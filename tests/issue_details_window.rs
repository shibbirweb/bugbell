use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use app::actions::load_issue_details::{DetailAnswer, DetailPart, DetailQuery, EventChoice};
use app::config::settings::{ProjectMapping, Settings};
use app::models::event_details::EventDetails;
use app::models::issue::{AppState, IssueStatus};
use app::services::sentry_details_json::{parse_event_details, parse_issue_details};
use app::support::errors::AppError;
use app::testing::{
    FakeDetailsSource, FakeIssueSource, FakeLauncher, FakeLoginItem, FakeSecretStore, TempDir, sample_issue,
    sample_record, ui_context,
};
use app::ui::{install, windows};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{AnyWindowHandle, App, AppContext as _, Role, ScrollDelta, TestAppContext, Window, point, px};

const DETAILS_KEY: &str = if cfg!(target_os = "macos") { "cmd-2" } else { "ctrl-2" };
const PROMPT_KEY: &str = if cfg!(target_os = "macos") { "cmd-1" } else { "ctrl-1" };
const SELECT_ALL: &str = if cfg!(target_os = "macos") { "cmd-a" } else { "ctrl-a" };

struct DetailsTest {
    temp: TempDir,
    details_source: Arc<FakeDetailsSource>,
    launcher: Arc<FakeLauncher>,
    window: AnyWindowHandle,
}

