use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::support::action::Action;
use crate::support::errors::AppError;
use crate::support::json_file::{read_json_or_default, write_json_atomic};

/// A Sentry issue as fetched in one poll.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Issue {
    pub id: String,
    pub short_id: String,
    pub title: String,
    pub culprit: Option<String>,
    pub project: String,
    pub permalink: String,
    pub level: Option<String>,
    pub count: Option<u64>,
    pub user_count: Option<u64>,
    pub first_seen: Option<String>,
    pub last_seen: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IssueStatus {
    #[default]
    Pending,
    Snoozed,
    Ignored,
    Handled,
}

/// What the app remembers about one assigned issue between polls.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct IssueRecord {
    pub short_id: String,
    pub title: String,
    pub project: String,
    pub permalink: String,
    pub status: IssueStatus,
    pub snooze_until: Option<i64>,
    pub first_seen_by_app: i64,
}

/// The contents of `state.json`: every assigned issue the app knows, keyed by Sentry issue id.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppState {
    pub baselined: bool,
    pub issues: BTreeMap<String, IssueRecord>,
}

impl AppState {
    pub fn load(data_dir: &Path) -> Result<AppState, AppError> {
        read_json_or_default(&data_dir.join("state.json"))
    }

    pub fn save(&self, data_dir: &Path) -> Result<(), AppError> {
        write_json_atomic(&data_dir.join("state.json"), self)
    }

    /// Loads the state, applies `change` and saves the result, holding `state.lock` the whole time, so the tray app
    /// and the MCP process never lose each other's updates. When `change` fails nothing is saved.
    pub fn with_state<T>(
        data_dir: &Path,
        change: impl FnOnce(&mut AppState) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let _state_lock = lock_state(data_dir)?;
        let mut state = AppState::load(data_dir)?;
        let changed = change(&mut state)?;
        state.save(data_dir)?;
        Ok(changed)
    }

    /// Later snoozes the issue, Ignore ignores it, and any launch action marks it handled.
    pub fn mark(&mut self, issue_id: &str, action: Action, now: i64, snooze_minutes: u32) -> Result<(), AppError> {
        let Some(record) = self.issues.get_mut(issue_id) else {
            return Err(AppError::UnknownIssue {
                issue_id: issue_id.to_string(),
            });
        };
        match action {
            Action::Later => {
                record.status = IssueStatus::Snoozed;
                record.snooze_until = Some(now + i64::from(snooze_minutes) * 60);
            }
            Action::Ignore => {
                record.status = IssueStatus::Ignored;
                record.snooze_until = None;
            }
            Action::VerifyReal
            | Action::ReproduceLocally
            | Action::InvestigatePlan
            | Action::Fix
            | Action::OpenSession => {
                record.status = IssueStatus::Handled;
                record.snooze_until = None;
            }
        }
        Ok(())
    }

    /// Pending issues, oldest first by when the app first saw them, then by issue id.
    pub fn pending_issues(&self) -> Vec<(&str, &IssueRecord)> {
        let mut pending: Vec<(&str, &IssueRecord)> = self
            .issues
            .iter()
            .filter(|(_, record)| record.status == IssueStatus::Pending)
            .map(|(issue_id, record)| (issue_id.as_str(), record))
            .collect();
        pending.sort_by(|left, right| {
            left.1
                .first_seen_by_app
                .cmp(&right.1.first_seen_by_app)
                .then_with(|| left.0.cmp(right.0))
        });
        pending
    }
}

/// Blocks until this process holds the exclusive lock on `state.lock`; the lock is released when the file is dropped.
fn lock_state(data_dir: &Path) -> Result<File, AppError> {
    fs::create_dir_all(data_dir).map_err(|error| AppError::io(data_dir, &error))?;
    let lock_path = data_dir.join("state.lock");
    let lock_file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)
        .map_err(|error| AppError::io(&lock_path, &error))?;
    lock_file.lock().map_err(|error| AppError::io(&lock_path, &error))?;
    Ok(lock_file)
}
