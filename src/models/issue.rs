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

impl IssueStatus {
    /// The short label the Issue window shows next to an issue in the All assigned view.
    pub fn label(self) -> &'static str {
        match self {
            IssueStatus::Pending => "new",
            IssueStatus::Snoozed => "snoozed",
            IssueStatus::Ignored => "ignored",
            IssueStatus::Handled => "handled",
        }
    }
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event_count: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_count: Option<u64>,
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

    /// Every issue still assigned, whatever its status, newest first by when the app first saw it, then by the
    /// higher Sentry issue id (newer issues get higher ids).
    pub fn assigned_issues(&self) -> Vec<(&str, &IssueRecord)> {
        let mut assigned: Vec<(&str, &IssueRecord)> = self
            .issues
            .iter()
            .map(|(issue_id, record)| (issue_id.as_str(), record))
            .collect();
        assigned.sort_by(|left, right| {
            right
                .1
                .first_seen_by_app
                .cmp(&left.1.first_seen_by_app)
                .then_with(|| compare_issue_ids(right.0, left.0))
        });
        assigned
    }
}

/// Sentry issue ids are numbers sent as strings, so `"10"` is above `"9"`; ids that are not numbers compare as text
/// and are above every number.
fn compare_issue_ids(left: &str, right: &str) -> std::cmp::Ordering {
    match (left.parse::<u64>(), right.parse::<u64>()) {
        (Ok(left_number), Ok(right_number)) => left_number.cmp(&right_number),
        (Ok(_), Err(_)) => std::cmp::Ordering::Less,
        (Err(_), Ok(_)) => std::cmp::Ordering::Greater,
        (Err(_), Err(_)) => left.cmp(right),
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
