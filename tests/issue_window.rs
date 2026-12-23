use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use app::actions::build_prompt::preview_event;
use app::actions::filter_issues::{
    AssigneeFilter, FilterField, IssueFilters, IssueListing, IssueView, ListingScope, SeenFilter, SeenPeriod,
};
use app::actions::sort_issues::IssueSort;
use app::config::settings::{OpenClaudeIn, ProjectMapping, Settings};
use app::models::event::Event;
use app::models::issue::{AppState, Assignee, Issue, IssueStatus, Priority, SentryStatus};
use app::services::sentry::{IssuePage, IssueSource};
use app::services::watcher::Watcher;
use app::support::action::Action;
use app::support::errors::AppError;
use app::testing::{
    FakeDesktopLauncher, FakeIssueSource, FakeLauncher, FakeLinkOpener, FakeLoginItem, FakeSecretStore, TempDir,
    sample_issue, sample_person, sample_record, ui_context,
};
use app::ui::{UiContext, install, windows};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{AnyWindowHandle, App, AppContext as _, Role, ScrollDelta, TestAppContext, Window, point, px};

const SELECT_ALL: &str = if cfg!(target_os = "macos") { "cmd-a" } else { "ctrl-a" };

struct IssueTest {
    temp: TempDir,
    launcher: Arc<FakeLauncher>,
    desktop_launcher: Arc<FakeDesktopLauncher>,
    link_opener: Arc<FakeLinkOpener>,
    window: AnyWindowHandle,
}

impl IssueTest {
    /// Opens the Issue window over a `state.json` with issues 1, 2, 3 and so on, one for each status.
    fn open(settings: Settings, statuses: &[IssueStatus], cx: &mut TestAppContext) -> IssueTest {
        IssueTest::open_with_sentry(settings, statuses, Arc::new(FakeIssueSource::default()), cx)
    }

