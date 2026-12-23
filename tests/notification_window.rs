//! What the Issue window shows after a click on a notification, and its marks, history line and Copy summary.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use app::actions::filter_issues::{FilterField, IssueFilters, IssueView};
use app::config::quiet_hours::{QuietHours, TimeOfDay};
use app::config::settings::{OpenClaudeIn, ProjectMapping, Settings};
use app::models::history::StartedSession;
use app::models::issue::{AppState, IssueRecord, IssueStatus, Priority, Substatus};
use app::services::notifier::NotificationTarget;
use app::support::action::Action;
use app::testing::{FakeIssueSource, FakeLoginItem, FakeSecretStore, TempDir, sample_issue, sample_record, ui_context};
use app::ui::{UiContext, install, unix_now, windows};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{AnyWindowHandle, App, AppContext as _, Role, TestAppContext, Window};

struct NotificationTest {
    temp: TempDir,
}

impl NotificationTest {
    /// Issues 1, 2, 3 and so on with these statuses, and no window yet.
    fn new(statuses: &[IssueStatus], cx: &mut TestAppContext) -> NotificationTest {
        NotificationTest::with_settings(statuses, Settings::default(), cx)
    }

    fn with_settings(statuses: &[IssueStatus], settings: Settings, cx: &mut TestAppContext) -> NotificationTest {
        NotificationTest::with_source(statuses, settings, FakeIssueSource::default(), cx)
    }

    fn with_source(
        statuses: &[IssueStatus],
        settings: Settings,
        issue_source: FakeIssueSource,
        cx: &mut TestAppContext,
    ) -> NotificationTest {
        let temp = TempDir::new("notification-window");
        let issues = statuses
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
        .save(temp.path())
        .unwrap();
        let (context, _) = ui_context(
            temp.path(),
            settings,
            issue_source,
            Arc::new(FakeSecretStore {
                token: Mutex::new(Some("test-token".to_string())),
            }),
            Arc::new(FakeLoginItem::default()),
        );
        cx.update(|cx| install(context, cx));
        NotificationTest { temp }
    }

    fn click_notification(&self, target: NotificationTarget, cx: &mut TestAppContext) {
        cx.update(|cx| windows::issues::open_from_notification(target, cx));
        cx.run_until_parked();
    }

    fn click_issue(&self, issue_id: &str, cx: &mut TestAppContext) {
        self.click_notification(NotificationTarget::Issue(issue_id.to_string()), cx);
    }

    fn open_window(&self, cx: &mut TestAppContext) {
        cx.update(windows::issues::open);
        cx.run_until_parked();
    }

    fn change_record(&self, issue_id: &str, change: impl FnOnce(&mut IssueRecord)) {
        AppState::with_state(self.temp.path(), |state| {
            change(state.issues.get_mut(issue_id).unwrap());
            Ok(())
        })
        .unwrap();
    }

    fn add_session(&self, issue_id: &str, template: &str, days_ago: i64) {
        AppState::with_state(self.temp.path(), |state| {
            let session = StartedSession {
                started_at: unix_now() - days_ago * 24 * 60 * 60,
                template: template.to_string(),
                opened_in: OpenClaudeIn::Terminal,
            };
            state.history.add(issue_id, session);
            Ok(())
        })
        .unwrap();
    }
}

fn act<T>(cx: &mut TestAppContext, action: impl FnOnce(&mut Window, &mut App) -> T) -> T {
    let window: AnyWindowHandle = cx.windows()[0];
    let result = cx
        .update_window(window, |_, window, cx| {
            window.render_frame(cx);
            action(window, cx)
        })
        .expect("the Issue window is open");
    cx.run_until_parked();
    result
}

fn click(element_id: &'static str, cx: &mut TestAppContext) {
    act(cx, |window, cx| window.click(element_id, cx));
}

fn shown_issue(window: &Window) -> Option<String> {
    window
        .find_all_by_role(Role::ListBoxOption)
        .into_iter()
        .find(|row| row.selected() == Some(true))
        .and_then(|row| row.label().map(str::to_string))
}

fn is_in_view(view_button: &'static str, window: &Window) -> bool {
    window.find(view_button).selected() == Some(true)
}

fn label_of(element_id: &'static str, window: &Window) -> Option<String> {
    let element = window.try_find(element_id)?;
    element.label().map(str::to_string)
}

