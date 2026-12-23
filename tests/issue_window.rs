use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use app::config::settings::{OpenClaudeIn, ProjectMapping, Settings};
use app::models::issue::{AppState, IssueStatus};
use app::services::watcher::Watcher;
use app::support::action::Action;
use app::testing::{
    FakeDesktopLauncher, FakeIssueSource, FakeLauncher, FakeLoginItem, FakeSecretStore, TempDir, sample_issue,
    sample_record, ui_context,
};
use app::ui::{UiContext, install, windows};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{AnyWindowHandle, App, AppContext as _, Role, TestAppContext, Window};

const SELECT_ALL: &str = if cfg!(target_os = "macos") { "cmd-a" } else { "ctrl-a" };

struct IssueTest {
    temp: TempDir,
    launcher: Arc<FakeLauncher>,
    desktop_launcher: Arc<FakeDesktopLauncher>,
    window: AnyWindowHandle,
}

impl IssueTest {
    /// Opens the Issue window over a `state.json` with issues 1, 2, 3 and so on, one for each status.
    fn open(settings: Settings, statuses: &[IssueStatus], cx: &mut TestAppContext) -> IssueTest {
        let temp = TempDir::new("issue-window");
        save_issues(temp.path(), statuses);
        let launcher = Arc::new(FakeLauncher::default());
        let desktop_launcher = Arc::new(FakeDesktopLauncher::default());
        let (mut context, _) = ui_context(
            temp.path(),
            settings.clone(),
            FakeIssueSource::default(),
            Arc::new(FakeSecretStore::default()),
            Arc::new(FakeLoginItem::default()),
        );
        context.services.launcher = launcher.clone();
        context.services.desktop_launcher = desktop_launcher.clone();
        context.watcher = Watcher::new(temp.path().to_path_buf(), settings, context.services.clone());
        cx.update(|cx| {
            install(context, cx);
            windows::issues::open(cx);
        });
        cx.run_until_parked();
        let window = cx.windows()[0];
        IssueTest {
            temp,
            launcher,
            desktop_launcher,
            window,
        }
    }

    fn act(&self, cx: &mut TestAppContext, action: impl FnOnce(&mut Window, &mut App)) {
        cx.update_window(self.window, |_, window, cx| {
            window.render_frame(cx);
            action(window, cx);
        })
        .expect("the Issue window is open");
        cx.run_until_parked();
    }

    fn click(&self, element_id: &'static str, cx: &mut TestAppContext) {
        self.act(cx, |window, cx| window.click(element_id, cx));
    }

    fn reopen(&mut self, cx: &mut TestAppContext) {
        self.act(cx, |window, _| window.remove_window());
        cx.update(windows::issues::open);
        cx.run_until_parked();
        self.window = cx.windows()[0];
    }

    fn status_of(&self, issue_id: &str) -> IssueStatus {
        AppState::load(self.temp.path()).unwrap().issues[issue_id].status
    }

    /// Changes the issue in `state.json` behind the window's back, as the MCP server does.
    fn mark_elsewhere(&self, issue_id: &str, action: Action) {
        AppState::with_state(self.temp.path(), |state| {
            state.mark(issue_id, action, 1_766_100_000, 30)
        })
        .unwrap();
    }
}

