use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc;

use app::actions::watch_status::WatchStatus;
use app::config::paths::AppPaths;
use app::config::settings::Settings;
use app::models::issue::{AppState, IssueStatus};
use app::services::watcher::{Watcher, WatcherServices};
use app::testing::{
    FakeDesktopLauncher, FakeIssueSource, FakeLauncher, FakeLoginItem, FakeNotifier, FakeSecretStore, TempDir,
    sample_record,
};
use app::ui::{IssueWindow, SettingsWindow, TemplatesWindow, UiContext, handlers, install, with_context};
use slint::Model;

/// Runs the real Issue window handlers over a `state.json` with 25 pending issues. One test for the whole window:
/// the testing backend can be set up only once per process.
#[test]
fn the_issue_window_lists_one_load_at_a_time() {
    i_slint_backend_testing::init_no_event_loop();
    let temp = TempDir::new("issue-window");
    let data_dir = temp.path().join("data");
    save_pending_issues(&data_dir, 25);
    let context = ui_context(temp.path(), &data_dir);
    install(context.clone());
    let window = &context.issue_window;

    with_context(handlers::issues::open);
    assert_eq!(window.get_issues().row_count(), 10);
    assert_eq!(window.get_show_more_text(), "Show more (15 left)");
    assert_eq!(window.get_selected_issue(), 0);

    select_row(window, 3);
    let selected_row = listed_rows(window)[3].clone();
    window.invoke_show_more();
    assert_eq!(window.get_issues().row_count(), 20);
    assert_eq!(window.get_show_more_text(), "Show more (5 left)");
    assert_eq!(window.get_selected_issue(), 3);
    assert_eq!(listed_rows(window)[3], selected_row);
    assert_eq!(window.get_issue_heading(), selected_row.replacen("  ", " ", 1));

    window.invoke_show_more();
    assert_eq!(window.get_issues().row_count(), 25);
    assert_eq!(window.get_show_more_text(), "");

    select_row(window, 0);
    window.invoke_later();
    assert_eq!(window.get_issues().row_count(), 24);
    assert_eq!(window.get_show_more_text(), "");

    window.set_show_all(true);
    window.invoke_view_changed();
    assert_eq!(window.get_issues().row_count(), 10);
    assert_eq!(window.get_show_more_text(), "Show more (15 left)");

    context.watcher.borrow_mut().update_settings(Settings {
        issues_per_load: 5,
        ..Settings::default()
    });
    with_context(handlers::issues::open);
    assert!(!window.get_show_all());
    assert_eq!(window.get_issues().row_count(), 5);
    assert_eq!(window.get_show_more_text(), "Show more (19 left)");
}

fn save_pending_issues(data_dir: &Path, issue_count: i64) {
    let issues: BTreeMap<String, _> = (1..=issue_count)
        .map(|issue_number| {
            let issue_id = issue_number.to_string();
            let record = sample_record(&issue_id, IssueStatus::Pending, 1_766_000_000 + issue_number);
            (issue_id, record)
        })
        .collect();
    AppState {
        baselined: true,
        issues,
    }
    .save(data_dir)
    .unwrap();
}

fn ui_context(config_dir: &Path, data_dir: &Path) -> Rc<UiContext> {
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
            data_dir: data_dir.to_path_buf(),
        },
        services: services.clone(),
        login_item: Arc::new(FakeLoginItem::default()),
        watcher: RefCell::new(Watcher::new(data_dir.to_path_buf(), Settings::default(), services)),
        poll_commands,
        settings_window: SettingsWindow::new().unwrap(),
        issue_window: IssueWindow::new().unwrap(),
        templates_window: TemplatesWindow::new().unwrap(),
        tray: RefCell::new(None),
        watch_status: RefCell::new(WatchStatus::default()),
        listed_issues: RefCell::new(Vec::new()),
        shown_limit: Cell::new(0),
    })
}

/// What a click on a list row does: it becomes the current row and the list reports the change.
fn select_row(window: &IssueWindow, row_index: i32) {
    window.set_selected_issue(row_index);
    window.invoke_issue_selected(row_index);
}

fn listed_rows(window: &IssueWindow) -> Vec<String> {
    window.get_issues().iter().map(|row| row.text.to_string()).collect()
}
