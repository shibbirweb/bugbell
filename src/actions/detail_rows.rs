use std::collections::HashSet;
use std::sync::Arc;

use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::actions::describe_activity::describe_activity;
use crate::actions::describe_issue::{count_text, full_time};
use crate::actions::load_issue_details::{DetailPart, LoadedDetails};
use crate::models::event::StackFrame;
use crate::models::event_details::{DetailField, DetailedBreadcrumb, DetailedFrame, EventDetails, Trace};
use crate::models::issue_details::{EventCount, IssueDetails, TagSpread};
use crate::support::errors::AppError;

/// How far a row stands in, so it lines up with what it belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Inset {
    #[default]
    None,
    /// Under a frame of a stack trace.
    Frame,
    /// Under the text of an activity.
    Activity,
}

/// One line or block of the Details tab. The tab draws only the rows on screen, so a trace with hundreds of frames or a
/// body of a megabyte stays quick: no row holds more than a small piece of text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DetailRow {
    Section {
        fold_id: String,
        title: &'static str,
        summary: String,
        is_open: bool,
        has_copy_trace: bool,
    },
    Subtitle(String),
    /// A quiet line of Bugbell's own.
    Note(String),
    Failed {
        part: DetailPart,
        message: String,
    },
    Event {
        event_id: Arc<str>,
        time: String,
    },
    Charts(Vec<EventChart>),
    TagShare {
        /// Only on the first value of a tag.
        key: Option<String>,
        value: String,
        percent: u64,
        count: u64,
    },
    Trace {
        fold_id: String,
        title: String,
        note: Option<String>,
        is_open: bool,
    },
    Frame {
        fold_id: String,
        function: String,
        place: String,
        is_in_app: bool,
        is_open: bool,
        /// Whether there are source lines or variables to unfold.
        can_open: bool,
    },
    Source {
        lines: Vec<(u64, String)>,
        failed_line: Option<u64>,
    },
    /// A line that unfolds what is under it, such as the library frames between two frames of the app.
    Fold {
        fold_id: String,
        text: String,
        is_open: bool,
        inset: Inset,
    },
    Field {
        name: String,
        text: Arc<str>,
        is_code: bool,
        inset: Inset,
    },
    /// A text of its own, or the next piece of a long one.
    Text {
        text: Arc<str>,
        is_code: bool,
        inset: Inset,
    },
    ShowAll {
        fold_id: String,
        label: String,
        full_text: Arc<str>,
        inset: Inset,
    },
    Breadcrumb {
        time: String,
        category: String,
        level: Option<String>,
        text: Arc<str>,
    },
    Activity {
        time: String,
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventChart {
    pub title: &'static str,
    pub total: u64,
    pub bars: Vec<ChartBar>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartBar {
    pub label: String,
    pub count: u64,
    /// Of the highest bar.
    pub percent: u64,
}

/// What the user folded or unfolded. Everything else is as it is by default.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Folds {
    toggled: HashSet<String>,
}

impl Folds {
    pub fn toggle(&mut self, fold_id: &str) {
        if !self.toggled.remove(fold_id) {
            self.toggled.insert(fold_id.to_string());
        }
    }

    /// Keeps what the user did to whole sections, for the next event or issue.
    pub fn keep_sections(&mut self) {
        self.toggled.retain(|fold_id| fold_id.starts_with(SECTION_PREFIX));
    }

    fn is_open(&self, fold_id: &str, is_open_at_first: bool) -> bool {
        is_open_at_first != self.toggled.contains(fold_id)
    }
}

const SECTION_PREFIX: &str = "section-";

/// The rows of the Details tab for what is loaded so far. A section that Sentry has nothing for is left out.
pub fn detail_rows(details: &LoadedDetails, folds: &Folds, time_zone: &TimeZone) -> Vec<DetailRow> {
    let mut rows = Rows {
        rows: Vec::new(),
        folds,
        time_zone,
        inset: Inset::None,
    };
    rows.add_overview(details);
    match &details.event.value {
        Some(event) => rows.add_event(event),
        None if details.event.is_loading() => rows.add_note("Loading the event..."),
        None => {}
    }
    rows.add_failure(details, DetailPart::Event);
    rows.add_activity(details);
    rows.add_failure(details, DetailPart::Feedback);
    rows.add_suspect_commits(details);
    rows.add_failure(details, DetailPart::SuspectCommits);
    rows.add_attachments(details);
    rows.add_failure(details, DetailPart::Attachments);
    rows.add_missing_access(details);
    rows.rows
}

/// The whole stack trace as text for the clipboard, the failing frame first.
pub fn stack_trace_text(event: &EventDetails) -> String {
    let mut lines = Vec::new();
    for (position, trace) in event.exceptions.iter().rev().chain(&event.threads).enumerate() {
        if position > 0 {
            lines.push(String::new());
        }
        let title = trace.title.as_deref().unwrap_or("Unknown exception");
        lines.push(match &trace.message {
            Some(message) => format!("{title}: {message}"),
            None => title.to_string(),
        });
        for frame in trace.frames.iter().rev() {
            let library_mark = if frame.frame.is_in_app { "" } else { " [library]" };
            let function = function_name(&frame.frame);
            lines.push(format!("  at {function} ({}){library_mark}", frame_place(&frame.frame)));
        }
    }
    lines.join("\n")
}

/// One line of the activity, with what somebody wrote.
struct TimelineEntry<'a> {
    sentry_time: Option<&'a str>,
    text: String,
    comment: Option<Arc<str>>,
}

