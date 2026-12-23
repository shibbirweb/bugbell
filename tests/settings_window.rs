use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

use app::actions::remember_views::{IssueViews, ViewChoices};
use app::actions::sort_issues::IssueSort;
use app::config::quiet_hours::{QuietHours, TimeOfDay};
use app::config::settings::{OpenClaudeIn, ProjectMapping, Settings};
use app::jobs::check_assignments::PollCommand;
use app::support::errors::AppError;
use app::testing::{FakeIssueSource, FakeLoginItem, FakeSecretStore, TempDir, sample_issue, ui_context};
use app::ui::{UiContext, install, windows};
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{AnyWindowHandle, App, AppContext as _, ClipboardItem, MouseButton, TestAppContext, Window};

const SELECT_ALL: &str = if cfg!(target_os = "macos") { "cmd-a" } else { "ctrl-a" };
const PASTE: &str = if cfg!(target_os = "macos") { "cmd-v" } else { "ctrl-v" };

struct SettingsTest {
    temp: TempDir,
    secret_store: Arc<FakeSecretStore>,
    login_item: Arc<FakeLoginItem>,
    poll_commands: Receiver<PollCommand>,
    window: AnyWindowHandle,
}

impl SettingsTest {
    fn open(settings: Settings, issue_source: FakeIssueSource, cx: &mut TestAppContext) -> SettingsTest {
        let temp = TempDir::new("settings-window");
        let secret_store = Arc::new(FakeSecretStore {
            token: Mutex::new(Some("saved-test-token".to_string())),
        });
        let login_item = Arc::new(FakeLoginItem::default());
        let (context, poll_commands) = ui_context(
            temp.path(),
            settings,
            issue_source,
            secret_store.clone(),
            login_item.clone(),
        );
        cx.update(|cx| {
            install(context, cx);
            windows::settings::open(cx);
        });
        cx.run_until_parked();
        let window = cx.windows()[0];
        SettingsTest {
            temp,
            secret_store,
            login_item,
            poll_commands,
            window,
        }
    }

    fn act(&self, cx: &mut TestAppContext, action: impl FnOnce(&mut Window, &mut App)) {
        cx.update_window(self.window, |_, window, cx| {
            window.render_frame(cx);
            action(window, cx);
        })
        .expect("the Settings window is open");
        cx.run_until_parked();
    }

    fn is_open(&self, cx: &mut TestAppContext) -> bool {
        !cx.windows().is_empty()
    }

    fn has_saved_file(&self) -> bool {
        self.temp.path().join("settings.json").exists()
    }

    fn saved_settings(&self) -> Settings {
        Settings::load(self.temp.path()).unwrap()
    }

    fn token(&self) -> Option<String> {
        self.secret_store.token.lock().unwrap().clone()
    }
}

fn quiet_hours(from: &str, to: &str) -> QuietHours {
    QuietHours {
        is_on: true,
        from: TimeOfDay::parse(from).unwrap(),
        to: TimeOfDay::parse(to).unwrap(),
    }
}

fn click_label(label: &str, window: &mut Window, cx: &mut App) {
    let position = window.find_by_label(label).bounds().center();
    window.pointer_down(position, MouseButton::Left, cx);
    window.pointer_up(position, MouseButton::Left, cx);
}

fn replace_text(label: &str, text: &str, window: &mut Window, cx: &mut App) {
    click_label(label, window, cx);
    window.press(SELECT_ALL, cx);
    window.input(text, cx);
}

