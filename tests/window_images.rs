//! Renders the windows with made-up data to `target/window-images`, to look at them without running the app.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use app::config::settings::{ProjectMapping, Settings};
use app::models::issue::{AppState, IssueRecord, IssueStatus};
use app::testing::{FakeIssueSource, FakeLoginItem, FakeSecretStore, TempDir, sample_issue, ui_context};
use app::ui::{install, theme, windows};
use gpui_kit::component::ThemeMode;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, App, AppContext as _, HeadlessAppContext, Window};

fn main() {
    let image_folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/window-images");
    std::fs::create_dir_all(&image_folder).expect("create the image folder");
    for theme_mode in [ThemeMode::Light, ThemeMode::Dark] {
        let render = |name: &str, issues: Vec<IssueRecord>, open: fn(&mut App), prepare: fn(&mut Window, &mut App)| {
            let image_path = image_folder.join(format!("{name}-{}.png", theme_mode.name()));
            render_window(&image_path, theme_mode, issues, open, prepare);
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
            window.click("open-claude-in", cx);
        });
        render("issues", made_up_issues(), windows::issues::open, |window, cx| {
            window.click("view-all", cx);
            window.click("issue-12", cx);
        });
        render("issues-new", made_up_issues(), windows::issues::open, |window, cx| {
            window.click("issue-9", cx);
            window.click("copy-prompt", cx);
        });
        render("issues-empty", Vec::new(), windows::issues::open, |_, _| {});
        render("templates", Vec::new(), windows::templates::open, |_, _| {});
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

/// Issue ids count down from 12, the newest, so the All assigned view lists them in this order.
fn made_up_issues() -> Vec<IssueRecord> {
    let issue = |short_id: &str, title: &str, project: &str, level: &str, counts: (u64, u64), status: IssueStatus| {
        IssueRecord {
            short_id: short_id.to_string(),
            title: title.to_string(),
            project: project.to_string(),
            permalink: format!("https://acme.sentry.io/issues/{short_id}/"),
            status,
            level: Some(level.to_string()),
            event_count: Some(counts.0),
            user_count: Some(counts.1),
            ..IssueRecord::default()
        }
    };
    use IssueStatus::{Handled, Ignored, Pending, Snoozed};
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
        issue("MOBILE-API-7B", photo_title, "mobile-api", "error", (54, 29), Handled),
        issue(
            "WORKER-19",
            "Could not parse the import file",
            "worker",
            "error",
            (9, 2),
            Handled,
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
            Handled,
        ),
        issue(
            "WEB-BACKEND-2T",
            "Session expired during sign-in",
            "web-backend",
            "error",
            (112, 97),
            Handled,
        ),
        issue(
            "WORKER-14",
            "Retry limit reached for a webhook",
            "worker",
            "error",
            (33, 4),
            Handled,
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
    let state = AppState {
        baselined: true,
        issues,
    };
    state.save(data_dir).expect("save the made-up issues");
}

fn render_window(
    image_path: &Path,
    theme_mode: ThemeMode,
    issues: Vec<IssueRecord>,
    open: impl FnOnce(&mut App),
    prepare: impl FnOnce(&mut Window, &mut App),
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
        issues: (1..=12).map(|number| sample_issue(&number.to_string())).collect(),
        fail_with: None,
    };
    let secret_store = Arc::new(FakeSecretStore {
        token: Mutex::new(Some("test-token".to_string())),
    });
    let (context, _poll_commands) = ui_context(
        temp.path(),
        settings,
        issue_source,
        secret_store,
        Arc::new(FakeLoginItem::default()),
    );
    cx.update(|cx| {
        install(context, cx);
        open(cx);
    });
    cx.run_until_parked();
    let window_handle: AnyWindowHandle = cx.update(|cx| cx.windows()[0]);
    cx.update(|cx| theme::apply(theme_mode, cx));
    cx.update_window(window_handle, |_, window, cx| {
        window.render_frame(cx);
        prepare(window, cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    cx.update_window(window_handle, |_, window, cx| window.render_frame(cx))
        .expect("the window is open");
    let image = cx.capture_screenshot(window_handle).expect("render the window");
    image.save(image_path).expect("write the image");
    println!("{}", image_path.display());
}