struct Rows<'a> {
    rows: Vec<DetailRow>,
    folds: &'a Folds,
    time_zone: &'a TimeZone,
    /// Of the rows that are added next.
    inset: Inset,
}

impl Rows<'_> {
    fn add_overview(&mut self, details: &LoadedDetails) {
        let is_loading = details.issue.is_loading() && details.issue.value.is_none();
        let failures = [DetailPart::Issue, DetailPart::TagSpreads].map(|part| visible_failure(details, part));
        let has_failure = failures.iter().any(Option::is_some);
        let tag_spreads = details.tag_spreads.value.as_deref().unwrap_or_default();
        if !is_loading && !has_failure && details.issue.value.is_none() && tag_spreads.is_empty() {
            return;
        }
        let summary = details.issue.value.as_ref().map(overview_summary).unwrap_or_default();
        if !self.add_section("overview", "Overview", summary, true) {
            return;
        }
        if is_loading {
            self.add_note("Loading...");
        }
        if let Some(issue) = &details.issue.value {
            self.add_issue_overview(issue);
        }
        self.add_failure(details, DetailPart::Issue);
        self.add_tag_spreads(tag_spreads);
        self.add_failure(details, DetailPart::TagSpreads);
        if let Some(issue) = &details.issue.value
            && !issue.other.is_empty()
            && self.add_fold("fold-more-issue", "More about this issue".to_string(), false)
        {
            self.add_fields("issue", &issue.other, false);
        }
    }

    fn add_issue_overview(&mut self, issue: &IssueDetails) {
        let charts: Vec<EventChart> = [
            ("Last 24 hours", &issue.last_24_hours, "%-d %b, %H:%M"),
            ("Last 30 days", &issue.last_30_days, "%-d %b"),
        ]
        .into_iter()
        .filter(|(_, counts, _)| !counts.is_empty())
        .map(|(title, counts, time_format)| event_chart(title, counts, time_format, self.time_zone))
        .collect();
        if !charts.is_empty() {
            self.rows.push(DetailRow::Charts(charts));
        }
        for (name, sentry_time, release) in [
            ("First seen", &issue.first_seen, &issue.first_release),
            ("Last seen", &issue.last_seen, &issue.last_release),
        ] {
            let time = sentry_time
                .as_deref()
                .map(|sentry_time| self.date_and_time(sentry_time));
            let release = release.as_ref().map(|release| format!("in release {release}"));
            let parts: Vec<String> = [time, release].into_iter().flatten().collect();
            if !parts.is_empty() {
                self.add_text_field(name, &parts.join(", "));
            }
        }
    }

    /// One line for each main tag, so the error is not far down. The bars of all tags are folded under them.
    fn add_tag_spreads(&mut self, tag_spreads: &[TagSpread]) {
        let main_tags = [
            ("Browser", "browser"),
            ("System", "os"),
            ("Environment", "environment"),
            ("Release", "release"),
        ];
        for (name, key) in main_tags {
            if let Some(tag_spread) = tag_spreads.iter().find(|tag_spread| tag_spread.key == key) {
                self.add_text_field(name, &top_values_text(tag_spread));
            }
        }
        if tag_spreads.is_empty() {
            return;
        }
        let text = format!("Spread of {}", count_text(count(tag_spreads.len()), "tag", "tags"));
        if self.add_fold("fold-tag-spreads", text, false) {
            for tag_spread in tag_spreads {
                self.add_tag_spread(tag_spread);
            }
        }
    }

    fn add_tag_spread(&mut self, tag_spread: &TagSpread) {
        for (position, value) in tag_spread.values.iter().enumerate() {
            self.rows.push(DetailRow::TagShare {
                key: (position == 0).then(|| tag_spread.key.clone()),
                value: shortened(&value.value, 200),
                percent: percent_of(value.count, tag_spread.total),
                count: value.count,
            });
        }
    }

    fn add_event(&mut self, event: &EventDetails) {
        if let Some(event_id) = &event.id {
            self.rows.push(DetailRow::Event {
                event_id: event_id.clone(),
                time: event
                    .created_at
                    .as_deref()
                    .map(|created_at| self.date_and_time(created_at))
                    .unwrap_or_default(),
            });
        }
        self.add_error(event);
        if !event.evidence.is_empty() && self.add_section("evidence", "Evidence", String::new(), true) {
            self.add_fields("evidence", &event.evidence, false);
        }
        self.add_breadcrumbs(&event.breadcrumbs);
        self.add_request(event);
        if !event.user.is_empty() && self.add_section("user", "Affected user", String::new(), true) {
            self.add_fields("user", &event.user, false);
        }
        self.add_tags_and_contexts(event);
        let additional_count = count_text(count(event.additional_data.len()), "value", "values");
        if !event.additional_data.is_empty()
            && self.add_section("additional", "Additional data", additional_count, true)
        {
            self.add_fields("additional", &event.additional_data, true);
        }
        if !event.other.is_empty() && self.add_section("other", "More from this event", String::new(), false) {
            self.add_fields("other", &event.other, false);
        }
    }

    fn add_error(&mut self, event: &EventDetails) {
        if event.message.is_none() && event.exceptions.is_empty() && event.threads.is_empty() {
            return;
        }
        let summary = match event.exceptions.len() {
            0 | 1 => String::new(),
            exception_count => format!("{exception_count} in a chain, the last one first"),
        };
        let has_frames = event
            .exceptions
            .iter()
            .chain(&event.threads)
            .any(|trace| !trace.frames.is_empty());
        let fold_id = section_id("error");
        let is_open = self.folds.is_open(&fold_id, true);
        self.rows.push(DetailRow::Section {
            fold_id,
            title: "Error",
            summary,
            is_open,
            has_copy_trace: has_frames,
        });
        if !is_open {
            return;
        }
        if let Some(message) = &event.message {
            self.add_long_text("message", message, false);
        }
        for (position, trace) in event.exceptions.iter().rev().enumerate() {
            let title = trace.title.as_deref().unwrap_or("Unknown exception");
            let title = if position > 0 {
                format!("Caused by: {title}")
            } else {
                title.to_string()
            };
            self.add_trace(&format!("exception-{position}"), title, trace, true);
        }
        for (position, thread) in event.threads.iter().enumerate() {
            let title = thread.title.clone().unwrap_or_default();
            self.add_trace(&format!("thread-{position}"), title, thread, thread.note.is_some());
        }
    }

    /// The frames of the app stand on their own with their source; runs of library frames are folded into one line. A trace
    /// without any frame of the app shows all its frames instead.
    fn add_trace(&mut self, trace_id: &str, title: String, trace: &Trace, is_open_at_first: bool) {
        let is_open = self.folds.is_open(trace_id, is_open_at_first);
        self.rows.push(DetailRow::Trace {
            fold_id: trace_id.to_string(),
            title: shortened(&title, 300),
            note: trace.note.as_deref().map(|note| shortened(note, 300)),
            is_open,
        });
        if !is_open {
            return;
        }
        if let Some(message) = &trace.message {
            self.add_long_text(&format!("{trace_id}-message"), message, false);
        }
        let frames: Vec<(usize, &DetailedFrame)> = trace.frames.iter().rev().enumerate().collect();
        let has_app_frames = frames.iter().any(|(_, frame)| frame.frame.is_in_app);
        if !has_app_frames {
            for (position, frame) in frames {
                self.add_frame(trace_id, position, frame, position == 0);
            }
            return;
        }
        for run in frames.chunk_by(|(_, left), (_, right)| left.frame.is_in_app == right.frame.is_in_app) {
            let (first_position, first_frame) = run[0];
            let is_app_run = first_frame.frame.is_in_app;
            let text = count_text(count(run.len()), "library frame", "library frames");
            if is_app_run || self.add_fold(&format!("{trace_id}-libraries-{first_position}"), text, false) {
                for (position, frame) in run {
                    self.add_frame(trace_id, *position, frame, is_app_run);
                }
            }
        }
    }

    fn add_frame(&mut self, trace_id: &str, position: usize, frame: &DetailedFrame, is_open_at_first: bool) {
        let fold_id = format!("{trace_id}-frame-{position}");
        let can_open = !frame.frame.source_lines.is_empty() || !frame.variables.is_empty();
        let is_open = can_open && self.folds.is_open(&fold_id, is_open_at_first);
        self.rows.push(DetailRow::Frame {
            fold_id: fold_id.clone(),
            function: shortened(function_name(&frame.frame), 300),
            place: shortened(&frame_place(&frame.frame), 500),
            is_in_app: frame.frame.is_in_app,
            is_open,
            can_open,
        });
        if !is_open {
            return;
        }
        let outer_inset = std::mem::replace(&mut self.inset, Inset::Frame);
        self.add_source(&fold_id, &frame.frame);
        if !frame.variables.is_empty() {
            let text = format!("Local variables ({})", frame.variables.len());
            let variables_id = format!("{fold_id}-variables");
            if self.add_fold(&variables_id, text, false) {
                self.add_fields(&variables_id, &frame.variables, true);
            }
        }
        self.inset = outer_inset;
    }

    /// Lines of minified code can be very long. They are cut until the user asks for all of them.
    fn add_source(&mut self, frame_id: &str, frame: &StackFrame) {
        let max_line_chars = 300;
        if frame.source_lines.is_empty() {
            return;
        }
        let is_cut = frame
            .source_lines
            .iter()
            .any(|(_, line)| is_longer(line, max_line_chars));
        let source_id = format!("{frame_id}-source");
        let is_whole = is_cut && self.folds.is_open(&source_id, false);
        if !is_whole {
            let lines = frame.source_lines.iter();
            self.rows.push(DetailRow::Source {
                lines: lines
                    .map(|(line_number, line)| (*line_number, shortened(line, max_line_chars)))
                    .collect(),
                failed_line: frame.line,
            });
        }
        if is_cut {
            let whole_lines: Vec<String> = frame
                .source_lines
                .iter()
                .map(|(line_number, line)| format!("{line_number}  {line}"))
                .collect();
            let whole_source: Arc<str> = whole_lines.join("\n").into();
            if is_whole {
                self.add_pieces(&whole_source, true);
            }
            self.add_show_all(source_id, is_whole, &whole_source);
        }
    }

    /// Newest last, as they happened. Only the last ones show until the user asks for the earlier ones.
    fn add_breadcrumbs(&mut self, breadcrumbs: &[DetailedBreadcrumb]) {
        let shown_count = 10;
        if breadcrumbs.is_empty() {
            return;
        }
        let summary = count_text(count(breadcrumbs.len()), "step", "steps");
        if !self.add_section("breadcrumbs", "Breadcrumbs", summary, true) {
            return;
        }
        let earlier_count = breadcrumbs.len().saturating_sub(shown_count);
        let is_showing_earlier = earlier_count > 0
            && self.add_fold(
                "fold-earlier-breadcrumbs",
                count_text(count(earlier_count), "earlier step", "earlier steps"),
                false,
            );
        let first_shown = if is_showing_earlier { 0 } else { earlier_count };
        for (position, breadcrumb) in breadcrumbs.iter().enumerate().skip(first_shown) {
            let text = breadcrumb_text(breadcrumb);
            let time = breadcrumb
                .time
                .as_deref()
                .map(|sentry_time| time_text(sentry_time, "%H:%M:%S", self.time_zone))
                .unwrap_or_default();
            let row = |text: Arc<str>| DetailRow::Breadcrumb {
                time,
                category: shortened(breadcrumb.category.as_deref().unwrap_or("step"), 60),
                level: breadcrumb.level.as_deref().map(|level| shortened(level, 20)),
                text,
            };
            self.add_long(&format!("breadcrumb-{position}"), &text, false, row);
        }
    }

    fn add_request(&mut self, event: &EventDetails) {
        let Some(request) = &event.request else {
            return;
        };
        let has_fields = [&request.query, &request.headers, &request.cookies, &request.environment]
            .into_iter()
            .any(|fields| !fields.is_empty());
        if request.url.is_none() && request.method.is_none() && request.body.is_none() && !has_fields {
            return;
        }
        if !self.add_section("request", "Request", String::new(), true) {
            return;
        }
        if let Some(method) = &request.method {
            self.add_text_field("Method", method);
        }
        if let Some(url) = &request.url {
            self.add_long_field("request-url", "URL", url, false);
        }
        if !request.query.is_empty() {
            self.rows.push(DetailRow::Subtitle("Query".to_string()));
            self.add_fields("request-query", &request.query, false);
        }
        if let Some(body) = &request.body {
            self.rows.push(DetailRow::Subtitle("Body".to_string()));
            self.add_long_text("request-body", body, true);
        }
        for (title, id, fields) in [
            ("Headers", "request-headers", &request.headers),
            ("Cookies", "request-cookies", &request.cookies),
            ("Server environment", "request-environment", &request.environment),
        ] {
            if !fields.is_empty() {
                self.rows.push(DetailRow::Subtitle(title.to_string()));
                self.add_fields(id, fields, false);
            }
        }
    }

    fn add_tags_and_contexts(&mut self, event: &EventDetails) {
        if event.tags.is_empty() && event.contexts.is_empty() {
            return;
        }
        let mut counts = Vec::new();
        if !event.tags.is_empty() {
            counts.push(count_text(count(event.tags.len()), "tag", "tags"));
        }
        if !event.contexts.is_empty() {
            counts.push(count_text(count(event.contexts.len()), "context", "contexts"));
        }
        if !self.add_section("tags", "Tags and contexts", counts.join(", "), true) {
            return;
        }
        if !event.tags.is_empty() {
            self.rows.push(DetailRow::Subtitle("Tags".to_string()));
            self.add_fields("tag", &event.tags, false);
        }
        for (position, context) in event.contexts.iter().enumerate() {
            self.rows
                .push(DetailRow::Subtitle(shortened(&context_title(&context.name), 100)));
            self.add_fields(&format!("context-{position}"), &context.fields, false);
        }
    }

    /// Newest first: what people and Sentry did, their comments, and what users of the app wrote.
    fn add_activity(&mut self, details: &LoadedDetails) {
        let activity = details
            .issue
            .value
            .as_ref()
            .map(|issue| issue.activity.as_slice())
            .unwrap_or_default();
        let feedback = details.feedback.value.as_deref().unwrap_or_default();
        let mut entries: Vec<TimelineEntry> = Vec::new();
        for entry in activity {
            let comment = entry.data["text"].as_str().map(Arc::from);
            entries.push(TimelineEntry {
                sentry_time: entry.time.as_deref(),
                text: describe_activity(entry),
                comment,
            });
        }
        for report in feedback {
            let name = report.name.as_deref().unwrap_or("Someone");
            let email = report.email.as_deref().filter(|email| *email != name);
            let author = match email {
                Some(email) => format!("{name} ({email})"),
                None => name.to_string(),
            };
            entries.push(TimelineEntry {
                sentry_time: report.time.as_deref(),
                text: format!("User feedback from {author}"),
                comment: Some(report.comments.clone()),
            });
        }
        if entries.is_empty() {
            return;
        }
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.sentry_time.and_then(read_time)));
        let summary = count_text(count(entries.len()), "entry", "entries");
        if !self.add_section("activity", "Activity", summary, true) {
            return;
        }
        for (position, entry) in entries.into_iter().enumerate() {
            let time = entry
                .sentry_time
                .map(|sentry_time| self.date_and_time(sentry_time))
                .unwrap_or_default();
            self.rows.push(DetailRow::Activity {
                time,
                text: shortened(&entry.text, 500),
            });
            if let Some(comment) = entry.comment {
                self.inset = Inset::Activity;
                self.add_long_text(&format!("comment-{position}"), &comment, false);
                self.inset = Inset::None;
            }
        }
    }

    fn add_suspect_commits(&mut self, details: &LoadedDetails) {
        let commits = details.suspect_commits.value.as_deref().unwrap_or_default();
        let summary = count(commits.len()).to_string();
        if commits.is_empty() || !self.add_section("commits", "Suspect commits", summary, true) {
            return;
        }
        for (position, commit) in commits.iter().enumerate() {
            let author = commit.author.as_deref().unwrap_or("Unknown author");
            self.rows.push(DetailRow::Activity {
                time: commit
                    .time
                    .as_deref()
                    .map(|sentry_time| self.date_and_time(sentry_time))
                    .unwrap_or_default(),
                text: shortened(&format!("{author} in {}", commit.id), 300),
            });
            if !commit.message.is_empty() {
                self.inset = Inset::Activity;
                self.add_long_text(&format!("commit-{position}"), &commit.message, false);
                self.inset = Inset::None;
            }
        }
    }

    fn add_attachments(&mut self, details: &LoadedDetails) {
        let attachments = details.attachments.value.as_deref().unwrap_or_default();
        let summary = count(attachments.len()).to_string();
        if attachments.is_empty() || !self.add_section("attachments", "Attachments", summary, true) {
            return;
        }
        let shown_event_id = details.event.value.as_ref().and_then(|event| event.id.as_deref());
        for attachment in attachments {
            let is_of_shown_event = attachment.event_id.is_some() && attachment.event_id.as_deref() == shown_event_id;
            let parts: Vec<String> = [
                attachment.content_type.clone(),
                attachment.bytes.map(size_text),
                attachment
                    .time
                    .as_deref()
                    .map(|sentry_time| self.date_and_time(sentry_time)),
                is_of_shown_event.then(|| "from this event".to_string()),
            ]
            .into_iter()
            .flatten()
            .collect();
            self.add_text_field(&shortened(&attachment.name, 200), &parts.join(", "));
        }
        self.add_note("Bugbell lists attachments but does not download them.");
    }

    fn add_failure(&mut self, details: &LoadedDetails, part: DetailPart) {
        if let Some(error) = visible_failure(details, part) {
            self.rows.push(DetailRow::Failed {
                part,
                message: format!("Could not load {}: {error}", part.label()),
            });
        }
    }

    /// One line for everything the token may not read. Bugbell never asks for a token that may do more.
    fn add_missing_access(&mut self, details: &LoadedDetails) {
        let unreadable_parts: Vec<&str> = details
            .failed_parts()
            .into_iter()
            .filter(|(_, error)| **error == AppError::SentryMissingScope)
            .map(|(part, _)| part.label())
            .collect();
        if !unreadable_parts.is_empty() {
            let text = format!(
                "Left out, because your token may not read it: {}.",
                unreadable_parts.join(", ")
            );
            self.add_note(&text);
        }
    }

    /// Adds the headline of a section and returns whether the section is open.
    fn add_section(&mut self, name: &str, title: &'static str, summary: String, is_open_at_first: bool) -> bool {
        let fold_id = section_id(name);
        let is_open = self.folds.is_open(&fold_id, is_open_at_first);
        self.rows.push(DetailRow::Section {
            fold_id,
            title,
            summary,
            is_open,
            has_copy_trace: false,
        });
        is_open
    }

    fn add_fold(&mut self, fold_id: &str, text: String, is_open_at_first: bool) -> bool {
        let is_open = self.folds.is_open(fold_id, is_open_at_first);
        self.rows.push(DetailRow::Fold {
            fold_id: fold_id.to_string(),
            text,
            is_open,
            inset: self.inset,
        });
        is_open
    }

    fn add_note(&mut self, text: &str) {
        self.rows.push(DetailRow::Note(text.to_string()));
    }

    fn add_fields(&mut self, owner_id: &str, fields: &[DetailField], is_code: bool) {
        for (position, field) in fields.iter().enumerate() {
            self.add_long_field(&format!("{owner_id}-{position}"), &field.name, &field.value, is_code);
        }
    }

    fn add_text_field(&mut self, name: &str, text: &str) {
        self.rows.push(DetailRow::Field {
            name: name.to_string(),
            text: text.into(),
            is_code: false,
            inset: self.inset,
        });
    }

    fn add_long_field(&mut self, id: &str, name: &str, text: &Arc<str>, is_code: bool) {
        let inset = self.inset;
        self.add_long(id, text, is_code, |text| DetailRow::Field {
            name: shortened(name, 200),
            text,
            is_code,
            inset,
        });
    }

    fn add_long_text(&mut self, id: &str, text: &Arc<str>, is_code: bool) {
        let inset = self.inset;
        self.add_long(id, text, is_code, |text| DetailRow::Text { text, is_code, inset });
    }

    /// Adds a text of any length. A very long one is cut, with a Show all that lays it out in pieces.
    fn add_long(&mut self, id: &str, text: &Arc<str>, is_code: bool, first_row: impl FnOnce(Arc<str>) -> DetailRow) {
        let first_piece = next_piece(text, 1_000, 12);
        if first_piece.len() == text.len() {
            self.rows.push(first_row(text.clone()));
            return;
        }
        let fold_id = format!("{id}-all");
        let is_whole = self.folds.is_open(&fold_id, false);
        self.rows.push(first_row(first_piece.trim_end_matches('\n').into()));
        if is_whole {
            self.add_pieces(&text[first_piece.len()..], is_code);
        }
        self.add_show_all(fold_id, is_whole, text);
    }

    fn add_pieces(&mut self, text: &str, is_code: bool) {
        let mut rest = text;
        while !rest.is_empty() {
            let piece = next_piece(rest, 2_000, 40);
            self.rows.push(DetailRow::Text {
                text: piece.trim_end_matches('\n').into(),
                is_code,
                inset: self.inset,
            });
            rest = &rest[piece.len()..];
        }
    }

    fn add_show_all(&mut self, fold_id: String, is_whole: bool, full_text: &Arc<str>) {
        let label = if is_whole {
            "Show less".to_string()
        } else {
            let char_count = count(full_text.chars().count());
            format!("Show all ({})", count_text(char_count, "character", "characters"))
        };
        self.rows.push(DetailRow::ShowAll {
            fold_id,
            label,
            full_text: full_text.clone(),
            inset: self.inset,
        });
    }

    fn date_and_time(&self, sentry_time: &str) -> String {
        full_time(Some(sentry_time), self.time_zone.clone()).unwrap_or_else(|| shortened(sentry_time, 40))
    }
}

