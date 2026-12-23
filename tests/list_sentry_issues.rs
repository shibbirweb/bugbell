use app::actions::list_sentry_issues::{SentryList, sentry_issue, tracked_issue};
use app::models::issue::{AppState, IssueRecord, IssueStatus, SentryStatus};
use app::services::sentry::IssuePage;
use app::support::errors::AppError;
use app::testing::{sample_issue, sample_person, sample_record};

fn page(issue_ids: &[&str], next_cursor: Option<&str>) -> Result<IssuePage, AppError> {
    Ok(IssuePage {
        issues: issue_ids.iter().map(|issue_id| sample_issue(issue_id)).collect(),
        next_cursor: next_cursor.map(str::to_string),
    })
}

fn issue_ids(list: &SentryList) -> Vec<&str> {
    list.issues().iter().map(|issue| issue.id.as_str()).collect()
}

#[test]
fn pages_are_added_and_a_repeated_issue_is_listed_once() {
    let mut list = SentryList::default();
    let first_request = list.request_first_page();
    assert!(list.is_loading());
    assert!(list.receive(first_request, page(&["1", "2"], Some("next"))));
    assert!(!list.is_loading());
    assert!(list.has_more());

    let (second_request, cursor) = list.request_next_page().unwrap();
    assert_eq!(cursor, "next");
    assert_eq!(list.request_next_page(), None);
    assert!(list.receive(second_request, page(&["2", "3"], None)));

    assert_eq!(issue_ids(&list), ["1", "2", "3"]);
    assert!(!list.has_more());
    assert_eq!(list.request_next_page(), None);
}

#[test]
fn a_late_answer_changes_nothing() {
    let mut list = SentryList::default();
    let late_request = list.request_first_page();
    list.clear();
    assert!(!list.receive(late_request, page(&["1"], None)));

    let newer_request = list.request_first_page();
    assert!(!list.receive(late_request, page(&["1"], None)));
    assert!(list.is_loading());
    assert!(list.receive(newer_request, page(&["2"], None)));
    assert!(!list.receive(newer_request, page(&["3"], None)));

    assert_eq!(issue_ids(&list), ["2"]);
}

#[test]
fn a_refresh_replaces_the_issues_and_an_error_keeps_them() {
    let mut list = SentryList::default();
    let first_request = list.request_first_page();
    list.receive(first_request, page(&["1", "2"], Some("next")));

    let failed_request = list.request_first_page();
    assert_eq!(issue_ids(&list), ["1", "2"]);
    assert!(list.receive(failed_request, Err(AppError::SentryTokenRejected)));
    assert_eq!(list.error(), Some(&AppError::SentryTokenRejected));
    assert_eq!(issue_ids(&list), ["1", "2"]);

    let refresh_request = list.request_first_page();
    assert_eq!(list.error(), None);
    list.receive(refresh_request, page(&["3"], None));
    assert_eq!(issue_ids(&list), ["3"]);
}

#[test]
fn an_issue_of_someone_else_has_no_bugbell_status_until_it_is_opened() {
    let mut issue = sample_issue("50");
    issue.assignee = Some(sample_person("Robin Vale"));
    let mut state = AppState::default();

    let listed = sentry_issue(&issue, &state);
    assert_eq!(listed.status, None);
    assert!(!listed.can_change_status());
    assert_eq!(listed.assignee_name(), "Robin Vale");
    assert_eq!(listed.assigned_text(), "Assigned to Robin Vale");

    state.opened_elsewhere.insert("50".to_string());
    assert_eq!(sentry_issue(&issue, &state).status, Some(IssueStatus::Opened));

    issue.assignee = None;
    let unassigned = sentry_issue(&issue, &state);
    assert_eq!(unassigned.assignee_name(), "Unassigned");
    assert_eq!(unassigned.assigned_text(), "Unassigned");
}

#[test]
fn later_and_ignore_are_only_for_the_users_unresolved_issues() {
    let mut state = AppState::default();
    state
        .issues
        .insert("1".to_string(), sample_record("1", IssueStatus::Snoozed, 100));
    let mut issue = sample_issue("1");

    let listed = sentry_issue(&issue, &state);
    assert_eq!(listed.status, Some(IssueStatus::Snoozed));
    assert!(listed.can_change_status());

    issue.sentry_status = Some(SentryStatus::Resolved);
    assert!(!sentry_issue(&issue, &state).can_change_status());
}

#[test]
fn a_tracked_issue_saved_without_an_assignee_is_the_users_and_unresolved() {
    let listed = tracked_issue("1", &sample_record("1", IssueStatus::Seen, 100));

    assert_eq!(listed.assignee_name(), "You");
    assert_eq!(listed.assigned_text(), "Assigned to you");
    assert_eq!(listed.sentry_status(), Some(SentryStatus::Unresolved));
    assert!(listed.can_change_status());
}

#[test]
fn a_refresh_says_when_an_issue_was_resolved_or_given_away() {
    let before = tracked_issue("1", &IssueRecord::new(&sample_issue("1"), IssueStatus::Pending, 100));
    assert_eq!(before.news_in(&sample_issue("1")), None);

    let mut issue = sample_issue("1");
    issue.sentry_status = Some(SentryStatus::Resolved);
    assert_eq!(
        before.news_in(&issue).as_deref(),
        Some("WEB-1 is now resolved in Sentry.")
    );
    issue.assignee = Some(sample_person("Robin Vale"));
    assert_eq!(
        before.news_in(&issue).as_deref(),
        Some("WEB-1 is now resolved in Sentry and is now assigned to Robin Vale.")
    );
    issue.sentry_status = Some(SentryStatus::Archived);
    issue.assignee = None;
    assert_eq!(
        before.news_in(&issue).as_deref(),
        Some("WEB-1 is now archived in Sentry and is no longer assigned to anyone.")
    );

    // Saved before Bugbell kept the name: the name is not news.
    let without_name = tracked_issue("1", &sample_record("1", IssueStatus::Seen, 100));
    assert_eq!(without_name.news_in(&sample_issue("1")), None);

    let mut nobodys = sample_issue("1");
    nobodys.assignee = None;
    assert_eq!(
        sentry_issue(&nobodys, &AppState::default())
            .news_in(&sample_issue("1"))
            .as_deref(),
        Some("WEB-1 is now assigned to Ada Example.")
    );
}

#[test]
fn a_refreshed_issue_keeps_its_place_in_the_list() {
    let mut list = SentryList::default();
    let request = list.request_first_page();
    list.receive(request, page(&["1", "2", "3"], None));

    let mut refreshed = sample_issue("2");
    refreshed.title = "New title".to_string();
    list.replace(&refreshed);
    list.replace(&sample_issue("9"));

    assert_eq!(issue_ids(&list), ["1", "2", "3"]);
    assert_eq!(list.issues()[1].title, "New title");
}
