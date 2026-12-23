use crate::models::issue::{AppState, Assignee, Issue, IssueRecord, IssueStatus, SentryStatus};
use crate::services::sentry::IssuePage;
use crate::support::errors::AppError;

/// One issue as the Issue window lists it. `status` is Bugbell's own; an issue that is not the user's has none until
/// Claude was opened for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedIssue {
    pub issue_id: String,
    pub record: IssueRecord,
    pub status: Option<IssueStatus>,
    pub is_tracked: bool,
    /// The issue as Sentry just sent it, for the views that are read from Sentry.
    pub sentry_issue: Option<Issue>,
}

impl ListedIssue {
    /// Bugbell tracks only unresolved issues, so one saved before it kept the Sentry status is unresolved.
    pub fn sentry_status(&self) -> Option<SentryStatus> {
        match self.sentry_issue {
            Some(_) => self.record.sentry_status,
            None => Some(self.record.sentry_status.unwrap_or(SentryStatus::Unresolved)),
        }
    }

    /// Later and Ignore steer notifications, which exist only for the user's own unresolved issues.
    pub fn can_change_status(&self) -> bool {
        let is_closed = matches!(
            self.sentry_status(),
            Some(SentryStatus::Resolved | SentryStatus::Archived)
        );
        self.is_tracked && !is_closed
    }

    /// Who the issue is assigned to. A tracked issue is the user's, even when it was saved without a name.
    pub fn assignee_name(&self) -> String {
        match &self.record.assignee {
            Some(assignee) => assignee.label(),
            None if self.sentry_issue.is_none() => "You".to_string(),
            None => "Unassigned".to_string(),
        }
    }

    pub fn assigned_text(&self) -> String {
        match &self.record.assignee {
            Some(assignee) => format!("Assigned to {}", assignee.label()),
            None if self.sentry_issue.is_none() => "Assigned to you".to_string(),
            None => "Unassigned".to_string(),
        }
    }

    /// What a refresh changed that the user should not miss: the issue was resolved, archived, opened again or given to
    /// someone else. `None` when none of that happened.
    pub fn news_in(&self, issue: &Issue) -> Option<String> {
        let mut news = Vec::new();
        if let Some(status) = issue.sentry_status
            && self.sentry_status() != Some(status)
        {
            news.push(format!("is now {} in Sentry", status.label().to_lowercase()));
        }
        // An issue of the user's may be saved without a name. Then nobody can say whether the name is new.
        let was_assignee_known = self.record.assignee.is_some() || self.sentry_issue.is_some();
        match (&self.record.assignee, &issue.assignee) {
            (Some(_), None) => news.push("is no longer assigned to anyone".to_string()),
            (before, Some(now)) if was_assignee_known && before.as_ref().map(Assignee::label) != Some(now.label()) => {
                news.push(format!("is now assigned to {}", now.label()));
            }
            _ => {}
        }
        if news.is_empty() {
            return None;
        }
        Some(format!("{} {}.", self.record.short_id, news.join(" and ")))
    }
}

/// One of the user's own issues, from the state file.
pub fn tracked_issue(issue_id: &str, record: &IssueRecord) -> ListedIssue {
    ListedIssue {
        issue_id: issue_id.to_string(),
        record: record.clone(),
        status: Some(record.status),
        is_tracked: true,
        sentry_issue: None,
    }
}

/// An issue read from Sentry for the window, with what Bugbell knows about it.
pub fn sentry_issue(issue: &Issue, state: &AppState) -> ListedIssue {
    let tracked_status = state.issues.get(&issue.id).map(|record| record.status);
    let opened_status = state
        .opened_elsewhere
        .contains(&issue.id)
        .then_some(IssueStatus::Opened);
    let status = tracked_status.or(opened_status);
    ListedIssue {
        issue_id: issue.id.clone(),
        record: IssueRecord::new(issue, status.unwrap_or_default(), 0),
        status,
        is_tracked: tracked_status.is_some(),
        sentry_issue: Some(issue.clone()),
    }
}

/// The pages of one Sentry list loaded so far. It lives in memory only. Each request has a number, and an answer to
/// any but the latest request is dropped.
#[derive(Debug, Default)]
pub struct SentryList {
    issues: Vec<Issue>,
    error: Option<AppError>,
    next_cursor: Option<String>,
    last_request_number: u64,
    waiting_for: Option<RequestedPage>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RequestedPage {
    First,
    Next,
}

impl SentryList {
    pub fn issues(&self) -> &[Issue] {
        &self.issues
    }

    pub fn error(&self) -> Option<&AppError> {
        self.error.as_ref()
    }

    pub fn is_loading(&self) -> bool {
        self.waiting_for.is_some()
    }

    pub fn has_more(&self) -> bool {
        self.next_cursor.is_some()
    }

    /// Empties the list and forgets any request still on its way.
    pub fn clear(&mut self) {
        *self = SentryList {
            last_request_number: self.last_request_number,
            ..SentryList::default()
        };
    }

    /// Puts a refreshed issue in the place of the one listed before.
    pub fn replace(&mut self, issue: &Issue) {
        if let Some(listed) = self.issues.iter_mut().find(|listed| listed.id == issue.id) {
            *listed = issue.clone();
        }
    }

    /// Starts a request for the first page and returns its number. The issues already listed stay until the answer.
    pub fn request_first_page(&mut self) -> u64 {
        self.start_request(RequestedPage::First)
    }

    /// Starts a request for the page after the listed issues: its number and cursor. `None` when there is no more or a
    /// request is on its way.
    pub fn request_next_page(&mut self) -> Option<(u64, String)> {
        if self.is_loading() {
            return None;
        }
        let cursor = self.next_cursor.clone()?;
        Some((self.start_request(RequestedPage::Next), cursor))
    }

    /// Takes the answer to a request. Returns whether it was used: a late answer changes nothing.
    pub fn receive(&mut self, request_number: u64, page_result: Result<IssuePage, AppError>) -> bool {
        if request_number != self.last_request_number {
            return false;
        }
        let Some(requested_page) = self.waiting_for.take() else {
            return false;
        };
        match page_result {
            Ok(page) => {
                if requested_page == RequestedPage::First {
                    self.issues.clear();
                }
                // The order can change between two requests, so a page may repeat an issue.
                for issue in page.issues {
                    if !self.issues.iter().any(|listed| listed.id == issue.id) {
                        self.issues.push(issue);
                    }
                }
                self.next_cursor = page.next_cursor;
            }
            Err(error) => self.error = Some(error),
        }
        true
    }

    fn start_request(&mut self, requested_page: RequestedPage) -> u64 {
        self.last_request_number += 1;
        self.waiting_for = Some(requested_page);
        self.error = None;
        self.last_request_number
    }
}