/// An error that gets a line of its own. What the token may not read is named once, at the end.
fn visible_failure(details: &LoadedDetails, part: DetailPart) -> Option<&AppError> {
    details
        .failed_parts()
        .into_iter()
        .find(|(failed_part, _)| *failed_part == part)
        .map(|(_, error)| error)
        .filter(|error| **error != AppError::SentryMissingScope)
}

fn overview_summary(issue: &IssueDetails) -> String {
    let events = issue.event_count.map(|events| count_text(events, "event", "events"));
    let users = issue
        .user_count
        .map(|users| count_text(users, "user affected", "users affected"));
    let parts: Vec<String> = [events, users].into_iter().flatten().collect();
    parts.join(", ")
}

/// Such as "Chrome 143.0 (62%), Safari 26.1 (24%)".
fn top_values_text(tag_spread: &TagSpread) -> String {
    let shown_count = 3;
    let mut texts: Vec<String> = tag_spread
        .values
        .iter()
        .take(shown_count)
        .map(|value| {
            let percent = percent_text(percent_of(value.count, tag_spread.total));
            format!("{} ({percent})", shortened(&value.value, 60))
        })
        .collect();
    if tag_spread.values.len() > shown_count {
        texts.push("others".to_string());
    }
    texts.join(", ")
}