#[gpui_kit::test]
fn a_click_opens_the_window_on_the_issue_even_beyond_the_first_page(cx: &mut TestAppContext) {
    let test = NotificationTest::new(&[IssueStatus::Pending; 25], cx);
    assert!(cx.windows().is_empty());

    test.click_issue("17", cx);

    assert_eq!(cx.windows().len(), 1);
    act(cx, |window, _| {
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-17 TypeError: example 17"));
        assert!(is_in_view("view-new", window));
        assert_eq!(window.find_all_by_role(Role::ListBoxOption).len(), 17);
    });
}

#[gpui_kit::test]
fn a_click_goes_to_the_issue_in_a_window_that_is_already_open(cx: &mut TestAppContext) {
    let test = NotificationTest::new(&[IssueStatus::Pending; 3], cx);
    test.open_window(cx);
    click("view-mine", cx);

    test.click_issue("2", cx);

    assert_eq!(cx.windows().len(), 1);
    act(cx, |window, _| {
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-2 TypeError: example 2"));
    });
}

#[gpui_kit::test]
fn a_click_on_the_issue_on_screen_keeps_what_the_user_typed(cx: &mut TestAppContext) {
    let test = NotificationTest::new(&[IssueStatus::Pending; 3], cx);
    test.open_window(cx);
    act(cx, |window, cx| {
        window.click("note", cx);
        window.input("My note", cx);
    });

    test.click_issue("1", cx);

    act(cx, |window, _| assert_eq!(window.find("note").value(), Some("My note")));
}

#[gpui_kit::test]
fn an_issue_that_is_no_longer_new_is_shown_among_all_of_the_users(cx: &mut TestAppContext) {
    let test = NotificationTest::new(&[IssueStatus::Pending, IssueStatus::Opened], cx);

    test.click_issue("2", cx);

    act(cx, |window, _| {
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-2 TypeError: example 2"));
        assert!(is_in_view("view-mine", window));
    });
}

#[gpui_kit::test]
fn an_issue_that_is_gone_leads_to_the_new_ones_and_says_so(cx: &mut TestAppContext) {
    let test = NotificationTest::new(&[IssueStatus::Pending; 2], cx);

    test.click_issue("99", cx);

    act(cx, |window, _| {
        assert!(is_in_view("view-new", window));
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-1 TypeError: example 1"));
        let status = label_of("issue-status", window).unwrap();
        assert!(status.contains("no longer on your list"), "{status}");
    });
}

#[gpui_kit::test]
fn a_notification_about_several_issues_opens_the_new_ones(cx: &mut TestAppContext) {
    let test = NotificationTest::new(&[IssueStatus::Pending, IssueStatus::Seen], cx);
    test.open_window(cx);
    click("view-mine", cx);

    test.click_notification(NotificationTarget::NewIssues, cx);

    act(cx, |window, _| {
        assert!(is_in_view("view-new", window));
        assert_eq!(label_of("issue-status", window), None);
    });
    cx.update(|cx| assert_eq!(cx.global::<UiContext>().clicked_notification, None));
}

#[gpui_kit::test]
fn a_check_never_opens_a_window(cx: &mut TestAppContext) {
    let _test = NotificationTest::new(&[IssueStatus::Pending], cx);

    cx.update(|cx| {
        cx.global_mut::<UiContext>()
            .apply_poll(Ok(vec![sample_issue("1"), sample_issue("2")]));
    });
    cx.run_until_parked();

    assert!(cx.windows().is_empty());
}

#[gpui_kit::test]
fn quiet_hours_show_in_the_status_and_a_pause_keeps_what_is_held(cx: &mut TestAppContext) {
    // Quiet but for one minute a day, so it is quiet whenever the tests run, except then.
    let quiet_hours = |is_on: bool| QuietHours {
        is_on,
        from: TimeOfDay::parse("00:01").unwrap(),
        to: TimeOfDay::parse("00:00").unwrap(),
    };
    let settings = Settings {
        quiet_hours: quiet_hours(true),
        ..Settings::default()
    };
    let test = NotificationTest::with_settings(&[IssueStatus::Seen], settings, cx);
    let held_issues = || AppState::load(test.temp.path()).unwrap().held_issues.len();
    cx.update(|cx| {
        let context = cx.global_mut::<UiContext>();
        context.apply_poll(Ok(vec![sample_issue("1"), sample_issue("2")]));
        assert_eq!(context.watch_status.status_line(), "Quiet until 00:00");
        assert_eq!(context.watch_status.pending_count, 1);
        assert_eq!(held_issues(), 1);

        context.toggle_pause();
        context.watcher.update_settings(Settings {
            quiet_hours: quiet_hours(false),
            ..Settings::default()
        });
        let now = unix_now();
        assert!(context.has_new_quiet_time(now));
        context.follow_quiet_hours(now);
        assert!(!context.has_new_quiet_time(now));
        assert_eq!(held_issues(), 1);

        context.toggle_pause();
        context.follow_quiet_hours(now);
        assert_eq!(held_issues(), 0);
        assert_eq!(context.watch_status.status_line(), "Watching, 1 new");
    });
}

