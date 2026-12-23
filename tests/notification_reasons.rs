//! When a known issue that came back or got worse is notified: once per change, and never by surprise.

use app::actions::reconcile_assignments::{ReconcileOutcome, reconcile};
use app::models::issue::{AppState, Issue, IssueRecord, IssueStatus, Substatus};
use app::testing::sample_issue;

use IssueStatus::{Ignored, Opened, Pending, Seen, Snoozed};
use Substatus::{Escalating, New, Ongoing, Regressed};

fn issue_with(substatus: Option<Substatus>) -> Issue {
    Issue {
        substatus,
        ..sample_issue("1")
    }
}

/// The state after a check that found issue 1 with this substatus.
fn state_with(status: IssueStatus, substatus: Option<Substatus>) -> AppState {
    let mut state = AppState {
        baselined: true,
        ..AppState::default()
    };
    let mut record = IssueRecord::new(&issue_with(substatus), status, 100);
    if status == Snoozed {
        record.snooze_until = Some(1_000);
    }
    state.issues.insert("1".to_string(), record);
    state
}

fn check(state: AppState, substatus: Option<Substatus>, now: i64) -> ReconcileOutcome {
    reconcile(state, &[issue_with(substatus)], true, now)
}

#[test]
fn a_known_issue_that_comes_back_or_gets_worse_is_new_again_and_notified_once() {
    for status in [Pending, Opened, Seen] {
        for (before, after) in [
            (Ongoing, Regressed),
            (New, Escalating),
            (Regressed, Escalating),
            (Escalating, Regressed),
        ] {
            let first = check(state_with(status, Some(before)), Some(after), 200);
            assert_eq!(first.to_notify, [issue_with(Some(after))], "{status:?} {after:?}");
            assert_eq!(first.state.issues["1"].status, Pending);
            assert_eq!(first.state.issues["1"].first_seen_by_app, 100);

            let second = check(first.state, Some(after), 300);
            assert!(second.to_notify.is_empty(), "{status:?} {after:?} rang twice");
            assert_eq!(second.state.issues["1"].status, Pending);
        }
    }
}

#[test]
fn each_new_change_is_notified_again() {
    let mut state = state_with(Opened, Some(Ongoing));
    let mut notified_count = 0;
    for (position, substatus) in [Regressed, Regressed, Ongoing, Regressed, Escalating, Escalating]
        .into_iter()
        .enumerate()
    {
        let outcome = check(state, Some(substatus), 200 + position as i64);
        notified_count += outcome.to_notify.len();
        state = outcome.state;
    }
    assert_eq!(notified_count, 3);
}

#[test]
fn a_change_for_the_better_is_silent() {
    for (before, after) in [
        (Some(Regressed), Some(Ongoing)),
        (Some(Escalating), Some(Ongoing)),
        (Some(New), Some(Ongoing)),
        (Some(Regressed), None),
    ] {
        let outcome = check(state_with(Opened, before), after, 200);
        assert!(outcome.to_notify.is_empty());
        assert_eq!(outcome.state.issues["1"].status, Opened);
        assert_eq!(outcome.state.issues["1"].substatus, after);
    }
}

#[test]
fn an_ignored_issue_never_notifies() {
    let outcome = check(state_with(Ignored, Some(Ongoing)), Some(Regressed), 200);

    assert!(outcome.to_notify.is_empty());
    assert_eq!(outcome.state.issues["1"].status, Ignored);
}

#[test]
fn a_snoozed_issue_waits_for_its_time_and_is_notified_once_then() {
    let during = check(state_with(Snoozed, Some(Ongoing)), Some(Escalating), 999);
    assert!(during.to_notify.is_empty());
    assert_eq!(during.state.issues["1"].status, Snoozed);
    assert_eq!(during.state.issues["1"].snooze_until, Some(1_000));

    let due = check(during.state, Some(Escalating), 1_000);
    assert_eq!(due.to_notify, [issue_with(Some(Escalating))]);

    let after = check(due.state, Some(Escalating), 1_100);
    assert!(after.to_notify.is_empty());
}

#[test]
fn the_first_check_and_the_first_one_after_the_update_are_silent() {
    let first = check(AppState::default(), Some(Regressed), 200);
    assert!(first.to_notify.is_empty());
    assert_eq!(first.state.issues["1"].status, Seen);

    for status in [Pending, Opened, Seen, Ignored] {
        let updated = check(state_with(status, None), Some(Regressed), 200);
        assert!(updated.to_notify.is_empty(), "{status:?}");
        assert_eq!(updated.state.issues["1"].status, status);
        assert_eq!(updated.state.issues["1"].substatus, Some(Regressed));

        let next = check(updated.state, Some(Regressed), 300);
        assert!(next.to_notify.is_empty(), "{status:?}");
    }
}

#[test]
fn a_resolved_issue_that_comes_back_is_notified_once() {
    let resolved = reconcile(state_with(Opened, Some(Ongoing)), &[], true, 200);
    assert!(resolved.state.issues.is_empty());

    let back = check(resolved.state, Some(Regressed), 300);
    assert_eq!(back.to_notify, [issue_with(Some(Regressed))]);
    assert!(check(back.state, Some(Regressed), 400).to_notify.is_empty());
}

#[test]
fn switched_off_only_new_and_due_issues_notify_as_before() {
    for status in [Pending, Opened, Seen, Ignored] {
        let outcome = reconcile(
            state_with(status, Some(Ongoing)),
            &[issue_with(Some(Regressed))],
            false,
            200,
        );
        assert!(outcome.to_notify.is_empty(), "{status:?}");
        assert_eq!(outcome.state.issues["1"].status, status);

        // Switching it on later does not notify what happened before.
        assert!(check(outcome.state, Some(Regressed), 300).to_notify.is_empty());
    }

    let baselined = AppState {
        baselined: true,
        ..AppState::default()
    };
    let new = reconcile(baselined, &[issue_with(Some(Regressed))], false, 200);
    assert_eq!(new.to_notify.len(), 1);
    let due = reconcile(
        state_with(Snoozed, Some(Ongoing)),
        &[issue_with(Some(Ongoing))],
        false,
        1_000,
    );
    assert_eq!(due.to_notify.len(), 1);
}
