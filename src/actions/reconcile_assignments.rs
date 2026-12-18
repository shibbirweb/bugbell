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
/// The first call only records what is already assigned (as handled) and notifies nothing. After that, a new
/// issue becomes pending and is notified, a snoozed issue whose time is up becomes pending and is notified
/// again, and an issue that is no longer assigned is forgotten, so a later reassignment notifies again.
pub fn reconcile(state: AppState, fetched: &[Issue], now: i64) -> ReconcileOutcome {
    if !state.baselined {
        return baseline(fetched, now);
    }

    let mut previous_issues = state.issues;
    let mut issues = BTreeMap::new();
    let mut to_notify = Vec::new();
    for issue in fetched {
        if issues.contains_key(&issue.id) {
            continue;
        }
        let record = match previous_issues.remove(&issue.id) {
            Some(known_record) => {
                let (record, is_due) = refresh_known(known_record, issue, now);
                if is_due {
                    to_notify.push(issue.clone());
                }
                record
            }
            None => {
                to_notify.push(issue.clone());
                new_record(issue, IssueStatus::Pending, now)
            }
        };
        issues.insert(issue.id.clone(), record);
    }

    ReconcileOutcome {
        state: AppState {
            baselined: true,
            issues,
        },
        to_notify,
    }
}

fn baseline(fetched: &[Issue], now: i64) -> ReconcileOutcome {
    let issues = fetched
        .iter()
        .map(|issue| (issue.id.clone(), new_record(issue, IssueStatus::Handled, now)))
        .collect();
    ReconcileOutcome {
        state: AppState {
            baselined: true,
            issues,
        },
        to_notify: Vec::new(),
    }
}

/// Returns the updated record and whether a snooze just ran out.
fn refresh_known(mut record: IssueRecord, issue: &Issue, now: i64) -> (IssueRecord, bool) {
    record.title = issue.title.clone();
    record.permalink = issue.permalink.clone();
    record.level = issue.level.clone();
    record.event_count = issue.count;
    record.user_count = issue.user_count;
    let is_due = record.status == IssueStatus::Snoozed && record.snooze_until.is_none_or(|until| until <= now);
    if is_due {
        record.status = IssueStatus::Pending;
        record.snooze_until = None;
    }
    (record, is_due)
}

fn new_record(issue: &Issue, status: IssueStatus, now: i64) -> IssueRecord {
    IssueRecord {
        short_id: issue.short_id.clone(),
        title: issue.title.clone(),
        project: issue.project.clone(),
        permalink: issue.permalink.clone(),
        status,
        snooze_until: None,
        first_seen_by_app: now,
        level: issue.level.clone(),
        event_count: issue.count,
        user_count: issue.user_count,
    }
}