fn save_issues(data_dir: &Path, statuses: &[IssueStatus]) {
    let issues: BTreeMap<String, _> = statuses
        .iter()
        .zip(1_i64..)
        .map(|(status, issue_number)| {
            let issue_id = issue_number.to_string();
            let record = sample_record(&issue_id, *status, 1_766_000_000 + issue_number);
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

fn mapped_settings(repo_path: &Path) -> Settings {
    Settings {
        projects: vec![ProjectMapping {
            sentry_project: "web-backend".to_string(),
            repo_path: repo_path.to_path_buf(),
        }],
        ..Settings::default()
    }
}

fn row_count(window: &Window) -> usize {
    window.find_all_by_role(Role::ListBoxOption).len()
}

fn shown_issue(window: &Window) -> Option<String> {
    window
        .find_all_by_role(Role::ListBoxOption)
        .into_iter()
        .find(|row| row.selected() == Some(true))
        .and_then(|row| row.label().map(str::to_string))
}

fn show_more_label(window: &Window) -> Option<String> {
    window
        .try_find("show-more")
        .and_then(|button| button.label().map(str::to_string))
}

fn prompt(window: &Window) -> String {
    window.find_by_label("Prompt").value().unwrap_or_default().to_string()
}

fn status_text(window: &Window) -> String {
    window.find("issue-status").label().unwrap_or_default().to_string()
}

fn replace_prompt(text: &str, window: &mut Window, cx: &mut App) {
    focus_prompt(window, cx);
    window.press(SELECT_ALL, cx);
    window.input(text, cx);
}

fn focus_prompt(window: &mut Window, cx: &mut App) {
    window.click("note", cx);
    window.press("shift-tab", cx);
    assert_eq!(window.find_by_label("Prompt").focused(), Some(true));
}

#[gpui_kit::test]
fn the_window_lists_one_load_at_a_time(cx: &mut TestAppContext) {
    let mut test = IssueTest::open(Settings::default(), &[IssueStatus::Pending; 25], cx);
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 10);
        assert_eq!(show_more_label(window).as_deref(), Some("Show more (15 left)"));
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-1 TypeError: example 1"));
    });

    test.click("issue-4", cx);
    test.click("show-more", cx);
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 20);
        assert_eq!(show_more_label(window).as_deref(), Some("Show more (5 left)"));
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-4 TypeError: example 4"));
        assert!(prompt(window).contains("WEB-4"), "{}", prompt(window));
    });

    test.click("show-more", cx);
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 25);
        assert_eq!(show_more_label(window), None);
    });

    test.click("issue-1", cx);
    test.click("later", cx);
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 24);
        assert_eq!(show_more_label(window), None);
        assert_eq!(status_text(window), "WEB-1 snoozed for 30 minutes.");
    });

    test.click("view-all", cx);
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 10);
        assert_eq!(show_more_label(window).as_deref(), Some("Show more (15 left)"));
    });

    cx.update(|cx| {
        cx.global_mut::<UiContext>().watcher.update_settings(Settings {
            issues_per_load: 5,
            ..Settings::default()
        });
    });
    test.reopen(cx);
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 5);
        assert_eq!(show_more_label(window).as_deref(), Some("Show more (19 left)"));
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-2 TypeError: example 2"));
    });
}

#[gpui_kit::test]
fn an_empty_new_view_leads_to_all_assigned(cx: &mut TestAppContext) {
    let statuses = [IssueStatus::Handled, IssueStatus::Ignored, IssueStatus::Snoozed];
    let test = IssueTest::open(Settings::default(), &statuses, cx);
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 0);
        assert!(window.try_find("later").is_none());
    });
    test.click("show-all-assigned", cx);
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 3);
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-3 TypeError: example 3"));
    });
    test.click("view-new", cx);
    test.act(cx, |window, _| assert_eq!(row_count(window), 0));
}

#[gpui_kit::test]
fn buttons_act_on_the_shown_issue_after_the_list_changed_elsewhere(cx: &mut TestAppContext) {
    let test = IssueTest::open(Settings::default(), &[IssueStatus::Pending; 4], cx);
    test.click("issue-3", cx);
    test.mark_elsewhere("1", Action::Fix);
    test.click("ignore", cx);
    assert_eq!(test.status_of("1"), IssueStatus::Handled);
    assert_eq!(test.status_of("2"), IssueStatus::Pending);
    assert_eq!(test.status_of("3"), IssueStatus::Ignored);
    assert_eq!(test.status_of("4"), IssueStatus::Pending);
    test.act(cx, |window, _| assert_eq!(status_text(window), "WEB-3 ignored."));
    cx.update(|cx| assert_eq!(cx.global::<UiContext>().watch_status.pending_count, 2));
}

#[gpui_kit::test]
fn return_in_the_note_starts_claude_with_the_edited_prompt(cx: &mut TestAppContext) {
    let repo_folder = TempDir::new("issue-window-repo");
    let test = IssueTest::open(mapped_settings(repo_folder.path()), &[IssueStatus::Pending; 2], cx);
    test.act(cx, |window, cx| {
        replace_prompt("Edited prompt", window, cx);
        window.click("note", cx);
        window.input("Mind the cache", cx);
        window.press("enter", cx);
    });

    let launches = test.launcher.launches.lock().unwrap().clone();
    assert_eq!(launches.len(), 1);
    let (repo_path, prompt_file, _) = &launches[0];
    assert_eq!(repo_path, repo_folder.path());
    assert_eq!(
        fs::read_to_string(prompt_file).unwrap(),
        "Edited prompt\n\nNote from me:\nMind the cache"
    );
    assert_eq!(test.status_of("1"), IssueStatus::Handled);
    test.act(cx, |window, _| {
        assert_eq!(
            status_text(window),
            "Opened Claude Code for WEB-1 in a new terminal window."
        );
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-2 TypeError: example 2"));
        assert_eq!(window.find("note").value().unwrap_or_default(), "");
        assert!(prompt(window).contains("WEB-2"), "{}", prompt(window));
    });
}

