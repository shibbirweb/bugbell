use std::collections::BTreeMap;

use app::actions::reconcile_assignments::reconcile;
use app::models::issue::{AppState, IssueStatus, SentryStatus};
use app::testing::{sample_issue, sample_person, sample_record, sample_team};

fn baselined_state(records: &[(&str, IssueStatus)]) -> AppState {
    let issues: BTreeMap<_, _> = records
        .iter()
        .map(|(issue_id, status)| (issue_id.to_string(), sample_record(issue_id, *status, 100)))
        .collect();
    AppState {
        baselined: true,
        issues,
        ..AppState::default()
    }
}

#[test]
fn first_poll_records_every_issue_as_seen_and_notifies_nothing() {
    let fetched = vec![sample_issue("1"), sample_issue("2")];

    let outcome = reconcile(AppState::default(), &fetched, true, 500);

    assert!(outcome.state.baselined);
    assert!(outcome.to_notify.is_empty());
    assert_eq!(outcome.state.issues.len(), 2);
    for record in outcome.state.issues.values() {
        assert_eq!(record.status, IssueStatus::Seen);
        assert_eq!(record.first_seen_by_app, 500);
    }
}

#[test]
fn first_poll_with_nothing_assigned_still_sets_baselined() {
    let outcome = reconcile(AppState::default(), &[], true, 500);

    assert!(outcome.state.baselined);
    assert!(outcome.state.issues.is_empty());
    assert!(outcome.to_notify.is_empty());
}

#[test]
fn new_issue_after_baseline_is_pending_and_notified() {
    let state = baselined_state(&[("1", IssueStatus::Seen)]);
    let fetched = vec![sample_issue("1"), sample_issue("2")];

    let outcome = reconcile(state, &fetched, true, 700);

    assert_eq!(outcome.to_notify, vec![sample_issue("2")]);
    let new_record = &outcome.state.issues["2"];
    assert_eq!(new_record.status, IssueStatus::Pending);
    assert_eq!(new_record.first_seen_by_app, 700);
    assert_eq!(new_record.short_id, "WEB-2");
    assert_eq!(new_record.project, "web-backend");
}

#[test]
fn snoozed_issue_whose_snooze_ran_out_is_pending_and_notified_again() {
    let mut state = baselined_state(&[("1", IssueStatus::Snoozed)]);
    state.issues.get_mut("1").unwrap().snooze_until = Some(700);

    let outcome = reconcile(state, &[sample_issue("1")], true, 700);

    assert_eq!(outcome.to_notify, vec![sample_issue("1")]);
    let record = &outcome.state.issues["1"];
    assert_eq!(record.status, IssueStatus::Pending);
    assert_eq!(record.snooze_until, None);
    assert_eq!(record.first_seen_by_app, 100);
}

#[test]
fn snoozed_issue_before_its_time_stays_snoozed_and_silent() {
    let mut state = baselined_state(&[("1", IssueStatus::Snoozed)]);
    state.issues.get_mut("1").unwrap().snooze_until = Some(701);

    let outcome = reconcile(state, &[sample_issue("1")], true, 700);

    assert!(outcome.to_notify.is_empty());
    let record = &outcome.state.issues["1"];
    assert_eq!(record.status, IssueStatus::Snoozed);
    assert_eq!(record.snooze_until, Some(701));
}

#[test]
fn ignored_issue_is_not_notified() {
    let state = baselined_state(&[("1", IssueStatus::Ignored)]);

    let outcome = reconcile(state, &[sample_issue("1")], true, 700);

    assert!(outcome.to_notify.is_empty());
    assert_eq!(outcome.state.issues["1"].status, IssueStatus::Ignored);
}

#[test]
fn seen_issue_is_not_notified() {
    let state = baselined_state(&[("1", IssueStatus::Seen)]);

    let outcome = reconcile(state, &[sample_issue("1")], true, 700);

    assert!(outcome.to_notify.is_empty());
    assert_eq!(outcome.state.issues["1"].status, IssueStatus::Seen);
}

#[test]
fn pending_issue_is_not_notified_again() {
    let state = baselined_state(&[("1", IssueStatus::Pending)]);

    let outcome = reconcile(state, &[sample_issue("1")], true, 700);

    assert!(outcome.to_notify.is_empty());
    assert_eq!(outcome.state.issues["1"].status, IssueStatus::Pending);
}