    fn open_with_sentry(
        settings: Settings,
        statuses: &[IssueStatus],
        issue_source: Arc<dyn IssueSource + Send + Sync>,
        cx: &mut TestAppContext,
    ) -> IssueTest {
        let temp = TempDir::new("issue-window");
        save_issues(temp.path(), statuses);
        let launcher = Arc::new(FakeLauncher::default());
        let desktop_launcher = Arc::new(FakeDesktopLauncher::default());
        let link_opener = Arc::new(FakeLinkOpener::default());
        let (mut context, _) = ui_context(
            temp.path(),
            settings.clone(),
            FakeIssueSource::default(),
            Arc::new(FakeSecretStore {
                token: Mutex::new(Some("test-token".to_string())),
            }),
            Arc::new(FakeLoginItem::default()),
        );
        context.services.issue_source = issue_source;
        context.services.launcher = launcher.clone();
        context.services.desktop_launcher = desktop_launcher.clone();
        context.services.link_opener = link_opener.clone();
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
            link_opener,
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

    /// Gives the first action another text, as the Templates window does.
    fn use_template(&self, body: &str, cx: &mut TestAppContext) {
        cx.update(|cx| {
            let watcher = &mut cx.global_mut::<UiContext>().watcher;
            let mut templates = watcher.templates().clone();
            templates.update("verify", "Verify it's real", body, false).unwrap();
            watcher.update_templates(templates);
        });
        cx.run_until_parked();
    }

    fn opened_links(&self) -> Vec<String> {
        self.link_opener.opened.lock().unwrap().clone()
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
        ..AppState::default()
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

    test.click("view-mine", cx);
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
fn an_empty_new_view_leads_to_mine(cx: &mut TestAppContext) {
    let statuses = [IssueStatus::Opened, IssueStatus::Ignored, IssueStatus::Snoozed];
    let test = IssueTest::open(Settings::default(), &statuses, cx);
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 0);
        assert!(window.try_find("later").is_none());
    });
    test.click("show-mine", cx);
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
    assert_eq!(test.status_of("1"), IssueStatus::Opened);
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
    assert_eq!(test.status_of("1"), IssueStatus::Opened);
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
    assert_eq!(test.status_of("2"), IssueStatus::Opened);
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
    for element_id in ["issue-2", "note", "view-mine", "copy-prompt"] {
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

/// Answers like Sentry over made-up issues, remembers what the window asked for, and fails while `fail_with` is set.
#[derive(Default)]
struct RecordingSource {
    sentry: FakeIssueSource,
    requests: Mutex<Vec<(IssueListing, Option<String>)>>,
    issue_requests: Mutex<Vec<String>>,
    event_requests: Mutex<Vec<String>>,
    environment_requests: Mutex<usize>,
    fail_with: Mutex<Option<AppError>>,
}

impl RecordingSource {
    fn over(issues: Vec<Issue>) -> Arc<RecordingSource> {
        Arc::new(RecordingSource {
            sentry: FakeIssueSource {
                issues,
                ..FakeIssueSource::default()
            },
            ..RecordingSource::default()
        })
    }

    /// What Sentry says now about single issues, and the latest event of each.
    fn with_events(issues: Vec<Issue>, events: &[(&str, Event)]) -> Arc<RecordingSource> {
        let events: HashMap<String, Event> = events
            .iter()
            .map(|(issue_id, event)| (issue_id.to_string(), event.clone()))
            .collect();
        Arc::new(RecordingSource {
            sentry: FakeIssueSource {
                issues,
                events,
                ..FakeIssueSource::default()
            },
            ..RecordingSource::default()
        })
    }

    fn issue_requests(&self) -> Vec<String> {
        self.issue_requests.lock().unwrap().clone()
    }

    fn event_requests(&self) -> Vec<String> {
        self.event_requests.lock().unwrap().clone()
    }

    fn environment_requests(&self) -> usize {
        *self.environment_requests.lock().unwrap()
    }

    fn request_count(&self) -> usize {
        self.requests.lock().unwrap().len()
    }

    fn last_request(&self) -> (IssueListing, Option<String>) {
        self.requests.lock().unwrap().last().cloned().expect("a request")
    }
}

impl IssueSource for RecordingSource {
    fn fetch_assigned(&self, settings: &Settings, token: &str) -> Result<Vec<Issue>, AppError> {
        self.sentry.fetch_assigned(settings, token)
    }

    fn fetch_page(
        &self,
        settings: &Settings,
        token: &str,
        listing: &IssueListing,
        cursor: Option<&str>,
    ) -> Result<IssuePage, AppError> {
        self.requests
            .lock()
            .unwrap()
            .push((listing.clone(), cursor.map(str::to_string)));
        if let Some(error) = self.fail_with.lock().unwrap().clone() {
            return Err(error);
        }
        self.sentry.fetch_page(settings, token, listing, cursor)
    }

    fn fetch_issue(&self, settings: &Settings, token: &str, issue_id: &str) -> Result<Issue, AppError> {
        self.issue_requests.lock().unwrap().push(issue_id.to_string());
        if let Some(error) = self.fail_with.lock().unwrap().clone() {
            return Err(error);
        }
        self.sentry.fetch_issue(settings, token, issue_id)
    }

    fn fetch_latest_event(&self, settings: &Settings, token: &str, issue_id: &str) -> Result<Event, AppError> {
        self.event_requests.lock().unwrap().push(issue_id.to_string());
        if let Some(error) = self.fail_with.lock().unwrap().clone() {
            return Err(error);
        }
        self.sentry.fetch_latest_event(settings, token, issue_id)
    }

    fn fetch_environments(&self, settings: &Settings, token: &str) -> Result<Vec<String>, AppError> {
        *self.environment_requests.lock().unwrap() += 1;
        if let Some(error) = self.fail_with.lock().unwrap().clone() {
            return Err(error);
        }
        self.sentry.fetch_environments(settings, token)
    }
}

fn issue_of(issue_id: &str, assignee: Option<Assignee>, sentry_status: SentryStatus) -> Issue {
    Issue {
        assignee,
        sentry_status: Some(sentry_status),
        ..sample_issue(issue_id)
    }
}

/// Issue 1 is the user's, 50 is Robin's, 51 is nobody's and 60 is the user's resolved one.
fn issues_of_everyone() -> Vec<Issue> {
    vec![
        issue_of("1", Some(sample_person("Ada Example")), SentryStatus::Unresolved),
        issue_of("50", Some(sample_person("Robin Vale")), SentryStatus::Unresolved),
        issue_of("51", None, SentryStatus::Unresolved),
        issue_of("60", Some(sample_person("Ada Example")), SentryStatus::Resolved),
    ]
}

fn acme_settings(repo_path: &Path) -> Settings {
    Settings {
        org_slug: "acme".to_string(),
        ..mapped_settings(repo_path)
    }
}

fn everyone(assigned_to: Option<AssigneeFilter>) -> IssueListing {
    listing(
        ListingScope::Everyone,
        IssueFilters {
            assigned_to: assigned_to.into_iter().collect(),
            ..IssueFilters::default()
        },
        &["web-backend"],
    )
}

fn listing(scope: ListingScope, filters: IssueFilters, known_projects: &[&str]) -> IssueListing {
    IssueListing {
        scope,
        filters,
        sort: IssueSort::ViewOrder,
        known_projects: known_projects.iter().map(|project| project.to_string()).collect(),
    }
}

fn in_project(project: &str) -> IssueFilters {
    let mut filters = IssueFilters::default();
    filters.toggle_value(FilterField::Project, project);
    filters
}

fn label_of(element_id: &'static str, window: &Window) -> String {
    window.find(element_id).label().unwrap_or_default().to_string()
}

fn choose_next(select_id: &'static str, test: &IssueTest, cx: &mut TestAppContext) {
    test.click(select_id, cx);
    test.act(cx, |window, cx| window.press("down", cx));
    test.act(cx, |window, cx| window.press("enter", cx));
}

/// Lets the time pass after which the window takes the typed text.
fn stop_typing(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_millis(500));
    cx.run_until_parked();
}

fn type_into(field_id: &'static str, text: &str, test: &IssueTest, cx: &mut TestAppContext) {
    test.act(cx, |window, cx| {
        window.click(field_id, cx);
        window.input(text, cx);
    });
}

/// Shows the filters under More, which are below the visible part of the panel.
fn show_more_filters(test: &IssueTest, cx: &mut TestAppContext) {
    test.click("more-filters", cx);
    scroll_filters(-20_000., test, cx);
}

fn scroll_filters(distance: f32, test: &IssueTest, cx: &mut TestAppContext) {
    test.act(cx, |window, cx| {
        window.scroll("filter-rows", ScrollDelta::Pixels(point(px(0.), px(distance))), cx);
    });
}

#[gpui_kit::test]
fn everyone_lists_all_issues_with_their_assignee(cx: &mut TestAppContext) {
    let source = RecordingSource::over(issues_of_everyone());
    let settings = acme_settings(Path::new("/path/to/repo"));
    let test = IssueTest::open_with_sentry(settings, &[IssueStatus::Pending], source.clone(), cx);
    assert_eq!(source.request_count(), 0);

    test.click("view-everyone", cx);
    assert_eq!(source.last_request(), (everyone(None), None));
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 3);
        assert_eq!(label_of("assigned-to", window), "Assigned to Ada Example");
        assert_eq!(label_of("sentry-status", window), "Unresolved in Sentry");
        assert!(label_of("first-seen", window).starts_with("First seen "));
        assert!(label_of("last-seen", window).starts_with("Last seen "));
        assert!(window.try_find("later").is_some());
        assert!(window.try_find("ignore").is_some());
    });
    test.click("issue-50", cx);
    test.act(cx, |window, _| {
        assert_eq!(label_of("assigned-to", window), "Assigned to Robin Vale");
        assert!(prompt(window).contains("WEB-50"), "{}", prompt(window));
        assert!(window.try_find("later").is_none());
        assert!(window.try_find("ignore").is_none());
        assert!(window.try_find("copy-prompt").is_some());
        assert!(window.try_find("open-in-sentry").is_some());
    });
    test.click("issue-51", cx);
    test.act(cx, |window, _| {
        assert_eq!(label_of("assigned-to", window), "Unassigned")
    });
}

#[gpui_kit::test]
fn resolved_lists_the_users_resolved_issues(cx: &mut TestAppContext) {
    let source = RecordingSource::over(issues_of_everyone());
    let test = IssueTest::open_with_sentry(acme_settings(Path::new("/path/to/repo")), &[], source.clone(), cx);

    test.click("view-resolved", cx);

    assert_eq!(
        source.last_request(),
        (
            listing(ListingScope::Resolved, IssueFilters::default(), &["web-backend"]),
            None
        )
    );
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 1);
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-60 TypeError: example 60"));
        assert_eq!(label_of("sentry-status", window), "Resolved in Sentry");
        assert!(window.try_find("later").is_none());
    });
}

