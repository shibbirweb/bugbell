use slint::{ComponentHandle, ModelRc, SharedString, StandardListViewItem, VecModel};

use crate::actions::build_prompt::append_note;
use crate::actions::page_issue_list::{issue_page, next_shown_limit, show_more_text};
use crate::actions::take_issue_action::find_repo_path;
use crate::config::settings::OpenClaudeIn;
use crate::models::issue::{IssueRecord, IssueStatus};
use crate::services::opener::open_link;
use crate::support::action::Action;
use crate::support::errors::AppError;
use crate::ui::{UiContext, unix_now, with_context};

pub fn wire(context: &UiContext) {
    let window = &context.issue_window;
    window.on_view_changed(|| {
        with_context(|context| {
            context.issue_window.set_status_text(SharedString::new());
            reset_shown_limit(context);
            reload(context, None);
        })
    });
    window.on_show_more(|| with_context(show_more));
    window.on_issue_selected(|issue_index| with_context(|context| show_issue(context, issue_index)));
    window.on_action_selected(|_| with_context(refresh_prompt));
    window.on_start_in_terminal(|| with_context(|context| launch(context, OpenClaudeIn::Terminal)));
    window.on_open_in_claude_desktop(|| with_context(|context| launch(context, OpenClaudeIn::ClaudeDesktop)));
    window.on_copy_prompt(|| with_context(copy_prompt));
    window.on_open_in_sentry(|| with_context(open_in_sentry));
    window.on_later(|| with_context(|context| change_status(context, Action::Later)));
    window.on_ignore(|| with_context(|context| change_status(context, Action::Ignore)));
}

/// Opens on the New view, with the button for the Open Claude in setting as the primary one.
pub fn open(context: &UiContext) {
    let window = &context.issue_window;
    let open_claude_in = context.watcher.borrow().settings().open_claude_in;
    window.set_prefers_claude_desktop(open_claude_in == OpenClaudeIn::ClaudeDesktop);
    window.set_show_all(false);
    window.set_status_text(SharedString::new());
    show_template_names(context);
    reset_shown_limit(context);
    reload(context, None);
    if let Err(error) = window.show() {
        eprintln!("bugbell: cannot show the Issue window: {error}");
    }
}

/// After the templates were saved: the Action list shows their names again, and the prompt follows the chosen one.
pub fn templates_changed(context: &UiContext) {
    show_template_names(context);
    refresh_prompt(context);
}

/// Adds the next load of issues under the ones listed, keeping the selected issue.
fn show_more(context: &UiContext) {
    let selected_issue_id =
        listed_issue(context, context.issue_window.get_selected_issue()).map(|(issue_id, _)| issue_id);
    let issues_per_load = context.watcher.borrow().settings().issues_per_load;
    let shown_count = context.listed_issues.borrow().len();
    context.shown_limit.set(next_shown_limit(
        shown_count,
        usize::try_from(issues_per_load).unwrap_or(usize::MAX),
    ));
    reload(context, selected_issue_id.as_deref());
}

/// Lists the issues of the current view again (New: the pending ones, All assigned: every assigned one), up to the
/// shown limit, and selects `keep_issue_id` when it is still listed, otherwise the first issue.
fn reload(context: &UiContext, keep_issue_id: Option<&str>) {
    let window = &context.issue_window;
    let is_showing_all = window.get_show_all();
    let listed_result = if is_showing_all {
        context.watcher.borrow().assigned_issues()
    } else {
        context.watcher.borrow().pending_issues()
    };
    let mut listed_issues = match listed_result {
        Ok(listed_issues) => listed_issues,
        Err(error) => {
            window.set_status_text(error.to_string().into());
            Vec::new()
        }
    };
    let pending_count = listed_issues
        .iter()
        .filter(|(_, record)| record.status == IssueStatus::Pending)
        .count();
    let page = issue_page(listed_issues.len(), context.shown_limit.get());
    listed_issues.truncate(page.shown_count);
    let rows: Vec<StandardListViewItem> = listed_issues
        .iter()
        .map(|(_, record)| StandardListViewItem::from(issue_row_text(record, is_showing_all).as_str()))
        .collect();
    let selected_position = keep_issue_id
        .and_then(|issue_id| listed_issues.iter().position(|(listed_id, _)| listed_id == issue_id))
        .unwrap_or(0);
    let selected_index = if listed_issues.is_empty() {
        -1
    } else {
        i32::try_from(selected_position).unwrap_or(0)
    };
    window.set_is_empty(listed_issues.is_empty());
    window.set_empty_text(empty_text(is_showing_all).into());
    *context.listed_issues.borrow_mut() = listed_issues;
    window.set_issues(ModelRc::new(VecModel::from(rows)));
    window.set_show_more_text(show_more_text(page).into());
    context.set_pending_count(pending_count);
    window.set_selected_issue(selected_index);
    show_issue(context, selected_index);
}

/// Opening the window or switching the view lists one load again, as many as the Issues per load setting.
fn reset_shown_limit(context: &UiContext) {
    let issues_per_load = context.watcher.borrow().settings().issues_per_load;
    context
        .shown_limit
        .set(usize::try_from(issues_per_load).unwrap_or(usize::MAX));
}