#[gpui_kit::test]
fn save_writes_every_field_and_closes_the_window(cx: &mut TestAppContext) {
    let repo_folder = TempDir::new("settings-window-repo");
    let mapping_line = format!("web-backend = {}", repo_folder.path().display());
    let test = SettingsTest::open(Settings::default(), FakeIssueSource::default(), cx);
    test.act(cx, |window, cx| {
        replace_text("Sentry URL", "https://sentry.example", window, cx);
        replace_text("Organization slug", "acme", window, cx);
        replace_text("Personal token", "new-test-token", window, cx);
        replace_text("Check every", "7", window, cx);
        replace_text("Later snoozes for", "45", window, cx);
        replace_text("Issues per load", "20", window, cx);
        replace_text("Claude command", "claude-test", window, cx);
        window.click("notify-changes", cx);
        window.click("quiet-hours", cx);
    });
    test.act(cx, |window, cx| {
        replace_text("Quiet hours from", "22:30", window, cx);
        window.click("start-at-login", cx);
        click_label("Projects", window, cx);
        cx.write_to_clipboard(ClipboardItem::new_string(mapping_line.clone()));
        window.press(PASTE, cx);
        window.click("open-claude-in", cx);
    });
    test.act(cx, |window, cx| window.press("down", cx));
    test.act(cx, |window, cx| window.press("enter", cx));
    test.act(cx, |window, cx| window.click("save", cx));

    assert!(!test.is_open(cx));
    let expected_settings = Settings {
        sentry_base_url: "https://sentry.example".to_string(),
        org_slug: "acme".to_string(),
        poll_minutes: 7,
        snooze_minutes: 45,
        notify_changes: false,
        quiet_hours: quiet_hours("22:30", "09:00"),
        claude_command: "claude-test".to_string(),
        open_claude_in: OpenClaudeIn::ClaudeDesktop,
        start_at_login: true,
        issues_per_load: 20,
        projects: vec![ProjectMapping {
            sentry_project: "web-backend".to_string(),
            repo_path: repo_folder.path().to_path_buf(),
        }],
        issue_views: IssueViews::default(),
    };
    assert_eq!(test.saved_settings(), expected_settings);
    assert_eq!(test.token().as_deref(), Some("new-test-token"));
    assert_eq!(*test.login_item.changes.lock().unwrap(), vec![true]);
    assert_eq!(
        test.poll_commands.try_recv().unwrap(),
        PollCommand::SettingsChanged(Box::new(expected_settings))
    );
}

#[gpui_kit::test]
fn the_window_shows_the_saved_settings_and_saves_them_unchanged(cx: &mut TestAppContext) {
    let repo_folder = TempDir::new("settings-window-repo");
    let settings = Settings {
        sentry_base_url: "https://sentry.example".to_string(),
        org_slug: "acme".to_string(),
        poll_minutes: 12,
        snooze_minutes: 90,
        notify_changes: false,
        quiet_hours: quiet_hours("21:15", "06:45"),
        claude_command: "claude-test".to_string(),
        open_claude_in: OpenClaudeIn::ClaudeDesktop,
        start_at_login: true,
        issues_per_load: 25,
        projects: vec![ProjectMapping {
            sentry_project: "web-backend".to_string(),
            repo_path: repo_folder.path().to_path_buf(),
        }],
        issue_views: IssueViews {
            mine: ViewChoices {
                sort: IssueSort::Priority,
                ..ViewChoices::default()
            },
            ..IssueViews::default()
        },
    };
    let test = SettingsTest::open(settings.clone(), FakeIssueSource::default(), cx);
    test.act(cx, |window, cx| window.click("save", cx));
    assert!(!test.is_open(cx));
    assert_eq!(test.saved_settings(), settings);
    assert_eq!(test.token().as_deref(), Some("saved-test-token"));
}

#[gpui_kit::test]
fn a_refused_save_says_why_and_saves_nothing(cx: &mut TestAppContext) {
    let test = SettingsTest::open(Settings::default(), FakeIssueSource::default(), cx);
    test.act(cx, |window, cx| {
        replace_text("Sentry URL", "sentry.example", window, cx);
        replace_text("Personal token", "new-test-token", window, cx);
        window.click("save", cx);
        let reason = window.find("save-status").label().unwrap_or_default().to_string();
        assert!(reason.contains("Sentry URL"), "{reason}");
    });
    test.act(cx, |window, cx| {
        replace_text("Sentry URL", "https://sentry.example", window, cx);
        replace_text("Check every", "0", window, cx);
        window.press("enter", cx);
    });
    test.act(cx, |window, _| {
        let reason = window.find("save-status").label().unwrap_or_default().to_string();
        assert!(reason.contains("Check every"), "{reason}");
    });
    assert!(test.is_open(cx));
    assert!(!test.has_saved_file());
    assert_eq!(test.token().as_deref(), Some("saved-test-token"));
}

