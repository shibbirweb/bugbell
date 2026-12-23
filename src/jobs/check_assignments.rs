use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use crate::config::settings::Settings;
use crate::models::issue::Issue;
use crate::services::keychain::SecretStore;
use crate::services::sentry::IssueSource;
use crate::services::watcher::fetch_assignments;
use crate::support::errors::AppError;

/// What the UI thread can ask of the poll thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PollCommand {
    CheckNow,
    Pause,
    Resume,
    SettingsChanged(Box<Settings>),
    Quit,
}

/// Starts the poll thread. It fetches at once, then every `poll_minutes` and on `CheckNow`, and hands each result
/// to `report`. Paused, it fetches nothing at all. It stops on `Quit` or when every sender is dropped.
pub fn start_polling(
    issue_source: Arc<dyn IssueSource + Send + Sync>,
    secret_store: Arc<dyn SecretStore + Send + Sync>,
    settings: Settings,
    report: impl Fn(Result<Vec<Issue>, AppError>) + Send + 'static,
) -> Sender<PollCommand> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || run_poll_loop(issue_source, secret_store, settings, receiver, report));
    sender
}

/// The wait between polls; never under a minute.
pub fn poll_interval(settings: &Settings) -> Duration {
    Duration::from_secs(u64::from(settings.poll_minutes.max(1)) * 60)
}

fn run_poll_loop(
    issue_source: Arc<dyn IssueSource + Send + Sync>,
    secret_store: Arc<dyn SecretStore + Send + Sync>,
    mut settings: Settings,
    receiver: Receiver<PollCommand>,
    report: impl Fn(Result<Vec<Issue>, AppError>),
) {
    let mut is_paused = false;
    let mut should_fetch = true;
    loop {
        if should_fetch && !is_paused {
            report(fetch_assignments(
                issue_source.as_ref(),
                secret_store.as_ref(),
                &settings,
            ));
        }
        should_fetch = match receiver.recv_timeout(poll_interval(&settings)) {
            Ok(PollCommand::CheckNow) | Err(RecvTimeoutError::Timeout) => true,
            Ok(PollCommand::Pause) => {
                is_paused = true;
                false
            }
            Ok(PollCommand::Resume) => {
                let was_paused = is_paused;
                is_paused = false;
                was_paused
            }
            Ok(PollCommand::SettingsChanged(new_settings)) => {
                settings = *new_settings;
                true
            }
            Ok(PollCommand::Quit) | Err(RecvTimeoutError::Disconnected) => return,
        };
    }
}
