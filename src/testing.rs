//! Shared test setup and fakes. Only tests use this module.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

use crate::actions::filter_issues::{AssigneeFilter, IssueListing, ListingScope, sentry_query};
use crate::actions::load_issue_details::{DetailAnswer, DetailQuery};
use crate::actions::watch_status::WatchStatus;
use crate::config::paths::AppPaths;
use crate::config::settings::Settings;
use crate::jobs::check_assignments::PollCommand;
use crate::models::event::Event;
use crate::models::issue::{
    Assignee, AssigneeKind, Issue, IssueRecord, IssueStatus, Priority, SentryStatus, Substatus,
};
use crate::services::claude_desktop::DesktopLauncher;
use crate::services::keychain::SecretStore;
use crate::services::login_item::LoginItem;
use crate::services::notifier::Notifier;
use crate::services::opener::LinkOpener;
use crate::services::sentry::{IssuePage, IssueSource};
use crate::services::sentry_details::DetailsSource;
use crate::services::terminal::Launcher;
use crate::services::watcher::{Watcher, WatcherServices};
use crate::support::errors::AppError;
use crate::ui::{UiContext, unix_now};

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
        priority: Some(Priority::Medium),
        count: Some(3),
        user_count: Some(1),
        first_seen: Some("2026-01-01T00:00:00Z".to_string()),
        last_seen: Some("2026-01-02T00:00:00Z".to_string()),
        sentry_status: Some(SentryStatus::Unresolved),
        substatus: Some(Substatus::Ongoing),
        assignee: Some(sample_person("Ada Example")),
    }
}

/// The made-up person the fake Sentry token belongs to is called Ada Example.
pub fn sample_person(name: &str) -> Assignee {
    let email_name = name.to_lowercase().replace(' ', ".");
    Assignee {
        kind: AssigneeKind::User,
        id: email_name.clone(),
        name: name.to_string(),
        email: Some(format!("{email_name}@example.com")),
    }
}

pub fn sample_team(slug: &str) -> Assignee {
    Assignee {
        kind: AssigneeKind::Team,
        id: slug.to_string(),
        name: slug.to_string(),
        email: None,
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
        priority: None,
        event_count: None,
        user_count: None,
        first_seen: None,
        last_seen: None,
        sentry_status: None,
        substatus: None,
        assignee: None,
    }
}

/// Returns the issues it was given and the latest event of each by issue id, or an error when `fail_with` is set.
#[derive(Default)]
pub struct FakeIssueSource {
    pub issues: Vec<Issue>,
    pub events: HashMap<String, Event>,
    pub environments: Vec<String>,
    /// The ids that match a filter only Sentry can answer. Every issue does when it is `None`.
    pub matching_ids: Option<Vec<String>>,
    pub fail_with: Option<AppError>,
}

impl IssueSource for FakeIssueSource {
    fn fetch_assigned(&self, _settings: &Settings, _token: &str) -> Result<Vec<Issue>, AppError> {
        match &self.fail_with {
            Some(error) => Err(error.clone()),
            None => Ok(self.issues.clone()),
        }
    }

    /// Filters and pages `issues` as Sentry would. The cursor is the position of the next issue.
    fn fetch_page(
        &self,
        settings: &Settings,
        _token: &str,
        listing: &IssueListing,
        cursor: Option<&str>,
    ) -> Result<IssuePage, AppError> {
        if let Some(error) = &self.fail_with {
            return Err(error.clone());
        }
        let Some(query) = sentry_query(listing, settings) else {
            return Ok(IssuePage::default());
        };
        let page_size = usize::try_from(settings.issues_per_load).expect("page size");
        let start = cursor.map_or(0, |cursor| cursor.parse().expect("a cursor of this fake"));
        let matching: Vec<Issue> = self
            .issues
            .iter()
            .filter(|issue| query.projects.is_empty() || query.projects.contains(&issue.project))
            .filter(|issue| is_listed(issue, listing, self.matching_ids.as_ref()))
            .cloned()
            .collect();
        let end = matching.len().min(start + page_size);
        Ok(IssuePage {
            issues: matching[start..end].to_vec(),
            next_cursor: (end < matching.len()).then(|| end.to_string()),
        })
    }

    fn fetch_issue(&self, _settings: &Settings, _token: &str, issue_id: &str) -> Result<Issue, AppError> {
        if let Some(error) = &self.fail_with {
            return Err(error.clone());
        }
        let issue = self.issues.iter().find(|issue| issue.id == issue_id);
        issue.cloned().ok_or(AppError::SentryIssueNotFound)
    }

    fn fetch_latest_event(&self, _settings: &Settings, _token: &str, issue_id: &str) -> Result<Event, AppError> {
        if let Some(error) = &self.fail_with {
            return Err(error.clone());
        }
        self.events.get(issue_id).cloned().ok_or(AppError::SentryNoEvent)
    }