/// A share too small for a whole percent is not shown as none.
pub fn percent_text(percent: u64) -> String {
    if percent == 0 {
        return "<1%".to_string();
    }
    format!("{percent}%")
}

fn event_chart(title: &'static str, counts: &[EventCount], time_format: &str, time_zone: &TimeZone) -> EventChart {
    let highest = counts.iter().map(|count| count.count).max().unwrap_or(0);
    let bars = counts
        .iter()
        .map(|event_count| {
            let start = Timestamp::from_second(event_count.start)
                .map(|start| {
                    start
                        .to_zoned_datetime(time_zone.clone())
                        .strftime(time_format)
                        .to_string()
                })
                .unwrap_or_default();
            let events = count_text(event_count.count, "event", "events");
            ChartBar {
                label: format!("{start}: {events}"),
                count: event_count.count,
                percent: percent_of(event_count.count, highest),
            }
        })
        .collect();
    EventChart {
        title,
        total: counts.iter().fold(0, |sum, count| sum.saturating_add(count.count)),
        bars,
    }
}

fn breadcrumb_text(breadcrumb: &DetailedBreadcrumb) -> Arc<str> {
    let data: Vec<String> = breadcrumb
        .data
        .iter()
        .map(|field| format!("{}: {}", field.name, field.value))
        .collect();
    match (&breadcrumb.message, data.is_empty()) {
        (Some(message), true) => message.clone(),
        (Some(message), false) => format!("{message}\n{}", data.join("\n")).into(),
        (None, _) => data.join("\n").into(),
    }
}

