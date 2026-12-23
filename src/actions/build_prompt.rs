use std::path::Path;

use crate::actions::describe_event::event_value;
use crate::config::templates::PromptTemplate;
use crate::models::event::{Breadcrumb, Event, EventException, EventRequest, EventTag, StackFrame};
use crate::models::issue::{Assignee, AssigneeKind, Issue, Priority, SentryStatus};
use crate::support::action::Action;

/// The first prompt Claude Code gets for a launch action: its built-in template with the default text, filled from
/// the issue. Later and Ignore open no session, so they build no prompt.
pub fn build_prompt(action: Action, issue: &Issue, repo_path: Option<&Path>, note: Option<&str>) -> Option<String> {
    let template = PromptTemplate::builtin(action)?;
    Some(render(&template, issue, repo_path, note))
}

/// Fills a template from the issue: every placeholder of `placeholders` gets its value (a missing value becomes
/// empty), an unknown `{name}` stays as written, and the note goes where `{note}` is or under "Note from me:" at the
/// end.
pub fn render(template: &PromptTemplate, issue: &Issue, repo_path: Option<&Path>, note: Option<&str>) -> String {
    append_note(&render_for_editing(template, issue, repo_path, None), note)
}

/// Like `render`, but `{note}` stays in the text, so the user sees where a note typed later will go. The placeholders
/// of the latest event are filled from `event`; without one they say that it is not loaded.
pub fn render_for_editing(
    template: &PromptTemplate,
    issue: &Issue,
    repo_path: Option<&Path>,
    event: Option<&Event>,
) -> String {
    let body = place_safety_block(&template.body, template.include_safety_check);
    fill_placeholders(&body, |name| {
        let value = placeholder_value(name, issue, repo_path, event, template.include_safety_check)?;
        // The user's note is filled in later, and must not land inside a value that happens to say `{note}`.
        Some(value.replace("{note}", "{ note }"))
    })
}

/// Whether the text uses a placeholder that needs the issue's latest event from Sentry.
pub fn uses_latest_event(body: &str) -> bool {
    let mut is_used = false;
    fill_placeholders(body, |name| {
        is_used |= placeholders()
            .iter()
            .any(|placeholder| placeholder.name == name && placeholder.group == PlaceholderGroup::LatestEvent);
        None
    });
    is_used
}

/// One placeholder a template can use and what it means, as the Templates window lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placeholder {
    pub name: &'static str,
    pub meaning: &'static str,
    pub group: PlaceholderGroup,
}

/// Where a placeholder's value comes from. Only the latest event needs a request of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceholderGroup {
    Issue,
    LatestEvent,
}

impl PlaceholderGroup {
    pub fn label(self) -> &'static str {
        match self {
            PlaceholderGroup::Issue => "Issue",
            PlaceholderGroup::LatestEvent => "Latest event",
        }
    }
}

/// Every placeholder `render` fills, in the order the Templates window lists them. The one list the variables panel,
/// the unknown-name warning and the tests read.
pub fn placeholders() -> [Placeholder; 28] {
    let of_issue = |name, meaning| Placeholder {
        name,
        meaning,
        group: PlaceholderGroup::Issue,
    };
    let of_event = |name, meaning| Placeholder {
        name,
        meaning,
        group: PlaceholderGroup::LatestEvent,
    };
    [
        of_issue("link", "Link to the issue in Sentry"),
        of_issue("short_id", "The short id, such as WEB-BACKEND-3K"),
        of_issue("issue_id", "Sentry's issue number, as in the link"),
        of_issue("title", "The error message"),
        of_issue("project", "The Sentry project"),
        of_issue("repo", "The local repo folder mapped to the project"),
        of_issue("culprit", "Where in the code the error happened"),
        of_issue("level", "The kind of event: error, warning, ..."),
        of_issue("priority", "How urgent Sentry or a teammate rates it"),
        of_issue("events", "How many times the error happened"),
        of_issue("users", "How many users it affected"),
        of_issue("first_seen", "When Sentry first saw it"),
        of_issue("last_seen", "When Sentry last saw it"),
        of_issue("assignee", "Who it is assigned to in Sentry"),
        of_issue("sentry_status", "Unresolved, resolved or archived in Sentry"),
        of_issue(
            "note",
            "Your note from the Issue window; without it the note goes at the end",
        ),
        of_issue("details", "The issue header the built-in prompts start with"),
        of_issue("safety", "Where the safety check goes; without it, first"),
        of_event("stacktrace", "The error and its frames, the failing one first"),
        of_event("exception", "Only the error's type and message"),
        of_event("environment", "Where the app ran, such as production"),
        of_event("release", "The app's release"),
        of_event("tags", "The tags, without those about the user"),
        of_event("request", "Method and address, without the query"),
        of_event("breadcrumbs", "The last 10 steps before it, newest first"),
        of_event("event_time", "When this event happened"),
        of_event("event_link", "Link to this event in Sentry"),
        of_event("replay_link", "Link to its session replay"),
    ]
}