#[gpui_kit::test]
fn show_more_loads_the_next_page_from_sentry(cx: &mut TestAppContext) {
    let issues = (1..=12).map(|number| sample_issue(&number.to_string())).collect();
    let source = RecordingSource::over(issues);
    let settings = Settings {
        issues_per_load: 5,
        ..acme_settings(Path::new("/path/to/repo"))
    };
    let test = IssueTest::open_with_sentry(settings, &[], source.clone(), cx);
    test.click("view-everyone", cx);
    for (expected_rows, expected_label) in [(5, Some("Show more")), (10, Some("Show more")), (12, None)] {
        test.act(cx, |window, _| {
            assert_eq!(row_count(window), expected_rows);
            assert_eq!(show_more_label(window).as_deref(), expected_label);
        });
        if expected_label.is_some() {
            test.click("show-more", cx);
        }
    }
    assert_eq!(source.request_count(), 3);
    assert_eq!(source.last_request().1.as_deref(), Some("10"));
}

#[gpui_kit::test]
fn the_assignee_filter_asks_sentry_again(cx: &mut TestAppContext) {
    let source = RecordingSource::over(issues_of_everyone());
    let test = IssueTest::open_with_sentry(acme_settings(Path::new("/path/to/repo")), &[], source.clone(), cx);
    test.click("view-everyone", cx);

    test.click("open-filters", cx);
    test.click("pick-assignee-Me", cx);
    assert_eq!(source.last_request(), (everyone(Some(AssigneeFilter::Me)), None));
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 1);
        assert_eq!(label_of("assigned-to", window), "Assigned to Ada Example");
    });

    // A second name widens the list, and taking the first away leaves only the second.
    test.click("pick-assignee-Unassigned", cx);
    test.act(cx, |window, _| assert_eq!(row_count(window), 2));
    test.click("pick-assignee-Me", cx);
    assert_eq!(
        source.last_request(),
        (everyone(Some(AssigneeFilter::Unassigned)), None)
    );
    test.act(cx, |window, _| {
        assert_eq!(label_of("assigned-to", window), "Unassigned")
    });

    // The people of the first list are still offered, and typing a part of a name finds them.
    test.click("pick-assignee-Unassigned", cx);
    type_into("filter-assignee", "rob", &test, cx);
    test.act(cx, |window, _| {
        assert!(window.try_find("pick-assignee-ada.example@example.com").is_none());
    });
    test.act(cx, |window, cx| window.press("enter", cx));
    let robin = AssigneeFilter::Person {
        name: "Robin Vale".to_string(),
        email: "robin.vale@example.com".to_string(),
    };
    assert_eq!(source.last_request(), (everyone(Some(robin)), None));
    test.act(cx, |window, _| {
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-50 TypeError: example 50"));
    });
}

#[gpui_kit::test]
fn an_answer_for_a_view_the_user_left_is_dropped(cx: &mut TestAppContext) {
    let source = RecordingSource::over(issues_of_everyone());
    let settings = acme_settings(Path::new("/path/to/repo"));
    let test = IssueTest::open_with_sentry(settings, &[IssueStatus::Pending], source.clone(), cx);

    test.act(cx, |window, cx| {
        window.click("view-everyone", cx);
        window.click("view-resolved", cx);
    });
    assert_eq!(source.request_count(), 2);
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 1);
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-60 TypeError: example 60"));
    });

    test.act(cx, |window, cx| {
        window.click("view-everyone", cx);
        window.click("view-new", cx);
    });
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 1);
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-1 TypeError: example 1"));
    });
}

#[gpui_kit::test]
fn everyone_without_mapped_projects_points_to_settings(cx: &mut TestAppContext) {
    let source = RecordingSource::over(issues_of_everyone());
    let settings = Settings {
        org_slug: "acme".to_string(),
        ..Settings::default()
    };
    let test = IssueTest::open_with_sentry(settings, &[], source.clone(), cx);
    test.click("view-everyone", cx);
    assert_eq!(source.request_count(), 0);
    test.act(cx, |window, _| {
        assert_eq!(label_of("empty-title", window), "No mapped projects");
        assert!(window.try_find("open-settings").is_some());
    });

    cx.update(|cx| {
        cx.global_mut::<UiContext>()
            .watcher
            .update_settings(acme_settings(Path::new("/path/to/repo")));
    });
    cx.run_until_parked();
    assert_eq!(source.request_count(), 1);
    test.act(cx, |window, _| assert_eq!(row_count(window), 3));
}

#[gpui_kit::test]
fn a_failed_request_is_shown_and_can_be_tried_again(cx: &mut TestAppContext) {
    let source = RecordingSource::over(issues_of_everyone());
    *source.fail_with.lock().unwrap() = Some(AppError::SentryMissingScope);
    let test = IssueTest::open_with_sentry(acme_settings(Path::new("/path/to/repo")), &[], source.clone(), cx);
    test.click("view-everyone", cx);
    test.act(cx, |window, _| {
        assert_eq!(label_of("empty-title", window), "Could not load the issues");
    });

    *source.fail_with.lock().unwrap() = None;
    test.click("try-again", cx);
    test.act(cx, |window, _| assert_eq!(row_count(window), 3));

    *source.fail_with.lock().unwrap() = Some(AppError::SentryMissingScope);
    test.click("refresh-issues", cx);
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 3);
        assert!(status_text(window).contains("403"), "{}", status_text(window));
    });
}

#[gpui_kit::test]
fn an_empty_answer_says_so(cx: &mut TestAppContext) {
    let test = IssueTest::open(acme_settings(Path::new("/path/to/repo")), &[], cx);
    test.click("view-everyone", cx);
    test.act(cx, |window, _| {
        assert_eq!(label_of("empty-title", window), "No unresolved issues");
    });
    test.click("view-resolved", cx);
    test.act(cx, |window, _| {
        assert_eq!(label_of("empty-title", window), "No resolved issues");
    });
}