impl DetailsTest {
    /// Opens the Issue window with issues 1 and 2. Sentry has the full details of issue 1.
    fn open(repo_path: &Path, cx: &mut TestAppContext) -> DetailsTest {
        let temp = TempDir::new("issue-details");
        let records = [("1", 1_766_000_001), ("2", 1_766_000_002)];
        AppState {
            baselined: true,
            issues: records
                .into_iter()
                .map(|(issue_id, first_seen)| {
                    let record = sample_record(issue_id, IssueStatus::Pending, first_seen);
                    (issue_id.to_string(), record)
                })
                .collect(),
            ..AppState::default()
        }
        .save(temp.path())
        .unwrap();
        let settings = Settings {
            org_slug: "acme".to_string(),
            projects: vec![ProjectMapping {
                sentry_project: "web-backend".to_string(),
                repo_path: repo_path.to_path_buf(),
            }],
            ..Settings::default()
        };
        let details_source = Arc::new(FakeDetailsSource::default());
        let issue = parse_issue_details(include_str!("fixtures/issue_details/issue.json")).unwrap();
        details_source.answer("1", DetailQuery::Issue, Ok(DetailAnswer::Issue(Box::new(issue))));
        details_source.answer("1", latest(), event_answer(full_event()));
        let launcher = Arc::new(FakeLauncher::default());
        let issue_source = FakeIssueSource {
            issues: vec![sample_issue("1"), sample_issue("2")],
            ..FakeIssueSource::default()
        };
        let secret_store = Arc::new(FakeSecretStore {
            token: Mutex::new(Some("test-token".to_string())),
        });
        let login_item = Arc::new(FakeLoginItem::default());
        let (mut context, _) = ui_context(temp.path(), settings.clone(), issue_source, secret_store, login_item);
        context.details_source = details_source.clone();
        context.services.launcher = launcher.clone();
        context.watcher =
            app::services::watcher::Watcher::new(temp.path().to_path_buf(), settings, context.services.clone());
        cx.update(|cx| {
            install(context, cx);
            windows::issues::open(cx);
        });
        cx.run_until_parked();
        let window = cx.windows()[0];
        DetailsTest {
            temp,
            details_source,
            launcher,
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

    fn shows(&self, text: &str, cx: &mut TestAppContext) -> bool {
        let mut is_shown = false;
        self.act(cx, |window, _| {
            is_shown = texts(window).iter().any(|shown| shown.contains(text))
        });
        is_shown
    }

    fn request_count(&self) -> usize {
        self.details_source.requested().len()
    }
}

fn latest() -> DetailQuery {
    DetailQuery::Event(EventChoice::Latest)
}

fn full_event() -> EventDetails {
    parse_event_details(include_str!("fixtures/issue_details/event.json")).unwrap()
}

fn event_answer(event: EventDetails) -> Result<DetailAnswer, AppError> {
    Ok(DetailAnswer::Event(Box::new(event)))
}

/// An event with only an id, a message and its neighbours.
fn small_event(event_id: &str, older_id: Option<&str>, newer_id: Option<&str>) -> EventDetails {
    EventDetails {
        id: Some(event_id.into()),
        previous_event_id: older_id.map(str::to_string),
        next_event_id: newer_id.map(str::to_string),
        message: Some(format!("message of {event_id}").into()),
        ..EventDetails::default()
    }
}

/// The texts that can be selected. Their labels carry the text as their value.
fn texts(window: &Window) -> Vec<String> {
    let labels = window.find_all_by_role(Role::Label).into_iter();
    labels.filter_map(|label| label.value().map(str::to_string)).collect()
}

fn prompt(window: &Window) -> String {
    window.find_by_label("Prompt").value().unwrap_or_default().to_string()
}

#[gpui_kit::test]
fn details_load_only_when_their_tab_opens(cx: &mut TestAppContext) {
    let repo_folder = TempDir::new("details-repo");
    let test = DetailsTest::open(repo_folder.path(), cx);
    assert_eq!(test.request_count(), 0);

    test.click("tab-details", cx);
    let requested: Vec<DetailQuery> = test
        .details_source
        .requested()
        .into_iter()
        .map(|(_, query)| query)
        .collect();
    assert_eq!(requested.len(), 6);
    for query in [
        DetailQuery::Issue,
        latest(),
        DetailQuery::TagSpreads,
        DetailQuery::Attachments,
        DetailQuery::Feedback,
    ] {
        assert!(requested.contains(&query), "{query:?}");
    }
    assert!(test.shows("web-backend@2.11.0", cx));
    test.act(cx, |window, _| {
        assert!(window.try_find("section-overview").is_some());
        assert!(window.try_find("start-in-terminal").is_some());
        assert!(window.try_find("note").is_none());
    });

    test.click("tab-prompt", cx);
    test.click("tab-details", cx);
    assert_eq!(test.request_count(), 6);
}

#[gpui_kit::test]
fn an_edited_prompt_is_kept_across_tabs_and_shortcuts_switch_them(cx: &mut TestAppContext) {
    let repo_folder = TempDir::new("details-repo");
    let test = DetailsTest::open(repo_folder.path(), cx);
    test.act(cx, |window, cx| {
        window.click("note", cx);
        window.input("Mind the cache", cx);
        window.press("shift-tab", cx);
        window.press(SELECT_ALL, cx);
        window.input("Edited prompt", cx);
        window.press(DETAILS_KEY, cx);
    });
    test.act(cx, |window, cx| {
        assert!(window.try_find("issue-details").is_some());
        window.press(PROMPT_KEY, cx);
    });
    test.act(cx, |window, _| {
        assert!(window.try_find("issue-details").is_none());
        assert_eq!(prompt(window), "Edited prompt");
        assert_eq!(window.find("note").value(), Some("Mind the cache"));
    });
}

#[gpui_kit::test]
fn the_tab_stays_for_the_next_issue_and_the_arrow_keys_still_move(cx: &mut TestAppContext) {
    let repo_folder = TempDir::new("details-repo");
    let test = DetailsTest::open(repo_folder.path(), cx);
    test.details_source
        .answer("2", latest(), event_answer(small_event("second", None, None)));
    test.click("tab-details", cx);
    test.act(cx, |window, cx| window.press("down", cx));
    assert!(test.shows("message of second", cx));
    assert!(!test.shows("web-backend@2.11.0", cx));

    // A click into the details takes the focus there, and the keys still move through the issues.
    test.click("section-error", cx);
    test.act(cx, |window, cx| window.press("up", cx));
    assert!(test.shows("web-backend@2.11.0", cx));
    test.act(cx, |window, cx| window.press("escape", cx));
    assert!(cx.windows().is_empty());
}

#[gpui_kit::test]
fn an_answer_for_an_issue_the_user_left_is_dropped(cx: &mut TestAppContext) {
    let repo_folder = TempDir::new("details-repo");
    let test = DetailsTest::open(repo_folder.path(), cx);
    test.details_source
        .answer("2", latest(), event_answer(small_event("second", None, None)));
    // Both clicks come before any answer.
    test.act(cx, |window, cx| {
        window.click("tab-details", cx);
        window.click("issue-2", cx);
    });
    assert!(test.shows("message of second", cx));
    assert!(!test.shows("web-backend@2.11.0", cx));
}

#[gpui_kit::test]
fn a_failed_section_can_be_tried_again_beside_a_good_one(cx: &mut TestAppContext) {
    let repo_folder = TempDir::new("details-repo");
    let test = DetailsTest::open(repo_folder.path(), cx);
    test.details_source
        .answer("1", DetailQuery::Issue, Err(AppError::SentryStatus { status: 502 }));
    test.details_source
        .answer("1", latest(), event_answer(small_event("first", None, None)));
    test.click("tab-details", cx);
    assert!(test.shows("Sentry answered with HTTP 502", cx));
    assert!(test.shows("message of first", cx));

    let issue = parse_issue_details(include_str!("fixtures/issue_details/issue.json")).unwrap();
    test.details_source
        .answer("1", DetailQuery::Issue, Ok(DetailAnswer::Issue(Box::new(issue))));
    test.act(cx, |window, cx| {
        window.click(("retry", DetailPart::Issue as usize), cx);
    });
    assert!(!test.shows("HTTP 502", cx));
    assert!(test.shows("web-backend@2.11.0", cx));
}

#[gpui_kit::test]
fn the_buttons_step_through_the_events(cx: &mut TestAppContext) {
    let repo_folder = TempDir::new("details-repo");
    let test = DetailsTest::open(repo_folder.path(), cx);
    let exact = |event_id: &str| DetailQuery::Event(EventChoice::Exact(event_id.to_string()));
    let newest = small_event("newest", Some("middle"), None);
    let middle = small_event("middle", Some("oldest"), Some("newest"));
    let oldest = small_event("oldest", None, Some("middle"));
    let source = &test.details_source;
    // Without the overview the event is at the top of the list.
    source.answer("1", DetailQuery::Issue, Err(AppError::SentryMissingScope));
    source.answer("1", latest(), event_answer(newest));
    source.answer("1", exact("middle"), event_answer(middle));
    source.answer("1", DetailQuery::Event(EventChoice::Oldest), event_answer(oldest));

    test.click("tab-details", cx);
    assert!(test.shows("message of newest", cx));
    // There is nothing newer, so the button does nothing.
    let count_before = test.request_count();
    test.click("event-newer", cx);
    assert_eq!(test.request_count(), count_before);

    for (button_id, event_id) in [
        ("event-older", "middle"),
        ("event-first", "oldest"),
        ("event-newer", "middle"),
        ("event-latest", "newest"),
    ] {
        test.click(button_id, cx);
        assert!(test.shows(&format!("message of {event_id}"), cx), "{button_id}");
    }

    test.click("copy-event-id", cx);
    let copied_text = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied_text.as_deref(), Some("newest"));
}

#[gpui_kit::test]
fn sections_fold_and_the_stack_trace_can_be_copied(cx: &mut TestAppContext) {
    let repo_folder = TempDir::new("details-repo");
    let test = DetailsTest::open(repo_folder.path(), cx);
    test.details_source
        .answer("1", DetailQuery::Issue, Err(AppError::SentryMissingScope));
    test.click("tab-details", cx);
    assert!(test.shows("app/services/checkout.js:42:22", cx));
    test.click("copy-stack-trace", cx);
    let copied_text = cx
        .read_from_clipboard()
        .and_then(|item| item.text())
        .unwrap_or_default();
    assert!(copied_text.contains("at calculateOrderTotal"), "{copied_text}");

    test.click("section-error", cx);
    assert!(!test.shows("app/services/checkout.js:42:22", cx));
    test.click("section-error", cx);
    assert!(test.shows("app/services/checkout.js:42:22", cx));
}

#[gpui_kit::test]
fn a_huge_event_opens_scrolls_and_draws_only_what_is_in_view(cx: &mut TestAppContext) {
    let repo_folder = TempDir::new("details-repo");
    let test = DetailsTest::open(repo_folder.path(), cx);
    let mut event = full_event();
    let last_exception = event.exceptions.last_mut().unwrap();
    let frame = last_exception.frames.last().cloned().unwrap();
    last_exception.frames = vec![frame; 800];
    if let Some(request) = &mut event.request {
        request.body = Some("body ".repeat(200_000).into());
    }
    test.details_source.answer("1", latest(), event_answer(event));
    test.click("tab-details", cx);
    test.act(cx, |window, cx| {
        assert!(texts(window).len() < 500, "{}", texts(window).len());
        let first_texts = texts(window);
        window.scroll("issue-details", ScrollDelta::Pixels(point(px(0.), px(-3_000.))), cx);
        assert_ne!(texts(window), first_texts);
        assert!(texts(window).len() < 500, "{}", texts(window).len());
    });
}

#[gpui_kit::test]
fn refresh_loads_the_open_details_again(cx: &mut TestAppContext) {
    let repo_folder = TempDir::new("details-repo");
    let test = DetailsTest::open(repo_folder.path(), cx);
    test.details_source
        .answer("1", DetailQuery::Issue, Err(AppError::SentryMissingScope));
    test.click("refresh-issue", cx);
    assert_eq!(test.request_count(), 0);
    test.click("tab-details", cx);
    test.details_source
        .answer("1", latest(), event_answer(small_event("fresh", None, None)));
    test.click("refresh-issue", cx);
    assert!(test.shows("message of fresh", cx));
}

#[gpui_kit::test]
fn nothing_of_the_details_is_written_to_disk(cx: &mut TestAppContext) {
    let repo_folder = TempDir::new("details-repo");
    let test = DetailsTest::open(repo_folder.path(), cx);
    test.click("tab-details", cx);
    assert!(test.shows("web-backend@2.11.0", cx));
    test.click("refresh-issue", cx);
    // Claude can be started from this tab too. The prompt file is the one thing that is written.
    test.click("start-in-terminal", cx);
    assert_eq!(test.launcher.launches.lock().unwrap().len(), 1);

    let mut written_files = Vec::new();
    read_files(test.temp.path(), &mut written_files);
    read_files(repo_folder.path(), &mut written_files);
    assert!(written_files.len() >= 2, "{written_files:?}");
    for private_text in [
        "noor",
        "203.0.113.24",
        "ORD-1042",
        "WINTER",
        "User-Agent",
        "web-backend@2.11.0",
        "calculateOrderTotal",
        "Only happens when",
    ] {
        for file_text in &written_files {
            assert!(!file_text.contains(private_text), "{private_text} in {file_text}");
        }
    }
}

fn read_files(folder: &Path, file_texts: &mut Vec<String>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            read_files(&path, file_texts);
        } else {
            file_texts.push(String::from_utf8_lossy(&fs::read(&path).unwrap()).to_string());
        }
    }
}