fn function_name(frame: &StackFrame) -> &str {
    frame.function.as_deref().unwrap_or("(unknown function)")
}

fn frame_place(frame: &StackFrame) -> String {
    let mut place = frame.file.clone().unwrap_or_else(|| "unknown file".to_string());
    if let Some(line) = frame.line {
        place.push_str(&format!(":{line}"));
        if let Some(column) = frame.column {
            place.push_str(&format!(":{column}"));
        }
    }
    place
}

/// Sentry's names for contexts, written as its site does.
fn context_title(name: &str) -> String {
    match name {
        "os" => "Operating system".to_string(),
        "gpu" => "GPU".to_string(),
        _ => {
            let mut characters = name.chars();
            let first = characters.next().map(|first| first.to_uppercase().to_string());
            let title: String = first.into_iter().chain(characters.map(String::from)).collect();
            title.replace('_', " ")
        }
    }
}

fn section_id(name: &str) -> String {
    format!("{SECTION_PREFIX}{name}")
}

/// The start of a text, at most `max_chars` characters and `max_lines` lines, with the line break after it.
fn next_piece(text: &str, max_chars: usize, max_lines: usize) -> &str {
    let mut line_count = 0;
    for (char_count, (position, character)) in text.char_indices().enumerate() {
        if char_count == max_chars {
            return &text[..position];
        }
        if character == '\n' {
            line_count += 1;
            if line_count == max_lines {
                return &text[..=position];
            }
        }
    }
    text
}