#[gpui_kit::test]
fn an_issue_that_came_back_or_gets_worse_is_marked(cx: &mut TestAppContext) {
    let test = NotificationTest::new(&[IssueStatus::Pending; 3], cx);
    test.change_record("1", |record| record.substatus = Some(Substatus::Regressed));
    test.change_record("2", |record| record.substatus = Some(Substatus::Escalating));
    test.change_record("3", |record| record.substatus = Some(Substatus::Ongoing));
    test.open_window(cx);

    act(cx, |window, _| {
        assert_eq!(label_of("substatus", window).as_deref(), Some("This issue came back"));
        assert_eq!(label_of("substatus-1", window).as_deref(), Some("WEB-1 came back"));
        assert_eq!(
            label_of("substatus-2", window).as_deref(),
            Some("WEB-2 is getting worse")
        );
        assert_eq!(label_of("substatus-3", window), None);
    });
    click("issue-3", cx);
    act(cx, |window, _| assert_eq!(label_of("substatus", window), None));
}

#[gpui_kit::test]
fn the_history_shows_the_last_start_and_unfolds_the_others(cx: &mut TestAppContext) {
    let test = NotificationTest::new(&[IssueStatus::Pending; 3], cx);
    test.add_session("1", "Investigate and plan", 5);
    test.add_session("1", "Fix it", 2);
    test.add_session("2", "Fix it", 3);
    test.open_window(cx);

    act(cx, |window, _| {
        assert_eq!(
            label_of("latest-session", window).as_deref(),
            Some("Fix it, 2 days ago, terminal")
        );
        assert_eq!(
            label_of("earlier-sessions", window).as_deref(),
            Some("1 earlier session")
        );
        assert!(window.try_find(("earlier-session", 0_usize)).is_none());
    });
    click("earlier-sessions", cx);
    act(cx, |window, _| {
        let earlier_session = window.find(("earlier-session", 0_usize));
        assert_eq!(
            earlier_session.label(),
            Some("Investigate and plan, 5 days ago, terminal")
        );
    });

    click("issue-2", cx);
    act(cx, |window, _| {
        assert_eq!(
            label_of("latest-session", window).as_deref(),
            Some("Fix it, 3 days ago, terminal")
        );
        assert!(window.try_find("earlier-sessions").is_none());
    });
    click("issue-3", cx);
    act(cx, |window, _| assert!(window.try_find("latest-session").is_none()));
}

#[gpui_kit::test]
fn starting_claude_adds_to_the_history_at_once(cx: &mut TestAppContext) {
    let repo_folder = TempDir::new("notification-window-repo");
    let settings = Settings {
        projects: vec![ProjectMapping {
            sentry_project: "web-backend".to_string(),
            repo_path: repo_folder.path().to_path_buf(),
        }],
        ..Settings::default()
    };
    let _test = NotificationTest::with_settings(&[IssueStatus::Seen], settings, cx);
    cx.update(windows::issues::open);
    cx.run_until_parked();
    click("view-mine", cx);

    click("open-in-claude-desktop", cx);

    act(cx, |window, _| {
        assert_eq!(
            label_of("latest-session", window).as_deref(),
            Some("Verify it's real, just now, Claude Desktop")
        );
    });
}

#[gpui_kit::test]
fn copy_summary_puts_the_text_on_the_clipboard_and_changes_nothing(cx: &mut TestAppContext) {
    let test = NotificationTest::new(&[IssueStatus::Pending], cx);
    test.change_record("1", |record| {
        record.priority = Some(Priority::High);
        record.user_count = Some(12);
    });
    let state_before = saved_state(test.temp.path());
    test.open_window(cx);

    click("copy-summary", cx);

    let copied = cx.read_from_clipboard().and_then(|item| item.text()).unwrap();
    assert_eq!(
        copied,
        "WEB-1 TypeError: example 1\nweb-backend, high priority, 12 users\nhttps://acme.sentry.example/issues/1/"
    );
    act(cx, |window, _| {
        assert_eq!(label_of("issue-status", window).as_deref(), Some("Summary copied."));
    });
    assert_eq!(saved_state(test.temp.path()), state_before);
}

