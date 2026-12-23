use crate::actions::take_issue_action::saved_issue;
use crate::models::issue::{AppState, Issue, IssueStatus};

/// Takes the issues a check wants to notify and returns those to notify now. In quiet hours that is none: they are
/// held in the state. After them the held issues come first, if they are still new, so one notification sums up.
pub fn hold_or_release(state: &mut AppState, to_notify: Vec<Issue>, is_quiet: bool) -> Vec<Issue> {
    if is_quiet {
        state.held_issues.extend(to_notify.into_iter().map(|issue| issue.id));
        return Vec::new();
    }
    let held_issues = std::mem::take(&mut state.held_issues);
    let mut released: Vec<Issue> = held_issues
        .iter()
        .filter(|issue_id| !to_notify.iter().any(|issue| issue.id == **issue_id))
        .filter_map(|issue_id| {
            let record = state.issues.get(issue_id)?;
            (record.status == IssueStatus::Pending).then(|| saved_issue(issue_id, record))
        })
        .collect();
    released.extend(to_notify);
    released
}
