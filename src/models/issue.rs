use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::history::History;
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
    pub priority: Option<Priority>,
    pub count: Option<u64>,
    pub user_count: Option<u64>,
    pub first_seen: Option<String>,
    pub last_seen: Option<String>,
    pub sentry_status: Option<SentryStatus>,
    pub substatus: Option<Substatus>,
    pub assignee: Option<Assignee>,
}

/// Whether the issue is resolved in Sentry, unlike `IssueStatus`, which is Bugbell's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SentryStatus {
    Unresolved,
    Resolved,
    /// Sentry's site says archived, its API still says ignored.
    #[serde(rename = "ignored")]
    Archived,
}

impl SentryStatus {
    pub fn label(self) -> &'static str {
        match self {
            SentryStatus::Unresolved => "Unresolved",
            SentryStatus::Resolved => "Resolved",
            SentryStatus::Archived => "Archived",
        }
    }
}

/// What Sentry says about an unresolved issue beyond its status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Substatus {
    New,
    Ongoing,
    /// It happens more often than Sentry expected.
    Escalating,
    /// It was resolved and happened again.
    Regressed,
}

impl Substatus {
    /// Why the issue matters now, for the two that say so.
    pub fn alert_label(self) -> Option<&'static str> {
        match self {
            Substatus::Regressed => Some("Came back"),
            Substatus::Escalating => Some("Getting worse"),
            Substatus::New | Substatus::Ongoing => None,
        }
    }
}

/// How urgent Sentry or a teammate rates the issue, unlike its level, which is the kind of event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    High,
    Medium,
    Low,
}

impl Priority {
    pub fn label(self) -> &'static str {
        match self {
            Priority::High => "High",
            Priority::Medium => "Medium",
            Priority::Low => "Low",
        }
    }
}

/// The person or team an issue is assigned to in Sentry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Assignee {
    pub kind: AssigneeKind,
    pub id: String,
    pub name: String,
    /// Only for searching Sentry, which knows people by email. Never saved.
    #[serde(skip)]
    pub email: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AssigneeKind {
    User,
    Team,
}

impl Assignee {
    /// The name as Sentry shows it: a team has a `#` before it.
    pub fn label(&self) -> String {
        match self.kind {
            AssigneeKind::User => self.name.clone(),
            AssigneeKind::Team => format!("#{}", self.name),
        }
    }
}

/// Bugbell's own status of an issue. Seen: it was already assigned at the first check. Opened: Claude was opened for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IssueStatus {
    #[default]
    Pending,
    Snoozed,
    Ignored,
    Opened,
    Seen,
}

impl IssueStatus {
    /// What the Issue window's status badge says.
    pub fn label(self) -> &'static str {
        match self {
            IssueStatus::Pending => "New",
            IssueStatus::Snoozed => "Snoozed",
            IssueStatus::Ignored => "Ignored",
            IssueStatus::Opened => "Opened",
            IssueStatus::Seen => "Seen",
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
    pub priority: Option<Priority>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event_count: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_count: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_seen: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_seen: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sentry_status: Option<SentryStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub substatus: Option<Substatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assignee: Option<Assignee>,
}

impl IssueRecord {
    pub fn new(issue: &Issue, status: IssueStatus, now: i64) -> IssueRecord {
        IssueRecord {
            short_id: issue.short_id.clone(),
            title: issue.title.clone(),
            project: issue.project.clone(),
            permalink: issue.permalink.clone(),
            status,
            snooze_until: None,
            first_seen_by_app: now,
            level: issue.level.clone(),
            priority: issue.priority,
            event_count: issue.count,
            user_count: issue.user_count,
            first_seen: issue.first_seen.clone(),
            last_seen: issue.last_seen.clone(),
            sentry_status: issue.sentry_status,
            substatus: issue.substatus,
            assignee: issue.assignee.clone(),
        }
    }

    /// Takes over what Sentry says now. Bugbell's own status stays.
    pub fn update_from(&mut self, issue: &Issue) {
        self.title = issue.title.clone();
        self.permalink = issue.permalink.clone();
        self.level = issue.level.clone();
        self.priority = issue.priority;
        self.event_count = issue.count;
        self.user_count = issue.user_count;
        self.first_seen = issue.first_seen.clone();
        self.last_seen = issue.last_seen.clone();
        self.sentry_status = issue.sentry_status;
        self.substatus = issue.substatus;
        self.assignee = issue.assignee.clone();
    }
}

/// The contents of `state.json`: every assigned issue the app knows, keyed by Sentry issue id.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppState {
    pub baselined: bool,
    pub issues: BTreeMap<String, IssueRecord>,
    /// Issues Claude was opened for that are not the user's own unresolved ones: ids only, never notified or counted.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub opened_elsewhere: BTreeSet<String>,
    /// Issues that would have been notified in quiet hours. They wait for the end of them.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub held_issues: BTreeSet<String>,
    /// Kept for every issue Claude was started for, the user's own or not.
    #[serde(skip_serializing_if = "History::is_empty")]
    pub history: History,
}

impl AppState {
    pub fn load(data_dir: &Path) -> Result<AppState, AppError> {
        let state_path = data_dir.join("state.json");
        let mut saved_state: Option<Value> = read_json_or_default(&state_path)?;
        let Some(saved_state) = saved_state.as_mut() else {
            return Ok(AppState::default());
        };
        split_handled(saved_state);
        serde_json::from_value(saved_state.take()).map_err(|error| AppError::CorruptFile {
            path: state_path,
            message: error.to_string(),
        })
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

    /// Later snoozes the issue, Ignore ignores it, and any launch action marks it opened.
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
                record.status = IssueStatus::Opened;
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

/// Older versions saved "handled" both for issues from the first check and for issues Claude was opened for. The first
/// check gave all its issues the same, earliest time.
fn split_handled(saved_state: &mut Value) {
    let Some(records) = saved_state.get_mut("issues").and_then(Value::as_object_mut) else {
        return;
    };
    let first_check = records.values().filter_map(saved_first_seen_by_app).min();
    for record in records.values_mut() {
        if record.get("status").and_then(Value::as_str) != Some("handled") {
            continue;
        }
        let is_from_first_check = first_check.is_some() && saved_first_seen_by_app(record) == first_check;
        record["status"] = Value::from(if is_from_first_check { "seen" } else { "opened" });
    }
}

fn saved_first_seen_by_app(record: &Value) -> Option<i64> {
    record.get("first_seen_by_app").and_then(Value::as_i64)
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
