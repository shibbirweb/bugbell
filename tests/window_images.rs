//! Renders the windows with made-up data to `target/window-images`, to look at them without running the app.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use app::actions::build_prompt::preview_event;
use app::actions::load_issue_details::{DetailAnswer, DetailQuery, EventChoice};
use app::config::settings::{OpenClaudeIn, ProjectMapping, Settings};
use app::models::history::StartedSession;
use app::models::issue::{AppState, Assignee, Issue, IssueRecord, IssueStatus, Priority, SentryStatus, Substatus};
use app::services::sentry_details_json::{
    parse_attachments, parse_event_details, parse_feedback, parse_issue_details, parse_suspect_commits,
    parse_tag_spreads,
};
use app::testing::{
    FakeDetailsSource, FakeIssueSource, FakeLoginItem, FakeSecretStore, TempDir, sample_person, sample_team, ui_context,
};
use app::ui::{UiContext, install, theme, unix_now, windows};
use gpui_kit::component::ThemeMode;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, App, HeadlessAppContext, ScrollDelta, Window, point, px, size};
use jiff::Timestamp;

/// Clicks and types in the window before its image is made. What it asks Sentry is answered before the next step.
type PrepareStep = fn(&mut Window, &mut App);

fn main() {
    let image_folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/window-images");
    std::fs::create_dir_all(&image_folder).expect("create the image folder");
    for theme_mode in [ThemeMode::Light, ThemeMode::Dark] {
        let render = |name: &str, issues: Vec<IssueRecord>, open: fn(&mut App), prepare: fn(&mut Window, &mut App)| {
            let image_path = image_folder.join(format!("{name}-{}.png", theme_mode.name()));
            render_window(&image_path, theme_mode, issues, open, &[prepare]);
        };
        render("settings", Vec::new(), windows::settings::open, |window, cx| {
            window.click("test-connection", cx);
        });
        render("settings-refused", Vec::new(), windows::settings::open, |window, cx| {
            window.click("sentry-url", cx);
            for _ in 0..3 {
                window.press("shift-tab", cx);
            }
            window.input("mobile-app", cx);
            window.press("enter", cx);
            window.click("save", cx);
        });
        render("settings-choice", Vec::new(), windows::settings::open, |window, cx| {
            window.click("start-at-login", cx);
            window.click("quiet-hours", cx);
            window.click("open-claude-in", cx);
        });
        render("issues", made_up_issues(), windows::issues::open, |window, cx| {
            window.click("view-mine", cx);
            window.click("issue-12", cx);
        });
        render(
            "issues-badges",
            made_up_issues(),
            windows::issues::open,
            |window, cx| {
                window.click("view-mine", cx);
                for _ in 0..6 {
                    window.press("down", cx);
                }
            },
        );
        render("issues-new", made_up_issues(), windows::issues::open, |window, cx| {
            window.click("issue-9", cx);
            window.click("copy-prompt", cx);
        });
        render(
            "issues-everyone",
            made_up_issues(),
            windows::issues::open,
            |window, cx| {
                window.click("view-everyone", cx);
            },
        );
        render(
            "issues-everyone-small",
            made_up_issues(),
            windows::issues::open,
            |window, cx| {
                window.resize(size(px(920.), px(560.)));
                window.bounds_changed(cx);
                window.click("view-everyone", cx);
            },
        );
        render(
            "issues-resolved",
            made_up_issues(),
            windows::issues::open,
            |window, cx| {
                window.click("view-resolved", cx);
            },
        );
        render(
            "issues-refreshed-small",
            made_up_issues(),
            windows::issues::open,
            |window, cx| {
                window.resize(size(px(920.), px(560.)));
                window.bounds_changed(cx);
                window.click("view-mine", cx);
                window.click("issue-12", cx);
                window.click("refresh-issue", cx);
            },
        );
        render(
            "issues-stack-trace",
            made_up_issues(),
            windows::issues::open,
            |window, cx| {
                use_stack_trace_template(cx);
                window.click("view-mine", cx);
                window.click("issue-12", cx);
            },
        );
        render("details", made_up_issues(), windows::issues::open, open_details);
        render(
            "details-small",
            made_up_issues(),
            windows::issues::open,
            |window, cx| {
                window.resize(size(px(920.), px(560.)));
                window.bounds_changed(cx);
                open_details(window, cx);
            },
        );
        render(
            "details-failed",
            made_up_issues(),
            windows::issues::open,
            |window, cx| {
                window.click("view-mine", cx);
                window.click("issue-11", cx);
                window.click("tab-details", cx);
            },
        );
        let filter_images: [(&str, &[PrepareStep]); 4] = [
            ("filters", &[open_everyone, open_filters]),
            ("filters-small", &[make_small, open_everyone, open_filters]),
            (
                "filters-more-small",
                &[
                    make_small,
                    open_everyone,
                    open_filters,
                    open_more_filters,
                    filter_by_http_status,
                    filter_by_category,
                    filter_by_tag,
                    scroll_filters_to_the_end,
                ],
            ),
            (
                "filters-chips-small",
                &[
                    make_small,
                    open_everyone,
                    open_filters,
                    open_more_filters,
                    filter_by_http_status,
                    filter_by_category,
                    filter_by_tag,
                    close_filters,
                ],
            ),
        ];
        for (name, steps) in filter_images {
            let image_path = image_folder.join(format!("{name}-{}.png", theme_mode.name()));
            render_window(&image_path, theme_mode, made_up_issues(), windows::issues::open, steps);
        }
        let detail_images: [(&str, PrepareStep); 3] = [
            ("details-error", scroll_to_error),
            ("details-request", scroll_to_request),
            ("details-activity", scroll_to_activity),
        ];
        let history_path = image_folder.join(format!("issues-history-small-{}.png", theme_mode.name()));
        let history_steps = [open_small as PrepareStep, unfold_history];
        render_window(
            &history_path,
            theme_mode,
            made_up_issues(),
            windows::issues::open,
            &history_steps,
        );
        for (name, prepare) in detail_images {
            let image_path = image_folder.join(format!("{name}-{}.png", theme_mode.name()));
            let steps = [open_details as PrepareStep, prepare];
            render_window(&image_path, theme_mode, made_up_issues(), windows::issues::open, &steps);
        }
        render("issues-empty", Vec::new(), windows::issues::open, |_, _| {});
        render("templates", Vec::new(), windows::templates::open, |_, _| {});
        render(
            "templates-event-variables",
            Vec::new(),
            windows::templates::open,
            |window, cx| {
                window.scroll(("variable", 2_usize), ScrollDelta::Pixels(point(px(0.), px(-920.))), cx);
            },
        );
        render(
            "templates-custom",
            Vec::new(),
            windows::templates::open,
            |window, cx| {
                window.click("new-template", cx);
                window.click("template-name", cx);
                window.input(" for the Sentry MCP", cx);
                window.press("tab", cx);
                window.press("cmd-down", cx);
                window.input("Look at {culprit} first, {reviewer}.", cx);
            },
        );
    }
}

