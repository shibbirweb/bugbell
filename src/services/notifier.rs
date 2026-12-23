use async_channel::Sender;

use crate::models::issue::{Issue, Priority, Substatus};
use crate::support::errors::AppError;

/// Tells the user about issues that need them: desktop notifications in the app, a recorder in tests.
pub trait Notifier {
    fn notify_new(&self, issues: &[Issue]) -> Result<(), AppError>;
}

/// One desktop notification per check that found something. A click on it is sent as what to show.
pub struct DesktopNotifier {
    clicks: Sender<NotificationTarget>,
}

/// What a click on a notification leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotificationTarget {
    Issue(String),
    /// The notification was about several issues.
    NewIssues,
}

/// The two lines of a notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationText {
    pub summary: String,
    pub body: String,
}

impl DesktopNotifier {
    /// On macOS the bundle id must be set before the first notification: without it the notification library asks
    /// the user to locate an application named "use_default".
    pub fn new(bundle_id: &str, clicks: Sender<NotificationTarget>) -> DesktopNotifier {
        #[cfg(target_os = "macos")]
        {
            let _ = notify_rust::set_application(bundle_id);
            crate::services::mac_notification::send_clicks_to(clicks.clone());
        }
        #[cfg(target_os = "windows")]
        register_app_name(bundle_id);
        #[cfg(target_os = "linux")]
        {
            let _ = bundle_id;
        }
        DesktopNotifier { clicks }
    }
}

impl Notifier for DesktopNotifier {
    fn notify_new(&self, issues: &[Issue]) -> Result<(), AppError> {
        let (Some(text), Some(target)) = (notification_text(issues), notification_target(issues)) else {
            return Ok(());
        };
        let clicks = self.clicks.clone();
        // Showing a notification can block on some systems; the UI thread must not wait for it.
        std::thread::spawn(move || show(&text, target, &clicks));
        Ok(())
    }
}

#[cfg(target_os = "macos")]
fn show(text: &NotificationText, target: NotificationTarget, _clicks: &Sender<NotificationTarget>) {
    crate::services::mac_notification::show(text, &target);
}

/// Windows shows a notification under the name saved for its app id, and drops one with an unknown id.
#[cfg(target_os = "windows")]
fn register_app_name(app_id: &str) {
    let _ = windows_registry::CURRENT_USER
        .create(format!(r"Software\Classes\AppUserModelId\{app_id}"))
        .and_then(|key| key.set_string("DisplayName", "Bugbell"));
}

/// Waits on its own thread until the system closes the notification or the user clicks it.
#[cfg(not(target_os = "macos"))]
fn show(text: &NotificationText, target: NotificationTarget, clicks: &Sender<NotificationTarget>) {
    let mut notification = notify_rust::Notification::new();
    notification.appname("Bugbell").summary(&text.summary).body(&text.body);
    #[cfg(target_os = "windows")]
    notification.app_id(crate::config::paths::APP_ID);
    #[cfg(target_os = "linux")]
    notification
        .icon(crate::config::paths::APP_ID)
        .hint(notify_rust::Hint::DesktopEntry(
            crate::config::paths::APP_ID.to_string(),
        ))
        .action("default", "Open");
    let Ok(handle) = notification.show() else {
        return;
    };
    let _ = handle.wait_for_response(|response: &notify_rust::NotificationResponse| {
        let is_click = matches!(response, notify_rust::NotificationResponse::Default)
            || matches!(response, notify_rust::NotificationResponse::Action(action) if action == "default");
        if is_click {
            let _ = clicks.try_send(target);
        }
    });
}

/// The issue itself, or the New view when there are several. `None` without issues.
pub fn notification_target(issues: &[Issue]) -> Option<NotificationTarget> {
    match issues {
        [] => None,
        [issue] => Some(NotificationTarget::Issue(issue.id.clone())),
        _ => Some(NotificationTarget::NewIssues),
    }
}

/// The issue id a system notification carries, so a click on any of them finds its issue. `unique_part` keeps two
/// notifications about the same issue apart.
pub fn notification_identifier(target: &NotificationTarget, unique_part: u128) -> String {
    match target {
        NotificationTarget::Issue(issue_id) => format!("issue:{unique_part}:{issue_id}"),
        NotificationTarget::NewIssues => format!("new:{unique_part}"),
    }
}

/// The reverse of `notification_identifier`. An unknown identifier leads to the New view.
pub fn target_from_identifier(identifier: &str) -> NotificationTarget {
    let issue_id = identifier
        .strip_prefix("issue:")
        .and_then(|rest| rest.split_once(':'))
        .map(|(_, issue_id)| issue_id)
        .filter(|issue_id| !issue_id.is_empty());
    match issue_id {
        Some(issue_id) => NotificationTarget::Issue(issue_id.to_string()),
        None => NotificationTarget::NewIssues,
    }
}

/// For one issue "1 new Sentry issue", "Came back" or "Getting worse", then its short id and title. For several their
/// number, then the short ids, each with what is special about it. A high priority is named in both.
pub fn notification_text(issues: &[Issue]) -> Option<NotificationText> {
    match issues {
        [] => None,
        [issue] => {
            let reason = alert_label(issue).unwrap_or("1 new Sentry issue");
            let summary = if issue.priority == Some(Priority::High) {
                format!("{reason}, high priority")
            } else {
                reason.to_string()
            };
            Some(NotificationText {
                summary,
                body: format!("{} {}", issue.short_id, issue.title),
            })
        }
        _ => {
            let are_all_new = issues.iter().all(|issue| alert_label(issue).is_none());
            let kind = if are_all_new {
                "new Sentry issues"
            } else {
                "Sentry issues need you"
            };
            Some(NotificationText {
                summary: format!("{} {kind}", issues.len()),
                body: issues
                    .iter()
                    .map(short_id_with_reason)
                    .collect::<Vec<String>>()
                    .join(", "),
            })
        }
    }
}

fn short_id_with_reason(issue: &Issue) -> String {
    let mut remarks = Vec::new();
    remarks.extend(alert_label(issue).map(str::to_lowercase));
    if issue.priority == Some(Priority::High) {
        remarks.push("high priority".to_string());
    }
    if remarks.is_empty() {
        return issue.short_id.clone();
    }
    format!("{} ({})", issue.short_id, remarks.join(", "))
}

fn alert_label(issue: &Issue) -> Option<&'static str> {
    issue.substatus.and_then(Substatus::alert_label)
}
