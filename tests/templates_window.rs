use std::fs;
use std::sync::Arc;

use app::config::settings::Settings;
use app::config::templates::{PromptTemplate, Templates};
use app::support::action::Action;
use app::testing::{FakeIssueSource, FakeLoginItem, FakeSecretStore, TempDir, ui_context};
use app::ui::{UiContext, install, windows};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{AnyWindowHandle, App, AppContext as _, Role, TestAppContext, Window};

const SELECT_ALL: &str = if cfg!(target_os = "macos") { "cmd-a" } else { "ctrl-a" };

struct TemplatesTest {
    temp: TempDir,
    window: AnyWindowHandle,
}

impl TemplatesTest {
    fn open(cx: &mut TestAppContext) -> TemplatesTest {
        TemplatesTest::open_in(TempDir::new("templates-window"), cx)
    }

    fn open_in(temp: TempDir, cx: &mut TestAppContext) -> TemplatesTest {
        let (context, _) = ui_context(
            temp.path(),
            Settings::default(),
            FakeIssueSource::default(),
            Arc::new(FakeSecretStore::default()),
            Arc::new(FakeLoginItem::default()),
        );
        cx.update(|cx| {
            install(context, cx);
            windows::templates::open(cx);
        });
        cx.run_until_parked();
        let window = cx.windows()[0];
        TemplatesTest { temp, window }
    }

    fn act(&self, cx: &mut TestAppContext, action: impl FnOnce(&mut Window, &mut App)) {
        cx.update_window(self.window, |_, window, cx| {
            window.render_frame(cx);
            action(window, cx);
        })
        .expect("the Templates window is open");
        cx.run_until_parked();
    }

    fn click(&self, element_id: &'static str, cx: &mut TestAppContext) {
        self.act(cx, |window, cx| window.click(element_id, cx));
    }

    fn saved_templates(&self) -> Templates {
        Templates::load(self.temp.path()).unwrap()
    }

    fn saved_template(&self, template_id: &str) -> PromptTemplate {
        self.saved_templates().find(template_id).unwrap().clone()
    }
}

fn type_name(name: &str, window: &mut Window, cx: &mut App) {
    window.click("template-name", cx);
    window.press(SELECT_ALL, cx);
    window.input(name, cx);
}

fn type_body(body: &str, window: &mut Window, cx: &mut App) {
    window.click("template-name", cx);
    window.press("tab", cx);
    assert_eq!(window.find_by_label("Prompt text").focused(), Some(true));
    window.press(SELECT_ALL, cx);
    window.input(body, cx);
}

fn status_text(window: &Window) -> String {
    window.find("template-status").label().unwrap_or_default().to_string()
}

fn preview(window: &Window) -> String {
    window.find_by_label("Preview").value().unwrap_or_default().to_string()
}

fn builtin(action: Action) -> PromptTemplate {
    PromptTemplate::builtin(action).unwrap()
}

#[gpui_kit::test]
fn the_window_saves_what_the_user_typed(cx: &mut TestAppContext) {
    let test = TemplatesTest::open(cx);
    test.click("new-template", cx);
    test.act(cx, |window, cx| {
        type_name("Sentry link", window, cx);
        type_body("{link} Check this Sentry issue with the Sentry MCP.", window, cx);
    });
    test.act(cx, |window, cx| {
        assert!(preview(window).starts_with("Safety:\n"), "{}", preview(window));
        window.click("save", cx);
    });

    let user_template = test.saved_template("custom-1");
    assert_eq!(user_template.name, "Sentry link");
    assert_eq!(
        user_template.body,
        "{link} Check this Sentry issue with the Sentry MCP."
    );
    assert!(user_template.include_safety_check);
    test.act(cx, |window, _| {
        assert_eq!(status_text(window), "Template saved.");
        let rows = window.find_all_by_role(Role::ListBoxOption);
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[5].label(), Some("Sentry link"));
        assert_eq!(rows[5].selected(), Some(true));
    });
    cx.update(|cx| {
        let templates = cx.global::<UiContext>().watcher.templates();
        assert_eq!(templates.find("custom-1").unwrap().name, "Sentry link");
    });

    test.click("template-fix", cx);
    test.act(cx, |window, _| {
        assert_eq!(window.find("template-name").value(), Some("Fix it"));
    });
    test.click("template-custom-1", cx);
    test.act(cx, |window, cx| {
        assert_eq!(window.find("template-name").value(), Some("Sentry link"));
        type_name("Sentry link 2", window, cx);
        window.click("save", cx);
    });
    assert_eq!(test.saved_template("custom-1").name, "Sentry link 2");
    assert_eq!(test.saved_template("verify"), builtin(Action::VerifyReal));
    assert_eq!(test.saved_templates().templates.len(), 6);
}

