use crate::models::issue::IssueRecord;

/// The Issue window's activity line, such as "1,284 events, 312 users", from what Sentry last reported. Empty when it
/// reported neither count.
pub fn activity_text(record: &IssueRecord) -> String {
    let mut parts = Vec::new();
    if let Some(event_count) = record.event_count {
        parts.push(count_text(event_count, "event", "events"));
    }
    if let Some(user_count) = record.user_count {
        parts.push(count_text(user_count, "user", "users"));
    }
    parts.join(", ")
}

fn count_text(count: u64, singular: &str, plural: &str) -> String {
    if count == 1 {
        return format!("1 {singular}");
    }
    format!("{} {plural}", grouped_digits(count))
}

fn grouped_digits(count: u64) -> String {
    let digits = count.to_string();
    let mut grouped = String::new();
    for (position, digit) in digits.chars().enumerate() {
        if position > 0 && (digits.len() - position).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}
