use crate::models::issue::Issue;
use crate::support::errors::AppError;

/// Tells the user about newly assigned issues: desktop notifications in the app, a recorder in tests.
pub trait Notifier {
    fn notify_new(&self, issues: &[Issue]) -> Result<(), AppError>;
}

/// One desktop notification per poll that found new issues.
pub struct DesktopNotifier;

/// The two lines of a notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationText {
    pub summary: String,
    pub body: String,
}

impl DesktopNotifier {
    /// On macOS the bundle id must be set before the first notification: without it the notification library asks
    /// the user to locate an application named "use_default".
    pub fn new(bundle_id: &str) -> DesktopNotifier {
        #[cfg(target_os = "macos")]
        {
            let _ = notify_rust::set_application(bundle_id);
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = bundle_id;
        }
        DesktopNotifier
    }
}

impl Notifier for DesktopNotifier {
    fn notify_new(&self, issues: &[Issue]) -> Result<(), AppError> {
        let Some(text) = notification_text(issues) else {
            return Ok(());
        };
        // Showing a notification can block on some systems; the UI thread must not wait for it.
        std::thread::spawn(move || {
            let _ = notify_rust::Notification::new()
                .appname("Bugbell")
                .summary(&text.summary)
                .body(&text.body)
                .show();
        });
        Ok(())
    }
}

/// "1 new Sentry issue" with the short id and title, or "<n> new Sentry issues" with the short ids.
pub fn notification_text(issues: &[Issue]) -> Option<NotificationText> {
    match issues {
        [] => None,
        [issue] => Some(NotificationText {
            summary: "1 new Sentry issue".to_string(),
            body: format!("{} {}", issue.short_id, issue.title),
        }),
        _ => Some(NotificationText {
            summary: format!("{} new Sentry issues", issues.len()),
            body: issues
                .iter()
                .map(|issue| issue.short_id.as_str())
                .collect::<Vec<&str>>()
                .join(", "),
        }),
    }
}