#[gpui_kit::test]
fn a_check_asks_nothing_for_the_window_and_sentry_views_change_no_count(cx: &mut TestAppContext) {
    let repo_folder = TempDir::new("issue-window-repo");
    let source = RecordingSource::over(issues_of_everyone());
    let test = IssueTest::open_with_sentry(
        acme_settings(repo_folder.path()),
        &[IssueStatus::Pending],
        source.clone(),
        cx,
    );
    test.click("view-everyone", cx);
    test.click("issue-50", cx);
    test.click("start-in-terminal", cx);
    assert_eq!(test.launcher.launches.lock().unwrap().len(), 1);
    test.act(cx, |window, _| {
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-50 TypeError: example 50"));
    });
    cx.update(|cx| {
        assert_eq!(cx.global::<UiContext>().watch_status.pending_count, 1);
        cx.global_mut::<UiContext>().apply_poll(Ok(vec![sample_issue("1")]));
        assert_eq!(cx.global::<UiContext>().watch_status.pending_count, 1);
    });
    cx.run_until_parked();
    assert_eq!(source.request_count(), 1);

    let state = AppState::load(test.temp.path()).unwrap();
    assert_eq!(state.issues.keys().collect::<Vec<_>>(), ["1"]);
    assert!(state.opened_elsewhere.contains("50"));
    let state_text = fs::read_to_string(test.temp.path().join("state.json")).unwrap();
    assert!(!state_text.contains("Robin"), "{state_text}");
}

/// Adds issue 9 of the project `worker` to the user's own issues.
fn save_worker_issue(test: &IssueTest) {
    AppState::with_state(test.temp.path(), |state| {
        let mut record = sample_record("9", IssueStatus::Pending, 1_766_000_009);
        record.project = "worker".to_string();
        state.issues.insert("9".to_string(), record);
        Ok(())
    })
    .unwrap();
}

fn settings_with_worker() -> Settings {
    let mut settings = acme_settings(Path::new("/path/to/repo"));
    settings.projects.push(ProjectMapping {
        sentry_project: "worker".to_string(),
        repo_path: "/path/to/worker".into(),
    });
    settings
}

#[gpui_kit::test]
fn the_project_filter_narrows_new_and_mine_but_not_the_count(cx: &mut TestAppContext) {
    let mut test = IssueTest::open(Settings::default(), &[IssueStatus::Pending; 12], cx);
    save_worker_issue(&test);
    test.reopen(cx);
    test.act(cx, |window, _| {
        assert_eq!(show_more_label(window).as_deref(), Some("Show more (2 left)"));
    });

    test.click("open-filters", cx);
    test.click("pick-project-web-backend", cx);
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 10);
        assert_eq!(show_more_label(window).as_deref(), Some("Show more (1 left)"));
    });
    test.click("pick-project-web-backend", cx);
    test.click("pick-project-worker", cx);
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 1);
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-9 TypeError: example 9"));
    });
    test.click("close-filters", cx);

    // Each view has its own filters.
    test.click("view-mine", cx);
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 10);
        assert!(window.try_find("remove-filter-project").is_none());
    });
    test.click("view-new", cx);
    test.act(cx, |window, _| assert_eq!(row_count(window), 1));

    test.click("later", cx);
    cx.update(|cx| assert_eq!(cx.global::<UiContext>().watch_status.pending_count, 11));
}

#[gpui_kit::test]
fn an_empty_filtered_list_names_the_filter_and_can_clear_it(cx: &mut TestAppContext) {
    let mut test = IssueTest::open(Settings::default(), &[IssueStatus::Pending], cx);
    save_worker_issue(&test);
    test.reopen(cx);
    test.click("open-filters", cx);
    test.click("pick-project-web-backend", cx);
    test.click("close-filters", cx);
    test.click("ignore", cx);
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 0);
        assert_eq!(label_of("empty-title", window), "No issues match the filters");
        assert_eq!(label_of("empty-text", window), "Project: web-backend.");
    });

    test.click("clear-filters", cx);
    test.act(cx, |window, _| {
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-9 TypeError: example 9"));
    });
}

#[gpui_kit::test]
fn filters_go_into_the_request_together_and_stay_in_their_view(cx: &mut TestAppContext) {
    let mut worker_issue = issue_of("70", Some(sample_person("Ada Example")), SentryStatus::Unresolved);
    worker_issue.project = "worker".to_string();
    let mut issues = issues_of_everyone();
    issues.push(worker_issue);
    let source = RecordingSource::over(issues);
    let test = IssueTest::open_with_sentry(settings_with_worker(), &[IssueStatus::Pending], source.clone(), cx);
    let projects = ["web-backend", "worker"];
    test.click("view-everyone", cx);
    test.click("open-filters", cx);
    test.click("pick-project-worker", cx);
    test.click("pick-assignee-Me", cx);
    let filters = IssueFilters {
        assigned_to: vec![AssigneeFilter::Me],
        ..in_project("worker")
    };
    let expected = (listing(ListingScope::Everyone, filters, &projects), None);
    assert_eq!(source.last_request(), expected);
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 1);
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-70 TypeError: example 70"));
    });
    test.click("close-filters", cx);

    test.click("view-resolved", cx);
    let unfiltered = listing(ListingScope::Resolved, IssueFilters::default(), &projects);
    assert_eq!(source.last_request(), (unfiltered, None));
    test.click("view-everyone", cx);
    assert_eq!(source.last_request(), expected);
}

#[gpui_kit::test]
fn the_search_waits_until_the_user_stops_typing(cx: &mut TestAppContext) {
    let source = RecordingSource::over(issues_of_everyone());
    let test = IssueTest::open_with_sentry(acme_settings(Path::new("/path/to/repo")), &[], source.clone(), cx);
    test.click("view-everyone", cx);
    assert_eq!(source.request_count(), 1);

    type_into("search-issues", "example 50", &test, cx);
    assert_eq!(source.request_count(), 1);
    stop_typing(cx);
    assert_eq!(source.request_count(), 2);
    assert_eq!(source.last_request().0.filters.search_text, "example 50");
    test.act(cx, |window, cx| {
        assert_eq!(row_count(window), 1);
        assert_eq!(window.find("search-issues").focused(), Some(true));
        window.input("0", cx);
    });
    stop_typing(cx);
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 0);
        assert_eq!(label_of("empty-text", window), "Search: example 500.");
        assert_eq!(window.find("search-issues").focused(), Some(true));
    });
    test.click("clear-filters", cx);
    test.act(cx, |window, _| assert_eq!(row_count(window), 3));
}