fn make_small(window: &mut Window, cx: &mut App) {
    window.resize(size(px(920.), px(560.)));
    window.bounds_changed(cx);
}

fn open_everyone(window: &mut Window, cx: &mut App) {
    window.click("view-everyone", cx);
}

fn open_filters(window: &mut Window, cx: &mut App) {
    window.click("open-filters", cx);
    window.click("pick-priority-high", cx);
    window.click("pick-priority-medium", cx);
    window.click("pick-assignee-Me", cx);
}

/// The steps under More set one filter each, as a user does, so the chips have to scroll.
fn open_more_filters(window: &mut Window, cx: &mut App) {
    window.click("pick-level-error", cx);
    scroll_filters_to_the_end(window, cx);
    window.click("more-filters", cx);
}

fn filter_by_http_status(window: &mut Window, cx: &mut App) {
    scroll_filters_to_the_end(window, cx);
    window.click("filter-http-status", cx);
    window.input("500", cx);
    window.press("enter", cx);
}

fn filter_by_category(window: &mut Window, cx: &mut App) {
    scroll_filters_to_the_end(window, cx);
    window.click("pick-category-error", cx);
}

fn filter_by_tag(window: &mut Window, cx: &mut App) {
    scroll_filters_to_the_end(window, cx);
    window.click("filter-tag-name", cx);
    window.input("server", cx);
    window.click("filter-tag-value", cx);
    window.input("web-8", cx);
    window.press("enter", cx);
}

