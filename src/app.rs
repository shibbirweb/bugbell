use std::sync::Arc;

use crate::config::paths::AppPaths;
use crate::config::settings::Settings;
use crate::services::claude_desktop::ClaudeDesktop;
use crate::services::keychain::Keychain;
use crate::services::login_item::{LoginItem, SystemLoginItem};
use crate::services::notifier::DesktopNotifier;
use crate::services::sentry::SentryClient;
use crate::services::terminal::TerminalLauncher;
use crate::services::watcher::{Watcher, WatcherServices};
use crate::support::errors::AppError;

/// The tray app's services and Watcher, built once at startup.
pub struct App {
    pub paths: AppPaths,
    pub watcher: Watcher,
    pub services: WatcherServices,
    pub login_item: Arc<dyn LoginItem + Send + Sync>,
    pub startup_error: Option<String>,
}

/// Builds the real services and the Watcher. An unreadable `settings.json` is reported in the tray and left on
/// disk untouched; the app runs on defaults until the user saves Settings.
pub fn configure() -> Result<App, AppError> {
    let paths = AppPaths::resolve()?;
    let (settings, startup_error) = match Settings::load(&paths.config_dir) {
        Ok(settings) => (settings, None),
        Err(error) => (Settings::default(), Some(error.to_string())),
    };
    let services = WatcherServices {
        issue_source: Arc::new(SentryClient::new()),
        secret_store: Arc::new(Keychain::new()),
        notifier: Arc::new(DesktopNotifier::new("io.github.shibbirweb.bugbell")),
        launcher: Arc::new(TerminalLauncher::for_this_os()),
        desktop_launcher: Arc::new(ClaudeDesktop::for_this_os()),
    };
    let watcher = Watcher::new(paths.data_dir.clone(), settings, services.clone());
    Ok(App {
        paths,
        watcher,
        services,
        login_item: Arc::new(SystemLoginItem),
        startup_error,
    })
}