#[gpui_kit::test]
fn a_snoozed_issue_from_a_notification_can_still_be_opened(cx: &mut TestAppContext) {
    let test = NotificationTest::new(&[IssueStatus::Pending; 2], cx);
    AppState::with_state(test.temp.path(), |state| state.mark("1", Action::Later, unix_now(), 30)).unwrap();

    test.click_issue("1", cx);

    act(cx, |window, _| {
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-1 TypeError: example 1"));
        assert!(is_in_view("view-mine", window));
    });
}

fn saved_state(folder: &Path) -> String {
    fs::read_to_string(folder.join("state.json")).unwrap()
}

fn prompt(window: &Window) -> String {
    window.find_by_label("Prompt").value().unwrap_or_default().to_string()
}

fn settings_with_new_filters(filters: IssueFilters) -> Settings {
    let mut settings = Settings {
        org_slug: "acme".to_string(),
        projects: vec![ProjectMapping {
            sentry_project: "web-backend".to_string(),
            repo_path: "/path/to/repo".into(),
        }],
        ..Settings::default()
    };
    settings.issue_views.choices_mut(IssueView::New).filters = filters;
    settings
}

/// Closes the window, which saves the filters, and checks that they are the ones from before.
fn assert_filters_survive(settings: &Settings, cx: &mut TestAppContext) {
    act(cx, |window, _| window.remove_window());
    assert!(cx.windows().is_empty());
    cx.update(|cx| assert_eq!(cx.global::<UiContext>().watcher.settings(), settings));
}

#[gpui_kit::test]
fn an_issue_hidden_by_a_saved_filter_is_shown_and_the_filter_survives(cx: &mut TestAppContext) {
    let mut filters = IssueFilters::default();
    filters.toggle_value(FilterField::Priority, "high");
    let settings = settings_with_new_filters(filters);
    let test = NotificationTest::with_settings(&[IssueStatus::Pending; 3], settings.clone(), cx);
    test.change_record("1", |record| record.priority = Some(Priority::High));

    test.click_issue("2", cx);

    act(cx, |window, _| {
        assert!(prompt(window).contains("WEB-2"), "{}", prompt(window));
        assert_eq!(window.find_all_by_role(Role::ListBoxOption).len(), 1);
        assert_eq!(shown_issue(window), None);
        assert!(window.try_find("filter-chips").is_some());
        assert_eq!(
            label_of("issue-status", window).as_deref(),
            Some("Your search or filters hide this issue in the list.")
        );
    });

    // One the filter lets through is shown with its row.
    test.click_issue("1", cx);
    act(cx, |window, _| {
        assert_eq!(shown_issue(window).as_deref(), Some("WEB-1 TypeError: example 1"));
        assert_eq!(label_of("issue-status", window), None);
    });
    assert_filters_survive(&settings, cx);
}

#[gpui_kit::test]
fn an_issue_is_shown_while_sentry_still_answers_the_filter(cx: &mut TestAppContext) {
    let settings = settings_with_new_filters(IssueFilters {
        is_handled: Some(false),
        ..IssueFilters::default()
    });
    let issue_source = FakeIssueSource {
        issues: vec![sample_issue("1"), sample_issue("2"), sample_issue("3")],
        matching_ids: Some(vec!["1".to_string(), "2".to_string()]),
        ..FakeIssueSource::default()
    };
    let test = NotificationTest::with_source(&[IssueStatus::Pending; 3], settings.clone(), issue_source, cx);
    test.open_window(cx);

    for (issue_id, has_row) in [("2", true), ("3", false)] {
        click("view-mine", cx);
        click("issue-1", cx);
        cx.update(|cx| {
            windows::issues::open_from_notification(NotificationTarget::Issue(issue_id.to_string()), cx);
        });
        let window = cx.windows()[0];
        // Nothing has been answered yet: the test decides when the other tasks run.
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert!(is_in_view("view-new", window));
            assert!(window.find_all_by_role(Role::ListBoxOption).is_empty());
            assert!(
                prompt(window).contains(&format!("WEB-{issue_id}")),
                "{}",
                prompt(window)
            );
            assert_eq!(label_of("issue-status", window), None);
        })
        .unwrap();
        cx.run_until_parked();

        act(cx, |window, _| {
            assert_eq!(window.find_all_by_role(Role::ListBoxOption).len(), 2);
            assert!(
                prompt(window).contains(&format!("WEB-{issue_id}")),
                "{}",
                prompt(window)
            );
            assert_eq!(shown_issue(window).is_some(), has_row);
        });
    }
    assert_filters_survive(&settings, cx);
}
