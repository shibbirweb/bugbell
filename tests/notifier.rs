use app::models::issue::{Issue, Priority, Substatus};
use app::services::notifier::{
    NotificationTarget, NotificationText, notification_identifier, notification_target, notification_text,
    target_from_identifier,
};
use app::testing::sample_issue;

fn issue(issue_id: &str, substatus: Option<Substatus>, priority: Priority) -> Issue {
    Issue {
        substatus,
        priority: Some(priority),
        ..sample_issue(issue_id)
    }
}

fn text(issues: &[Issue]) -> (String, String) {
    let NotificationText { summary, body } = notification_text(issues).unwrap();
    (summary, body)
}

#[test]
fn no_new_issues_means_no_notification() {
    assert_eq!(notification_text(&[]), None);
    assert_eq!(notification_target(&[]), None);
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

#[test]
fn one_issue_says_why_it_matters_and_names_only_a_high_priority() {
    use Priority::{High, Low, Medium};
    let summary = |substatus: Option<Substatus>, priority: Priority| text(&[issue("1", substatus, priority)]).0;

    assert_eq!(summary(Some(Substatus::Regressed), Medium), "Came back");
    assert_eq!(summary(Some(Substatus::Escalating), Low), "Getting worse");
    assert_eq!(
        summary(Some(Substatus::Escalating), High),
        "Getting worse, high priority"
    );
    assert_eq!(summary(Some(Substatus::New), High), "1 new Sentry issue, high priority");
    assert_eq!(summary(Some(Substatus::Ongoing), Medium), "1 new Sentry issue");
    assert_eq!(summary(None, Low), "1 new Sentry issue");
}

#[test]
fn several_issues_say_what_is_special_about_each() {
    let issues = [
        issue("1", Some(Substatus::Regressed), Priority::High),
        issue("2", Some(Substatus::Escalating), Priority::Low),
        issue("3", Some(Substatus::New), Priority::High),
        issue("4", None, Priority::Medium),
    ];

    assert_eq!(
        text(&issues),
        (
            "4 Sentry issues need you".to_string(),
            "WEB-1 (came back, high priority), WEB-2 (getting worse), WEB-3 (high priority), WEB-4".to_string(),
        )
    );
    assert_eq!(text(&issues[2..]).0, "2 new Sentry issues");
}

#[test]
fn a_click_leads_to_the_one_issue_or_to_the_new_ones() {
    let one = notification_target(&[sample_issue("4501")]).unwrap();
    let several = notification_target(&[sample_issue("1"), sample_issue("2")]).unwrap();

    assert_eq!(one, NotificationTarget::Issue("4501".to_string()));
    assert_eq!(several, NotificationTarget::NewIssues);
    for target in [one, several] {
        let identifier = notification_identifier(&target, 7);
        assert_eq!(target_from_identifier(&identifier), target);
        assert_ne!(identifier, notification_identifier(&target, 8));
    }
    for unknown_identifier in ["", "issue:", "issue:7:", "something else"] {
        assert_eq!(
            target_from_identifier(unknown_identifier),
            NotificationTarget::NewIssues
        );
    }
}