/// A made-up but realistic issue for the Templates window's preview and variables panel. Generic names only.
pub fn preview_issue() -> Issue {
    Issue {
        id: "4512987301".to_string(),
        short_id: "WEB-BACKEND-3K".to_string(),
        title: "TypeError: Cannot read properties of undefined (reading 'total')".to_string(),
        culprit: Some("app/services/checkout.js in calculateOrderTotal".to_string()),
        project: "web-backend".to_string(),
        permalink: "https://acme.sentry.io/issues/4512987301/".to_string(),
        level: Some("error".to_string()),
        priority: Some(Priority::High),
        count: Some(1284),
        user_count: Some(37),
        first_seen: Some("2026-12-02T08:14:09Z".to_string()),
        last_seen: Some("2026-12-18T16:41:55Z".to_string()),
        sentry_status: Some(SentryStatus::Unresolved),
        assignee: Some(Assignee {
            kind: AssigneeKind::User,
            id: "7".to_string(),
            name: "Ada Example".to_string(),
            email: None,
        }),
    }
}

/// The made-up latest event of the sample issue.
pub fn preview_event() -> Event {
    let text = |text: &str| Some(text.to_string());
    let tag = |key: &str, value: &str| EventTag {
        key: key.to_string(),
        value: value.to_string(),
    };
    let breadcrumb = |time: &str, category: &str, message: &str| Breadcrumb {
        time: text(time),
        category: text(category),
        message: text(message),
    };
    Event {
        id: text("4f1c9e0b7a2d4c58b6e3d1f0a9c87b65"),
        created_at: text("2026-12-18T16:41:55Z"),
        release: text("web-backend@2.14.0"),
        tags: vec![
            tag("environment", "production"),
            tag("browser", "Chrome 143.0"),
            tag("os", "Windows 11"),
        ],
        exceptions: vec![EventException {
            kind: text("TypeError"),
            message: text("Cannot read properties of undefined (reading 'total')"),
            frames: vec![
                StackFrame {
                    function: text("dispatchEvent"),
                    file: text("node_modules/framework/events.js"),
                    line: Some(210),
                    column: Some(9),
                    is_in_app: false,
                    source_lines: Vec::new(),
                },
                StackFrame {
                    function: text("calculateOrderTotal"),
                    file: text("app/services/checkout.js"),
                    line: Some(42),
                    column: Some(22),
                    is_in_app: true,
                    source_lines: vec![
                        (41, "  const cart = carts.get(order.cartId);".to_string()),
                        (42, "  const amount = cart.total;".to_string()),
                        (43, "  return amount + order.shipping;".to_string()),
                    ],
                },
            ],
        }],
        breadcrumbs: vec![
            breadcrumb("2026-12-18T16:41:48Z", "navigation", "/cart to /checkout"),
            breadcrumb("2026-12-18T16:41:54Z", "ui.click", "button#place-order"),
        ],
        request: Some(EventRequest {
            method: text("POST"),
            url: "https://shop.example.com/checkout".to_string(),
        }),
        replay_id: text("a81d5c3e9f604b72a1c4e6d80b3f2975"),
    }
}

/// The repo folder the sample issue's project is mapped to.
pub fn preview_repo_path() -> &'static Path {
    Path::new("/path/to/web-backend")
}

