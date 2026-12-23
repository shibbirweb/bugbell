use std::collections::BTreeMap;

use crate::models::issue::{AppState, Issue, IssueRecord, IssueStatus};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconcileOutcome {
    pub state: AppState,
    pub to_notify: Vec<Issue>,
}

/// Merges the issues from a successful fetch into the state. Call it only after a fetch succeeded: a failed
/// fetch must leave the state as it is.
///
/// The first call only records what is already assigned (as seen) and notifies nothing. After that, a new
/// issue becomes pending and is notified, a snoozed issue whose time is up becomes pending and is notified
/// again, and an issue that is no longer assigned is forgotten, so a later reassignment notifies again.
///
/// With `notifies_changes`, a known issue that Sentry now calls regressed or escalating also becomes pending and is
/// notified, once per change. Ignored issues never are, and snoozed ones wait for their time.
pub fn reconcile(mut state: AppState, fetched: &[Issue], notifies_changes: bool, now: i64) -> ReconcileOutcome {
    state.history.forget_old(now);
    if !state.baselined {
        return baseline(state, fetched, now);
    }

    let mut previous_issues = std::mem::take(&mut state.issues);
    let mut to_notify = Vec::new();
    for issue in fetched {
        if state.issues.contains_key(&issue.id) {
            continue;
        }
        let record = match previous_issues.remove(&issue.id) {
            Some(known_record) => {
                let (record, is_due) = refresh_known(known_record, issue, notifies_changes, now);
                if is_due {
                    to_notify.push(issue.clone());
                }
                record
            }
            None => {
                to_notify.push(issue.clone());
                IssueRecord::new(issue, IssueStatus::Pending, now)
            }
        };
        state.issues.insert(issue.id.clone(), record);
    }

    ReconcileOutcome { state, to_notify }
}

fn baseline(state: AppState, fetched: &[Issue], now: i64) -> ReconcileOutcome {
    let issues: BTreeMap<String, IssueRecord> = fetched
        .iter()
        .map(|issue| (issue.id.clone(), IssueRecord::new(issue, IssueStatus::Seen, now)))
        .collect();
    ReconcileOutcome {
        state: AppState {
            baselined: true,
            issues,
            ..state
        },
        to_notify: Vec::new(),
    }
}

/// Returns the updated record and whether to notify it: a snooze just ran out, or the issue just changed for the worse.
fn refresh_known(mut record: IssueRecord, issue: &Issue, notifies_changes: bool, now: i64) -> (IssueRecord, bool) {
    let has_changed = notifies_changes && is_change_for_the_worse(&record, issue);
    record.update_from(issue);
    let is_due = match record.status {
        IssueStatus::Ignored => false,
        IssueStatus::Snoozed => record.snooze_until.is_none_or(|until| until <= now),
        IssueStatus::Pending | IssueStatus::Opened | IssueStatus::Seen => has_changed,
    };
    if is_due {
        record.status = IssueStatus::Pending;
        record.snooze_until = None;
    }
    (record, is_due)
}

/// A record without a substatus was saved before Bugbell read it, or Sentry did not send one. Then nobody can say
/// whether this is new, so the first check after an update stays silent.
fn is_change_for_the_worse(record: &IssueRecord, issue: &Issue) -> bool {
    let needs_attention = issue
        .substatus
        .is_some_and(|substatus| substatus.alert_label().is_some());
    needs_attention && record.substatus.is_some() && record.substatus != issue.substatus
}
