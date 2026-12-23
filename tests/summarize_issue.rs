use app::actions::list_sentry_issues::{sentry_issue, tracked_issue};
use app::actions::summarize_issue::summarize_issue;
use app::models::issue::{AppState, Issue, IssueRecord, IssueStatus, Priority};
use app::testing::{sample_issue, sample_record, sample_team};

#[test]
fn a_summary_has_what_a_teammate_needs() {
    let issue = Issue {
        priority: Some(Priority::High),
        count: Some(1_284),
        user_count: Some(312),
        ..sample_issue("1")
    };
    let record = IssueRecord::new(&issue, IssueStatus::Pending, 100);

    assert_eq!(
        summarize_issue(&tracked_issue("1", &record)),
        "WEB-1 TypeError: example 1\n\
         web-backend, high priority, 1,284 events, 312 users\n\
         First seen 1 Jan 2026, 00:00 UTC, last seen 2 Jan 2026, 00:00 UTC\n\
         Assigned to Ada Example\n\
         https://acme.sentry.example/issues/1/"
    );
}

#[test]
fn what_sentry_did_not_send_is_left_out() {
    let record = sample_record("1", IssueStatus::Pending, 100);

    assert_eq!(
        summarize_issue(&tracked_issue("1", &record)),
        "WEB-1 TypeError: example 1\nweb-backend\nhttps://acme.sentry.example/issues/1/"
    );
}

#[test]
fn an_issue_from_sentry_names_its_team_or_says_that_it_is_unassigned() {
    let mut issue = sample_issue("50");
    issue.assignee = Some(sample_team("platform"));
    let summary = summarize_issue(&sentry_issue(&issue, &AppState::default()));
    assert!(summary.contains("\nAssigned to #platform\n"), "{summary}");

    issue.assignee = None;
    let summary = summarize_issue(&sentry_issue(&issue, &AppState::default()));
    assert!(summary.contains("\nUnassigned\n"), "{summary}");
    assert!(!summary.contains('@'), "{summary}");
}