#[gpui_kit::test]
fn a_built_in_template_is_edited_and_reset(cx: &mut TestAppContext) {
    let test = TemplatesTest::open(cx);
    test.click("template-fix", cx);
    test.act(cx, |window, cx| {
        assert!(window.try_find("delete-template").is_none());
        type_body("{link} only", window, cx);
        window.click("save", cx);
    });
    assert_eq!(test.saved_template("fix").body, "{link} only");
    test.click("reset-to-default", cx);
    assert_eq!(test.saved_templates(), Templates::default());
    test.act(cx, |window, _| {
        assert_eq!(status_text(window), "Template reset to its default text.");
    });
}

#[gpui_kit::test]
fn a_user_template_is_deleted(cx: &mut TestAppContext) {
    let test = TemplatesTest::open(cx);
    test.click("new-template", cx);
    assert_eq!(test.saved_templates().templates.len(), 6);
    test.act(cx, |window, cx| {
        assert!(window.try_find("reset-to-default").is_none());
        window.click("delete-template", cx);
    });
    assert_eq!(test.saved_templates(), Templates::default());
    test.act(cx, |window, _| {
        assert_eq!(window.find("template-verify").selected(), Some(true));
        assert_eq!(status_text(window), "Template deleted.");
    });
}

#[gpui_kit::test]
fn save_changes_the_shown_template_after_the_list_changed_elsewhere(cx: &mut TestAppContext) {
    let temp = TempDir::new("templates-window");
    let mut templates = Templates::default();
    for name in ["First", "Second", "Third"] {
        templates.add(name);
    }
    templates.save(temp.path()).unwrap();
    let test = TemplatesTest::open_in(temp, cx);
    test.click("template-custom-2", cx);
    templates.delete("custom-1").unwrap();
    templates.save(test.temp.path()).unwrap();
    test.act(cx, |window, cx| {
        type_name("Second renamed", window, cx);
        window.click("save", cx);
    });

    let saved_templates = test.saved_templates();
    assert_eq!(saved_templates.templates.len(), 7);
    assert_eq!(saved_templates.find("custom-2").unwrap().name, "Second renamed");
    assert_eq!(saved_templates.find("custom-3").unwrap().name, "Third");
    assert_eq!(saved_templates.find("verify").unwrap(), &builtin(Action::VerifyReal));
    test.act(cx, |window, _| {
        assert_eq!(window.find("template-custom-2").selected(), Some(true));
    });
}

#[gpui_kit::test]
fn a_click_on_a_variable_copies_it(cx: &mut TestAppContext) {
    let test = TemplatesTest::open(cx);
    test.act(cx, |window, cx| {
        assert_eq!(window.find(("variable", 0_usize)).label(), Some("{link}"));
        assert!(window.try_find(("variable", 13_usize)).is_some());
        assert!(window.try_find(("variable", 14_usize)).is_none());
        window.click(("variable", 0_usize), cx);
    });
    let copied_text = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied_text.as_deref(), Some("{link}"));
    test.act(cx, |window, _| assert_eq!(status_text(window), "Copied {link}"));
}

