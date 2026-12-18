use std::path::Path;

use crate::models::issue::Issue;
use crate::support::action::Action;

/// The first prompt Claude Code gets for an issue: the issue header, the safety rules, the task for the chosen
/// action and the user's optional note. Later and Ignore open no session, so they build no prompt.
pub fn build_prompt(action: Action, issue: &Issue, repo_path: Option<&Path>, note: Option<&str>) -> Option<String> {
    let task = action_instructions(action)?;
    let prompt = format!(
        "{}\n\nRead the issue with the Sentry tools (start from the permalink) before anything else.\n\n{}\n\n\
         Task ({}):\n{task}",
        issue_header(issue, repo_path),
        safety_rules(),
        action.label(),
    );
    Some(append_note(&prompt, note))
}

/// The task text for one action, or `None` for Later and Ignore.
pub fn action_instructions(action: Action) -> Option<&'static str> {
    match action {
        Action::VerifyReal => Some(
            "Decide whether this is a real bug, noise, a bot, or already fixed. Look at the event trend, the \
             releases and environments it happens in, and the affected users, and check whether the code path still \
             exists on the current main branch. Make no code changes. End with a short verdict (real bug, noise, \
             bot, or already fixed) and the evidence for it.",
        ),
        Action::ReproduceLocally => Some(
            "Find the steps and the data that trigger this error and reproduce it in the local environment. Report \
             the exact steps and the evidence (output, logs or screenshots). Do not fix it yet.",
        ),
        Action::InvestigatePlan => Some(
            "Find the root cause in the code and write a plan with the exact change: the files, the functions and \
             what to change in each. Do not edit any code.",
        ),
        Action::Fix => Some(
            "Find the root cause and make the smallest fix on a new branch, named as this repository's instructions \
             say. Verify the fix with tests or by reproducing the error before and after. Stop before committing and \
             show me the change.",
        ),
        Action::OpenSession => Some("Load the issue and summarize it in a few lines, then wait for my instructions."),
        Action::Later | Action::Ignore => None,
    }
}

/// The safety block every prompt carries, so a new session never breaks work in progress.
pub fn safety_rules() -> &'static str {
    "Safety:\nBefore switching branches or editing any file, run `git status` and check the current branch. If there \
     are uncommitted changes, or the branch belongs to another task, stop and ask me what to do. Follow this \
     repository's own instructions (CLAUDE.md or AGENTS.md) for branch names, commits and style. Do not commit or \
     push unless I say so."
}

/// Adds the user's note at the end under "Note from me:"; a missing or blank note leaves the prompt as it is.
pub fn append_note(prompt: &str, note: Option<&str>) -> String {
    match note.map(str::trim) {
        Some(note_text) if !note_text.is_empty() => format!("{}\n\nNote from me:\n{note_text}", prompt.trim_end()),
        _ => prompt.to_string(),
    }
}

fn issue_header(issue: &Issue, repo_path: Option<&Path>) -> String {
    let mut lines = vec![
        format!("Sentry issue {}: {}", issue.short_id, issue.title),
        format!("Project: {}", issue.project),
    ];
    if let Some(culprit) = non_empty(&issue.culprit) {
        lines.push(format!("Culprit: {culprit}"));
    }
    if let Some(level) = non_empty(&issue.level) {
        lines.push(format!("Level: {level}"));
    }
    if let Some(count) = issue.count {
        lines.push(format!("Events: {count}"));
    }
    if let Some(user_count) = issue.user_count {
        lines.push(format!("Users affected: {user_count}"));
    }
    if let Some(first_seen) = non_empty(&issue.first_seen) {
        lines.push(format!("First seen: {first_seen}"));
    }
    if let Some(last_seen) = non_empty(&issue.last_seen) {
        lines.push(format!("Last seen: {last_seen}"));
    }
    lines.push(format!("Permalink: {}", issue.permalink));
    if let Some(repo_folder) = repo_path {
        lines.push(format!("Repository: {}", repo_folder.display()));
    }
    lines.join("\n")
}

fn non_empty(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|text| !text.trim().is_empty())
}
