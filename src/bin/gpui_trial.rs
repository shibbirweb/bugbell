//! Throwaway trial: GPUI (through GPUI Kit) with the `tray-icon` crate. Made-up data only.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectState};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, IndexPath, Sizable as _, Theme, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyWindowHandle, App, AsyncApp, Context, Entity, FontWeight, QuitMode, SharedString, Subscription, TitlebarOptions,
    Window, WindowBounds, WindowOptions, WindowingRequest, div, px, size,
};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

const MENU_SHOW: &str = "show";
const MENU_NOTIFY: &str = "notify";
const MENU_QUIT: &str = "quit";
/// Not in the menu: sent by `--measure` to close the window without a click.
const COMMAND_CLOSE: &str = "close";

const ACTIONS: [&str; 5] = ["Verify", "Reproduce", "Plan a fix", "Fix", "Just open"];

fn main() {
    #[cfg(target_os = "macos")]
    let _ = notify_rust::set_application("io.github.shibbirweb.bugbell.trial");

    let (command_sender, commands) = async_channel::unbounded::<String>();
    if std::env::args().any(|argument| argument == "--measure") {
        start_measure_script(command_sender.clone());
    }
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        let _ = command_sender.try_send(event.id.0);
    })));

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .with_quit_mode(QuitMode::Explicit)
        .with_windowing(WindowingRequest::Headless)
        .run(move |cx| {
            gpui_kit::init(cx);
            let tray_icon = match build_tray() {
                Ok(tray_icon) => tray_icon,
                Err(message) => {
                    eprintln!("gpui-trial: cannot create the menu bar icon: {message}");
                    cx.quit();
                    return;
                }
            };
            eprintln!("tray ok (pid {})", std::process::id());
            cx.on_window_closed(|cx, _| eprintln!("window closed, {} left", cx.windows().len()))
                .detach();
            cx.spawn(async move |cx| {
                let _tray_icon = tray_icon;
                let mut issue_window: Option<AnyWindowHandle> = None;
                while let Ok(command) = commands.recv().await {
                    eprintln!("command {command}");
                    match command.as_str() {
                        MENU_SHOW => show_issue_window(&mut issue_window, cx).await,
                        MENU_NOTIFY => notify(),
                        MENU_QUIT => cx.update(|cx| cx.quit()),
                        COMMAND_CLOSE => {
                            if let Some(window_handle) = issue_window.take() {
                                let _ = window_handle.update(cx, |_, window, _| window.remove_window());
                            }
                        }
                        _ => {}
                    }
                }
            })
            .detach();
        });
}

/// Opens and closes the window three times on a fixed schedule, so memory can be read without a click.
fn start_measure_script(command_sender: async_channel::Sender<String>) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(12));
        for _ in 0..3 {
            let _ = command_sender.try_send(MENU_SHOW.to_string());
            std::thread::sleep(Duration::from_secs(12));
            let _ = command_sender.try_send(COMMAND_CLOSE.to_string());
            std::thread::sleep(Duration::from_secs(8));
        }
    });
}

fn build_tray() -> Result<TrayIcon, String> {
    let menu = Menu::new();
    menu.append_items(&[
        &MenuItem::with_id(MENU_SHOW, "Show window", true, None),
        &MenuItem::with_id(MENU_NOTIFY, "Notify", true, None),
        &MenuItem::with_id(MENU_QUIT, "Quit", true, None),
    ])
    .map_err(|error| error.to_string())?;
    TrayIconBuilder::new()
        .with_icon_templated(tray_icon_image()?)
        .with_menu(Box::new(menu))
        .with_tooltip("Bugbell GPUI trial")
        .build()
        .map_err(|error| error.to_string())
}