fn scroll_filters_to_the_end(window: &mut Window, cx: &mut App) {
    let to_the_end = ScrollDelta::Pixels(point(px(0.), px(-20_000.)));
    window.scroll("filter-rows", to_the_end, cx);
}

fn close_filters(window: &mut Window, cx: &mut App) {
    window.click("close-filters", cx);
}

fn open_details(window: &mut Window, cx: &mut App) {
    window.click("view-mine", cx);
    window.click("issue-12", cx);
    window.click("tab-details", cx);
}

fn open_small(window: &mut Window, cx: &mut App) {
    window.resize(size(px(920.), px(560.)));
    window.bounds_changed(cx);
    window.click("issue-12", cx);
}

fn unfold_history(window: &mut Window, cx: &mut App) {
    window.click("earlier-sessions", cx);
    window.click("copy-summary", cx);
}

fn scroll_to_error(window: &mut Window, cx: &mut App) {
    window.click("section-overview", cx);
    window.click("exception-0-libraries-1", cx);
    window.click("exception-0-frame-0-variables", cx);
}

fn scroll_to_request(window: &mut Window, cx: &mut App) {
    window.click("section-overview", cx);
    window.click("section-error", cx);
}

fn scroll_to_activity(window: &mut Window, cx: &mut App) {
    let to_the_end = ScrollDelta::Pixels(point(px(0.), px(-20_000.)));
    // The rows get their real height only when they come into view.
    window.scroll("issue-details", to_the_end, cx);
    window.scroll("issue-details", to_the_end, cx);
}

fn use_stack_trace_template(cx: &mut App) {
    let watcher = &mut cx.global_mut::<UiContext>().watcher;
    let mut templates = watcher.templates().clone();
    let body = "{link}\n\n{stacktrace}\n\n{breadcrumbs}\n\nFind the cause in {repo}, release {release}.";
    templates
        .update("verify", "Verify it's real", body, true)
        .expect("a valid template");
    watcher.update_templates(templates);
}

/// Issue ids count down from 12, the newest, so the Mine view lists them in this order.
fn made_up_issues() -> Vec<IssueRecord> {
    let issue = |short_id: &str, title: &str, project: &str, level: &str, counts: (u64, u64), status: IssueStatus| {
        IssueRecord {
            short_id: short_id.to_string(),
            title: title.to_string(),
            project: project.to_string(),
            permalink: format!("https://acme.sentry.io/issues/{short_id}/"),
            status,
            level: Some(level.to_string()),
            priority: match level {
                "error" if counts.0 < 60 => Some(Priority::Medium),
                "error" | "fatal" => Some(Priority::High),
                "warning" => Some(Priority::Low),
                _ => None,
            },
            substatus: match short_id {
                "WEB-BACKEND-3K" => Some(Substatus::Regressed),
                "MOBILE-API-7Q" => Some(Substatus::Escalating),
                _ => Some(Substatus::Ongoing),
            },
            event_count: Some(counts.0),
            user_count: Some(counts.1),
            first_seen: Some(hours_ago(counts.0 * 2)),
            last_seen: Some(hours_ago(counts.1 % 60)),
            sentry_status: Some(SentryStatus::Unresolved),
            assignee: Some(sample_person("Ada Example")),
            ..IssueRecord::default()
        }
    };
    use IssueStatus::{Ignored, Opened, Pending, Seen, Snoozed};
    let checkout_title = "TypeError: Cannot read properties of undefined (reading 'total')";
    let photo_title = "OutOfMemoryError: Failed to allocate a 48 MB bitmap while resizing the profile photo";
    vec![
        issue(
            "WEB-BACKEND-3K",
            checkout_title,
            "web-backend",
            "error",
            (1_284, 312),
            Pending,
        ),
        issue(
            "MOBILE-API-7Q",
            "Timeout while calling the payment service",
            "mobile-api",
            "error",
            (86, 41),
            Pending,
        ),
        issue(
            "WORKER-1C",
            "Queue is 15 minutes behind",
            "worker",
            "warning",
            (17, 0),
            Pending,
        ),
        issue(
            "BILLING-22",
            "Invoice PDF has no line items",
            "billing",
            "fatal",
            (3, 1),
            Pending,
        ),
        issue(
            "WEB-BACKEND-3F",
            "Slow query on the orders page",
            "web-backend",
            "warning",
            (302, 88),
            Snoozed,
        ),
        issue("MOBILE-API-7B", photo_title, "mobile-api", "error", (54, 29), Opened),
        issue(
            "WORKER-19",
            "Could not parse the import file",
            "worker",
            "error",
            (9, 2),
            Seen,
        ),
        issue(
            "WEB-BACKEND-2Z",
            "Deprecated option in the mailer",
            "web-backend",
            "info",
            (640, 0),
            Ignored,
        ),
        issue(
            "MOBILE-API-6X",
            "Unexpected end of JSON input",
            "mobile-api",
            "error",
            (21, 13),
            Opened,
        ),
        issue(
            "WEB-BACKEND-2T",
            "Session expired during sign-in",
            "web-backend",
            "error",
            (112, 97),
            Seen,
        ),
        issue(
            "WORKER-14",
            "Retry limit reached for a webhook",
            "worker",
            "error",
            (33, 4),
            Opened,
        ),
        issue(
            "WEB-BACKEND-2M",
            "Missing translation for a button",
            "web-backend",
            "info",
            (5, 5),
            Ignored,
        ),
    ]
}

