use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::tz::TimeZone;

use crate::actions::build_prompt::render_for_editing;
use crate::actions::filter_issues::IssueListing;
use crate::actions::hold_notifications::hold_or_release;
use crate::actions::list_sentry_issues::{ListedIssue, sentry_issue};
use crate::actions::load_issue_details::{DetailAnswer, DetailQuery};
use crate::actions::quiet_hours::quiet_until;
use crate::actions::reconcile_assignments::reconcile;
use crate::actions::take_issue_action::{
    IssueActionPlan, find_repo_path, plan_issue_action, plan_launch, preview_prompt,
};
use crate::config::settings::{OpenClaudeIn, Settings};
use crate::config::templates::{PromptTemplate, Templates};
use crate::models::event::Event;
use crate::models::history::StartedSession;
use crate::models::issue::{AppState, Issue, IssueRecord};
use crate::services::claude_desktop::DesktopLauncher;
use crate::services::keychain::SecretStore;
use crate::services::notifier::Notifier;
use crate::services::opener::LinkOpener;
use crate::services::sentry::{IssuePage, IssueSource};
use crate::services::sentry_details::DetailsSource;
use crate::services::terminal::{Launcher, write_prompt_file};
use crate::support::action::Action;
use crate::support::errors::AppError;

/// The services the Watcher works through: real ones in the app, fakes in tests.
#[derive(Clone)]
pub struct WatcherServices {
    pub issue_source: Arc<dyn IssueSource + Send + Sync>,
    pub secret_store: Arc<dyn SecretStore + Send + Sync>,
    pub notifier: Arc<dyn Notifier + Send + Sync>,
    pub launcher: Arc<dyn Launcher + Send + Sync>,
    pub desktop_launcher: Arc<dyn DesktopLauncher + Send + Sync>,
    pub link_opener: Arc<dyn LinkOpener + Send + Sync>,
}

/// What one poll left behind, for the tray: how many issues wait for the user and the error, if the poll failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PollOutcome {
    pub pending_count: usize,
    pub last_error: Option<String>,
}

/// Ties the services together for one poll and one user action. The state file is read before and written after
/// every change, so another process (the MCP mode) never has its changes overwritten by a stale copy.
pub struct Watcher {
    data_dir: PathBuf,
    settings: Settings,
    templates: Templates,
    services: WatcherServices,
    latest_issues: HashMap<String, Issue>,
    has_quiet_hours: bool,
    /// The system's own when there is none, asked every time because the user may travel.
    fixed_time_zone: Option<TimeZone>,
}

impl Watcher {
    pub fn new(data_dir: PathBuf, settings: Settings, services: WatcherServices) -> Watcher {
        Watcher {
            data_dir,
            settings,
            templates: Templates::default(),
            services,
            latest_issues: HashMap::new(),
            has_quiet_hours: true,
            fixed_time_zone: None,
        }
    }

    /// For the MCP mode: a check that Claude was asked for is answered at once, and leaves the issues the tray app holds
    /// for the end of the quiet hours to the tray app.
    pub fn without_quiet_hours(self) -> Watcher {
        Watcher {
            has_quiet_hours: false,
            ..self
        }
    }

