use std::sync::Arc;

use app::actions::describe_activity::describe_activity;
use app::actions::detail_rows::{DetailRow, Folds, Inset, detail_rows, stack_trace_text};
use app::actions::load_issue_details::{DetailAnswer, DetailPart, DetailQuery, EventChoice, LoadedDetails};
use app::models::event::StackFrame;
use app::models::event_details::{DetailField, DetailedBreadcrumb, DetailedFrame, EventDetails, Trace};
use app::models::issue_details::{IssueActivity, IssueDetails};
use app::services::sentry_details_json::{
    parse_attachments, parse_event_details, parse_feedback, parse_issue_details, parse_suspect_commits,
    parse_tag_spreads,
};
use app::support::errors::AppError;
use jiff::tz::TimeZone;
use serde_json::json;

fn full_event() -> EventDetails {
    parse_event_details(include_str!("fixtures/issue_details/event.json")).unwrap()
}

fn full_issue() -> IssueDetails {
    parse_issue_details(include_str!("fixtures/issue_details/issue.json")).unwrap()
}

/// Asks and answers one query, and returns what to ask next.
fn load(details: &mut LoadedDetails, query: DetailQuery, answer: Result<DetailAnswer, AppError>) -> Vec<DetailQuery> {
    details.start(&query, 1);
    details.receive(query.part(), 1, answer)
}

fn load_event(details: &mut LoadedDetails, event: EventDetails) -> Vec<DetailQuery> {
    let answer = Ok(DetailAnswer::Event(Box::new(event)));
    load(details, DetailQuery::Event(EventChoice::Latest), answer)
}

fn load_issue(details: &mut LoadedDetails, issue: IssueDetails) -> Vec<DetailQuery> {
    load(details, DetailQuery::Issue, Ok(DetailAnswer::Issue(Box::new(issue))))
}

fn details_of(event: EventDetails) -> LoadedDetails {
    let mut details = LoadedDetails::new("12", "web-backend");
    load_event(&mut details, event);
    details
}

fn full_details() -> LoadedDetails {
    let mut details = details_of(full_event());
    load_issue(&mut details, full_issue());
    let tags = parse_tag_spreads(include_str!("fixtures/issue_details/tags.json")).unwrap();
    load(
        &mut details,
        DetailQuery::TagSpreads,
        Ok(DetailAnswer::TagSpreads(tags)),
    );
    let feedback = parse_feedback(include_str!("fixtures/issue_details/feedback.json")).unwrap();
    load(
        &mut details,
        DetailQuery::Feedback,
        Ok(DetailAnswer::Feedback(feedback)),
    );
    let attachments = parse_attachments(include_str!("fixtures/issue_details/attachments.json")).unwrap();
    load(
        &mut details,
        DetailQuery::Attachments,
        Ok(DetailAnswer::Attachments(attachments)),
    );
    let commits = parse_suspect_commits(include_str!("fixtures/issue_details/commits.json")).unwrap();
    let commits_query = DetailQuery::SuspectCommits {
        event_id: "4f1c9e0b7a2d4c58b6e3d1f0a9c87b65".to_string(),
    };
    load(&mut details, commits_query, Ok(DetailAnswer::SuspectCommits(commits)));
    details
}

fn rows_of(details: &LoadedDetails, opened: &[&str]) -> Vec<DetailRow> {
    let mut folds = Folds::default();
    for fold_id in opened {
        folds.toggle(fold_id);
    }
    detail_rows(details, &folds, &TimeZone::UTC)
}

fn section_titles(rows: &[DetailRow]) -> Vec<&'static str> {
    rows.iter()
        .filter_map(|row| match row {
            DetailRow::Section { title, .. } => Some(*title),
            _ => None,
        })
        .collect()
}

/// The rows of one section, without its headline.
fn section<'a>(rows: &'a [DetailRow], wanted: &str) -> &'a [DetailRow] {
    let is_section = |row: &DetailRow| matches!(row, DetailRow::Section { .. });
    let start = rows
        .iter()
        .position(|row| matches!(row, DetailRow::Section { title, .. } if *title == wanted))
        .unwrap_or_else(|| panic!("no section {wanted}"));
    let after = &rows[start + 1..];
    &after[..after.iter().position(is_section).unwrap_or(after.len())]
}

fn field_text(rows: &[DetailRow], wanted: &str) -> Option<String> {
    rows.iter().find_map(|row| match row {
        DetailRow::Field { name, text, .. } if name == wanted => Some(text.to_string()),
        _ => None,
    })
}

