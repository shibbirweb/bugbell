use slint::{ComponentHandle, ModelRc, SharedString, StandardListViewItem, VecModel};

use crate::actions::build_prompt::append_note;
use crate::actions::take_issue_action::find_repo_path;
use crate::models::issue::IssueRecord;
use crate::services::opener::open_link;
use crate::support::action::Action;
use crate::support::errors::AppError;
use crate::ui::{IssueWindow, UiContext, unix_now, with_context};

pub fn wire(context: &UiContext) {
    let window = &context.issue_window;
    let action_labels: Vec<SharedString> = launch_actions()
        .into_iter()
        .map(|action| SharedString::from(action.label()))
        .collect();
    window.set_action_labels(ModelRc::new(VecModel::from(action_labels)));
    window.on_issue_selected(|issue_index| with_context(|context| show_issue(context, issue_index)));
    window.on_action_selected(|_| with_context(refresh_prompt));
    window.on_start_in_terminal(|| {
        with_context(|context| {
            let action = selected_action(&context.issue_window);
            take_action(context, action);
        })
    });
    window.on_copy_prompt(|| with_context(copy_prompt));
    window.on_open_in_sentry(|| with_context(open_in_sentry));
    window.on_later(|| with_context(|context| take_action(context, Action::Later)));
    window.on_ignore(|| with_context(|context| take_action(context, Action::Ignore)));
}

pub fn open(context: &UiContext) {
    context.issue_window.set_status_text(SharedString::new());
    reload(context);
    if let Err(error) = context.issue_window.show() {
        eprintln!("bugbell: cannot show the Issue window: {error}");
    }
}

/// Lists the pending issues again and selects the first one.
fn reload(context: &UiContext) {
    let window = &context.issue_window;
    let pending_issues = match context.watcher.borrow().pending_issues() {
        Ok(pending_issues) => pending_issues,
        Err(error) => {
            window.set_status_text(error.to_string().into());
            Vec::new()
        }
    };
    let rows: Vec<StandardListViewItem> = pending_issues
        .iter()
        .map(|(_, record)| StandardListViewItem::from(format!("{}  {}", record.short_id, record.title).as_str()))
        .collect();
    let pending_count = pending_issues.len();
    *context.listed_issues.borrow_mut() = pending_issues;
    window.set_issues(ModelRc::new(VecModel::from(rows)));
    context.set_pending_count(pending_count);
    let first_index = if pending_count == 0 { -1 } else { 0 };
    window.set_selected_issue(first_index);
    show_issue(context, first_index);
}

fn show_issue(context: &UiContext, issue_index: i32) {
    let window = &context.issue_window;
    window.set_note_text(SharedString::new());
    let Some((_, record)) = listed_issue(context, issue_index) else {
        window.set_has_selection(false);
        window.set_prompt_text(SharedString::new());
        window.set_issue_details(SharedString::new());
        if context.listed_issues.borrow().is_empty() {
            window.set_issue_heading("No pending issues".into());
        } else {
            window.set_issue_heading("Pick an issue".into());
        }
        return;
    };
    window.set_has_selection(true);
    window.set_issue_heading(format!("{} {}", record.short_id, record.title).into());
    window.set_issue_details(format!("Project {}\n{}", record.project, record.permalink).into());
    if find_repo_path(context.watcher.borrow().settings(), &record.project).is_none() {
        window.set_status_text(
            AppError::UnmappedProject {
                project: record.project,
            }
            .to_string()
            .into(),
        );
    }
    refresh_prompt(context);
}

/// Replaces the prompt with the built one for the chosen action; edits made for another action are dropped.
fn refresh_prompt(context: &UiContext) {
    let window = &context.issue_window;
    let Some((issue_id, _)) = listed_issue(context, window.get_selected_issue()) else {
        return;
    };
    let action = selected_action(window);
    let preview = context.watcher.borrow().prompt_preview(&issue_id, action);
    match preview {
        Ok(prompt) => window.set_prompt_text(prompt.unwrap_or_default().into()),
        Err(error) => {
            window.set_prompt_text(SharedString::new());
            window.set_status_text(error.to_string().into());
        }
    }
}

fn take_action(context: &UiContext, action: Action) {
    let window = &context.issue_window;
    let Some((issue_id, record)) = listed_issue(context, window.get_selected_issue()) else {
        return;
    };
    let edited_prompt = window.get_prompt_text().to_string();
    let note_text = window.get_note_text().to_string();
    let result = context.watcher.borrow_mut().apply_action(
        &issue_id,
        action,
        Some(edited_prompt.as_str()),
        typed_note(&note_text),
        unix_now(),
    );
    match result {
        Ok(()) => {
            reload(context);
            window.set_status_text(done_message(context, action, &record).into());
        }
        Err(error) => window.set_status_text(error.to_string().into()),
    }
}

fn copy_prompt(context: &UiContext) {
    let window = &context.issue_window;
    let note_text = window.get_note_text().to_string();
    let prompt = append_note(&window.get_prompt_text(), typed_note(&note_text));
    let copied = arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_text(prompt));
    match copied {
        Ok(()) => window.set_status_text("Prompt copied.".into()),
        Err(error) => window.set_status_text(format!("Cannot copy the prompt: {error}").into()),
    }
}

fn open_in_sentry(context: &UiContext) {
    let window = &context.issue_window;
    let Some((_, record)) = listed_issue(context, window.get_selected_issue()) else {
        return;
    };
    if let Err(error) = open_link(&record.permalink) {
        window.set_status_text(error.to_string().into());
    }
}

fn listed_issue(context: &UiContext, issue_index: i32) -> Option<(String, IssueRecord)> {
    let issue_position = usize::try_from(issue_index).ok()?;
    context.listed_issues.borrow().get(issue_position).cloned()
}

fn launch_actions() -> Vec<Action> {
    Action::all().into_iter().filter(|action| action.is_launch()).collect()
}

fn selected_action(window: &IssueWindow) -> Action {
    usize::try_from(window.get_selected_action())
        .ok()
        .and_then(|action_position| launch_actions().get(action_position).copied())
        .unwrap_or(Action::VerifyReal)
}

fn typed_note(note_text: &str) -> Option<&str> {
    Some(note_text.trim()).filter(|note| !note.is_empty())
}

fn done_message(context: &UiContext, action: Action, record: &IssueRecord) -> String {
    match action {
        Action::Later => format!(
            "{} snoozed for {} minutes.",
            record.short_id,
            context.watcher.borrow().settings().snooze_minutes
        ),
        Action::Ignore => format!("{} ignored.", record.short_id),
        _ => format!("Opened Claude Code for {} in a new terminal window.", record.short_id),
    }
}