fn is_longer(text: &str, max_chars: usize) -> bool {
    text.chars().nth(max_chars).is_some()
}

fn shortened(text: &str, max_chars: usize) -> String {
    match text.char_indices().nth(max_chars) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text.to_string(),
    }
}

fn size_text(bytes: u64) -> String {
    match bytes {
        0..1_000 => count_text(bytes, "byte", "bytes"),
        1_000..1_000_000 => format!("{} KB", bytes / 1_000),
        _ => format!("{}.{} MB", bytes / 1_000_000, bytes % 1_000_000 / 100_000),
    }
}

fn time_text(sentry_time: &str, time_format: &str, time_zone: &TimeZone) -> String {
    read_time(sentry_time)
        .map(|time| {
            time.to_zoned_datetime(time_zone.clone())
                .strftime(time_format)
                .to_string()
        })
        .unwrap_or_else(|| shortened(sentry_time, 20))
}

fn read_time(sentry_time: &str) -> Option<Timestamp> {
    sentry_time.parse().ok()
}

fn percent_of(part: u64, whole: u64) -> u64 {
    if whole == 0 {
        return 0;
    }
    (part.saturating_mul(100) / whole).min(100)
}

fn count(length: usize) -> u64 {
    u64::try_from(length).unwrap_or(u64::MAX)
}