fn hours_ago(hours: u64) -> String {
    let hours = i64::try_from(hours).expect("a small number");
    Timestamp::from_second(unix_now() - hours * 3_600)
        .expect("a valid time")
        .to_string()
}

/// What Sentry answers: six unresolved issues of several people and six resolved ones of the user.
fn made_up_sentry_issues() -> Vec<Issue> {
    let assignees: [Option<Assignee>; 6] = [
        Some(sample_person("Ada Example")),
        Some(sample_person("Robin Vale")),
        None,
        Some(sample_team("platform")),
        Some(sample_person("Maximiliana Featherstone-Hargreaves")),
        Some(sample_person("Cleo Marsh")),
    ];
    made_up_issues()
        .into_iter()
        .zip((1..=12).rev())
        .enumerate()
        .map(|(position, (record, issue_number))| {
            let (sentry_status, assignee) = match assignees.get(position) {
                Some(assignee) => (SentryStatus::Unresolved, assignee.clone()),
                None => (SentryStatus::Resolved, record.assignee),
            };
            Issue {
                id: if position == 0 {
                    issue_number.to_string()
                } else {
                    format!("9{issue_number}")
                },
                short_id: record.short_id,
                title: record.title,
                culprit: None,
                project: record.project,
                permalink: record.permalink,
                level: record.level,
                priority: record.priority,
                count: record.event_count,
                user_count: record.user_count,
                first_seen: record.first_seen,
                last_seen: record.last_seen,
                sentry_status: Some(sentry_status),
                substatus: record.substatus.filter(|_| sentry_status == SentryStatus::Unresolved),
                assignee,
            }
        })
        .collect()
}

/// What Sentry answers for the details of the newest issue.
fn made_up_details() -> FakeDetailsSource {
    let event = parse_event_details(include_str!("fixtures/issue_details/event.json")).expect("the event");
    let issue = parse_issue_details(include_str!("fixtures/issue_details/issue.json")).expect("the issue");
    let tags = parse_tag_spreads(include_str!("fixtures/issue_details/tags.json")).expect("the tags");
    let feedback = parse_feedback(include_str!("fixtures/issue_details/feedback.json")).expect("the feedback");
    let attachments = parse_attachments(include_str!("fixtures/issue_details/attachments.json")).expect("attachments");
    let commits = parse_suspect_commits(include_str!("fixtures/issue_details/commits.json")).expect("the commits");
    let commits_query = DetailQuery::SuspectCommits {
        event_id: event.id.as_deref().expect("an event id").to_string(),
    };
    let latest_event = DetailQuery::Event(EventChoice::Latest);
    let details_source = FakeDetailsSource::default();
    for (query, answer) in [
        (DetailQuery::Issue, DetailAnswer::Issue(Box::new(issue))),
        (latest_event, DetailAnswer::Event(Box::new(event))),
        (DetailQuery::TagSpreads, DetailAnswer::TagSpreads(tags)),
        (DetailQuery::Feedback, DetailAnswer::Feedback(feedback)),
        (DetailQuery::Attachments, DetailAnswer::Attachments(attachments)),
        (commits_query, DetailAnswer::SuspectCommits(commits)),
    ] {
        details_source.answer("12", query, Ok(answer));
    }
    details_source
}

