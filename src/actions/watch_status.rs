use crate::services::watcher::PollOutcome;

/// What the tray shows: paused or watching, the pending count and the last error.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WatchStatus {
    pub is_paused: bool,
    pub has_checked: bool,
    pub pending_count: usize,
    pub last_error: Option<String>,
    /// The time of day the quiet hours end, such as "09:00", while they last.
    pub quiet_until: Option<String>,
}

impl WatchStatus {
    pub fn record_poll(&mut self, outcome: PollOutcome) {
        self.has_checked = true;
        self.pending_count = outcome.pending_count;
        self.last_error = outcome.last_error;
    }

    /// The disabled first line of the tray menu, short enough for a menu.
    pub fn status_line(&self) -> String {
        if self.is_paused {
            return "Paused".to_string();
        }
        if let Some(error) = &self.last_error {
            return shorten(error, 60);
        }
        if !self.has_checked {
            return "Checking Sentry...".to_string();
        }
        if let Some(quiet_until) = &self.quiet_until {
            return format!("Quiet until {quiet_until}");
        }
        match self.pending_count {
            0 => "Watching, nothing new".to_string(),
            pending_count => format!("Watching, {pending_count} new"),
        }
    }

    /// The tray's Review issues item, with the number of new issues when any wait.
    pub fn review_label(&self) -> String {
        match self.pending_count {
            0 => "Review issues".to_string(),
            pending_count => format!("Review issues ({pending_count} new)"),
        }
    }

    /// The pending count next to the menu bar icon; nothing when no issue waits.
    pub fn tray_title(&self) -> Option<String> {
        if self.pending_count == 0 {
            return None;
        }
        Some(self.pending_count.to_string())
    }

    /// The tray tooltip carries the full error, which the menu line may cut.
    pub fn tooltip(&self) -> String {
        match (&self.last_error, self.is_paused) {
            (Some(error), false) => format!("Bugbell: {error}"),
            _ => format!("Bugbell: {}", self.status_line()),
        }
    }
}

fn shorten(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let kept: String = text.chars().take(max_chars - 3).collect();
    format!("{}...", kept.trim_end())
}