#[gpui_kit::test]
fn the_open_claude_in_setting_picks_what_return_does(cx: &mut TestAppContext) {
    let repo_folder = TempDir::new("issue-window-repo");
    let settings = Settings {
        open_claude_in: OpenClaudeIn::ClaudeDesktop,
        ..mapped_settings(repo_folder.path())
    };
    let test = IssueTest::open(settings, &[IssueStatus::Pending; 2], cx);
    test.act(cx, |window, cx| {
        let desktop_button = window.find("open-in-claude-desktop").bounds();
        assert!(desktop_button.origin.x > window.find("start-in-terminal").bounds().origin.x);
        window.click("note", cx);
        window.press("enter", cx);
    });
    assert_eq!(test.desktop_launcher.launches.lock().unwrap().len(), 1);
    test.click("start-in-terminal", cx);
    assert_eq!(test.launcher.launches.lock().unwrap().len(), 1);
    assert_eq!(test.desktop_launcher.launches.lock().unwrap().len(), 1);
    assert_eq!(test.status_of("2"), IssueStatus::Handled);
}

#[gpui_kit::test]
fn an_unmapped_project_is_named_and_starts_nothing(cx: &mut TestAppContext) {
    let test = IssueTest::open(Settings::default(), &[IssueStatus::Pending], cx);
    test.act(cx, |window, cx| {
        let warning = window.find("mapping-warning").label().unwrap_or_default().to_string();
        assert!(warning.contains("web-backend"), "{warning}");
        window.click("start-in-terminal", cx);
    });
    test.act(cx, |window, _| {
        assert!(status_text(window).contains("web-backend"), "{}", status_text(window));
    });
    assert!(test.launcher.launches.lock().unwrap().is_empty());
    assert_eq!(test.status_of("1"), IssueStatus::Pending);
}

#[gpui_kit::test]
fn copy_prompt_puts_the_prompt_and_the_note_on_the_clipboard(cx: &mut TestAppContext) {
    let test = IssueTest::open(Settings::default(), &[IssueStatus::Pending], cx);
    test.act(cx, |window, cx| {
        replace_prompt("Edited prompt", window, cx);
        window.click("note", cx);
        window.input("Mind the cache", cx);
        window.click("copy-prompt", cx);
    });
    let copied_text = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(
        copied_text.as_deref(),
        Some("Edited prompt\n\nNote from me:\nMind the cache")
    );
    assert_eq!(test.status_of("1"), IssueStatus::Pending);
}

#[gpui_kit::test]
fn choosing_an_action_fills_its_prompt(cx: &mut TestAppContext) {
    let test = IssueTest::open(Settings::default(), &[IssueStatus::Pending], cx);
    test.act(cx, |window, _| {
        assert!(prompt(window).contains("Task (Verify it's real)"), "{}", prompt(window));
    });
    test.click("action", cx);
    test.act(cx, |window, cx| window.press("down", cx));
    test.act(cx, |window, cx| window.press("enter", cx));
    test.act(cx, |window, _| {
        assert!(
            prompt(window).contains("Task (Reproduce locally)"),
            "{}",
            prompt(window)
        );
    });
}

#[gpui_kit::test]
fn arrow_keys_move_through_the_list(cx: &mut TestAppContext) {
    let test = IssueTest::open(Settings::default(), &[IssueStatus::Pending; 3], cx);
    let expected_issues = [("down", "WEB-2"), ("down", "WEB-3"), ("down", "WEB-3"), ("up", "WEB-2")];
    for (key, short_id) in expected_issues {
        test.act(cx, |window, cx| window.press(key, cx));
        test.act(cx, |window, _| {
            let label = shown_issue(window).unwrap_or_default();
            assert!(label.starts_with(short_id), "{key}: {label}");
            assert!(prompt(window).contains(short_id), "{key}: {}", prompt(window));
        });
    }
}

