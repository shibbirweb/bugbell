use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::models::issue::IssueRecord;

/// The Issue window's activity line, such as "1,284 events, 312 users", from what Sentry last reported. Empty when it
/// reported neither count.
pub fn activity_text(record: &IssueRecord) -> String {
    let mut parts = Vec::new();
    if record.event_count.is_some() {
        parts.push(events_text(record));
    }
    if let Some(user_count) = record.user_count {
        parts.push(count_text(user_count, "user", "users"));
    }
    parts.join(", ")
}

/// How often the issue happened, such as "1,284 events". Empty when Sentry did not report it.
pub fn events_text(record: &IssueRecord) -> String {
    record
        .event_count
        .map(|event_count| count_text(event_count, "event", "events"))
        .unwrap_or_default()
}

/// How long ago a time Sentry sent was, such as "3 hours ago". `None` when it is missing or cannot be read.
pub fn time_ago(sentry_time: Option<&str>, now: i64) -> Option<String> {
    Some(elapsed_text(now - read_time(sentry_time)?.as_second()))
}

/// A time span up to now, such as "3 hours ago".
pub fn elapsed_text(seconds: i64) -> String {
    let minutes = seconds / 60;
    let hours = minutes / 60;
    let days = hours / 24;
    let (count, unit) = if minutes < 1 {
        return "just now".to_string();
    } else if hours < 1 {
        (minutes, "minute")
    } else if days < 1 {
        (hours, "hour")
    } else if days < 60 {
        (days, "day")
    } else if days < 730 {
        (days / 30, "month")
    } else {
        (days / 365, "year")
    };
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{plural} ago")
}

/// A time Sentry sent as the full date and time in `time_zone`, such as "2 Jan 2026, 17:30".
pub fn full_time(sentry_time: Option<&str>, time_zone: TimeZone) -> Option<String> {
    let local_time = read_time(sentry_time)?.to_zoned_datetime(time_zone);
    Some(local_time.strftime("%-d %b %Y, %H:%M").to_string())
}

/// The time of day of a moment in unix seconds, such as "17:30". Empty when it is out of range.
pub fn clock_time(moment: i64, time_zone: TimeZone) -> String {
    Timestamp::from_second(moment)
        .map(|timestamp| timestamp.to_zoned_datetime(time_zone).strftime("%H:%M").to_string())
        .unwrap_or_default()
}

/// A time Sentry sent in unix seconds.
pub fn seen_at(sentry_time: Option<&str>) -> Option<i64> {
    read_time(sentry_time).map(Timestamp::as_second)
}

fn read_time(sentry_time: Option<&str>) -> Option<Timestamp> {
    sentry_time?.parse().ok()
}

pub fn count_text(count: u64, singular: &str, plural: &str) -> String {
    if count == 1 {
        return format!("1 {singular}");
    }
    format!("{} {plural}", grouped_digits(count))
}

pub fn grouped_digits(count: u64) -> String {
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
