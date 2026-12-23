/// What Bugbell keeps of an issue's event in Sentry, in memory only. Local variables, the affected user, headers,
/// cookies, the request body and its query are not read from Sentry's answer at all, so they cannot reach a prompt.
/// Tags and messages are kept as sent; `describe_event` leaves out what is private in them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Event {
    pub id: Option<String>,
    pub created_at: Option<String>,
    pub release: Option<String>,
    pub tags: Vec<EventTag>,
    /// A chain of exceptions as Sentry sends it: the one that started it first, the one that was reported last.
    pub exceptions: Vec<EventException>,
    /// Oldest first.
    pub breadcrumbs: Vec<Breadcrumb>,
    pub request: Option<EventRequest>,
    pub replay_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EventTag {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EventException {
    pub kind: Option<String>,
    pub message: Option<String>,
    /// From the first caller to the frame that failed.
    pub frames: Vec<StackFrame>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StackFrame {
    pub function: Option<String>,
    pub file: Option<String>,
    pub line: Option<u64>,
    pub column: Option<u64>,
    /// The app's own code, not a library's.
    pub is_in_app: bool,
    pub source_lines: Vec<(u64, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Breadcrumb {
    pub time: Option<String>,
    pub category: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EventRequest {
    pub method: Option<String>,
    /// Without its query string.
    pub url: String,
}

impl Event {
    pub fn tag(&self, key: &str) -> Option<&str> {
        self.tags
            .iter()
            .find(|tag| tag.key == key)
            .map(|tag| tag.value.as_str())
    }

    /// The event's page on the user's own Sentry site, taken from the issue's link.
    pub fn link(&self, issue_link: &str) -> Option<String> {
        let event_id = self.id.as_deref().filter(|event_id| is_sentry_uuid(event_id))?;
        let (site, issue_path) = issue_link.rsplit_once("/issues/")?;
        let issue_number = issue_path.split(['/', '?', '#']).next()?;
        Some(format!("{site}/issues/{issue_number}/events/{event_id}/"))
    }

    /// The page of the event's session replay, on the site of the issue's link and never on one from the event.
    pub fn replay_link(&self, issue_link: &str) -> Option<String> {
        let replay_id = self
            .replay_id
            .as_deref()
            .filter(|replay_id| is_sentry_uuid(replay_id))?;
        let (site, _) = issue_link.rsplit_once("/issues/")?;
        Some(format!("{site}/explore/replays/{replay_id}/"))
    }
}

/// Sentry's ids for events and replays: 32 hexadecimal characters.
pub fn is_sentry_uuid(text: &str) -> bool {
    text.len() == 32 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}