#[gpui_kit::test]
fn new_is_searched_and_sorted_without_asking_sentry(cx: &mut TestAppContext) {
    let source = RecordingSource::over(Vec::new());
    let settings = acme_settings(Path::new("/path/to/repo"));
    let test = IssueTest::open_with_sentry(settings, &[IssueStatus::Pending; 12], source.clone(), cx);
    AppState::with_state(test.temp.path(), |state| {
        for (issue_id, event_count) in [("3", 50), ("7", 900)] {
            state.issues.get_mut(issue_id).unwrap().event_count = Some(event_count);
        }
        Ok(())
    })
    .unwrap();

    // The orders by name: the longest waiting, last seen, first seen, most events.
    for _ in 0..3 {
        choose_next("sort-issues", &test, cx);
    }
    test.click("issue-3", cx);
    test.act(cx, |window, cx| window.press("up", cx));
    test.act(cx, |window, _| {
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-7 TypeError: example 7"));
    });

    type_into("search-issues", "web-1", &test, cx);
    test.act(cx, |window, cx| window.press("enter", cx));
    test.act(cx, |window, _| assert_eq!(row_count(window), 4));
    assert_eq!(source.request_count(), 0);
    cx.update(|cx| {
        let watcher = &cx.global::<UiContext>().watcher;
        assert_eq!(watcher.pending_issues().unwrap().len(), 12);
    });
}

fn own_match_source(matching_ids: &[&str]) -> Arc<RecordingSource> {
    Arc::new(RecordingSource {
        sentry: FakeIssueSource {
            issues: (1..=4).map(|number| sample_issue(&number.to_string())).collect(),
            matching_ids: Some(matching_ids.iter().map(|issue_id| issue_id.to_string()).collect()),
            ..FakeIssueSource::default()
        },
        ..RecordingSource::default()
    })
}

#[gpui_kit::test]
fn new_asks_sentry_which_issues_match_a_field_it_does_not_save(cx: &mut TestAppContext) {
    let source = own_match_source(&["2", "4"]);
    let settings = acme_settings(Path::new("/path/to/repo"));
    let test = IssueTest::open_with_sentry(settings, &[IssueStatus::Pending; 3], source.clone(), cx);
    test.click("open-filters", cx);
    type_into("filter-environment", "production", &test, cx);
    assert_eq!(source.request_count(), 0);
    test.act(cx, |window, cx| window.press("enter", cx));

    assert_eq!(source.request_count(), 1);
    let (listing, _) = source.last_request();
    assert_eq!(listing.scope, ListingScope::OwnMatches);
    assert_eq!(listing.filters.values_of(FilterField::Environment), ["production"]);
    // Issue 4 matches too, but it is not one of the saved issues.
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 1);
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-2 TypeError: example 2"));
    });

    // A check changes neither the filter nor the count, and only a new issue makes the window ask again.
    let poll = |issue_ids: &[&str], cx: &mut TestAppContext| {
        let issues = issue_ids.iter().map(|issue_id| sample_issue(issue_id)).collect();
        cx.update(|cx| cx.global_mut::<UiContext>().apply_poll(Ok(issues)));
        cx.run_until_parked();
    };
    poll(&["1", "2", "3"], cx);
    assert_eq!(source.request_count(), 1);
    poll(&["1", "2", "3", "4"], cx);
    assert_eq!(source.request_count(), 2);
    test.act(cx, |window, _| assert_eq!(row_count(window), 2));
    cx.update(|cx| assert_eq!(cx.global::<UiContext>().watch_status.pending_count, 4));

    test.click("close-filters", cx);
    test.click("remove-filter-environment", cx);
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 4);
        assert!(window.try_find("filter-chips").is_none());
    });
    assert_eq!(source.request_count(), 2);
}

fn source_with_environments(environments: &[&str]) -> Arc<RecordingSource> {
    Arc::new(RecordingSource {
        sentry: FakeIssueSource {
            issues: issues_of_everyone(),
            environments: environments.iter().map(|name| name.to_string()).collect(),
            ..FakeIssueSource::default()
        },
        ..RecordingSource::default()
    })
}

#[gpui_kit::test]
fn environments_are_picked_from_sentrys_list(cx: &mut TestAppContext) {
    let source = source_with_environments(&["staging", "production"]);
    let test = IssueTest::open_with_sentry(acme_settings(Path::new("/path/to/repo")), &[], source.clone(), cx);
    test.click("view-everyone", cx);
    assert_eq!(source.environment_requests(), 0);

    test.click("open-filters", cx);
    assert_eq!(source.environment_requests(), 1);
    test.click("pick-environment-production", cx);
    test.click("pick-environment-staging", cx);
    let (listing, _) = source.last_request();
    assert_eq!(
        listing.filters.values_of(FilterField::Environment),
        ["production", "staging"]
    );

    test.click("close-filters", cx);
    test.click("open-filters", cx);
    assert_eq!(source.environment_requests(), 1);
    test.act(cx, |window, _| {
        let staging = window.find("pick-environment-staging");
        assert_eq!(staging.selected(), Some(true));
    });
}

#[gpui_kit::test]
fn many_environments_show_the_first_ten_until_the_user_types(cx: &mut TestAppContext) {
    let names: Vec<String> = (10..30).map(|number| format!("review-{number}")).collect();
    let source = source_with_environments(&names.iter().map(String::as_str).collect::<Vec<_>>());
    let test = IssueTest::open_with_sentry(acme_settings(Path::new("/path/to/repo")), &[], source, cx);
    test.click("open-filters", cx);
    test.act(cx, |window, _| {
        assert!(window.try_find("pick-environment-review-19").is_some());
        assert!(window.try_find("pick-environment-review-20").is_none());
    });

    type_into("filter-environment", "w-27", &test, cx);
    test.act(cx, |window, _| {
        assert!(window.try_find("pick-environment-review-27").is_some());
        assert!(window.try_find("pick-environment-review-10").is_none());
    });
}

