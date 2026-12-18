use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::actions::check_connection::{check_connection, connection_message};
use crate::actions::settings_form::{
    SettingsForm, form_from_settings, mapping_problem, missing_repo_folders, open_claude_in_at, open_claude_in_index,
    open_claude_in_labels, settings_from_form, token_to_save,
};
use crate::actions::sync_login_item::sync_login_item;
use crate::jobs::check_assignments::PollCommand;
use crate::ui::handlers;
use crate::ui::{SettingsWindow, StatusTone, UiContext, with_context};

pub fn wire(context: &UiContext) {
    let window = &context.settings_window;
    let choice_labels: Vec<SharedString> = open_claude_in_labels().into_iter().map(SharedString::from).collect();
    window.set_open_claude_in_labels(ModelRc::new(VecModel::from(choice_labels)));
    window.on_save(|| with_context(save));
    window.on_test_connection(|| with_context(test_connection));
    window.on_remove_token(|| with_context(remove_token));
    window.on_open_templates(|| with_context(handlers::templates::open));
    window.on_mapping_edited(|| {
        with_context(|context| {
            let window = &context.settings_window;
            window.set_mapping_error(mapping_problem(&window.get_mapping_text()).into());
        })
    });
    window.on_cancel(|| {
        with_context(|context| {
            let _ = context.settings_window.hide();
        })
    });
}

/// Fills the form from the saved settings. The token field stays empty; its placeholder says "saved" when the
/// keychain holds a token, and the keychain is only written when the user types a new one.
pub fn open(context: &UiContext) {
    let window = &context.settings_window;
    let form = form_from_settings(context.watcher.borrow().settings());
    window.set_sentry_base_url(form.sentry_base_url.into());
    window.set_org_slug(form.org_slug.into());
    window.set_token_text(SharedString::new());
    window.set_has_token(context.has_token());
    window.set_poll_minutes(form.poll_minutes);
    window.set_snooze_minutes(form.snooze_minutes);
    window.set_claude_command(form.claude_command.into());
    window.set_open_claude_in_index(open_claude_in_index(form.open_claude_in));
    window.set_start_at_login(form.start_at_login);
    window.set_issues_per_load(form.issues_per_load);
    window.set_mapping_error(mapping_problem(&form.mapping_text).into());
    window.set_mapping_text(form.mapping_text.into());
    show_status(window, "", StatusTone::Neutral);
    show_connection(window, "", StatusTone::Neutral);
    if let Err(error) = window.show() {
        eprintln!("bugbell: cannot show Settings: {error}");
    }
}

fn save(context: &UiContext) {
    let window = &context.settings_window;
    let settings = match settings_from_form(&read_form(window)) {
        Ok(settings) => settings,
        Err(error) => {
            show_status(window, &error.to_string(), StatusTone::Error);
            return;
        }
    };
    if let Err(error) = settings.save(&context.paths.config_dir) {
        show_status(window, &error.to_string(), StatusTone::Error);
        return;
    }
    let token_text = window.get_token_text();
    if let Some(token) = token_to_save(&token_text)
        && let Err(error) = context.services.secret_store.set_token(token)
    {
        show_status(
            window,
            &format!("Settings saved, but the token was not: {error}"),
            StatusTone::Warning,
        );
        return;
    }
    window.set_token_text(SharedString::new());
    window.set_has_token(context.has_token());
    context.watcher.borrow_mut().update_settings(settings.clone());
    let missing_folders = missing_repo_folders(&settings);
    let is_start_at_login = settings.start_at_login;
    context.send_poll_command(PollCommand::SettingsChanged(settings));
    if let Err(error) = sync_login_item(context.login_item.as_ref(), is_start_at_login) {
        show_status(window, &format!("Settings saved, but {error}"), StatusTone::Warning);
        return;
    }
    if missing_folders.is_empty() {
        let _ = window.hide();
        return;
    }
    let folder_list = missing_folders
        .iter()
        .map(|repo_path| repo_path.display().to_string())
        .collect::<Vec<String>>()
        .join(", ");
    show_status(
        window,
        &format!("Saved. These repo folders do not exist: {folder_list}"),
        StatusTone::Warning,
    );
}

/// Fetches once on a background thread with the values in the form, so a slow Sentry never freezes the window.
fn test_connection(context: &UiContext) {
    let window = &context.settings_window;
    let settings = match settings_from_form(&read_form(window)) {
        Ok(settings) => settings,
        Err(error) => {
            show_connection(window, &error.to_string(), StatusTone::Error);
            return;
        }
    };
    let token_text = window.get_token_text().to_string();
    let issue_source = context.services.issue_source.clone();
    let secret_store = context.services.secret_store.clone();
    let window_handle = window.as_weak();
    window.set_is_testing(true);
    show_connection(window, "Testing the connection...", StatusTone::Neutral);
    std::thread::spawn(move || {
        let result = check_connection(
            issue_source.as_ref(),
            secret_store.as_ref(),
            &settings,
            token_to_save(&token_text),
        );
        let message = connection_message(&result);
        let tone = if result.is_ok() {
            StatusTone::Success
        } else {
            StatusTone::Error
        };
        let _ = window_handle.upgrade_in_event_loop(move |window| {
            window.set_is_testing(false);
            show_connection(&window, &message, tone);
        });
    });
}

fn remove_token(context: &UiContext) {
    let window = &context.settings_window;
    match context.services.secret_store.delete_token() {
        Ok(()) => {
            window.set_has_token(false);
            show_connection(window, "Token removed from the keychain.", StatusTone::Neutral);
            let settings = context.watcher.borrow().settings().clone();
            context.send_poll_command(PollCommand::SettingsChanged(settings));
        }
        Err(error) => show_connection(window, &error.to_string(), StatusTone::Error),
    }
}

/// The line above Cancel and Save: why Save stopped, or what it could not finish.
fn show_status(window: &SettingsWindow, message: &str, tone: StatusTone) {
    window.set_status_text(message.into());
    window.set_status_tone(tone);
}

/// The line next to Test connection: the result of a test or of removing the token.
fn show_connection(window: &SettingsWindow, message: &str, tone: StatusTone) {
    window.set_connection_text(message.into());
    window.set_connection_tone(tone);
}

fn read_form(window: &SettingsWindow) -> SettingsForm {
    SettingsForm {
        sentry_base_url: window.get_sentry_base_url().to_string(),
        org_slug: window.get_org_slug().to_string(),
        poll_minutes: window.get_poll_minutes(),
        snooze_minutes: window.get_snooze_minutes(),
        claude_command: window.get_claude_command().to_string(),
        open_claude_in: open_claude_in_at(window.get_open_claude_in_index()),
        start_at_login: window.get_start_at_login(),
        issues_per_load: window.get_issues_per_load(),
        mapping_text: window.get_mapping_text().to_string(),
    }
}