/// The note the variables panel shows for `{note}`.
pub fn preview_note() -> &'static str {
    "Look at the retry code first."
}

/// What a placeholder becomes for the sample issue, with the safety check on and the sample note; `None` for a name
/// that is not a placeholder.
pub fn preview_value(name: &str) -> Option<String> {
    if name == "note" {
        return Some(preview_note().to_string());
    }
    placeholder_value(
        name,
        &preview_issue(),
        Some(preview_repo_path()),
        Some(&preview_event()),
        true,
    )
}

/// Every `{name}` in the body that is not a known placeholder, once each, in order of first use. Braces around
/// anything but letters, digits and underscores (JSON, code) are not counted.
pub fn unknown_placeholders(body: &str) -> Vec<String> {
    let mut unknown_names: Vec<String> = Vec::new();
    fill_placeholders(body, |name| {
        let is_placeholder_like = name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_');
        if !name.is_empty()
            && is_placeholder_like
            && !placeholders().iter().any(|placeholder| placeholder.name == name)
            && !unknown_names.iter().any(|unknown_name| unknown_name == name)
        {
            unknown_names.push(name.to_string());
        }
        None
    });
    unknown_names
}

/// The task text for one action, or `None` for Later and Ignore.
pub fn action_instructions(action: Action) -> Option<&'static str> {
    match action {
        Action::VerifyReal => Some(
            "Decide whether this is a real bug, noise, a bot, or already fixed. Look at the event trend, the \
             releases and environments it happens in, and the affected users, and check whether the code path still \
             exists on the current main branch. Make no code changes. End with a short verdict (real bug, noise, \
             bot, or already fixed) and the evidence for it.",
        ),
        Action::ReproduceLocally => Some(
            "Find the steps and the data that trigger this error and reproduce it in the local environment. Report \
             the exact steps and the evidence (output, logs or screenshots). Do not fix it yet.",
        ),
        Action::InvestigatePlan => Some(
            "Find the root cause in the code and write a plan with the exact change: the files, the functions and \
             what to change in each. Do not edit any code.",
        ),
        Action::Fix => Some(
            "Find the root cause and make the smallest fix on a new branch, named as this repository's instructions \
             say. Verify the fix with tests or by reproducing the error before and after. Stop before committing and \
             show me the change.",
        ),
        Action::OpenSession => Some("Load the issue and summarize it in a few lines, then wait for my instructions."),
        Action::Later | Action::Ignore => None,
    }
}

/// The safety block a prompt carries unless its template turns it off, so a new session never breaks work in
/// progress.
pub fn safety_rules() -> &'static str {
    "Safety:\nBefore switching branches or editing any file, run `git status` and check the current branch. If there \
     are uncommitted changes, or the branch belongs to another task, stop and ask me what to do. Follow this \
     repository's own instructions (CLAUDE.md or AGENTS.md) for branch names, commits and style. Do not commit or \
     push unless I say so."
}

/// Puts the user's note where the prompt has `{note}` (a missing note leaves it empty there), or else at the end
/// under "Note from me:"; a missing or blank note then leaves the prompt as it is.
pub fn append_note(prompt: &str, note: Option<&str>) -> String {
    let typed_note = note.map(str::trim).filter(|note_text| !note_text.is_empty());
    if prompt.contains("{note}") {
        return prompt.replace("{note}", typed_note.unwrap_or_default());
    }
    match typed_note {
        Some(note_text) => format!("{}\n\nNote from me:\n{note_text}", prompt.trim_end()),
        None => prompt.to_string(),
    }
}

/// With the safety check on, the block goes where the body has `{safety}`, or first when it has none. With it off,
/// a line holding only `{safety}` is removed with one blank line next to it, and any other `{safety}` becomes empty.
fn place_safety_block(body: &str, include_safety_check: bool) -> String {
    if include_safety_check {
        if body.contains("{safety}") {
            return body.to_string();
        }
        return format!("{{safety}}\n\n{body}");
    }
    let mut kept_lines: Vec<&str> = Vec::new();
    let mut is_after_removed_line = false;
    for line in body.split('\n') {
        if line.trim() == "{safety}" {
            if kept_lines.last().is_some_and(|kept_line| kept_line.trim().is_empty()) {
                kept_lines.pop();
                is_after_removed_line = false;
            } else {
                is_after_removed_line = true;
            }
            continue;
        }
        if is_after_removed_line && line.trim().is_empty() {
            is_after_removed_line = false;
            continue;
        }
        is_after_removed_line = false;
        kept_lines.push(line);
    }
    kept_lines.join("\n")
}