fn save_issues(data_dir: &Path, records: Vec<IssueRecord>) {
    let issues = records
        .into_iter()
        .zip((1_i64..=12).rev())
        .map(|(record, issue_number)| {
            let first_seen_by_app = 1_766_000_000 + issue_number;
            (
                issue_number.to_string(),
                IssueRecord {
                    first_seen_by_app,
                    ..record
                },
            )
        })
        .collect();
    let mut state = AppState {
        baselined: true,
        issues,
        ..AppState::default()
    };
    let day = 24 * 60 * 60;
    for (issue_id, template, days_ago, opened_in) in [
        ("12", "Verify it's real", 9, OpenClaudeIn::Terminal),
        ("12", "Reproduce locally", 8, OpenClaudeIn::Terminal),
        ("12", "Investigate and plan", 5, OpenClaudeIn::ClaudeDesktop),
        ("12", "Fix it", 2, OpenClaudeIn::Terminal),
        ("9", "Just open a session", 1, OpenClaudeIn::Terminal),
    ] {
        let session = StartedSession {
            started_at: unix_now() - days_ago * day,
            template: template.to_string(),
            opened_in,
        };
        state.history.add(issue_id, session);
    }
    state.save(data_dir).expect("save the made-up issues");
}

fn render_window(
    image_path: &Path,
    theme_mode: ThemeMode,
    issues: Vec<IssueRecord>,
    open: impl FnOnce(&mut App),
    prepare_steps: &[PrepareStep],
) {
    let temp = TempDir::new("window-images");
    save_issues(temp.path(), issues);
    let mut cx = HeadlessAppContext::with_platform(
        gpui_kit::platform::current_platform(true).text_system(),
        Arc::new(gpui_kit::assets::Assets),
        gpui_kit::platform::current_headless_renderer,
    );
    let settings = Settings {
        org_slug: "acme".to_string(),
        projects: ["web-backend", "mobile-api", "worker"]
            .into_iter()
            .map(|project| ProjectMapping {
                sentry_project: project.to_string(),
                repo_path: PathBuf::from(format!("/path/to/{project}")),
            })
            .collect(),
        ..Settings::default()
    };
    let issue_source = FakeIssueSource {
        issues: made_up_sentry_issues(),
        events: [("12".to_string(), preview_event())].into(),
        environments: ["production", "staging", "development"].map(str::to_string).to_vec(),
        ..FakeIssueSource::default()
    };
    let secret_store = Arc::new(FakeSecretStore {
        token: Mutex::new(Some("test-token".to_string())),
    });
    let (mut context, _poll_commands) = ui_context(
        temp.path(),
        settings,
        issue_source,
        secret_store,
        Arc::new(FakeLoginItem::default()),
    );
    context.details_source = Arc::new(made_up_details());
    cx.update(|cx| {
        install(context, cx);
        open(cx);
    });
    cx.run_until_parked();
    let window_handle: AnyWindowHandle = cx.update(|cx| cx.windows()[0]);
    cx.update(|cx| theme::apply(theme_mode, cx));
    for prepare in prepare_steps {
        cx.update_window(window_handle, |_, window, cx| {
            window.render_frame(cx);
            prepare(window, cx);
        })
        .expect("the window is open");
        cx.run_until_parked();
    }
    cx.update_window(window_handle, |_, window, cx| window.render_frame(cx))
        .expect("the window is open");
    let image = cx.capture_screenshot(window_handle).expect("render the window");
    image.save(image_path).expect("write the image");
    println!("{}", image_path.display());
}