#[gpui_kit::test]
fn cancel_and_escape_close_without_saving(cx: &mut TestAppContext) {
    let test = SettingsTest::open(Settings::default(), FakeIssueSource::default(), cx);
    test.act(cx, |window, cx| {
        replace_text("Organization slug", "acme", window, cx);
        window.click("cancel", cx);
    });
    assert!(!test.is_open(cx));

    for label in ["Organization slug", "Check every", "Projects", "Start at login"] {
        cx.update(windows::settings::open);
        cx.run_until_parked();
        let window = cx.windows()[0];
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            click_label(label, window, cx);
            window.press("escape", cx);
        })
        .ok();
        cx.run_until_parked();
        assert!(!test.is_open(cx), "Escape from {label}");
    }
    assert!(!test.has_saved_file());
}

#[gpui_kit::test]
fn return_saves_from_a_one_line_field(cx: &mut TestAppContext) {
    let test = SettingsTest::open(Settings::default(), FakeIssueSource::default(), cx);
    test.act(cx, |window, cx| {
        replace_text("Organization slug", "acme", window, cx);
        window.press("enter", cx);
    });
    assert!(!test.is_open(cx));
    assert_eq!(test.saved_settings().org_slug, "acme");
}

#[gpui_kit::test]
fn the_token_field_starts_empty_and_a_typed_token_is_gone_after_closing(cx: &mut TestAppContext) {
    let test = SettingsTest::open(Settings::default(), FakeIssueSource::default(), cx);
    test.act(cx, |window, cx| {
        let token_field = window.find("token");
        assert_eq!(token_field.placeholder(), Some("Saved in the keychain"));
        assert_eq!(token_field.value().unwrap_or_default(), "");
        assert_no_token_is_exposed(window);
        replace_text("Personal token", "typed-test-token", window, cx);
        assert_no_token_is_exposed(window);
        window.press("escape", cx);
    });
    assert!(!test.is_open(cx));

    cx.update(windows::settings::open);
    cx.run_until_parked();
    let reopened = cx.windows()[0];
    cx.update_window(reopened, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("token").value().unwrap_or_default(), "");
    })
    .unwrap();
    assert_eq!(test.token().as_deref(), Some("saved-test-token"));
}

#[gpui_kit::test]
fn remove_deletes_the_saved_token(cx: &mut TestAppContext) {
    let test = SettingsTest::open(Settings::default(), FakeIssueSource::default(), cx);
    test.act(cx, |window, cx| window.click("remove-token", cx));
    assert_eq!(test.token(), None);
    test.act(cx, |window, _| {
        assert_eq!(window.find("token").placeholder(), Some("A token with event:read"));
        assert_eq!(
            window.find("connection-status").label(),
            Some("Token removed from the keychain.")
        );
    });
}

#[gpui_kit::test]
fn tab_leaves_the_projects_editor_without_typing_a_tab(cx: &mut TestAppContext) {
    let test = SettingsTest::open(Settings::default(), FakeIssueSource::default(), cx);
    test.act(cx, |window, cx| {
        replace_text("Projects", "web-backend", window, cx);
        assert_eq!(window.find_by_label("Projects").focused(), Some(true));
        window.press("tab", cx);
        assert_eq!(window.find("cancel").focused(), Some(true));
        window.press("shift-tab", cx);
        assert_eq!(window.find_by_label("Projects").focused(), Some(true));
        window.press("shift-tab", cx);
        assert_eq!(window.find("prompt-templates").focused(), Some(true));
        assert_eq!(window.find_by_label("Projects").value(), Some("web-backend"));
    });
}

#[gpui_kit::test]
fn a_wrong_project_line_is_named_while_typing(cx: &mut TestAppContext) {
    let test = SettingsTest::open(Settings::default(), FakeIssueSource::default(), cx);
    test.act(cx, |window, cx| {
        assert!(window.try_find("mapping-problem").is_none());
        replace_text("Projects", "web-backend", window, cx);
    });
    test.act(cx, |window, cx| {
        let problem = window.find("mapping-problem").label().unwrap_or_default().to_string();
        assert!(problem.starts_with("line 1:"), "{problem}");
        window.input(" = /path/to/repo", cx);
    });
    test.act(cx, |window, _| assert!(window.try_find("mapping-problem").is_none()));
}

