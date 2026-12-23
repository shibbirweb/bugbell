use std::sync::Arc;

use app::testing::{FakeIssueSource, FakeLoginItem, FakeSecretStore, TempDir, ui_context};
use app::ui::{install, run_without_tray, windows};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, TestAppContext};

fn start(temp: &TempDir, cx: &mut TestAppContext) {
    let (context, _) = ui_context(
        temp.path(),
        app::config::settings::Settings::default(),
        FakeIssueSource::default(),
        Arc::new(FakeSecretStore::default()),
        Arc::new(FakeLoginItem::default()),
    );
    cx.update(|cx| install(context, cx));
}

#[gpui_kit::test]
fn without_a_tray_the_issue_window_opens_and_leads_to_the_other_windows(cx: &mut TestAppContext) {
    let temp = TempDir::new("without-tray");
    start(&temp, cx);

    cx.update(run_without_tray);
    cx.run_until_parked();

    assert_eq!(cx.windows().len(), 1);
    let issue_window = cx.windows()[0];
    for element_id in ["no-tray-settings", "no-tray-templates"] {
        cx.update_window(issue_window, |_, window, cx| {
            window.render_frame(cx);
            window.click(element_id, cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
    assert_eq!(cx.windows().len(), 3);
}

#[gpui_kit::test]
fn with_a_tray_escape_closes_the_issue_window(cx: &mut TestAppContext) {
    let temp = TempDir::new("with-tray-escape");
    start(&temp, cx);
    cx.update(windows::issues::open);
    cx.run_until_parked();

    let issue_window = cx.windows()[0];
    cx.update_window(issue_window, |_, window, cx| {
        window.render_frame(cx);
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();

    assert!(cx.windows().is_empty());
}