#[gpui_kit::test]
fn tab_leaves_the_prompt_without_typing_a_tab(cx: &mut TestAppContext) {
    let test = IssueTest::open(Settings::default(), &[IssueStatus::Pending], cx);
    test.act(cx, |window, cx| {
        replace_prompt("Edited prompt", window, cx);
        window.press("tab", cx);
        assert_eq!(window.find("note").focused(), Some(true));
        assert_eq!(prompt(window), "Edited prompt");
        window.press("tab", cx);
        assert_eq!(window.find("later").focused(), Some(true));
    });
}

#[gpui_kit::test]
fn escape_closes_from_every_part_of_the_window(cx: &mut TestAppContext) {
    let mut test = IssueTest::open(Settings::default(), &[IssueStatus::Pending; 2], cx);
    for element_id in ["issue-2", "note", "view-all", "copy-prompt"] {
        test.act(cx, |window, cx| {
            window.click(element_id, cx);
            window.press("escape", cx);
        });
        assert!(cx.windows().is_empty(), "Escape from {element_id}");
        cx.update(windows::issues::open);
        cx.run_until_parked();
        test.window = cx.windows()[0];
    }
    test.act(cx, |window, cx| {
        focus_prompt(window, cx);
        window.press("escape", cx);
    });
    assert!(cx.windows().is_empty(), "Escape from the prompt");
}

#[gpui_kit::test]
fn escape_closes_after_the_last_issue_was_ignored(cx: &mut TestAppContext) {
    let test = IssueTest::open(Settings::default(), &[IssueStatus::Pending], cx);
    test.act(cx, |window, cx| {
        window.click("note", cx);
        window.click("ignore", cx);
    });
    test.act(cx, |window, cx| {
        assert_eq!(status_text(window), "WEB-1 ignored.");
        window.press("escape", cx);
    });
    assert!(cx.windows().is_empty());
}

#[gpui_kit::test]
fn a_check_adds_new_issues_and_keeps_what_the_user_typed(cx: &mut TestAppContext) {
    let test = IssueTest::open(Settings::default(), &[IssueStatus::Pending; 2], cx);
    test.click("issue-2", cx);
    test.act(cx, |window, cx| {
        replace_prompt("Edited prompt", window, cx);
        window.click("note", cx);
        window.input("Mind the cache", cx);
    });
    cx.update(|cx| {
        let fetched_issues = vec![sample_issue("1"), sample_issue("7"), sample_issue("8")];
        cx.global_mut::<UiContext>().apply_poll(Ok(fetched_issues));
    });
    cx.run_until_parked();
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 3);
        assert!(window.try_find("issue-2").is_none());
        assert_eq!(prompt(window), "Edited prompt");
        assert_eq!(window.find("note").value(), Some("Mind the cache"));
    });
}

#[gpui_kit::test]
fn an_empty_window_shows_the_issue_a_check_brings(cx: &mut TestAppContext) {
    let test = IssueTest::open(Settings::default(), &[], cx);
    cx.update(|cx| cx.global_mut::<UiContext>().apply_poll(Ok(vec![sample_issue("5")])));
    cx.run_until_parked();
    test.act(cx, |window, _| {
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-5 TypeError: example 5"));
        assert!(prompt(window).contains("WEB-5"), "{}", prompt(window));
    });
}

#[gpui_kit::test]
fn a_saved_template_changes_the_prompt_of_an_open_window(cx: &mut TestAppContext) {
    let test = IssueTest::open(Settings::default(), &[IssueStatus::Pending], cx);
    test.act(cx, |window, cx| replace_prompt("Edited prompt", window, cx));
    let change_template = |template_id: &'static str, cx: &mut TestAppContext| {
        cx.update(|cx| {
            let watcher = &mut cx.global_mut::<UiContext>().watcher;
            let mut templates = watcher.templates().clone();
            templates
                .update(template_id, "Renamed", "Look at {short_id}", false)
                .unwrap();
            watcher.update_templates(templates);
        });
        cx.run_until_parked();
    };
    change_template("fix", cx);
    test.act(cx, |window, _| assert_eq!(prompt(window), "Edited prompt"));
    change_template("verify", cx);
    test.act(cx, |window, _| assert_eq!(prompt(window), "Look at WEB-1"));
}