#[gpui_kit::test]
fn the_preview_follows_the_text_and_the_safety_switch(cx: &mut TestAppContext) {
    let test = TemplatesTest::open(cx);
    test.act(cx, |window, cx| type_body("Look at {short_id} {nope}", window, cx));
    test.act(cx, |window, cx| {
        assert!(preview(window).starts_with("Safety:\n"), "{}", preview(window));
        assert!(preview(window).ends_with("Look at WEB-BACKEND-3K {nope}"));
        let warning = window
            .find("placeholder-warning")
            .label()
            .unwrap_or_default()
            .to_string();
        assert!(warning.contains("{nope}"), "{warning}");
        window.click("safety-check", cx);
    });
    test.act(cx, |window, cx| {
        assert_eq!(preview(window), "Look at WEB-BACKEND-3K {nope}");
        window.click("save", cx);
    });
    assert!(!test.saved_template("verify").include_safety_check);
}

#[gpui_kit::test]
fn a_refused_save_says_why_and_keeps_the_text(cx: &mut TestAppContext) {
    let test = TemplatesTest::open(cx);
    test.act(cx, |window, cx| {
        type_body("Only this", window, cx);
        type_name(" ", window, cx);
        window.press("enter", cx);
    });
    test.act(cx, |window, _| {
        assert!(status_text(window).contains("Template name"), "{}", status_text(window));
        assert_eq!(window.find_by_label("Prompt text").value(), Some("Only this"));
    });
    assert_eq!(test.saved_templates(), Templates::default());
}

#[gpui_kit::test]
fn return_saves_from_the_name(cx: &mut TestAppContext) {
    let test = TemplatesTest::open(cx);
    test.act(cx, |window, cx| {
        type_name("Check it", window, cx);
        window.press("enter", cx);
    });
    assert_eq!(test.saved_template("verify").name, "Check it");
}

#[gpui_kit::test]
fn an_invalid_file_is_reported_and_left_alone(cx: &mut TestAppContext) {
    let temp = TempDir::new("templates-window");
    let templates_path = temp.path().join("templates.json");
    fs::write(&templates_path, "not json").unwrap();
    let test = TemplatesTest::open_in(temp, cx);
    test.act(cx, |window, cx| {
        assert!(
            status_text(window).contains("templates.json"),
            "{}",
            status_text(window)
        );
        window.click("save", cx);
        window.click("new-template", cx);
        window.click("reset-to-default", cx);
    });
    assert_eq!(fs::read_to_string(&templates_path).unwrap(), "not json");
}

#[gpui_kit::test]
fn arrow_keys_move_through_the_templates(cx: &mut TestAppContext) {
    let test = TemplatesTest::open(cx);
    test.act(cx, |window, cx| window.press("down", cx));
    test.act(cx, |window, cx| {
        assert_eq!(window.find("template-name").value(), Some("Reproduce locally"));
        window.press("up", cx);
    });
    test.act(cx, |window, _| {
        assert_eq!(window.find("template-name").value(), Some("Verify it's real"));
    });
}

#[gpui_kit::test]
fn escape_closes_from_every_part_of_the_window(cx: &mut TestAppContext) {
    let mut test = TemplatesTest::open(cx);
    for element_id in ["template-fix", "template-name", "safety-check"] {
        test.act(cx, |window, cx| {
            window.click(element_id, cx);
            window.press("escape", cx);
        });
        assert!(cx.windows().is_empty(), "Escape from {element_id}");
        cx.update(windows::templates::open);
        cx.run_until_parked();
        test.window = cx.windows()[0];
    }
    test.act(cx, |window, cx| {
        type_body("Unsaved", window, cx);
        window.press("escape", cx);
    });
    assert!(cx.windows().is_empty(), "Escape from the prompt text");
    assert!(!test.temp.path().join("templates.json").exists());
}

#[gpui_kit::test]
fn tab_leaves_the_prompt_text(cx: &mut TestAppContext) {
    let test = TemplatesTest::open(cx);
    test.act(cx, |window, cx| {
        type_body("Only this", window, cx);
        window.press("tab", cx);
        assert_eq!(window.find("safety-check").focused(), Some(true));
        window.press("tab", cx);
        assert_eq!(window.find_by_label("Preview").focused(), Some(true));
        window.press("tab", cx);
        assert_eq!(window.find("reset-to-default").focused(), Some(true));
        assert_eq!(window.find_by_label("Prompt text").value(), Some("Only this"));
    });
}