#[gpui_kit::test]
fn without_sentrys_list_an_environment_can_still_be_typed(cx: &mut TestAppContext) {
    let source = source_with_environments(&["production"]);
    let test = IssueTest::open_with_sentry(acme_settings(Path::new("/path/to/repo")), &[], source.clone(), cx);
    test.click("view-everyone", cx);
    *source.fail_with.lock().unwrap() = Some(AppError::SentryMissingScope);
    test.click("open-filters", cx);
    assert_eq!(source.environment_requests(), 1);
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 3);
        assert!(window.try_find("issue-status").is_none());
        assert!(window.try_find("filter-problem").is_none());
        assert!(window.try_find("pick-environment-production").is_none());
    });

    *source.fail_with.lock().unwrap() = None;
    type_into("filter-environment", "staging", &test, cx);
    test.act(cx, |window, cx| window.press("enter", cx));
    let (listing, _) = source.last_request();
    assert_eq!(listing.filters.values_of(FilterField::Environment), ["staging"]);
}

#[gpui_kit::test]
fn every_kind_of_filter_can_be_set_in_the_panel(cx: &mut TestAppContext) {
    let source = RecordingSource::over(issues_of_everyone());
    let test = IssueTest::open_with_sentry(acme_settings(Path::new("/path/to/repo")), &[], source.clone(), cx);
    test.click("view-everyone", cx);
    test.click("open-filters", cx);
    test.click("pick-priority-high", cx);
    test.click("pick-priority-medium", cx);
    test.click("pick-level-error", cx);
    choose_next("filter-last-seen", &test, cx);
    test.act(cx, |window, _| {
        // Badges are Bugbell's own, and Sentry does not say that it can search by users.
        assert!(window.try_find("pick-badge-Snoozed").is_none());
    });
    show_more_filters(&test, cx);
    type_into("filter-http-status", "500", &test, cx);
    test.act(cx, |window, cx| window.press("enter", cx));
    scroll_filters(-20_000., &test, cx);
    type_into("filter-tag-name", "server", &test, cx);
    type_into("filter-tag-value", "web-8", &test, cx);
    test.click("add-tag-filter", cx);
    test.act(cx, |window, _| assert!(window.try_find("filter-users").is_none()));

    let (listing, _) = source.last_request();
    let filters = listing.filters;
    assert_eq!(filters.values_of(FilterField::Priority), ["high", "medium"]);
    assert_eq!(filters.values_of(FilterField::Level), ["error"]);
    assert_eq!(filters.last_seen, Some(SeenFilter::Within(SeenPeriod::Hour)));
    assert_eq!(filters.values_of(FilterField::HttpStatus), ["500"]);
    assert_eq!(filters.tags["server"], ["web-8"]);
    test.act(cx, |window, _| {
        assert_eq!(label_of("open-filters", window), "Filters, 5 on");
        assert_eq!(
            label_of("remove-filter-priority", window),
            "Remove the filter Priority: High, Medium"
        );
    });
    test.click("clear-panel-filters", cx);
    assert_eq!(source.last_request().0, everyone(None));
}

#[gpui_kit::test]
fn a_value_sentry_cannot_search_for_is_refused_with_the_reason(cx: &mut TestAppContext) {
    let source = RecordingSource::over(issues_of_everyone());
    let test = IssueTest::open_with_sentry(acme_settings(Path::new("/path/to/repo")), &[], source.clone(), cx);
    test.click("view-everyone", cx);
    test.click("open-filters", cx);
    type_into("filter-environment", "production\\", &test, cx);
    test.act(cx, |window, cx| window.press("enter", cx));
    test.act(cx, |window, _| {
        assert!(label_of("filter-problem", window).contains("backslash"));
        assert!(window.try_find("filter-chips").is_none());
    });
    assert_eq!(source.request_count(), 1);
}

#[gpui_kit::test]
fn escape_closes_the_filter_panel_and_then_the_window(cx: &mut TestAppContext) {
    let test = IssueTest::open(Settings::default(), &[IssueStatus::Pending], cx);
    test.click("open-filters", cx);
    test.act(cx, |window, cx| {
        window.click("filter-environment", cx);
        window.press("escape", cx);
    });
    test.act(cx, |window, cx| {
        assert!(window.try_find("filter-panel").is_none());
        assert_eq!(window.find("open-filters").focused(), Some(true));
        window.press("escape", cx);
    });
    assert!(cx.windows().is_empty());
}

#[gpui_kit::test]
fn a_refused_search_keeps_the_filters_and_leads_to_them(cx: &mut TestAppContext) {
    let source = RecordingSource::over(issues_of_everyone());
    let test = IssueTest::open_with_sentry(acme_settings(Path::new("/path/to/repo")), &[], source.clone(), cx);
    test.click("view-everyone", cx);
    test.click("open-filters", cx);
    *source.fail_with.lock().unwrap() = Some(AppError::SentryQueryRefused {
        reason: "Invalid priority".to_string(),
    });
    test.click("pick-priority-low", cx);
    test.click("close-filters", cx);
    test.act(cx, |window, _| {
        assert_eq!(label_of("empty-title", window), "Sentry did not accept the filters");
        let text = label_of("empty-text", window);
        assert!(
            text.contains("Invalid priority") && text.contains("Priority: Low"),
            "{text}"
        );
        assert!(window.try_find("remove-filter-priority").is_some());
    });
    test.click("change-filters", cx);
    test.act(cx, |window, _| assert!(window.try_find("filter-panel").is_some()));
}

#[gpui_kit::test]
fn a_late_answer_after_the_filter_changed_is_dropped(cx: &mut TestAppContext) {
    let source = RecordingSource::over(issues_of_everyone());
    let test = IssueTest::open_with_sentry(acme_settings(Path::new("/path/to/repo")), &[], source.clone(), cx);
    test.click("view-everyone", cx);
    test.click("open-filters", cx);
    test.act(cx, |window, cx| {
        window.click("pick-assignee-Me", cx);
        window.click("pick-assignee-Me", cx);
        window.click("pick-assignee-Unassigned", cx);
    });
    assert_eq!(source.request_count(), 4);
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 1);
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-51 TypeError: example 51"));
    });
}

