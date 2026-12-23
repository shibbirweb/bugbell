use std::sync::Arc;

use crate::models::event::StackFrame;

/// Everything Sentry sends about one event, only for the Details tab of the Issue window. It holds what `Event` leaves
/// out on purpose (local variables, the affected user, headers, cookies, the request body), so it must never reach a
/// prompt, a file, the log or the MCP server.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EventDetails {
    pub id: Option<Arc<str>>,
    pub created_at: Option<String>,
    pub previous_event_id: Option<String>,
    pub next_event_id: Option<String>,
    /// What a message event says; most errors have none.
    pub message: Option<Arc<str>>,
    /// A chain of exceptions as Sentry sends it: the one that started it first, the one that was reported last.
    pub exceptions: Vec<Trace>,
    /// Threads that have a stack trace of their own.
    pub threads: Vec<Trace>,
    /// What Sentry noticed for an issue that is not an error, such as a slow query.
    pub evidence: Vec<DetailField>,
    /// Oldest first.
    pub breadcrumbs: Vec<DetailedBreadcrumb>,
    pub request: Option<DetailedRequest>,
    pub user: Vec<DetailField>,
    pub tags: Vec<DetailField>,
    pub contexts: Vec<EventContext>,
    /// What the app itself added to the event.
    pub additional_data: Vec<DetailField>,
    /// The rest: the SDK, packages, processing errors and parts Bugbell has no view of its own for.
    pub other: Vec<DetailField>,
}

/// A name with its value as text. Objects and lists are written as indented JSON.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DetailField {
    pub name: String,
    pub value: Arc<str>,
}

/// An exception or a thread with its stack.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Trace {
    pub title: Option<String>,
    pub message: Option<Arc<str>>,
    /// Such as "Unhandled" or "Crashed".
    pub note: Option<String>,
    /// From the first caller to the frame that failed.
    pub frames: Vec<DetailedFrame>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DetailedFrame {
    pub frame: StackFrame,
    pub variables: Vec<DetailField>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DetailedBreadcrumb {
    pub time: Option<String>,
    pub category: Option<String>,
    pub level: Option<String>,
    pub message: Option<Arc<str>>,
    pub data: Vec<DetailField>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DetailedRequest {
    pub method: Option<String>,
    pub url: Option<Arc<str>>,
    pub query: Vec<DetailField>,
    pub body: Option<Arc<str>>,
    pub headers: Vec<DetailField>,
    pub cookies: Vec<DetailField>,
    pub environment: Vec<DetailField>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EventContext {
    pub name: String,
    pub fields: Vec<DetailField>,
}