#[gpui_kit::test]
fn missing_repo_folders_are_named_after_saving(cx: &mut TestAppContext) {
    let settings = Settings {
        projects: vec![ProjectMapping {
            sentry_project: "web-backend".to_string(),
            repo_path: PathBuf::from("/path/to/missing-repo"),
        }],
        ..Settings::default()
    };
    let test = SettingsTest::open(settings, FakeIssueSource::default(), cx);
    test.act(cx, |window, cx| {
        replace_text("Personal token", "new-test-token", window, cx);
        window.click("save", cx);
        let warning = window.find("save-status").label().unwrap_or_default().to_string();
        assert!(warning.contains("/path/to/missing-repo"), "{warning}");
        assert_eq!(window.find("token").value().unwrap_or_default(), "");
    });
    assert!(test.is_open(cx));
    assert!(test.has_saved_file());
    assert_eq!(test.token().as_deref(), Some("new-test-token"));
}

#[gpui_kit::test]
fn test_connection_reports_the_result(cx: &mut TestAppContext) {
    let settings = Settings {
        org_slug: "acme".to_string(),
        ..Settings::default()
    };
    let issue_source = FakeIssueSource {
        issues: vec![sample_issue("1"), sample_issue("2")],
        fail_with: None,
        ..FakeIssueSource::default()
    };
    let test = SettingsTest::open(settings, issue_source, cx);
    test.act(cx, |window, cx| window.click("test-connection", cx));
    test.act(cx, |window, _| {
        assert_eq!(
            window.find("connection-status").label(),
            Some("Connected. 2 unresolved issues are assigned to you.")
        );
    });
    assert!(!test.has_saved_file());
}

#[gpui_kit::test]
fn test_connection_reports_a_failure(cx: &mut TestAppContext) {
    let issue_source = FakeIssueSource {
        issues: Vec::new(),
        fail_with: Some(AppError::NotSetUp),
        ..FakeIssueSource::default()
    };
    let test = SettingsTest::open(Settings::default(), issue_source, cx);
    test.act(cx, |window, cx| window.click("test-connection", cx));
    test.act(cx, |window, _| {
        assert_eq!(
            window.find("connection-status").label(),
            Some(AppError::NotSetUp.to_string().as_str())
        );
    });
}

#[gpui_kit::test]
fn there_is_one_window_of_each_kind(cx: &mut TestAppContext) {
    let test = SettingsTest::open(Settings::default(), FakeIssueSource::default(), cx);
    test.act(cx, |window, cx| {
        replace_text("Organization slug", "unsaved", window, cx)
    });
    cx.update(|cx| {
        windows::settings::open(cx);
        windows::templates::open(cx);
        windows::templates::open(cx);
    });
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 2);
    test.act(cx, |window, _| {
        assert_eq!(window.find("organization").value(), Some("unsaved"));
    });
}

#[gpui_kit::test]
fn quitting_stops_the_poll_thread(cx: &mut TestAppContext) {
    let test = SettingsTest::open(Settings::default(), FakeIssueSource::default(), cx);
    cx.update(|cx| {
        cx.global_mut::<UiContext>().toggle_pause();
        cx.shutdown();
    });
    assert_eq!(test.poll_commands.try_recv().unwrap(), PollCommand::Pause);
    assert_eq!(test.poll_commands.try_recv().unwrap(), PollCommand::Quit);
}

fn assert_no_token_is_exposed(window: &Window) {
    for element in window.elements() {
        for text in [
            element.label(),
            element.value(),
            element.description(),
            element.placeholder(),
        ] {
            assert!(!text.unwrap_or_default().contains("test-token"), "{element:?}");
        }
    }
}

