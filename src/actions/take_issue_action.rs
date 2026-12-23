use std::path::{Path, PathBuf};

use crate::actions::build_prompt::{append_note, render, render_for_editing};
use crate::config::settings::Settings;
use crate::config::templates::PromptTemplate;
use crate::models::event::Event;
use crate::models::issue::{AppState, Issue, IssueRecord};
use crate::support::errors::AppError;

/// What the Watcher must do for the action the user chose on an issue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IssueActionPlan {
    /// Later or Ignore: only the issue's status changes.
    UpdateStatus,
    /// Open Claude Code in `repo_path` with `prompt`, then mark the issue opened.
    Launch { repo_path: PathBuf, prompt: String },
}

/// Decides what an action does without touching files or processes. With no template (Later or Ignore) only the
/// status changes. A launch needs the issue's project to be mapped to a repo folder; an edited prompt replaces the
/// one filled from the template, and the note is added to either.
pub fn plan_issue_action(
    state: &AppState,
    settings: &Settings,
    issue_id: &str,
    latest_issue: Option<&Issue>,
    template: Option<&PromptTemplate>,
    edited_prompt: Option<&str>,
    note: Option<&str>,
) -> Result<IssueActionPlan, AppError> {
    let record = find_record(state, issue_id)?;
    let Some(template) = template else {
        return Ok(IssueActionPlan::UpdateStatus);
    };
    let issue = Issue {
        project: record.project.clone(),
        ..issue_for_prompt(issue_id, record, latest_issue)
    };
    let (repo_path, prompt) = plan_launch(settings, &issue, template, edited_prompt, note)?;
    Ok(IssueActionPlan::Launch { repo_path, prompt })
}

/// The repo folder to open Claude Code in and the prompt to start it with, for any issue, tracked by Bugbell or not.
pub fn plan_launch(
    settings: &Settings,
    issue: &Issue,
    template: &PromptTemplate,
    edited_prompt: Option<&str>,
    note: Option<&str>,
) -> Result<(PathBuf, String), AppError> {
    let Some(repo_path) = find_repo_path(settings, &issue.project) else {
        return Err(AppError::UnmappedProject {
            project: issue.project.clone(),
        });
    };
    let prompt = match edited_prompt.filter(|prompt_text| !prompt_text.trim().is_empty()) {
        Some(prompt_text) => append_note(prompt_text, note),
        None => render(template, issue, Some(repo_path), note),
    };
    Ok((repo_path.to_path_buf(), prompt))
}

/// The prompt the Issue window shows for a template before the user edits it, with `{note}` left in place. An
/// unmapped project still gets a preview, with an empty `{repo}` and no repository line. `event` is the issue's latest
/// event, when it is loaded.
pub fn preview_prompt(
    state: &AppState,
    settings: &Settings,
    issue_id: &str,
    latest_issue: Option<&Issue>,
    template: &PromptTemplate,
    event: Option<&Event>,
) -> Result<String, AppError> {
    let record = find_record(state, issue_id)?;
    let issue = issue_for_prompt(issue_id, record, latest_issue);
    Ok(render_for_editing(
        template,
        &issue,
        find_repo_path(settings, &record.project),
        event,
    ))
}

/// The repo folder mapped to a Sentry project in Settings.
pub fn find_repo_path<'settings>(settings: &'settings Settings, project: &str) -> Option<&'settings Path> {
    settings
        .projects
        .iter()
        .find(|mapping| mapping.sentry_project == project)
        .map(|mapping| mapping.repo_path.as_path())
}

fn find_record<'state>(state: &'state AppState, issue_id: &str) -> Result<&'state IssueRecord, AppError> {
    state.issues.get(issue_id).ok_or_else(|| AppError::UnknownIssue {
        issue_id: issue_id.to_string(),
    })
}

/// The issue as last fetched, or, before the first fetch of this run, what the state file remembers.
fn issue_for_prompt(issue_id: &str, record: &IssueRecord, latest_issue: Option<&Issue>) -> Issue {
    match latest_issue {
        Some(issue) => issue.clone(),
        None => saved_issue(issue_id, record),
    }
}

/// An issue made from what the state file remembers of it.
pub fn saved_issue(issue_id: &str, record: &IssueRecord) -> Issue {
    Issue {
        id: issue_id.to_string(),
        short_id: record.short_id.clone(),
        title: record.title.clone(),
        project: record.project.clone(),
        permalink: record.permalink.clone(),
        priority: record.priority,
        sentry_status: record.sentry_status,
        substatus: record.substatus,
        assignee: record.assignee.clone(),
        ..Issue::default()
    }
}