    /// Quiet hours in this time zone instead of the system's.
    pub fn in_time_zone(self, time_zone: TimeZone) -> Watcher {
        Watcher {
            fixed_time_zone: Some(time_zone),
            ..self
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn update_settings(&mut self, settings: Settings) {
        self.settings = settings;
    }

    /// The prompt templates, the built-ins with their default text until `update_templates` gives the saved ones.
    pub fn templates(&self) -> &Templates {
        &self.templates
    }

    pub fn update_templates(&mut self, templates: Templates) {
        self.templates = templates;
    }

    /// One fetch with the current settings and the saved token.
    pub fn fetch_now(&self) -> Result<Vec<Issue>, AppError> {
        fetch_assignments(
            self.services.issue_source.as_ref(),
            self.services.secret_store.as_ref(),
            &self.settings,
        )
    }

    /// When the quiet hours end, in unix seconds; `None` when it is not quiet.
    pub fn quiet_until(&self, now: i64) -> Option<i64> {
        if !self.has_quiet_hours {
            return None;
        }
        quiet_until(&self.settings.quiet_hours, now, &self.time_zone())
    }

    pub fn time_zone(&self) -> TimeZone {
        self.fixed_time_zone.clone().unwrap_or_else(TimeZone::system)
    }

    /// Notifies once about the issues held in quiet hours that are still new. During them, and without such issues, it
    /// does nothing.
    pub fn release_held_issues(&self, now: i64) -> Result<(), AppError> {
        if self.quiet_until(now).is_some() || AppState::load(&self.data_dir)?.held_issues.is_empty() {
            return Ok(());
        }
        let to_notify = AppState::with_state(&self.data_dir, |state| Ok(hold_or_release(state, Vec::new(), false)))?;
        self.notify(&to_notify)
    }

    /// Merges a poll result into the state, saves it and notifies what `reconcile` found, or holds it in quiet hours.
    /// A failed fetch changes nothing and notifies nothing; it only comes back as `last_error`.
    pub fn apply_poll(&mut self, fetch_result: Result<Vec<Issue>, AppError>, now: i64) -> PollOutcome {
        let state = match AppState::load(&self.data_dir) {
            Ok(state) => state,
            Err(error) => {
                return PollOutcome {
                    pending_count: 0,
                    last_error: Some(error.to_string()),
                };
            }
        };
        let fetched = match fetch_result {
            Ok(fetched) => fetched,
            Err(error) => {
                return PollOutcome {
                    pending_count: state.pending_issues().len(),
                    last_error: Some(error.to_string()),
                };
            }
        };

        let mut pending_count = state.pending_issues().len();
        let saved = AppState::with_state(&self.data_dir, |state| {
            let outcome = reconcile(std::mem::take(state), &fetched, self.settings.notify_changes, now);
            *state = outcome.state;
            pending_count = state.pending_issues().len();
            if !self.has_quiet_hours {
                return Ok(outcome.to_notify);
            }
            Ok(hold_or_release(
                state,
                outcome.to_notify,
                self.quiet_until(now).is_some(),
            ))
        });
        let to_notify = match saved {
            Ok(to_notify) => to_notify,
            Err(error) => {
                return PollOutcome {
                    pending_count,
                    last_error: Some(error.to_string()),
                };
            }
        };
        self.latest_issues = fetched.into_iter().map(|issue| (issue.id.clone(), issue)).collect();

        PollOutcome {
            pending_count,
            last_error: self.notify(&to_notify).err().map(|error| error.to_string()),
        }
    }

    /// Later and Ignore only update the issue's status. A launch action writes the prompt file, opens Claude Code in
    /// the mapped repo in a new terminal window and marks the issue opened; if any step fails the state is left as
    /// it was.
    pub fn apply_action(
        &mut self,
        issue_id: &str,
        action: Action,
        edited_prompt: Option<&str>,
        note: Option<&str>,
        now: i64,
    ) -> Result<(), AppError> {
        self.apply_action_in(issue_id, action, OpenClaudeIn::Terminal, edited_prompt, note, now)
    }

    /// Like `apply_action`, but a launch action opens Claude Code where `open_claude_in` says. A launch action
    /// uses its built-in template as saved.
    pub fn apply_action_in(
        &mut self,
        issue_id: &str,
        action: Action,
        open_claude_in: OpenClaudeIn,
        edited_prompt: Option<&str>,
        note: Option<&str>,
        now: i64,
    ) -> Result<(), AppError> {
        let template = match action.template_id() {
            Some(template_id) => Some(self.templates.find(template_id)?.clone()),
            None => None,
        };
        self.apply_in(
            issue_id,
            template.as_ref(),
            action,
            open_claude_in,
            edited_prompt,
            note,
            now,
        )
    }

    /// Opens Claude Code for an issue with any template, built-in or the user's own, and marks the issue opened.
    pub fn apply_template_in(
        &mut self,
        issue_id: &str,
        template_id: &str,
        open_claude_in: OpenClaudeIn,
        edited_prompt: Option<&str>,
        note: Option<&str>,
        now: i64,
    ) -> Result<(), AppError> {
        let template = self.templates.find(template_id)?.clone();
        self.apply_in(
            issue_id,
            Some(&template),
            Action::OpenSession,
            open_claude_in,
            edited_prompt,
            note,
            now,
        )
    }

    /// Like `apply_template_in` for an issue the Issue window read from Sentry. One that is not among the user's own
    /// issues is only remembered as opened, so it never counts and never notifies.
    pub fn open_sentry_issue(
        &self,
        issue: &Issue,
        template_id: &str,
        open_claude_in: OpenClaudeIn,
        edited_prompt: Option<&str>,
        note: Option<&str>,
        now: i64,
    ) -> Result<(), AppError> {
        let template = self.templates.find(template_id)?;
        AppState::with_state(&self.data_dir, |state| {
            let (repo_path, prompt) = plan_launch(&self.settings, issue, template, edited_prompt, note)?;
            self.open_claude(&repo_path, &issue.short_id, &prompt, open_claude_in, now)?;
            remember_start(state, &issue.id, template, open_claude_in, now);
            if state.issues.contains_key(&issue.id) {
                return state.mark(&issue.id, Action::OpenSession, now, self.settings.snooze_minutes);
            }
            state.opened_elsewhere.insert(issue.id.clone());
            Ok(())
        })
    }

    /// Like `template_preview` for an issue the Issue window read from Sentry.
    pub fn sentry_issue_preview(
        &self,
        issue: &Issue,
        template_id: &str,
        event: Option<&Event>,
    ) -> Result<String, AppError> {
        let template = self.templates.find(template_id)?;
        let repo_path = find_repo_path(&self.settings, &issue.project);
        Ok(render_for_editing(template, issue, repo_path, event))
    }

    /// The prompt for an action as the Issue window shows it before editing; `None` for Later and Ignore.
    pub fn prompt_preview(&self, issue_id: &str, action: Action) -> Result<Option<String>, AppError> {
        match action.template_id() {
            Some(template_id) => self.template_preview(issue_id, template_id, None).map(Some),
            None => Ok(None),
        }
    }

    /// The prompt a template gives for an issue before editing, with `{note}` left where the note will go. `event` is
    /// the issue's latest event, when it is loaded.
    pub fn template_preview(
        &self,
        issue_id: &str,
        template_id: &str,
        event: Option<&Event>,
    ) -> Result<String, AppError> {
        let template = self.templates.find(template_id)?;
        let state = AppState::load(&self.data_dir)?;
        preview_prompt(
            &state,
            &self.settings,
            issue_id,
            self.latest_issues.get(issue_id),
            template,
            event,
        )
    }

    /// Takes over one issue the user refreshed and returns whether it is still one of the user's own. Only then it is
    /// saved, and Bugbell's own status never changes. Not a check: it notifies nothing.
    pub fn apply_refresh(&mut self, issue: &Issue) -> Result<bool, AppError> {
        if !AppState::load(&self.data_dir)?.issues.contains_key(&issue.id) {
            return Ok(false);
        }
        let is_own = AppState::with_state(&self.data_dir, |state| {
            let Some(record) = state.issues.get_mut(&issue.id) else {
                return Ok(false);
            };
            record.update_from(issue);
            Ok(true)
        })?;
        self.latest_issues.insert(issue.id.clone(), issue.clone());
        Ok(is_own)
    }

    /// The pending issues with their ids, oldest first, for the New view.
    pub fn pending_issues(&self) -> Result<Vec<(String, IssueRecord)>, AppError> {
        let state = AppState::load(&self.data_dir)?;
        Ok(state
            .pending_issues()
            .into_iter()
            .map(|(issue_id, record)| (issue_id.to_string(), record.clone()))
            .collect())
    }

    /// Every issue still assigned with its id, whatever its status, newest first, for the Mine view.
    pub fn assigned_issues(&self) -> Result<Vec<(String, IssueRecord)>, AppError> {
        let state = AppState::load(&self.data_dir)?;
        Ok(state
            .assigned_issues()
            .into_iter()
            .map(|(issue_id, record)| (issue_id.to_string(), record.clone()))
            .collect())
    }

    /// When Claude was started for an issue, newest first.
    pub fn started_sessions(&self, issue_id: &str) -> Result<Vec<StartedSession>, AppError> {
        Ok(AppState::load(&self.data_dir)?.history.of(issue_id))
    }

    /// Issues read from Sentry for the Everyone and Resolved views, with what Bugbell knows about each.
    pub fn sentry_issues(&self, issues: &[Issue]) -> Result<Vec<ListedIssue>, AppError> {
        let state = AppState::load(&self.data_dir)?;
        Ok(issues.iter().map(|issue| sentry_issue(issue, &state)).collect())
    }

    /// A launch (with a template) writes the prompt and opens Claude Code where `open_claude_in` says; Claude
    /// Desktop gets the prompt in its link, so no prompt file is written for it. `mark_as` sets the new status.
    #[allow(clippy::too_many_arguments)]
    fn apply_in(
        &mut self,
        issue_id: &str,
        template: Option<&PromptTemplate>,
        mark_as: Action,
        open_claude_in: OpenClaudeIn,
        edited_prompt: Option<&str>,
        note: Option<&str>,
        now: i64,
    ) -> Result<(), AppError> {
        AppState::with_state(&self.data_dir, |state| {
            let plan = plan_issue_action(
                state,
                &self.settings,
                issue_id,
                self.latest_issues.get(issue_id),
                template,
                edited_prompt,
                note,
            )?;
            if let IssueActionPlan::Launch { repo_path, prompt } = plan {
                let short_id = &state.issues[issue_id].short_id;
                self.open_claude(&repo_path, short_id, &prompt, open_claude_in, now)?;
                if let Some(template) = template {
                    remember_start(state, issue_id, template, open_claude_in, now);
                }
            }
            state.mark(issue_id, mark_as, now, self.settings.snooze_minutes)
        })
    }

    fn notify(&self, to_notify: &[Issue]) -> Result<(), AppError> {
        if to_notify.is_empty() {
            return Ok(());
        }
        self.services.notifier.notify_new(to_notify)
    }

    fn open_claude(
        &self,
        repo_path: &Path,
        short_id: &str,
        prompt: &str,
        open_claude_in: OpenClaudeIn,
        now: i64,
    ) -> Result<(), AppError> {
        match open_claude_in {
            OpenClaudeIn::Terminal => {
                let prompt_file = write_prompt_file(&self.data_dir.join("prompts"), short_id, prompt, now)?;
                self.services
                    .launcher
                    .open(repo_path, &prompt_file, &self.settings.claude_command)
            }
            OpenClaudeIn::ClaudeDesktop => self.services.desktop_launcher.open(repo_path, prompt),
        }
    }
}

fn remember_start(state: &mut AppState, issue_id: &str, template: &PromptTemplate, opened_in: OpenClaudeIn, now: i64) {
    let session = StartedSession {
        started_at: now,
        template: template.name.clone(),
        opened_in,
    };
    state.history.add(issue_id, session);
}

/// Reads the token and fetches the assigned issues. With no org slug or no saved token there is nothing to ask
/// Sentry, so it returns `AppError::NotSetUp` without a request.
pub fn fetch_assignments(
    issue_source: &dyn IssueSource,
    secret_store: &dyn SecretStore,
    settings: &Settings,
) -> Result<Vec<Issue>, AppError> {
    let token = token_when_set_up(secret_store, settings)?;
    issue_source.fetch_assigned(settings, &token)
}

/// Reads the token and fetches one page for the Everyone or Resolved view. Nothing from it is saved.
pub fn fetch_issue_page(
    issue_source: &dyn IssueSource,
    secret_store: &dyn SecretStore,
    settings: &Settings,
    listing: &IssueListing,
    cursor: Option<&str>,
) -> Result<IssuePage, AppError> {
    let token = token_when_set_up(secret_store, settings)?;
    issue_source.fetch_page(settings, &token, listing, cursor)
}

/// Reads the token and fetches all of the user's own issues that match a filter only Sentry can answer, for New and Mine.
/// It reads as many pages as a check does. Nothing from it is saved.
pub fn fetch_own_matches(
    issue_source: &dyn IssueSource,
    secret_store: &dyn SecretStore,
    settings: &Settings,
    listing: &IssueListing,
) -> Result<IssuePage, AppError> {
    let max_pages = 5;
    let token = token_when_set_up(secret_store, settings)?;
    let settings = Settings {
        issues_per_load: 100,
        ..settings.clone()
    };
    let mut matches = IssuePage::default();
    for _ in 0..max_pages {
        let page = issue_source.fetch_page(&settings, &token, listing, matches.next_cursor.as_deref())?;
        matches.issues.extend(page.issues);
        matches.next_cursor = page.next_cursor;
        if matches.next_cursor.is_none() {
            break;
        }
    }
    matches.next_cursor = None;
    Ok(matches)
}

/// Reads the token and fetches one issue as it is now, for Refresh.
pub fn fetch_issue(
    issue_source: &dyn IssueSource,
    secret_store: &dyn SecretStore,
    settings: &Settings,
    issue_id: &str,
) -> Result<Issue, AppError> {
    let token = token_when_set_up(secret_store, settings)?;
    issue_source.fetch_issue(settings, &token, issue_id)
}

/// Reads the token and fetches the latest event of one issue. It is never saved.
pub fn fetch_latest_event(
    issue_source: &dyn IssueSource,
    secret_store: &dyn SecretStore,
    settings: &Settings,
    issue_id: &str,
) -> Result<Event, AppError> {
    let token = token_when_set_up(secret_store, settings)?;
    issue_source.fetch_latest_event(settings, &token, issue_id)
}

/// Reads the token and fetches the names of the environments, for the filter panel.
pub fn fetch_environments(
    issue_source: &dyn IssueSource,
    secret_store: &dyn SecretStore,
    settings: &Settings,
) -> Result<Vec<String>, AppError> {
    let token = token_when_set_up(secret_store, settings)?;
    issue_source.fetch_environments(settings, &token)
}

/// Reads the token and fetches one part of what the Details tab shows. It is never saved.
pub fn fetch_details(
    details_source: &dyn DetailsSource,
    secret_store: &dyn SecretStore,
    settings: &Settings,
    issue_id: &str,
    project: &str,
    query: &DetailQuery,
) -> Result<DetailAnswer, AppError> {
    let token = token_when_set_up(secret_store, settings)?;
    details_source.fetch_details(settings, &token, issue_id, project, query)
}

fn token_when_set_up(secret_store: &dyn SecretStore, settings: &Settings) -> Result<String, AppError> {
    if settings.org_slug.trim().is_empty() {
        return Err(AppError::NotSetUp);
    }
    secret_store
        .get_token()?
        .filter(|token| !token.is_empty())
        .ok_or(AppError::NotSetUp)
}