#[gpui_kit::test]
fn the_views_are_remembered_without_other_people(cx: &mut TestAppContext) {
    let source = RecordingSource::over(issues_of_everyone());
    let mut test = IssueTest::open_with_sentry(
        acme_settings(Path::new("/path/to/repo")),
        &[IssueStatus::Pending, IssueStatus::Snoozed],
        source.clone(),
        cx,
    );
    test.click("open-filters", cx);
    test.click("pick-level-fatal", cx);
    test.click("close-filters", cx);
    choose_next("sort-issues", &test, cx);
    test.click("view-everyone", cx);
    test.click("open-filters", cx);
    test.click("pick-assignee-Me", cx);
    test.click("pick-assignee-robin.vale@example.com", cx);
    type_into("search-issues", "secret words", &test, cx);
    test.reopen(cx);

    let settings = Settings::load(test.temp.path()).unwrap();
    let everyone_choices = settings.issue_views.choices(IssueView::Everyone);
    assert_eq!(everyone_choices.filters.assigned_to, [AssigneeFilter::Me]);
    assert_eq!(settings.issue_views.choices(IssueView::New).sort, IssueSort::LastSeen);
    let settings_text = fs::read_to_string(test.temp.path().join("settings.json")).unwrap();
    assert!(
        !settings_text.contains("obin") && !settings_text.contains("secret"),
        "{settings_text}"
    );

    // The window opens with the filter on and says so.
    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 0);
        assert_eq!(label_of("empty-text", window), "Level: Fatal.");
        assert_eq!(label_of("open-filters", window), "Filters, 1 on");
    });
    test.click("clear-all-filters", cx);
    test.act(cx, |window, _| assert_eq!(row_count(window), 1));
}

fn open_two_issues(source: &Arc<RecordingSource>, cx: &mut TestAppContext) -> IssueTest {
    let settings = acme_settings(Path::new("/path/to/repo"));
    IssueTest::open_with_sentry(settings, &[IssueStatus::Pending; 2], source.clone(), cx)
}

#[gpui_kit::test]
fn the_latest_event_is_loaded_once_and_only_for_a_template_that_uses_it(cx: &mut TestAppContext) {
    let source = RecordingSource::with_events(Vec::new(), &[("1", preview_event()), ("2", preview_event())]);
    let test = open_two_issues(&source, cx);
    test.click("issue-2", cx);
    test.click("issue-1", cx);
    test.use_template("{short_id} {issue_id} {priority}", cx);
    assert!(source.event_requests().is_empty());

    test.use_template("{short_id}: {environment}", cx);
    test.act(cx, |window, _| {
        assert_eq!(prompt(window), "WEB-1: production");
        assert_eq!(label_of("prompt-hint", window), "You can edit the prompt first.");
    });
    test.click("issue-2", cx);
    test.click("issue-1", cx);
    test.act(cx, |window, _| assert_eq!(prompt(window), "WEB-1: production"));
    assert_eq!(source.event_requests(), ["1", "2"]);

    let state_text = fs::read_to_string(test.temp.path().join("state.json")).unwrap();
    assert!(!state_text.contains("production"), "{state_text}");
}

#[gpui_kit::test]
fn a_late_event_never_overwrites_an_edited_prompt(cx: &mut TestAppContext) {
    let source = RecordingSource::with_events(Vec::new(), &[("1", preview_event()), ("2", preview_event())]);
    let test = open_two_issues(&source, cx);
    test.use_template("{short_id}: {environment}", cx);

    test.act(cx, |window, cx| {
        window.click("issue-2", cx);
        window.render_frame(cx);
        assert_eq!(label_of("prompt-hint", window), "Loading event details...");
        assert_eq!(prompt(window), "WEB-2: (environment not loaded from Sentry)");
        replace_prompt("My own words", window, cx);
    });

    assert_eq!(source.event_requests(), ["1", "2"]);
    test.act(cx, |window, _| {
        assert_eq!(prompt(window), "My own words");
        assert_eq!(label_of("prompt-hint", window), "You can edit the prompt first.");
        assert!(
            status_text(window).contains("edited prompt stays"),
            "{}",
            status_text(window)
        );
    });
}

fn check_failed_event(error: AppError, reason: &str, cx: &mut TestAppContext) {
    let repo_folder = TempDir::new("issue-window-repo");
    let source = RecordingSource::with_events(Vec::new(), &[]);
    *source.fail_with.lock().unwrap() = Some(error);
    let settings = acme_settings(repo_folder.path());
    let test = IssueTest::open_with_sentry(settings, &[IssueStatus::Pending], source.clone(), cx);
    test.use_template("{short_id}: {stacktrace}", cx);
    test.act(cx, |window, _| {
        assert!(status_text(window).contains(reason), "{}", status_text(window));
        assert_eq!(prompt(window), "WEB-1: (stack trace not loaded from Sentry)");
    });
    test.click("start-in-terminal", cx);
    assert_eq!(test.launcher.launches.lock().unwrap().len(), 1);
}

#[gpui_kit::test]
fn a_rejected_token_says_so_and_blocks_no_start_button(cx: &mut TestAppContext) {
    check_failed_event(AppError::SentryTokenRejected, "401", cx);
}

#[gpui_kit::test]
fn an_issue_without_events_says_so_and_blocks_no_start_button(cx: &mut TestAppContext) {
    check_failed_event(AppError::SentryNoEvent, "404", cx);
}

#[gpui_kit::test]
fn a_network_error_is_shown_and_blocks_no_start_button(cx: &mut TestAppContext) {
    let error = AppError::SentryNetwork {
        message: "offline".to_string(),
    };
    check_failed_event(error, "offline", cx);
}

/// Issue 1 as Sentry has it after somebody worked on it.
fn changed_issue() -> Issue {
    Issue {
        title: "TypeError: new title".to_string(),
        priority: Some(Priority::High),
        count: Some(1_500),
        ..issue_of("1", Some(sample_person("Robin Vale")), SentryStatus::Resolved)
    }
}

#[gpui_kit::test]
fn refresh_updates_the_issue_on_screen_and_nothing_else(cx: &mut TestAppContext) {
    let source = RecordingSource::with_events(vec![changed_issue()], &[]);
    let test = open_two_issues(&source, cx);
    test.use_template("{title}: {events} events", cx);
    test.act(cx, |window, _| {
        assert!(window.try_find("refreshed-at").is_none());
        assert!(window.try_find("priority").is_none());
    });

    test.click("refresh-issue", cx);

    assert_eq!(source.issue_requests(), ["1"]);
    assert!(source.event_requests().is_empty());
    assert_eq!(source.request_count(), 0);
    test.act(cx, |window, _| {
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-1 TypeError: new title"));
        assert_eq!(label_of("sentry-status", window), "Resolved in Sentry");
        assert_eq!(label_of("assigned-to", window), "Assigned to Robin Vale");
        assert_eq!(label_of("priority", window), "High priority");
        assert_eq!(label_of("priority-1", window), "High priority");
        assert!(label_of("refreshed-at", window).starts_with("Refreshed "));
        assert_eq!(prompt(window), "TypeError: new title: 1500 events");
        assert_eq!(status_text(window), "WEB-1 is now resolved in Sentry.");
        assert_eq!(row_count(window), 2);
    });
    let state = AppState::load(test.temp.path()).unwrap();
    assert_eq!(state.issues["1"].title, "TypeError: new title");
    assert_eq!(state.issues["1"].status, IssueStatus::Pending);
    assert_eq!(
        state.issues["2"],
        sample_record("2", IssueStatus::Pending, 1_766_000_002)
    );
    cx.update(|cx| assert_eq!(cx.global::<UiContext>().watch_status.pending_count, 0));
}