/// One pass over the text, so a value that itself holds `{...}` (an issue title, say) is never filled again.
fn fill_placeholders(text: &str, mut value_of: impl FnMut(&str) -> Option<String>) -> String {
    let mut filled = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open_position) = rest.find('{') {
        filled.push_str(&rest[..open_position]);
        let after_open = &rest[open_position + 1..];
        let placeholder = after_open
            .find('}')
            .and_then(|close_position| value_of(&after_open[..close_position]).map(|value| (value, close_position)));
        match placeholder {
            Some((value, close_position)) => {
                filled.push_str(&value);
                rest = &after_open[close_position + 1..];
            }
            None => {
                filled.push('{');
                rest = after_open;
            }
        }
    }
    filled.push_str(rest);
    filled
}

/// The value of one placeholder, or `None` for `{note}` (filled later by `append_note`) and unknown names.
fn placeholder_value(
    name: &str,
    issue: &Issue,
    repo_path: Option<&Path>,
    event: Option<&Event>,
    include_safety_check: bool,
) -> Option<String> {
    let value = match name {
        "link" => issue.permalink.clone(),
        "short_id" => issue.short_id.clone(),
        "issue_id" => issue.id.clone(),
        "title" => issue.title.clone(),
        "project" => issue.project.clone(),
        "repo" => repo_path
            .map(|repo_folder| repo_folder.display().to_string())
            .unwrap_or_default(),
        "culprit" => issue.culprit.clone().unwrap_or_default(),
        "level" => issue.level.clone().unwrap_or_default(),
        "priority" => issue
            .priority
            .map(|priority| priority.label().to_lowercase())
            .unwrap_or_default(),
        "events" => issue.count.map(|count| count.to_string()).unwrap_or_default(),
        "users" => issue
            .user_count
            .map(|user_count| user_count.to_string())
            .unwrap_or_default(),
        "first_seen" => issue.first_seen.clone().unwrap_or_default(),
        "last_seen" => issue.last_seen.clone().unwrap_or_default(),
        "assignee" => issue.assignee.as_ref().map(Assignee::label).unwrap_or_default(),
        "sentry_status" => issue
            .sentry_status
            .map(|sentry_status| sentry_status.label().to_lowercase())
            .unwrap_or_default(),
        "details" => issue_header(issue, repo_path),
        "safety" if include_safety_check => safety_rules().to_string(),
        "safety" => String::new(),
        _ => return event_value(name, event, &issue.permalink),
    };
    Some(value)
}

fn issue_header(issue: &Issue, repo_path: Option<&Path>) -> String {
    let mut lines = vec![
        format!("Sentry issue {}: {}", issue.short_id, issue.title),
        format!("Project: {}", issue.project),
    ];
    if let Some(culprit) = non_empty(&issue.culprit) {
        lines.push(format!("Culprit: {culprit}"));
    }
    if let Some(level) = non_empty(&issue.level) {
        lines.push(format!("Level: {level}"));
    }
    if let Some(count) = issue.count {
        lines.push(format!("Events: {count}"));
    }
    if let Some(user_count) = issue.user_count {
        lines.push(format!("Users affected: {user_count}"));
    }
    if let Some(first_seen) = non_empty(&issue.first_seen) {
        lines.push(format!("First seen: {first_seen}"));
    }
    if let Some(last_seen) = non_empty(&issue.last_seen) {
        lines.push(format!("Last seen: {last_seen}"));
    }
    lines.push(format!("Permalink: {}", issue.permalink));
    if let Some(repo_folder) = repo_path {
        lines.push(format!("Repository: {}", repo_folder.display()));
    }
    lines.join("\n")
}

fn non_empty(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|text| !text.trim().is_empty())
}