fn tray_icon_image() -> Result<Icon, String> {
    let png_bytes = include_bytes!("../../resources/icons/tray-36.png");
    let image = image::load_from_memory_with_format(png_bytes, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?
        .into_rgba8();
    let (width, height) = image.dimensions();
    Icon::from_rgba(image.into_raw(), width, height).map_err(|error| error.to_string())
}

fn notify() {
    std::thread::spawn(|| {
        let shown = notify_rust::Notification::new()
            .appname("Bugbell GPUI Trial")
            .summary("1 new Sentry issue")
            .body("WEB-1 TypeError: cannot read property 'total' of undefined")
            .show();
        eprintln!("notification {}", if shown.is_ok() { "sent" } else { "failed" });
    });
}

/// Brings the open window to the front, or opens a new one when it was closed.
async fn show_issue_window(issue_window: &mut Option<AnyWindowHandle>, cx: &mut AsyncApp) {
    cx.update(|cx| cx.activate(true));
    if let Some(window_handle) = issue_window {
        let activated = window_handle.update(cx, |_, window, _| window.activate_window());
        if activated.is_ok() {
            eprintln!("window brought to the front");
            return;
        }
    }
    let opening = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(960.), px(640.)), cx)),
            window_min_size: Some(size(px(760.), px(520.))),
            titlebar: Some(TitlebarOptions {
                title: Some("Bugbell GPUI trial".into()),
                ..TitlebarOptions::default()
            }),
            ..WindowOptions::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| IssueWindow::new(window, cx)))
    });
    match opening.await {
        Ok((window_handle, issue_view)) => {
            cx.update(|cx| {
                cx.observe_release(&issue_view, |_, _| eprintln!("window content freed"))
                    .detach();
            });
            *issue_window = Some(window_handle);
            eprintln!("window opened");
        }
        Err(error) => eprintln!("gpui-trial: cannot open the window: {error}"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SampleStatus {
    New,
    Later,
    Handled,
}

struct SampleIssue {
    short_id: &'static str,
    title: &'static str,
    project: &'static str,
    culprit: &'static str,
    level: &'static str,
    events: u32,
    users: u32,
    status: SampleStatus,
}

fn sample_issues() -> Vec<SampleIssue> {
    vec![
        SampleIssue {
            short_id: "WEB-1",
            title: "TypeError: cannot read property 'total' of undefined",
            project: "web-backend",
            culprit: "checkout/summary in renderTotal",
            level: "error",
            events: 128,
            users: 41,
            status: SampleStatus::New,
        },
        SampleIssue {
            short_id: "WEB-2",
            title: "Timeout while calling the payment service",
            project: "web-backend",
            culprit: "payments/client in charge",
            level: "error",
            events: 17,
            users: 9,
            status: SampleStatus::New,
        },
        SampleIssue {
            short_id: "WEB-3",
            title: "Slow query on the orders page",
            project: "web-backend",
            culprit: "orders/list in index",
            level: "warning",
            events: 302,
            users: 88,
            status: SampleStatus::Later,
        },
        SampleIssue {
            short_id: "APP-7",
            title: "Image upload fails for large files",
            project: "web-frontend",
            culprit: "upload/form in submit",
            level: "error",
            events: 6,
            users: 3,
            status: SampleStatus::Handled,
        },
    ]
}

struct IssueWindow {
    issues: Vec<SampleIssue>,
    selected_issue: usize,
    is_showing_all: bool,
    action_select: Entity<SelectState<SearchableVec<&'static str>>>,
    prompt: Entity<TextareaState>,
    message: SharedString,
    _subscriptions: Vec<Subscription>,
}

impl IssueWindow {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Theme::sync_system_appearance(Some(window), cx);
        let action_select = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(ACTIONS.to_vec()),
                Some(IndexPath::new(0)),
                window,
                cx,
            )
        });
        let prompt = cx.new(|cx| TextareaState::new(window, cx));
        let subscriptions = vec![
            cx.observe_window_appearance(window, |_, window, cx| {
                Theme::sync_system_appearance(Some(window), cx);
            }),
            cx.subscribe_in(
                &action_select,
                window,
                |this, _, _: &SelectEvent<SearchableVec<&'static str>>, window, cx| this.reset_prompt(window, cx),
            ),
        ];
        let mut issue_window = IssueWindow {
            issues: sample_issues(),
            selected_issue: 0,
            is_showing_all: false,
            action_select,
            prompt,
            message: SharedString::default(),
            _subscriptions: subscriptions,
        };
        issue_window.reset_prompt(window, cx);
        issue_window
    }

    fn select_issue(&mut self, issue_index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.selected_issue = issue_index;
        self.message = SharedString::default();
        self.reset_prompt(window, cx);
        cx.notify();
    }

    fn reset_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let action = self
            .action_select
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or(ACTIONS[0]);
        let issue = &self.issues[self.selected_issue];
        let prompt_text = format!(
            "Sentry issue {} in {}\n{}\nCulprit: {}\n\nTask: {}.\nRead the issue first, then tell me what you found.",
            issue.short_id, issue.project, issue.title, issue.culprit, action
        );
        self.prompt
            .update(cx, |prompt, cx| prompt.set_value(prompt_text, window, cx));
    }

    fn mark_selected(&mut self, status: SampleStatus, message: String, cx: &mut Context<Self>) {
        self.issues[self.selected_issue].status = status;
        self.message = message.into();
        cx.notify();
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut issue_list = v_flex().id("issue-list").flex_1().gap_1().px_2().overflow_y_scroll();
        for (issue_index, issue) in self.issues.iter().enumerate() {
            if !self.is_showing_all && issue.status != SampleStatus::New {
                continue;
            }
            issue_list = issue_list.child(
                ListItem::new(("issue", issue_index))
                    .accessibility_label(issue.short_id)
                    .selected(issue_index == self.selected_issue)
                    .rounded_md()
                    .py_2()
                    .on_click(cx.listener(move |this, _, window, cx| this.select_issue(issue_index, window, cx)))
                    .child(
                        v_flex()
                            .gap_1()
                            .child(
                                h_flex()
                                    .justify_between()
                                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(issue.short_id))
                                    .child(status_tag(issue.status)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .truncate()
                                    .child(issue.title),
                            ),
                    ),
            );
        }
        v_flex()
            .w(px(280.))
            .h_full()
            .flex_shrink_0()
            .gap_3()
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(cx.theme().border)
            .child(
                div().px_3().pt_3().child(
                    TabBar::new("issue-filter")
                        .segmented()
                        .selected_index(usize::from(self.is_showing_all))
                        .children([Tab::new().label("New"), Tab::new().label("All assigned")])
                        .on_click(cx.listener(|this, tab_index: &usize, _, cx| {
                            this.is_showing_all = *tab_index == 1;
                            cx.notify();
                        })),
                ),
            )
            .child(issue_list)
    }

    fn render_details(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let issue = &self.issues[self.selected_issue];
        let short_id = issue.short_id;
        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .p_5()
            .gap_4()
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("{} in {}", issue.short_id, issue.project)),
                            )
                            .child(status_tag(issue.status)),
                    )
                    .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(issue.title))
                    .child(div().text_sm().text_color(cx.theme().muted_foreground).child(format!(
                        "{} | {} events | {} users | {}",
                        issue.level, issue.events, issue.users, issue.culprit
                    ))),
            )
            .child(
                h_flex().gap_3().child(div().text_sm().child("Action")).child(
                    Select::new(&self.action_select)
                        .id("action")
                        .accessibility_label("Action")
                        .w(px(220.)),
                ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(Textarea::new(&self.prompt).aria_label("Prompt").w_full().h(px(280.))),
            )
            .child(
                h_flex()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.message.clone()),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new("later")
                                    .label("Later")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.mark_selected(
                                            SampleStatus::Later,
                                            format!("{short_id} kept for later"),
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("start")
                                    .primary()
                                    .label("Start in terminal")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.mark_selected(
                                            SampleStatus::Handled,
                                            format!("{short_id} would start here (trial only)"),
                                            cx,
                                        );
                                    })),
                            ),
                    ),
            )
    }
}

