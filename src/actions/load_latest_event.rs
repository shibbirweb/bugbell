use std::collections::HashMap;

use crate::models::event::Event;
use crate::support::errors::AppError;

/// The latest events an open Issue window has loaded, by issue id. They live in memory only and go with the window.
#[derive(Debug, Default)]
pub struct LatestEvents {
    by_issue: HashMap<String, LatestEvent>,
}

#[derive(Debug, Default)]
struct LatestEvent {
    event: Option<Event>,
    is_loading: bool,
}

impl LatestEvents {
    pub fn event(&self, issue_id: &str) -> Option<&Event> {
        self.by_issue.get(issue_id)?.event.as_ref()
    }

    pub fn is_loading(&self, issue_id: &str) -> bool {
        self.by_issue
            .get(issue_id)
            .is_some_and(|latest_event| latest_event.is_loading)
    }

    /// Whether to ask Sentry now: not when the event is here or on its way. A failed request may be tried again.
    pub fn start_loading(&mut self, issue_id: &str) -> bool {
        if self.event(issue_id).is_some() {
            return false;
        }
        self.start_loading_again(issue_id)
    }

    /// Like `start_loading`, also when the event is here. It stays until the answer.
    pub fn start_loading_again(&mut self, issue_id: &str) -> bool {
        let latest_event = self.by_issue.entry(issue_id.to_string()).or_default();
        if latest_event.is_loading {
            return false;
        }
        latest_event.is_loading = true;
        true
    }

    /// Takes Sentry's answer. A failed one keeps the event from before and gives back the error.
    pub fn receive(&mut self, issue_id: &str, event_result: Result<Event, AppError>) -> Option<AppError> {
        let latest_event = self.by_issue.entry(issue_id.to_string()).or_default();
        latest_event.is_loading = false;
        match event_result {
            Ok(event) => {
                latest_event.event = Some(event);
                None
            }
            Err(error) => Some(error),
        }
    }
}
