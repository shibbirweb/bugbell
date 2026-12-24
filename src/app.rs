use std::sync::Arc;

use async_channel::Receiver;

use crate::config::paths::{APP_ID, AppPaths};
use crate::config::settings::Settings;
use crate::config::templates::Templates;
use crate::services::claude_desktop::ClaudeDesktop;
use crate::services::keychain::Keychain;
use crate::services::login_item::{LoginItem, SystemLoginItem};
use crate::services::notifier::{DesktopNotifier, NotificationTarget};
use crate::services::opener::SystemLinkOpener;
use crate::services::running_instance::RunningInstance;
use crate::services::sentry::SentryClient;
use crate::services::sentry_details::DetailsSource;
use crate::services::terminal::TerminalLauncher;
use crate::services::watcher::{Watcher, WatcherServices};
use crate::support::errors::AppError;

/// The tray app's services and Watcher, built once at startup.
pub struct App {
    pub paths: AppPaths,
    pub watcher: Watcher,
    pub services: WatcherServices,
    pub details_source: Arc<dyn DetailsSource + Send + Sync>,
    pub login_item: Arc<dyn LoginItem + Send + Sync>,
    pub notification_clicks: Receiver<NotificationTarget>,
    pub startup_error: Option<String>,
}

/// `None` when Bugbell runs already.
pub fn claim_running_instance() -> Result<Option<RunningInstance>, AppError> {
    RunningInstance::claim(&AppPaths::resolve()?.data_dir)
}

/// Builds the real services and the Watcher. An unreadable `settings.json` or `templates.json` is reported in the
/// tray and left on disk untouched; the app runs on defaults until the user saves Settings or fixes the file.
pub fn configure() -> Result<App, AppError> {
    let paths = AppPaths::resolve()?;
    let (settings, settings_error) = match Settings::load(&paths.config_dir) {
        Ok(settings) => (settings, None),
        Err(error) => (Settings::default(), Some(error.to_string())),
    };
    let (templates, templates_error) = match Templates::load(&paths.config_dir) {
        Ok(templates) => (templates, None),
        Err(error) => (Templates::default(), Some(error.to_string())),
    };
    let startup_error = settings_error.or(templates_error);
    let sentry_client = Arc::new(SentryClient::new());
    let (click_sender, notification_clicks) = async_channel::unbounded();
    let services = WatcherServices {
        issue_source: sentry_client.clone(),
        secret_store: Arc::new(Keychain::new()),
        notifier: Arc::new(DesktopNotifier::new(APP_ID, click_sender)),
        launcher: Arc::new(TerminalLauncher::for_this_os()),
        desktop_launcher: Arc::new(ClaudeDesktop::for_this_os()),
        link_opener: Arc::new(SystemLinkOpener),
    };
    let mut watcher = Watcher::new(paths.data_dir.clone(), settings, services.clone());
    watcher.update_templates(templates);
    Ok(App {
        paths,
        watcher,
        services,
        details_source: sentry_client,
        login_item: Arc::new(SystemLoginItem),
        notification_clicks,
        startup_error,
    })
}
