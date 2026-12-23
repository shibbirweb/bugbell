use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::config::settings::OpenClaudeIn;

/// One time Claude was started for an issue. The prompt is left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartedSession {
    pub started_at: i64,
    /// The template's name at that time, so it stays readable after the template is renamed or deleted.
    pub template: String,
    pub opened_in: OpenClaudeIn,
}

/// The started sessions by issue id, oldest first. It is kept apart from the issue records, so it is still there when an
/// issue leaves the list and comes back.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct History {
    sessions: BTreeMap<String, Vec<StartedSession>>,
}

impl History {
    pub fn is_empty(&self) -> bool {
        self.sessions.is_empty()
    }

    /// Adds a session and keeps the last 20 of the issue.
    pub fn add(&mut self, issue_id: &str, session: StartedSession) {
        let max_sessions = 20;
        let sessions = self.sessions.entry(issue_id.to_string()).or_default();
        sessions.push(session);
        let surplus = sessions.len().saturating_sub(max_sessions);
        sessions.drain(..surplus);
    }

    /// Drops what is older than 180 days.
    pub fn forget_old(&mut self, now: i64) {
        let oldest_kept = now - 180 * 24 * 60 * 60;
        self.sessions.retain(|_, sessions| {
            sessions.retain(|session| session.started_at >= oldest_kept);
            !sessions.is_empty()
        });
    }

    /// The sessions of one issue, newest first.
    pub fn of(&self, issue_id: &str) -> Vec<StartedSession> {
        let sessions = self.sessions.get(issue_id).into_iter().flatten();
        sessions.rev().cloned().collect()
    }
}