impl Render for IssueWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .size_full()
            .items_start()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.render_sidebar(cx))
            .child(self.render_details(cx))
    }
}

fn status_tag(status: SampleStatus) -> Tag {
    match status {
        SampleStatus::New => Tag::primary().small().child("New"),
        SampleStatus::Later => Tag::warning().small().child("Later"),
        SampleStatus::Handled => Tag::secondary().small().child("Handled"),
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::component::Root;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AppContext as _, Context, ElementId, TestAppContext, Window, px, size};

    use super::{IssueWindow, SampleStatus};

    #[gpui_kit::test]
    fn buttons_filter_and_prompt_work_in_a_headless_window(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let mut content = None;
        let window_handle = cx.open_window(
            size(px(960.), px(640.)),
            |window: &mut Window, cx: &mut Context<Root>| {
                let issue_view = cx.new(|cx| IssueWindow::new(window, cx));
                content = Some(issue_view.clone());
                Root::new(issue_view, window, cx)
            },
        );
        let issue_view = content.expect("the window ran its builder");
        let prompt_id: ElementId = cx.update(|cx| ("input", issue_view.read(cx).prompt.entity_id()).into());

        cx.update_window(window_handle.into(), |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find(("issue", 0usize)).is_some());
            assert!(window.try_find(("issue", 2usize)).is_none());

            window.within("issue-filter").click(1usize, cx);
            assert!(window.try_find(("issue", 2usize)).is_some());

            window.click(("issue", 1usize), cx);
            window.click(prompt_id, cx);
            window.input("typed ", cx);
            window.click("later", cx);
        })
        .expect("the window is open");

        cx.update(|cx| {
            let issue_window = issue_view.read(cx);
            assert_eq!(issue_window.selected_issue, 1);
            assert_eq!(issue_window.issues[1].status, SampleStatus::Later);
            assert_eq!(issue_window.message.as_ref(), "WEB-2 kept for later");
            let prompt_text = issue_window.prompt.read(cx).value();
            assert!(prompt_text.contains("typed "), "{prompt_text}");
            assert!(prompt_text.contains("WEB-2"), "{prompt_text}");
        });
    }
}