    fn fetch_environments(&self, _settings: &Settings, _token: &str) -> Result<Vec<String>, AppError> {
        match &self.fail_with {
            Some(error) => Err(error.clone()),
            None => Ok(self.environments.clone()),
        }
    }
}

fn is_listed(issue: &Issue, listing: &IssueListing, matching_ids: Option<&Vec<String>>) -> bool {
    let is_resolved = issue.sentry_status == Some(SentryStatus::Resolved);
    let is_own = issue.assignee == Some(sample_person("Ada Example"));
    let filters = &listing.filters;
    let is_in_scope = match listing.scope {
        ListingScope::Resolved => is_resolved && is_own,
        ListingScope::OwnMatches => !is_resolved && is_own,
        ListingScope::Everyone => !is_resolved && is_assigned_to(issue, &filters.assigned_to),
    };
    let is_match = !filters.needs_sentry() || matching_ids.is_none_or(|issue_ids| issue_ids.contains(&issue.id));
    let record = IssueRecord::new(issue, IssueStatus::Pending, 0);
    is_in_scope && is_match && (listing.scope == ListingScope::OwnMatches || filters.keeps(&record, unix_now()))
}

fn is_assigned_to(issue: &Issue, assigned_to: &[AssigneeFilter]) -> bool {
    assigned_to.is_empty()
        || assigned_to.iter().any(|assignee| match assignee {
            AssigneeFilter::Me => issue.assignee == Some(sample_person("Ada Example")),
            AssigneeFilter::Unassigned => issue.assignee.is_none(),
            AssigneeFilter::Person { email, .. } => {
                issue.assignee.as_ref().and_then(|assignee| assignee.email.as_ref()) == Some(email)
            }
            AssigneeFilter::Team { slug } => issue.assignee == Some(sample_team(slug)),
        })
}

/// Gives the first answer it has for the same issue and query, and records every request. A query it has no answer for is
/// one Sentry has nothing for.
#[derive(Default)]
pub struct FakeDetailsSource {
    pub answers: Mutex<Vec<FakeDetailAnswer>>,
    pub requests: Mutex<Vec<(String, DetailQuery)>>,
}

pub struct FakeDetailAnswer {
    issue_id: String,
    query: DetailQuery,
    answer: Result<DetailAnswer, AppError>,
}

impl FakeDetailsSource {
    /// Replaces the answer from before.
    pub fn answer(&self, issue_id: &str, query: DetailQuery, answer: Result<DetailAnswer, AppError>) {
        let mut answers = self.answers.lock().expect("answers lock");
        answers.retain(|known| known.issue_id != issue_id || known.query != query);
        answers.push(FakeDetailAnswer {
            issue_id: issue_id.to_string(),
            query,
            answer,
        });
    }

    pub fn requested(&self) -> Vec<(String, DetailQuery)> {
        self.requests.lock().expect("requests lock").clone()
    }
}

impl DetailsSource for FakeDetailsSource {
    fn fetch_details(
        &self,
        _settings: &Settings,
        _token: &str,
        issue_id: &str,
        _project: &str,
        query: &DetailQuery,
    ) -> Result<DetailAnswer, AppError> {
        self.requests
            .lock()
            .expect("requests lock")
            .push((issue_id.to_string(), query.clone()));
        let answers = self.answers.lock().expect("answers lock");
        let known_answer = answers
            .iter()
            .find(|known| known.issue_id == issue_id && known.query == *query);
        match known_answer {
            Some(known) => known.answer.clone(),
            None => match query {
                DetailQuery::Issue => Err(AppError::SentryIssueNotFound),
                DetailQuery::Event(_) => Err(AppError::SentryNoEvent),
                DetailQuery::TagSpreads => Ok(DetailAnswer::TagSpreads(Vec::new())),
                DetailQuery::Feedback => Ok(DetailAnswer::Feedback(Vec::new())),
                DetailQuery::Attachments => Ok(DetailAnswer::Attachments(Vec::new())),
                DetailQuery::SuspectCommits { .. } => Ok(DetailAnswer::SuspectCommits(Vec::new())),
            },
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

/// Records every link instead of opening the browser.
#[derive(Default)]
pub struct FakeLinkOpener {
    pub opened: Mutex<Vec<String>>,
}

impl LinkOpener for FakeLinkOpener {
    fn open(&self, link: &str) -> Result<(), AppError> {
        self.opened.lock().expect("opened links lock").push(link.to_string());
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
        link_opener: Arc::new(FakeLinkOpener::default()),
    };
    let (poll_commands, poll_receiver) = mpsc::channel();
    let context = UiContext {
        paths: AppPaths {
            config_dir: folder.to_path_buf(),
            data_dir: folder.to_path_buf(),
        },
        services: services.clone(),
        details_source: Arc::new(FakeDetailsSource::default()),
        login_item,
        watcher: Watcher::new(folder.to_path_buf(), settings, services),
        poll_commands,
        tray: None,
        has_no_tray: false,
        watch_status: WatchStatus::default(),
        windows: HashMap::new(),
        clicked_notification: None,
    };
    (context, poll_receiver)
}
