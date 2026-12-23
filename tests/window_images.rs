//! Renders the windows with made-up data to `target/window-images`, to look at them without running the app.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use app::config::settings::{ProjectMapping, Settings};
use app::testing::{FakeIssueSource, FakeLoginItem, FakeSecretStore, TempDir, sample_issue, ui_context};
use app::ui::windows::{self, WindowKind};
use app::ui::{install, theme};
use gpui_kit::component::ThemeMode;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, App, AppContext as _, HeadlessAppContext, Window};

fn main() {
    let image_folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/window-images");
    std::fs::create_dir_all(&image_folder).expect("create the image folder");
    for theme_mode in [ThemeMode::Light, ThemeMode::Dark] {
        let name = theme_mode.name();
        render_window(
            &image_folder.join(format!("settings-{name}.png")),
            theme_mode,
            windows::settings::open,
            |window, cx| window.click("test-connection", cx),
        );
        render_window(
            &image_folder.join(format!("settings-refused-{name}.png")),
            theme_mode,
            windows::settings::open,
            |window, cx| {
                window.click("sentry-url", cx);
                for _ in 0..3 {
                    window.press("shift-tab", cx);
                }
                window.input("mobile-app", cx);
                window.press("enter", cx);
                window.click("save", cx);
            },
        );
        render_window(
            &image_folder.join(format!("settings-choice-{name}.png")),
            theme_mode,
            windows::settings::open,
            |window, cx| {
                window.click("start-at-login", cx);
                window.click("open-claude-in", cx);
            },
        );
        render_window(
            &image_folder.join(format!("coming-next-{name}.png")),
            theme_mode,
            |cx| windows::coming_next::open(WindowKind::Issues, cx),
            |_, _| {},
        );
    }
}

fn render_window(
    image_path: &Path,
    theme_mode: ThemeMode,
    open: impl FnOnce(&mut App),
    prepare: impl FnOnce(&mut Window, &mut App),
) {
    let temp = TempDir::new("window-images");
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
