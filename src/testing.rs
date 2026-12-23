//! Shared test setup and fakes. Only tests use this module.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

use crate::actions::watch_status::WatchStatus;
use crate::config::paths::AppPaths;
use crate::config::settings::Settings;
use crate::jobs::check_assignments::PollCommand;
use crate::models::issue::{Issue, IssueRecord, IssueStatus};
use crate::services::claude_desktop::DesktopLauncher;
use crate::services::keychain::SecretStore;
use crate::services::login_item::LoginItem;
use crate::services::notifier::Notifier;
use crate::services::sentry::IssueSource;
use crate::services::terminal::Launcher;
use crate::services::watcher::{Watcher, WatcherServices};
use crate::support::errors::AppError;
use crate::ui::UiContext;

/// A fresh folder under the system temp folder, removed when dropped.
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new(label: &str) -> TempDir {
        static NEXT_FOLDER_NUMBER: AtomicUsize = AtomicUsize::new(0);
        let folder_number = NEXT_FOLDER_NUMBER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("bugbell-test-{label}-{}-{folder_number}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp folder");
        TempDir { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub fn sample_issue(issue_id: &str) -> Issue {
    Issue {
        id: issue_id.to_string(),
        short_id: format!("WEB-{issue_id}"),
        title: format!("TypeError: example {issue_id}"),
        culprit: Some("app/handlers/example".to_string()),
        project: "web-backend".to_string(),
        permalink: format!("https://acme.sentry.example/issues/{issue_id}/"),
        level: Some("error".to_string()),
        count: Some(3),
        user_count: Some(1),
        first_seen: Some("2026-01-01T00:00:00Z".to_string()),
        last_seen: Some("2026-01-02T00:00:00Z".to_string()),
    }
}

pub fn sample_record(issue_id: &str, status: IssueStatus, first_seen_by_app: i64) -> IssueRecord {
    let issue = sample_issue(issue_id);
    IssueRecord {
        short_id: issue.short_id,
        title: issue.title,
        project: issue.project,
        permalink: issue.permalink,
        status,
        snooze_until: None,
        first_seen_by_app,
        level: None,
        event_count: None,
        user_count: None,
    }
}

/// Returns the issues it was given, or an error when `fail_with` is set.
#[derive(Default)]
pub struct FakeIssueSource {
    pub issues: Vec<Issue>,
    pub fail_with: Option<AppError>,
}

impl IssueSource for FakeIssueSource {
    fn fetch_assigned(&self, _settings: &Settings, _token: &str) -> Result<Vec<Issue>, AppError> {
        match &self.fail_with {
            Some(error) => Err(error.clone()),
            None => Ok(self.issues.clone()),
        }
    }
}

/// Keeps the token in memory.
#[derive(Default)]
pub struct FakeSecretStore {
    pub token: Mutex<Option<String>>,
}

impl SecretStore for FakeSecretStore {
    fn get_token(&self) -> Result<Option<String>, AppError> {
        Ok(self.token.lock().expect("token lock").clone())
    }

    fn set_token(&self, token: &str) -> Result<(), AppError> {
        *self.token.lock().expect("token lock") = Some(token.to_string());
        Ok(())
    }

    fn delete_token(&self) -> Result<(), AppError> {
        *self.token.lock().expect("token lock") = None;
        Ok(())
    }
}

/// Records every batch of issues it was asked to notify, or fails when `fail_with` is set.
#[derive(Default)]
pub struct FakeNotifier {
    pub notified: Mutex<Vec<Vec<Issue>>>,
    pub fail_with: Option<AppError>,
}

impl Notifier for FakeNotifier {
    fn notify_new(&self, issues: &[Issue]) -> Result<(), AppError> {
        if let Some(error) = &self.fail_with {
            return Err(error.clone());
        }
        self.notified.lock().expect("notified lock").push(issues.to_vec());
        Ok(())
    }
}

/// Records every Claude Desktop launch as (repo path, prompt), or fails when `fail_with` is set.
#[derive(Default)]
pub struct FakeDesktopLauncher {
    pub launches: Mutex<Vec<(PathBuf, String)>>,
    pub fail_with: Option<AppError>,
}

impl DesktopLauncher for FakeDesktopLauncher {
    fn open(&self, repo_path: &Path, prompt: &str) -> Result<(), AppError> {
        if let Some(error) = &self.fail_with {
            return Err(error.clone());
        }
        self.launches
            .lock()
            .expect("desktop launches lock")
            .push((repo_path.to_path_buf(), prompt.to_string()));
        Ok(())
    }
}

/// Records every launch as (repo path, prompt file, claude command), or fails when `fail_with` is set.
#[derive(Default)]
pub struct FakeLauncher {
    pub launches: Mutex<Vec<(PathBuf, PathBuf, String)>>,
    pub fail_with: Option<AppError>,
}

impl Launcher for FakeLauncher {
    fn open(&self, repo_path: &Path, prompt_file: &Path, claude_command: &str) -> Result<(), AppError> {
        if let Some(error) = &self.fail_with {
            return Err(error.clone());
        }
        self.launches.lock().expect("launches lock").push((
            repo_path.to_path_buf(),
            prompt_file.to_path_buf(),
            claude_command.to_string(),
        ));
        Ok(())
    }
}

/// Keeps the login item state in memory and records every change, or fails when `fail_with` is set. A failing
/// fake cannot read its state either.
#[derive(Default)]
pub struct FakeLoginItem {
    pub is_enabled: Mutex<bool>,
    pub changes: Mutex<Vec<bool>>,
    pub fail_with: Option<AppError>,
}

impl LoginItem for FakeLoginItem {
    fn is_enabled(&self) -> Result<bool, AppError> {
        if let Some(error) = &self.fail_with {
            return Err(error.clone());
        }
        Ok(*self.is_enabled.lock().expect("login item lock"))
    }

    fn set_enabled(&self, is_enabled: bool) -> Result<(), AppError> {
        if let Some(error) = &self.fail_with {
            return Err(error.clone());
        }
        *self.is_enabled.lock().expect("login item lock") = is_enabled;
        self.changes.lock().expect("changes lock").push(is_enabled);
        Ok(())
    }
}

/// The UI context over fakes, with its files in `folder`, and the end that receives what it tells the poll thread.
pub fn ui_context(
    folder: &Path,
    settings: Settings,
    issue_source: FakeIssueSource,
    secret_store: Arc<FakeSecretStore>,
    login_item: Arc<FakeLoginItem>,
) -> (UiContext, Receiver<PollCommand>) {
    let services = WatcherServices {
        issue_source: Arc::new(issue_source),
        secret_store,
        notifier: Arc::new(FakeNotifier::default()),
        launcher: Arc::new(FakeLauncher::default()),
        desktop_launcher: Arc::new(FakeDesktopLauncher::default()),
    };
    let (poll_commands, poll_receiver) = mpsc::channel();
    let context = UiContext {
        paths: AppPaths {
            config_dir: folder.to_path_buf(),
            data_dir: folder.to_path_buf(),
        },
        services: services.clone(),
        login_item,
        watcher: Watcher::new(folder.to_path_buf(), settings, services),
        poll_commands,
        tray: None,
        watch_status: WatchStatus::default(),
        windows: HashMap::new(),
    };
    (context, poll_receiver)
}