fn show_issue(context: &UiContext, issue_index: i32) {
    let window = &context.issue_window;
    window.set_note_text(SharedString::new());
    let Some((_, record)) = listed_issue(context, issue_index) else {
        window.set_has_selection(false);
        window.set_prompt_text(SharedString::new());
        window.set_issue_details(SharedString::new());
        window.set_issue_heading("Pick an issue".into());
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

/// The Action list: every prompt template, built-ins first, then the user's own. The choice is kept while it exists.
fn show_template_names(context: &UiContext) {
    let window = &context.issue_window;
    let template_names: Vec<SharedString> = context
        .watcher
        .borrow()
        .templates()
        .templates
        .iter()
        .map(|template| SharedString::from(template.name.as_str()))
        .collect();
    let template_count = i32::try_from(template_names.len()).unwrap_or(0);
    window.set_action_labels(ModelRc::new(VecModel::from(template_names)));
    if window.get_selected_action() >= template_count {
        window.set_selected_action(0);
    }
}

/// Replaces the prompt with the one the chosen template gives; edits made for another template are dropped.
fn refresh_prompt(context: &UiContext) {
    let window = &context.issue_window;
    let Some((issue_id, _)) = listed_issue(context, window.get_selected_issue()) else {
        return;
    };
    let Some(template_id) = selected_template_id(context) else {
        return;
    };
    let preview = context.watcher.borrow().template_preview(&issue_id, &template_id);
    match preview {
        Ok(prompt) => window.set_prompt_text(prompt.into()),
        Err(error) => {
            window.set_prompt_text(SharedString::new());
            window.set_status_text(error.to_string().into());
        }
    }
}

/// Opens Claude Code with the prompt as shown (edited or not) for the chosen template.
fn launch(context: &UiContext, open_claude_in: OpenClaudeIn) {
    let window = &context.issue_window;
    let Some((issue_id, record)) = listed_issue(context, window.get_selected_issue()) else {
        return;
    };
    let Some(template_id) = selected_template_id(context) else {
        return;
    };
    let edited_prompt = window.get_prompt_text().to_string();
    let note_text = window.get_note_text().to_string();
    let result = context.watcher.borrow_mut().apply_template_in(
        &issue_id,
        &template_id,
        open_claude_in,
        Some(edited_prompt.as_str()),
        typed_note(&note_text),
        unix_now(),
    );
    finish(context, result, Action::OpenSession, open_claude_in, &issue_id, &record);
}

/// Later or Ignore.
fn change_status(context: &UiContext, action: Action) {
    let window = &context.issue_window;
    let Some((issue_id, record)) = listed_issue(context, window.get_selected_issue()) else {
        return;
    };
    let result =
        context
            .watcher
            .borrow_mut()
            .apply_action_in(&issue_id, action, OpenClaudeIn::Terminal, None, None, unix_now());
    finish(context, result, action, OpenClaudeIn::Terminal, &issue_id, &record);
}

fn finish(
    context: &UiContext,
    result: Result<(), AppError>,
    action: Action,
    open_claude_in: OpenClaudeIn,
    issue_id: &str,
    record: &IssueRecord,
) {
    let window = &context.issue_window;
    match result {
        Ok(()) => {
            reload(context, Some(issue_id));
            window.set_status_text(done_message(context, action, open_claude_in, record).into());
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

fn selected_template_id(context: &UiContext) -> Option<String> {
    let template_position = usize::try_from(context.issue_window.get_selected_action()).unwrap_or(0);
    let watcher = context.watcher.borrow();
    let templates = &watcher.templates().templates;
    templates
        .get(template_position)
        .or_else(|| templates.first())
        .map(|template| template.id.clone())
}

fn typed_note(note_text: &str) -> Option<&str> {
    Some(note_text.trim()).filter(|note| !note.is_empty())
}

fn done_message(context: &UiContext, action: Action, open_claude_in: OpenClaudeIn, record: &IssueRecord) -> String {
    match (action, open_claude_in) {
        (Action::Later, _) => format!(
            "{} snoozed for {} minutes.",
            record.short_id,
            context.watcher.borrow().settings().snooze_minutes
        ),
        (Action::Ignore, _) => format!("{} ignored.", record.short_id),
        (_, OpenClaudeIn::Terminal) => format!("Opened Claude Code for {} in a new terminal window.", record.short_id),
        (_, OpenClaudeIn::ClaudeDesktop) => format!(
            "Opened a new Claude Desktop session for {}. Confirm the folder there, then send the prompt.",
            record.short_id
        ),
    }
}

/// One list row: the short id and title, and in the All assigned view the issue's status after the short id.
fn issue_row_text(record: &IssueRecord, is_showing_all: bool) -> String {
    if is_showing_all {
        return format!("{} ({})  {}", record.short_id, record.status.label(), record.title);
    }
    format!("{}  {}", record.short_id, record.title)
}

fn empty_text(is_showing_all: bool) -> &'static str {
    if is_showing_all {
        return "No issues are assigned to you. Bugbell lists them here after it checks Sentry.";
    }
    "No new issues. Bugbell will notify you when one is assigned to you."
}
