use app::actions::describe_issue::{activity_text, clock_time, events_text, full_time, time_ago};
use app::models::issue::IssueStatus;
use app::testing::sample_record;
use jiff::Timestamp;
use jiff::tz::{self, TimeZone};

#[test]
fn activity_text_lists_events_and_users_with_grouped_digits() {
    let mut record = sample_record("1", IssueStatus::Pending, 100);
    record.event_count = Some(1_284);
    record.user_count = Some(312);

    assert_eq!(activity_text(&record), "1,284 events, 312 users");
}

#[test]
fn activity_text_uses_the_singular_for_one() {
    let mut record = sample_record("1", IssueStatus::Pending, 100);
    record.event_count = Some(1);
    record.user_count = Some(1);

    assert_eq!(activity_text(&record), "1 event, 1 user");
}

#[test]
fn activity_text_leaves_out_a_count_sentry_did_not_report() {
    let mut record = sample_record("1", IssueStatus::Pending, 100);
    record.event_count = Some(1_000_000);

    assert_eq!(activity_text(&record), "1,000,000 events");

    record.event_count = None;
    assert_eq!(activity_text(&record), "");
}

#[test]
fn events_text_is_the_event_count_alone() {
    let mut record = sample_record("1", IssueStatus::Pending, 100);
    assert_eq!(events_text(&record), "");

    record.event_count = Some(1_284);
    record.user_count = Some(312);
    assert_eq!(events_text(&record), "1,284 events");
}

#[test]
fn time_ago_uses_the_largest_unit_that_fits() {
    let sentry_time = "2026-01-02T11:30:00Z";
    let seen_at = sentry_time.parse::<Timestamp>().unwrap().as_second();
    let day = 86_400;
    let expected_texts = [
        (-600, "just now"),
        (59, "just now"),
        (60, "1 minute ago"),
        (3_599, "59 minutes ago"),
        (3_600, "1 hour ago"),
        (3 * 3_600, "3 hours ago"),
        (day, "1 day ago"),
        (12 * day, "12 days ago"),
        (60 * day, "2 months ago"),
        (729 * day, "24 months ago"),
        (730 * day, "2 years ago"),
    ];
    for (elapsed_seconds, expected_text) in expected_texts {
        assert_eq!(
            time_ago(Some(sentry_time), seen_at + elapsed_seconds).as_deref(),
            Some(expected_text)
        );
    }
}

#[test]
fn full_time_is_in_the_given_time_zone() {
    let sentry_time = Some("2026-01-02T20:30:00.123456Z");

    assert_eq!(
        full_time(sentry_time, TimeZone::UTC).as_deref(),
        Some("2 Jan 2026, 20:30")
    );
    assert_eq!(
        full_time(sentry_time, TimeZone::fixed(tz::offset(6))).as_deref(),
        Some("3 Jan 2026, 02:30")
    );
}

#[test]
fn a_missing_or_odd_time_gives_no_text() {
    for sentry_time in [None, Some(""), Some("yesterday")] {
        assert_eq!(time_ago(sentry_time, 1_766_000_000), None);
        assert_eq!(full_time(sentry_time, TimeZone::UTC), None);
    }
}

#[test]
fn clock_time_is_the_time_of_day_in_the_users_time_zone() {
    let two_hours_ahead = TimeZone::fixed(tz::offset(2));
    assert_eq!(clock_time(1_767_323_045, TimeZone::UTC), "03:04");
    assert_eq!(clock_time(1_767_323_045, two_hours_ahead), "05:04");
}
