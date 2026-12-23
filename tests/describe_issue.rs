use app::actions::describe_issue::activity_text;
use app::models::issue::IssueStatus;
use app::testing::sample_record;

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