#[test]
fn issue_no_longer_fetched_is_removed() {
    let state = baselined_state(&[("1", IssueStatus::Ignored), ("2", IssueStatus::Pending)]);

    let outcome = reconcile(state, &[sample_issue("2")], true, 700);

    assert!(!outcome.state.issues.contains_key("1"));
    assert!(outcome.state.issues.contains_key("2"));
    assert!(outcome.state.baselined);
}

#[test]
fn reassigned_issue_notifies_again_after_it_was_removed() {
    let state = baselined_state(&[("1", IssueStatus::Ignored)]);

    let unassigned = reconcile(state, &[], true, 700);
    let reassigned = reconcile(unassigned.state, &[sample_issue("1")], true, 800);

    assert_eq!(reassigned.to_notify, vec![sample_issue("1")]);
    assert_eq!(reassigned.state.issues["1"].status, IssueStatus::Pending);
    assert_eq!(reassigned.state.issues["1"].first_seen_by_app, 800);
}

#[test]
fn known_issue_gets_title_and_permalink_from_the_fetch() {
    let state = baselined_state(&[("1", IssueStatus::Seen)]);
    let mut fetched_issue = sample_issue("1");
    fetched_issue.title = "TypeError: renamed".to_string();
    fetched_issue.permalink = "https://acme.sentry.example/issues/1/?moved".to_string();

    let outcome = reconcile(state, &[fetched_issue], true, 700);

    let record = &outcome.state.issues["1"];
    assert_eq!(record.title, "TypeError: renamed");
    assert_eq!(record.permalink, "https://acme.sentry.example/issues/1/?moved");
    assert_eq!(record.status, IssueStatus::Seen);
}

#[test]
fn notifications_follow_fetch_order_and_duplicates_notify_once() {
    let state = baselined_state(&[]);
    let fetched = vec![sample_issue("3"), sample_issue("1"), sample_issue("3")];

    let outcome = reconcile(state, &fetched, true, 700);

    assert_eq!(outcome.to_notify, vec![sample_issue("3"), sample_issue("1")]);
    assert_eq!(outcome.state.issues.len(), 2);
}

#[test]
fn records_keep_the_level_and_counts_sentry_reported_and_follow_them() {
    let first = reconcile(AppState::default(), &[sample_issue("1")], true, 500);
    let record = &first.state.issues["1"];
    assert_eq!(record.level.as_deref(), Some("error"));
    assert_eq!(record.event_count, Some(3));
    assert_eq!(record.user_count, Some(1));
    assert_eq!(record.first_seen.as_deref(), Some("2026-01-01T00:00:00Z"));
    assert_eq!(record.last_seen.as_deref(), Some("2026-01-02T00:00:00Z"));
    assert_eq!(record.sentry_status, Some(SentryStatus::Unresolved));
    assert_eq!(record.assignee, Some(sample_person("Ada Example")));

    let mut busier_issue = sample_issue("1");
    busier_issue.level = Some("fatal".to_string());
    busier_issue.count = Some(40);
    busier_issue.user_count = Some(7);
    busier_issue.last_seen = Some("2026-01-03T00:00:00Z".to_string());
    busier_issue.assignee = Some(sample_team("platform"));
    let second = reconcile(first.state, &[busier_issue], true, 600);
    let record = &second.state.issues["1"];
    assert_eq!(record.level.as_deref(), Some("fatal"));
    assert_eq!(record.event_count, Some(40));
    assert_eq!(record.user_count, Some(7));
    assert_eq!(record.last_seen.as_deref(), Some("2026-01-03T00:00:00Z"));
    assert_eq!(record.assignee, Some(sample_team("platform")));
    assert_eq!(record.status, IssueStatus::Seen);
}

#[test]
fn a_check_keeps_the_issues_opened_for_others() {
    let mut state = AppState::default();
    state.opened_elsewhere.insert("50".to_string());

    let first = reconcile(state, &[sample_issue("1")], true, 500);
    let second = reconcile(first.state.clone(), &[], true, 600);

    assert!(first.state.opened_elsewhere.contains("50"));
    assert!(second.state.opened_elsewhere.contains("50"));
    assert!(second.to_notify.is_empty());
}
