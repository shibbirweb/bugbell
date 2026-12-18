use app::services::notifier::{NotificationText, notification_text};
use app::testing::sample_issue;

#[test]
fn no_new_issues_means_no_notification() {
    assert_eq!(notification_text(&[]), None);
}

#[test]
fn one_new_issue_names_its_short_id_and_title() {
    assert_eq!(
        notification_text(&[sample_issue("1A")]),
        Some(NotificationText {
            summary: "1 new Sentry issue".to_string(),
            body: "WEB-1A TypeError: example 1A".to_string(),
        })
    );
}

#[test]
fn several_new_issues_are_counted_and_listed_by_short_id() {
    let issues = vec![sample_issue("1"), sample_issue("2"), sample_issue("3")];

    assert_eq!(
        notification_text(&issues),
        Some(NotificationText {
            summary: "3 new Sentry issues".to_string(),
            body: "WEB-1, WEB-2, WEB-3".to_string(),
        })
    );
}