#[gpui_kit::test]
fn refresh_keeps_an_edited_prompt_and_runs_once_at_a_time(cx: &mut TestAppContext) {
    let source = RecordingSource::with_events(vec![changed_issue()], &[("1", preview_event())]);
    let test = open_two_issues(&source, cx);
    test.use_template("{title}: {environment}", cx);
    assert_eq!(source.event_requests(), ["1"]);

    test.act(cx, |window, cx| {
        replace_prompt("My own words", window, cx);
        window.click("refresh-issue", cx);
        window.render_frame(cx);
        window.click("refresh-issue", cx);
    });

    assert_eq!(source.issue_requests(), ["1"]);
    assert_eq!(source.event_requests(), ["1", "1"]);
    test.act(cx, |window, _| {
        assert_eq!(prompt(window), "My own words");
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-1 TypeError: new title"));
    });
}

#[gpui_kit::test]
fn a_failed_refresh_says_why_and_keeps_the_old_values(cx: &mut TestAppContext) {
    let source = RecordingSource::with_events(Vec::new(), &[]);
    let test = open_two_issues(&source, cx);
    let saved_before = fs::read_to_string(test.temp.path().join("state.json")).unwrap();
    for (error, reason) in [
        (None, "it was deleted"),
        (Some(AppError::SentryMissingScope), "403"),
        (
            Some(AppError::SentryNetwork {
                message: "offline".to_string(),
            }),
            "offline",
        ),
    ] {
        *source.fail_with.lock().unwrap() = error;
        test.click("refresh-issue", cx);
        test.act(cx, |window, _| {
            assert!(status_text(window).contains(reason), "{}", status_text(window));
            assert_eq!(shown_issue(window).as_deref(), Some("WEB-1 TypeError: example 1"));
            assert!(window.try_find("refreshed-at").is_none());
        });
    }
    assert_eq!(
        fs::read_to_string(test.temp.path().join("state.json")).unwrap(),
        saved_before
    );
}

#[gpui_kit::test]
fn refresh_works_for_someone_elses_issue_and_saves_nothing_of_it(cx: &mut TestAppContext) {
    let source = RecordingSource::over(issues_of_everyone());
    let test = open_two_issues(&source, cx);
    test.click("view-everyone", cx);
    test.click("issue-50", cx);
    let saved_before = fs::read_to_string(test.temp.path().join("state.json")).unwrap();

    test.click("refresh-issue", cx);

    assert_eq!(source.issue_requests(), ["50"]);
    assert_eq!(source.request_count(), 1);
    test.act(cx, |window, _| {
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-50 TypeError: example 50"));
        assert_eq!(label_of("priority-50", window), "Medium priority");
        assert!(window.try_find("refreshed-at").is_some());
    });
    assert_eq!(
        fs::read_to_string(test.temp.path().join("state.json")).unwrap(),
        saved_before
    );
}

#[gpui_kit::test]
fn an_issue_a_check_took_off_the_list_can_still_be_refreshed(cx: &mut TestAppContext) {
    let source = RecordingSource::with_events(vec![changed_issue()], &[]);
    let test = open_two_issues(&source, cx);
    test.use_template("{title}", cx);
    cx.update(|cx| cx.global_mut::<UiContext>().apply_poll(Ok(vec![sample_issue("2")])));
    cx.run_until_parked();

    test.click("refresh-issue", cx);

    test.act(cx, |window, _| {
        assert_eq!(row_count(window), 1);
        assert_eq!(label_of("sentry-status", window), "Resolved in Sentry");
        assert_eq!(prompt(window), "TypeError: new title");
        assert!(window.try_find("later").is_none());
    });
    let state = AppState::load(test.temp.path()).unwrap();
    assert_eq!(state.issues.keys().collect::<Vec<_>>(), ["2"]);
}

#[gpui_kit::test]
fn open_replay_opens_the_replay_of_the_latest_event_on_the_users_site(cx: &mut TestAppContext) {
    let malformed = Event {
        replay_id: Some("../../evil".to_string()),
        ..preview_event()
    };
    let source = RecordingSource::with_events(Vec::new(), &[("1", preview_event()), ("2", malformed)]);
    let test = open_two_issues(&source, cx);
    assert!(source.event_requests().is_empty());

    test.click("open-replay", cx);
    test.click("open-replay", cx);
    let replay_link = "https://acme.sentry.example/explore/replays/a81d5c3e9f604b72a1c4e6d80b3f2975/";
    assert_eq!(test.opened_links(), [replay_link, replay_link]);
    assert_eq!(source.event_requests(), ["1"]);

    test.click("issue-2", cx);
    test.click("open-replay", cx);
    assert_eq!(test.opened_links().len(), 2);
    test.act(cx, |window, _| {
        assert_eq!(status_text(window), "No replay for the latest event.");
    });
}

#[gpui_kit::test]
fn a_replay_does_not_open_after_the_user_moved_on(cx: &mut TestAppContext) {
    let source = RecordingSource::with_events(Vec::new(), &[("1", preview_event())]);
    let test = open_two_issues(&source, cx);

    test.act(cx, |window, cx| {
        window.click("open-replay", cx);
        window.render_frame(cx);
        window.click("issue-2", cx);
    });

    assert_eq!(source.event_requests(), ["1"]);
    assert!(test.opened_links().is_empty());

    *source.fail_with.lock().unwrap() = Some(AppError::SentryMissingScope);
    test.click("open-replay", cx);
    test.act(cx, |window, _| {
        assert!(status_text(window).contains("403"), "{}", status_text(window));
    });
}
