//! Only Linux lets an app draw its own title bar.
#![cfg(target_os = "linux")]

use std::sync::Arc;

use app::config::settings::Settings;
use app::testing::{FakeIssueSource, FakeLoginItem, FakeSecretStore, TempDir, ui_context};
use app::ui::{install, windows};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Decorations, TestAppContext, Tiling};

#[gpui_kit::test]
fn a_window_draws_its_title_bar_only_when_the_desktop_does_not(cx: &mut TestAppContext) {
    let temp = TempDir::new("window-frame");
    let (context, _) = ui_context(
        temp.path(),
        Settings::default(),
        FakeIssueSource::default(),
        Arc::new(FakeSecretStore::default()),
        Arc::new(FakeLoginItem::default()),
    );
    cx.update(|cx| {
        install(context, cx);
        windows::issues::open(cx);
    });
    cx.run_until_parked();
    let issue_window = cx.windows()[0];

    for (decorations, has_title_bar) in [
        (Decorations::Server, false),
        (
            Decorations::Client {
                tiling: Tiling::default(),
            },
            true,
        ),
    ] {
        cx.simulate_window_decorations_change(issue_window, decorations);
        cx.run_until_parked();
        cx.update_window(issue_window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.try_find("title-bar").is_some(), has_title_bar);
            assert!(window.try_find("view-mine").is_some());
        })
        .unwrap();
    }
}