fn frames(rows: &[DetailRow]) -> Vec<(String, bool)> {
    rows.iter()
        .filter_map(|row| match row {
            DetailRow::Frame { function, is_open, .. } => Some((function.clone(), *is_open)),
            _ => None,
        })
        .collect()
}

fn folds_of(rows: &[DetailRow]) -> Vec<(String, String)> {
    rows.iter()
        .filter_map(|row| match row {
            DetailRow::Fold { fold_id, text, .. } => Some((fold_id.clone(), text.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn everything_loaded_shows_every_section_in_order() {
    let rows = rows_of(&full_details(), &[]);
    assert_eq!(
        section_titles(&rows),
        vec![
            "Overview",
            "Error",
            "Breadcrumbs",
            "Request",
            "Affected user",
            "Tags and contexts",
            "Additional data",
            "More from this event",
            "Activity",
            "Suspect commits",
            "Attachments",
        ]
    );
    assert_eq!(
        field_text(section(&rows, "Affected user"), "email").as_deref(),
        Some("noor@example.com")
    );
    let request = section(&rows, "Request");
    assert_eq!(
        field_text(request, "URL").as_deref(),
        Some("https://shop.example.com/checkout")
    );
    assert_eq!(field_text(request, "coupon").as_deref(), Some("WINTER"));
    assert_eq!(field_text(request, "Content-Type").as_deref(), Some("application/json"));
    let tags = section(&rows, "Tags and contexts");
    assert_eq!(field_text(tags, "server_name").as_deref(), Some("web-2"));
    assert_eq!(field_text(tags, "arch").as_deref(), Some("x86_64"));
    assert_eq!(
        field_text(section(&rows, "Additional data"), "payment_method").as_deref(),
        Some("card")
    );
    assert_eq!(
        field_text(section(&rows, "Attachments"), "checkout-state.json").as_deref(),
        Some("application/json, 2 KB, 23 Dec 2026, 14:41, from this event")
    );
    assert!(matches!(
        &section(&rows, "Suspect commits")[0],
        DetailRow::Activity { text, .. } if text == "Robin Vale in 9d2e7c41"
    ));
}

#[test]
fn sections_without_data_are_left_out() {
    let mut details = details_of(EventDetails {
        user: vec![DetailField {
            name: "id".to_string(),
            value: "7".into(),
        }],
        ..EventDetails::default()
    });
    assert_eq!(section_titles(&rows_of(&details, &[])), vec!["Affected user"]);
    load_event(&mut details, EventDetails::default());
    assert!(rows_of(&details, &[]).is_empty());
}

#[test]
fn a_folded_section_keeps_only_its_headline() {
    let rows = rows_of(&full_details(), &["section-breadcrumbs", "section-other"]);
    assert!(section(&rows, "Breadcrumbs").is_empty());
    assert!(!section(&rows, "More from this event").is_empty());
}

#[test]
fn folds_of_sections_outlive_the_event_and_others_do_not() {
    let mut folds = Folds::default();
    folds.toggle("section-user");
    folds.toggle("exception-0-frame-0");
    folds.keep_sections();
    let mut only_section = Folds::default();
    only_section.toggle("section-user");
    assert_eq!(folds, only_section);
    folds.toggle("section-user");
    assert_eq!(folds, Folds::default());
}

#[test]
fn the_overview_shows_counts_releases_and_the_main_tags() {
    let rows = rows_of(&full_details(), &[]);
    let DetailRow::Section { summary, .. } = &rows[0] else {
        panic!("the overview comes first");
    };
    assert_eq!(summary, "1,284 events, 312 users affected");
    let overview = section(&rows, "Overview");
    let DetailRow::Charts(charts) = &overview[0] else {
        panic!("no charts");
    };
    assert_eq!(charts[0].bars.len(), 24);
    assert_eq!(charts[1].bars.len(), 30);
    let highest = charts[0].bars.iter().map(|bar| bar.percent).max();
    assert_eq!(highest, Some(100));
    assert_eq!(charts[0].bars[0].label, "22 Dec, 16:00: 4 events");
    assert_eq!(
        field_text(overview, "First seen").as_deref(),
        Some("26 Nov 2026, 09:12, in release web-backend@2.11.0")
    );
    assert_eq!(
        field_text(overview, "Browser").as_deref(),
        Some("Chrome 143.0 (62%), Safari 26.1 (24%), Firefox 146.0 (9%)")
    );
    assert_eq!(folds_of(overview)[0].1, "Spread of 5 tags");
    let is_share = |row: &DetailRow| matches!(row, DetailRow::TagShare { .. });
    assert!(!overview.iter().any(is_share));

    let opened_rows = rows_of(&full_details(), &["fold-tag-spreads"]);
    let shares: Vec<(Option<&str>, &str, u64)> = opened_rows
        .iter()
        .filter_map(|row| match row {
            DetailRow::TagShare {
                key, value, percent, ..
            } => Some((key.as_deref(), value.as_str(), *percent)),
            _ => None,
        })
        .collect();
    assert_eq!(shares[0], (Some("browser"), "Chrome 143.0", 62));
    assert_eq!(shares[1], (None, "Safari 26.1", 24));
    assert!(shares.contains(&(None, "web-1", 49)));
}

#[test]
fn rows_stand_in_under_what_they_belong_to() {
    let rows = rows_of(&full_details(), &["exception-0-frame-0-variables"]);
    let inset_of = |wanted: &str| {
        rows.iter().find_map(|row| match row {
            DetailRow::Field { name, inset, .. } if name == wanted => Some(*inset),
            DetailRow::Text { text, inset, .. } if text.starts_with(wanted) => Some(*inset),
            _ => None,
        })
    };
    assert_eq!(inset_of("cart"), Some(Inset::Frame));
    assert_eq!(inset_of("Only happens"), Some(Inset::Activity));
    assert_eq!(inset_of("Expire carts"), Some(Inset::Activity));
    assert_eq!(inset_of("Cannot read"), Some(Inset::None));
    assert_eq!(inset_of("Method"), Some(Inset::None));
}

#[test]
fn the_last_exception_comes_first_and_library_frames_are_folded() {
    let details = full_details();
    let rows = rows_of(&details, &[]);
    let error = section(&rows, "Error");
    let titles: Vec<&str> = error
        .iter()
        .filter_map(|row| match row {
            DetailRow::Trace { title, .. } => Some(title.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(titles, vec!["TypeError", "Caused by: LookupError"]);
    assert_eq!(
        frames(error),
        vec![
            ("calculateOrderTotal".to_string(), true),
            ("placeOrder".to_string(), true),
            ("get".to_string(), true),
        ]
    );
    let fold_texts: Vec<String> = folds_of(error).into_iter().map(|(_, text)| text).collect();
    assert_eq!(
        fold_texts,
        vec![
            "Local variables (2)",
            "1 library frame",
            "Local variables (1)",
            "2 library frames"
        ]
    );
    let opened_rows = rows_of(&details, &["exception-0-libraries-3", "exception-0-frame-0-variables"]);
    let opened_error = section(&opened_rows, "Error");
    assert!(frames(opened_error).contains(&("dispatch".to_string(), false)));
    assert_eq!(field_text(opened_error, "cart").as_deref(), Some("undefined"));
}

#[test]
fn a_trace_of_only_library_frames_shows_them() {
    let library_frame = |function: &str| DetailedFrame {
        frame: StackFrame {
            function: Some(function.to_string()),
            source_lines: vec![(1, "code".to_string())],
            ..StackFrame::default()
        },
        variables: Vec::new(),
    };
    let details = details_of(EventDetails {
        exceptions: vec![Trace {
            frames: vec![library_frame("first"), library_frame("last")],
            ..Trace::default()
        }],
        ..EventDetails::default()
    });
    assert_eq!(
        frames(&rows_of(&details, &[])),
        vec![("last".to_string(), true), ("first".to_string(), false)]
    );
}

#[test]
fn breadcrumbs_are_newest_last_and_the_earlier_ones_are_folded() {
    let breadcrumbs = (0..25)
        .map(|number| DetailedBreadcrumb {
            time: Some(format!("2026-12-23T10:00:{number:02}Z")),
            message: Some(format!("step {number}").into()),
            ..DetailedBreadcrumb::default()
        })
        .collect();
    let details = details_of(EventDetails {
        breadcrumbs,
        ..EventDetails::default()
    });
    let steps = |rows: &[DetailRow]| -> Vec<(String, String)> {
        rows.iter()
            .filter_map(|row| match row {
                DetailRow::Breadcrumb { time, text, .. } => Some((time.clone(), text.to_string())),
                _ => None,
            })
            .collect()
    };
    let rows = rows_of(&details, &[]);
    let shown_steps = steps(&rows);
    assert_eq!(shown_steps.len(), 10);
    assert_eq!(shown_steps[9], ("10:00:24".to_string(), "step 24".to_string()));
    assert_eq!(folds_of(&rows)[0].1, "15 earlier steps");
    assert_eq!(steps(&rows_of(&details, &["fold-earlier-breadcrumbs"])).len(), 25);
}

#[test]
fn a_huge_body_is_cut_and_opens_in_small_pieces() {
    let body: Arc<str> = "0123456789".repeat(100_000).into();
    let mut event = full_event();
    if let Some(request) = &mut event.request {
        request.body = Some(body.clone());
    }
    let details = details_of(event);
    let texts = |rows: &[DetailRow]| -> Vec<Arc<str>> {
        section(rows, "Request")
            .iter()
            .filter_map(|row| match row {
                DetailRow::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    };
    let rows = rows_of(&details, &[]);
    assert_eq!(texts(&rows).len(), 1);
    assert_eq!(texts(&rows)[0].len(), 1_000);
    assert!(rows.iter().any(|row| matches!(
        row,
        DetailRow::ShowAll { fold_id, label, full_text, .. }
            if fold_id == "request-body-all" && label == "Show all (1,000,000 characters)" && *full_text == body
    )));

    let opened_rows = rows_of(&details, &["request-body-all"]);
    let pieces = texts(&opened_rows);
    assert!(pieces.iter().all(|piece| piece.len() <= 2_000));
    assert_eq!(pieces.concat(), &*body);
}

#[test]
fn a_text_with_many_lines_or_wide_characters_is_cut_at_whole_characters() {
    let mut details = details_of(EventDetails {
        message: Some("line\n".repeat(100).into()),
        ..EventDetails::default()
    });
    let message = |rows: &[DetailRow]| match &section(rows, "Error")[0] {
        DetailRow::Text { text, .. } => text.to_string(),
        row => panic!("{row:?}"),
    };
    assert_eq!(message(&rows_of(&details, &[])).lines().count(), 12);
    load_event(
        &mut details,
        EventDetails {
            message: Some("\u{1F41E}".repeat(5_000).into()),
            ..EventDetails::default()
        },
    );
    assert_eq!(message(&rows_of(&details, &[])).chars().count(), 1_000);
}

#[test]
fn hundreds_of_frames_and_long_source_lines_stay_small() {
    let frames = (0..500)
        .map(|number| DetailedFrame {
            frame: StackFrame {
                function: Some(format!("step{number}")),
                line: Some(1),
                is_in_app: true,
                source_lines: vec![(1, "x".repeat(50_000))],
                ..StackFrame::default()
            },
            variables: Vec::new(),
        })
        .collect();
    let details = details_of(EventDetails {
        exceptions: vec![Trace {
            frames,
            ..Trace::default()
        }],
        ..EventDetails::default()
    });
    let rows = rows_of(&details, &[]);
    let widest_line = rows
        .iter()
        .filter_map(|row| match row {
            DetailRow::Source { lines, .. } => lines.iter().map(|(_, line)| line.len()).max(),
            _ => None,
        })
        .max();
    assert_eq!(widest_line, Some(303));
    let opened_rows = rows_of(&details, &["exception-0-frame-0-source"]);
    let shown_chars: usize = opened_rows
        .iter()
        .map(|row| match row {
            DetailRow::Text { text, .. } => text.len(),
            _ => 0,
        })
        .sum();
    assert_eq!(shown_chars, 50_003);
}

#[test]
fn a_failed_part_says_why_beside_the_parts_that_loaded() {
    let mut details = details_of(full_event());
    load(
        &mut details,
        DetailQuery::Issue,
        Err(AppError::SentryStatus { status: 502 }),
    );
    let rows = rows_of(&details, &[]);
    assert_eq!(
        section(&rows, "Overview")[0],
        DetailRow::Failed {
            part: DetailPart::Issue,
            message: "Could not load the overview and the activity: Sentry answered with HTTP 502, try again later"
                .to_string(),
        }
    );
    assert!(section_titles(&rows).contains(&"Error"));
    assert_eq!(details.retry_query(DetailPart::Issue), Some(DetailQuery::Issue));
    details.start(&DetailQuery::Issue, 2);
    assert!(details.failed_parts().is_empty());
}

#[test]
fn what_the_token_may_not_read_is_named_in_one_line() {
    let mut details = details_of(full_event());
    for query in [
        DetailQuery::Attachments,
        DetailQuery::SuspectCommits {
            event_id: "1".to_string(),
        },
    ] {
        load(&mut details, query, Err(AppError::SentryMissingScope));
    }
    let rows = rows_of(&details, &[]);
    let expected = "Left out, because your token may not read it: the attachments, the suspect commits.";
    assert_eq!(rows.last(), Some(&DetailRow::Note(expected.to_string())));
    assert!(!rows.iter().any(|row| matches!(row, DetailRow::Failed { .. })));
}

#[test]
fn loading_says_so_until_the_answer() {
    let mut details = LoadedDetails::new("12", "web-backend");
    for (query, request_number) in details.first_queries().into_iter().zip(1..) {
        details.start(&query, request_number);
    }
    let rows = rows_of(&details, &[]);
    assert_eq!(section(&rows, "Overview")[0], DetailRow::Note("Loading...".to_string()));
    assert!(rows.contains(&DetailRow::Note("Loading the event...".to_string())));
}

#[test]
fn an_answer_a_later_request_replaced_is_dropped() {
    let mut details = LoadedDetails::new("12", "web-backend");
    let query = DetailQuery::Event(EventChoice::Latest);
    details.start(&query, 1);
    details.start(&DetailQuery::Event(EventChoice::Oldest), 2);
    let answer = |event_id: &str| {
        Ok(DetailAnswer::Event(Box::new(EventDetails {
            id: Some(event_id.into()),
            ..EventDetails::default()
        })))
    };
    assert!(details.receive(DetailPart::Event, 1, answer("latest")).is_empty());
    assert!(details.event.value.is_none() && details.event.is_loading());
    let next_queries = details.receive(DetailPart::Event, 2, answer("oldest"));
    assert_eq!(
        next_queries,
        vec![DetailQuery::SuspectCommits {
            event_id: "oldest".to_string(),
        }]
    );
    assert!(!details.event.is_loading());
}

#[test]
fn feedback_is_asked_only_when_there_may_be_some() {
    let mut details = LoadedDetails::new("12", "web-backend");
    assert_eq!(load_issue(&mut details, full_issue()), vec![DetailQuery::Feedback]);
    let quiet_issue = IssueDetails {
        user_report_count: Some(0),
        ..full_issue()
    };
    assert!(load_issue(&mut details, quiet_issue).is_empty());
}

#[test]
fn the_neighbours_of_an_event_come_from_the_event() {
    let details = details_of(full_event());
    let previous_id = "0a1b2c3d4e5f60718293a4b5c6d7e8f9".to_string();
    assert_eq!(details.older_event(), Some(EventChoice::Exact(previous_id)));
    assert_eq!(details.newer_event(), None);
}

#[test]
fn the_activity_mixes_comments_and_feedback_newest_first() {
    let rows = rows_of(&full_details(), &[]);
    let texts: Vec<String> = section(&rows, "Activity")
        .iter()
        .filter_map(|row| match row {
            DetailRow::Activity { text, .. } => Some(text.clone()),
            DetailRow::Text { text, .. } => Some(format!("\"{text}\"")),
            _ => None,
        })
        .collect();
    assert_eq!(
        texts,
        vec![
            "User feedback from Noor Demo (noor@example.com)",
            "\"The page went blank when I pressed Place order.\"",
            "Robin Vale commented",
            "\"Only happens when the cart expired before checkout.\"",
            "Robin Vale assigned this issue to ada.example@example.com",
            "Sentry saw this issue come back in web-backend@2.14.0",
            "Ada Example resolved this issue",
            "Sentry saw this issue for the first time",
        ]
    );
}

#[test]
fn activities_are_put_into_words() {
    let cases = [
        (
            "set_priority",
            json!({"priority": "high", "reason": "issue_platform"}),
            "Sentry changed the priority to high (issue platform)",
        ),
        (
            "set_resolved_in_release",
            json!({"version": ""}),
            "Sentry resolved this issue in the next release",
        ),
        (
            "set_resolved_in_commit",
            json!({"commit": {"id": "9d2e7c41"}}),
            "Sentry resolved this issue in commit 9d2e7c41",
        ),
        (
            "assigned",
            json!({"assigneeType": "team", "assignee": "4"}),
            "Sentry assigned this issue to a team",
        ),
        (
            "merge",
            json!({"issues": [1, 2]}),
            "Sentry merged 2 issues into this one",
        ),
        (
            "create_issue",
            json!({"provider": "Jira", "title": "SHOP-7"}),
            "Sentry created Jira issue called SHOP-7",
        ),
        ("something_new", json!(null), "Sentry reported: something new"),
    ];
    for (kind, data, expected) in cases {
        let activity = IssueActivity {
            kind: kind.to_string(),
            data,
            ..IssueActivity::default()
        };
        assert_eq!(describe_activity(&activity), expected);
    }
}

#[test]
fn the_copied_stack_trace_has_every_frame() {
    let text = stack_trace_text(&full_event());
    assert!(text.starts_with("TypeError: Cannot read properties of undefined (reading 'total')\n"));
    assert!(text.contains("  at calculateOrderTotal (app/services/checkout.js:42:22)\n"));
    assert!(text.contains("  at remember (node_modules/framework/cache.js:54:9) [library]\n"));
    assert!(text.contains("\n\nLookupError: No cart for order ORD-1042\n"));
}
