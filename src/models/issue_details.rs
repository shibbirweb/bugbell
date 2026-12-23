use std::sync::Arc;

use serde_json::Value;

use crate::models::event_details::DetailField;

/// What Sentry's issue page shows beside the event, only for the Details tab and only in memory.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IssueDetails {
    pub event_count: Option<u64>,
    pub user_count: Option<u64>,
    pub first_seen: Option<String>,
    pub last_seen: Option<String>,
    pub first_release: Option<String>,
    pub last_release: Option<String>,
    pub last_24_hours: Vec<EventCount>,
    pub last_30_days: Vec<EventCount>,
    pub activity: Vec<IssueActivity>,
    pub user_report_count: Option<u64>,
    /// Culprit, platform, type, participants and the like.
    pub other: Vec<DetailField>,
}

/// How many events came in from `start` (unix seconds) until the next count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventCount {
    pub start: i64,
    pub count: u64,
}

/// One entry of Sentry's activity list. `data` differs for each kind; `describe_activity` puts it into words.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IssueActivity {
    pub kind: String,
    /// `None` when Sentry itself did it.
    pub author: Option<String>,
    pub time: Option<String>,
    pub data: Value,
}

/// How the events of an issue spread over the values of one tag.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TagSpread {
    pub key: String,
    pub total: u64,
    /// The most frequent first; Sentry sends the top ones only.
    pub values: Vec<TagValueCount>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TagValueCount {
    pub value: String,
    pub count: u64,
}

/// What a user of the app wrote about an error they ran into.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UserFeedback {
    pub name: Option<String>,
    pub email: Option<String>,
    pub time: Option<String>,
    pub comments: Arc<str>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EventAttachment {
    pub name: String,
    pub content_type: Option<String>,
    pub bytes: Option<u64>,
    pub time: Option<String>,
    pub event_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SuspectCommit {
    pub id: String,
    pub message: Arc<str>,
    pub author: Option<String>,
    pub time: Option<String>,
}
