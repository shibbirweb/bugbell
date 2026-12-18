use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc;

use app::actions::watch_status::WatchStatus;
use app::config::paths::AppPaths;
use app::config::settings::Settings;
use app::config::templates::{PromptTemplate, Templates};
use app::services::watcher::{Watcher, WatcherServices};
use app::support::action::Action;
use app::testing::{
    FakeDesktopLauncher, FakeIssueSource, FakeLauncher, FakeLoginItem, FakeNotifier, FakeSecretStore, TempDir,
};
use app::ui::{IssueWindow, SettingsWindow, TemplatesWindow, UiContext, handlers, install, with_context};
use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use slint::Model;

/// One test for the whole window: the testing backend can be set up only once per process.
#[test]
fn the_templates_window_saves_what_the_user_typed_through_its_buttons() {
    i_slint_backend_testing::init_no_event_loop();
    let temp = TempDir::new("templates-window");
    let config_dir = temp.path().join("config");
    let context = ui_context(&config_dir, temp.path().join("data"));
    install(context.clone());
    with_context(handlers::templates::open);
    let window = &context.templates_window;

    assert_eq!(window.get_variables().row_count(), 14);
    assert_eq!(window.get_variables().row_data(0).unwrap().placeholder, "{link}");
    window.invoke_copy_variable(0);
    assert!(
        window.get_status_text().contains("{link}"),
        "{}",
        window.get_status_text()
    );

    press(window, "Add template");
    type_into(window, 0, "Sentry link");
    type_into(window, 1, "{link}\n\nCheck this Sentry issue with the Sentry MCP.");
    press(window, "Save");

    assert_eq!(window.get_status_text(), "Template saved.");
    let user_template = saved_template(&config_dir, "custom-1");
    assert_eq!(user_template.name, "Sentry link");
    assert_eq!(
        user_template.body,
        "{link}\n\nCheck this Sentry issue with the Sentry MCP."
    );
    assert!(user_template.include_safety_check);
    assert_eq!(listed_rows(window).last().map(String::as_str), Some("Sentry link"));
    assert!(window.get_preview_text().starts_with("Safety:\n"));

    select_row(window, "Fix it (built in)");
    assert_eq!(window.get_name_text(), "Fix it");
    select_row(window, "Sentry link");
    assert_eq!(window.get_name_text(), "Sentry link");
    type_into(window, 0, "Sentry link 2");
    press(window, "Save");

    assert_eq!(saved_template(&config_dir, "custom-1").name, "Sentry link 2");
    assert_eq!(Templates::load(&config_dir).unwrap().templates.len(), 6);

    select_row(window, "Fix it (built in)");
    type_into(window, 1, "{link} only");
    press(window, "Save");
    assert_eq!(saved_template(&config_dir, "fix").body, "{link} only");
    press(window, "Reset to default");
    assert_eq!(
        saved_template(&config_dir, "fix"),
        PromptTemplate::builtin(Action::Fix).unwrap()
    );
    assert_eq!(saved_template(&config_dir, "custom-1").name, "Sentry link 2");

    select_row(window, "Sentry link 2");
    press(window, "Delete");
    assert_eq!(Templates::load(&config_dir).unwrap(), Templates::default());
}

fn ui_context(config_dir: &Path, data_dir: PathBuf) -> Rc<UiContext> {
    let services = WatcherServices {
        issue_source: Arc::new(FakeIssueSource::default()),
        secret_store: Arc::new(FakeSecretStore::default()),
        notifier: Arc::new(FakeNotifier::default()),
        launcher: Arc::new(FakeLauncher::default()),
        desktop_launcher: Arc::new(FakeDesktopLauncher::default()),
    };
    let (poll_commands, _poll_receiver) = mpsc::channel();
    Rc::new(UiContext {
        paths: AppPaths {
            config_dir: config_dir.to_path_buf(),
            data_dir: data_dir.clone(),
        },
        services: services.clone(),
        login_item: Arc::new(FakeLoginItem::default()),
        watcher: RefCell::new(Watcher::new(data_dir, Settings::default(), services)),
        poll_commands,
        settings_window: SettingsWindow::new().unwrap(),
        issue_window: IssueWindow::new().unwrap(),
        templates_window: TemplatesWindow::new().unwrap(),
        tray: RefCell::new(None),
        watch_status: RefCell::new(WatchStatus::default()),
        listed_issues: RefCell::new(Vec::new()),
    })
}

fn press(window: &TemplatesWindow, label: &str) {
    let button = ElementHandle::find_by_accessible_label(window, label)
        .find(|element| element.accessible_role() == Some(AccessibleRole::Button))
        .unwrap_or_else(|| panic!("no button {label} among {:?}", accessible_elements(window)));
    assert_ne!(button.accessible_enabled(), Some(false), "{label} is disabled");
    button.invoke_accessible_default_action();
}

/// The text fields in window order: 0 the name, 1 the prompt text, 2 the preview.
fn type_into(window: &TemplatesWindow, field_position: usize, text: &str) {
    let fields = ElementQuery::from_root(window)
        .match_descendants()
        .match_accessible_role(AccessibleRole::TextInput)
        .find_all();
    fields[field_position].set_accessible_value(text);
}

/// What a click on a row of the template list does: it becomes the current row and the list reports the change.
/// The list creates its rows only when it is drawn, which the testing backend does not do.
fn select_row(window: &TemplatesWindow, row_text: &str) {
    let row_index = listed_rows(window)
        .iter()
        .position(|listed_row| listed_row == row_text)
        .unwrap_or_else(|| panic!("no row {row_text}"));
    let row_index = i32::try_from(row_index).unwrap();
    window.set_selected_template(row_index);
    window.invoke_template_selected(row_index);
}

fn listed_rows(window: &TemplatesWindow) -> Vec<String> {
    window.get_templates().iter().map(|row| row.text.to_string()).collect()
}

/// Every element with an accessible role, as (role, label), for a failure message.
fn accessible_elements(window: &TemplatesWindow) -> Vec<(Option<AccessibleRole>, Option<String>)> {
    ElementQuery::from_root(window)
        .match_descendants()
        .find_all()
        .iter()
        .filter(|element| {
            element
                .accessible_role()
                .is_some_and(|role| role != AccessibleRole::None)
        })
        .map(|element| {
            (
                element.accessible_role(),
                element.accessible_label().map(|label| label.to_string()),
            )
        })
        .collect()
}

fn saved_template(config_dir: &Path, template_id: &str) -> PromptTemplate {
    Templates::load(config_dir).unwrap().find(template_id).unwrap().clone()
}
