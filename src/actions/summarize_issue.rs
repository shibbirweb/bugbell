use jiff::tz::TimeZone;

use crate::actions::describe_issue::{activity_text, full_time};
use crate::actions::list_sentry_issues::ListedIssue;

/// A short text about an issue for a teammate, with times in UTC. It says how many users are affected, never who.
pub fn summarize_issue(issue: &ListedIssue) -> String {
    let record = &issue.record;
    let priority = record
        .priority
        .map(|priority| format!("{} priority", priority.label().to_lowercase()));
    let facts = [Some(record.project.clone()), priority, Some(activity_text(record))];
    let seen = [
        seen_text("First seen", record.first_seen.as_deref()),
        seen_text("last seen", record.last_seen.as_deref()),
    ];
    // An issue of the user's saved without a name would read "Assigned to you", which is wrong for a teammate.
    let is_assignee_known = record.assignee.is_some() || issue.sentry_issue.is_some();
    let assigned_text = if is_assignee_known {
        issue.assigned_text()
    } else {
        String::new()
    };
    let lines = [
        format!("{} {}", record.short_id, record.title),
        joined(facts),
        joined(seen),
        assigned_text,
        record.permalink.clone(),
    ];
    let filled_lines: Vec<String> = lines.into_iter().filter(|line| !line.trim().is_empty()).collect();
    filled_lines.join("\n")
}

fn seen_text(label: &str, sentry_time: Option<&str>) -> Option<String> {
    let time = full_time(sentry_time, TimeZone::UTC)?;
    Some(format!("{label} {time} UTC"))
}

fn joined<const COUNT: usize>(parts: [Option<String>; COUNT]) -> String {
    let known_parts: Vec<String> = parts.into_iter().flatten().filter(|part| !part.is_empty()).collect();
    known_parts.join(", ")
}