#[gpui_kit::test]
fn a_step_button_changes_only_its_own_row(cx: &mut TestAppContext) {
    let settings = Settings {
        poll_minutes: 6,
        snooze_minutes: 31,
        issues_per_load: 8,
        ..Settings::default()
    };
    let test = SettingsTest::open(settings, FakeIssueSource::default(), cx);
    test.act(cx, |window, cx| click_step_button("Decrement", 0, window, cx));
    test.act(cx, |window, _| assert_eq!(shown_numbers(window), [5.0, 31.0, 8.0]));
    test.act(cx, |window, cx| click_step_button("Increment", 1, window, cx));
    test.act(cx, |window, _| assert_eq!(shown_numbers(window), [5.0, 32.0, 8.0]));
    test.act(cx, |window, cx| click_step_button("Increment", 2, window, cx));
    test.act(cx, |window, _| assert_eq!(shown_numbers(window), [5.0, 32.0, 9.0]));
    assert!(!test.has_saved_file());
}

#[gpui_kit::test]
fn numbers_lowered_with_the_minus_button_are_saved(cx: &mut TestAppContext) {
    let settings = Settings {
        poll_minutes: 6,
        snooze_minutes: 31,
        issues_per_load: 8,
        ..Settings::default()
    };
    let test = SettingsTest::open(settings.clone(), FakeIssueSource::default(), cx);
    settings.save(test.temp.path()).unwrap();
    for field_position in 0..3 {
        test.act(cx, |window, cx| {
            click_step_button("Decrement", field_position, window, cx);
        });
    }
    test.act(cx, |window, cx| window.click("save", cx));
    assert!(!test.is_open(cx));
    let saved_settings = test.saved_settings();
    assert_eq!(saved_settings.poll_minutes, 5);
    assert_eq!(saved_settings.snooze_minutes, 30);
    assert_eq!(saved_settings.issues_per_load, 7);
}

#[gpui_kit::test]
fn numbers_of_a_thousand_and_more_are_saved(cx: &mut TestAppContext) {
    let settings = Settings {
        snooze_minutes: 1441,
        ..Settings::default()
    };
    let test = SettingsTest::open(settings, FakeIssueSource::default(), cx);
    test.act(cx, |window, cx| {
        replace_text("Check every", "1200", window, cx);
        click_step_button("Decrement", 1, window, cx);
        window.click("save", cx);
    });
    assert!(!test.is_open(cx));
    assert_eq!(test.saved_settings().poll_minutes, 1200);
    assert_eq!(test.saved_settings().snooze_minutes, 1440);
}

fn shown_numbers(window: &Window) -> [f64; 3] {
    ["Check every", "Later snoozes for", "Issues per load"]
        .map(|label| window.find_by_label(label).numeric_value().expect("a number is shown"))
}

/// The number fields come top to bottom: Check every, Later snoozes for, Issues per load.
fn click_step_button(label: &str, field_position: usize, window: &mut Window, cx: &mut App) {
    let position = window.find_all_by_label(label)[field_position].bounds().center();
    window.pointer_down(position, MouseButton::Left, cx);
    window.pointer_up(position, MouseButton::Left, cx);
}

#[gpui_kit::test]
fn the_quiet_times_show_only_while_quiet_hours_are_on(cx: &mut TestAppContext) {
    let test = SettingsTest::open(Settings::default(), FakeIssueSource::default(), cx);
    test.act(cx, |window, cx| {
        assert!(window.try_find("quiet-from").is_none());
        window.click("quiet-hours", cx);
    });
    test.act(cx, |window, cx| {
        assert_eq!(window.find("quiet-from").value(), Some("20:00"));
        assert_eq!(window.find("quiet-to").value(), Some("09:00"));
        replace_text("Quiet hours to", "20:00", window, cx);
        window.press("enter", cx);
    });
    test.act(cx, |window, cx| {
        let reason = window.find("save-status").label().unwrap_or_default().to_string();
        assert!(reason.contains("Quiet hours"), "{reason}");
        window.click("quiet-hours", cx);
    });
    test.act(cx, |window, cx| {
        assert!(window.try_find("quiet-from").is_none());
        window.click("save", cx);
    });
    assert!(!test.is_open(cx));
    assert!(!test.saved_settings().quiet_hours.is_on);
}
