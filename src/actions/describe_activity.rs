use serde_json::Value;

use crate::models::issue_details::IssueActivity;

/// What happened, such as "Ada Example assigned this issue to Robin Vale". A kind Bugbell does not know keeps Sentry's
/// name for it.
pub fn describe_activity(activity: &IssueActivity) -> String {
    let author = activity.author.as_deref().unwrap_or("Sentry");
    format!("{author} {}", what_happened(activity))
}

fn what_happened(activity: &IssueActivity) -> String {
    let value = |key: &str| text_value(&activity.data[key]);
    let with = |text: &str, joint: &str, detail: Option<String>| match detail {
        Some(detail) => format!("{text} {joint} {detail}"),
        None => text.to_string(),
    };
    match activity.kind.as_str() {
        "note" => "commented".to_string(),
        "first_seen" => "saw this issue for the first time".to_string(),
        "assigned" => {
            let assignee = value("assigneeName").or_else(|| value("assigneeEmail"));
            let is_team = value("assigneeType").as_deref() == Some("team");
            let fallback = if is_team { "a team" } else { "someone" };
            with("assigned this issue", "to", assignee.or(Some(fallback.to_string())))
        }
        "unassigned" => "removed the assignee".to_string(),
        "set_resolved" => "resolved this issue".to_string(),
        "set_resolved_by_age" => "resolved this issue because it was quiet for a while".to_string(),
        "set_resolved_in_release" => {
            let release = value("version").or(Some("the next release".to_string()));
            with("resolved this issue", "in", release)
        }
        "set_resolved_in_commit" => {
            let commit = value("commit").or_else(|| text_value(&activity.data["commit"]["id"]));
            with("resolved this issue", "in commit", commit)
        }
        "set_resolved_in_pull_request" => {
            let pull_request = text_value(&activity.data["pullRequest"]["title"]);
            with("resolved this issue", "in pull request", pull_request)
        }
        "set_unresolved" => "marked this issue as unresolved".to_string(),
        "set_ignored" => with("archived this issue", "until", value("ignoreUntil")),
        "set_regression" => with("saw this issue come back", "in", value("version")),
        "set_escalating" => "marked this issue as escalating".to_string(),
        "auto_set_ongoing" => "marked this issue as ongoing".to_string(),
        "set_priority" => {
            let text = with("changed the priority", "to", value("priority"));
            match value("reason") {
                Some(reason) => format!("{text} ({})", reason.replace('_', " ")),
                None => text,
            }
        }
        "mark_reviewed" => "marked this issue as reviewed".to_string(),
        "create_issue" => {
            let provider = value("provider").unwrap_or_else(|| "a linked".to_string());
            with(&format!("created {provider} issue"), "called", value("title"))
        }
        "merge" => {
            let merged_count = activity.data["issues"].as_array().map_or(0, Vec::len);
            match merged_count {
                0 => "merged issues into this one".to_string(),
                1 => "merged 1 issue into this one".to_string(),
                _ => format!("merged {merged_count} issues into this one"),
            }
        }
        "set_public" => "made this issue public".to_string(),
        "set_private" => "made this issue private".to_string(),
        "deleted_attachment" => "deleted an attachment".to_string(),
        unknown_kind => format!("reported: {}", unknown_kind.replace('_', " ")),
    }
}

fn text_value(value: &Value) -> Option<String> {
    match value {
        Value::String(text) if !text.trim().is_empty() => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}
