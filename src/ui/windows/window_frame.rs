use gpui_kit::component::{TitleBar, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyView, Context, Decorations, SharedString, Window, div};

/// A window's content below a title bar of its own. Some Linux desktops, GNOME on Wayland among them, leave drawing it
/// to the app; without one the window could not be moved or closed with the mouse.
pub struct WindowFrame {
    title: SharedString,
    content: AnyView,
}

impl WindowFrame {
    pub fn new(title: &'static str, content: AnyView) -> WindowFrame {
        WindowFrame {
            title: title.into(),
            content,
        }
    }
}

impl Render for WindowFrame {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let has_no_title_bar = matches!(window.window_decorations(), Decorations::Client { .. });
        v_flex()
            .size_full()
            .when(has_no_title_bar, |frame| {
                frame.child(TitleBar::new().child(self.title.clone()))
            })
            .child(div().flex_1().min_h_0().w_full().child(self.content.clone()))
    }
}
