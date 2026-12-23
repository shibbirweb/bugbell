use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, FocusHandle, FontWeight, Window, div, px, size};

use crate::ui::theme::SPACE_S;
use crate::ui::windows::{CloseWindow, WINDOW_CONTEXT, WindowKind, show};

/// Stands in for a window that is not rebuilt on GPUI yet.
pub struct ComingNextWindow {
    window_kind: WindowKind,
    focus_handle: FocusHandle,
}

pub fn open(window_kind: WindowKind, cx: &mut App) {
    let window_size = size(px(440.), px(200.));
    show(window_kind, window_size, window_size, cx, move |window, cx| {
        cx.new(|cx| {
            let focus_handle = cx.focus_handle();
            focus_handle.focus(window, cx);
            ComingNextWindow {
                window_kind,
                focus_handle,
            }
        })
    });
}

impl Render for ComingNextWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .key_context(WINDOW_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(|_: &CloseWindow, window, _| window.remove_window())
            .items_center()
            .justify_center()
            .gap(SPACE_S)
            .bg(cx.theme().sidebar)
            .text_color(cx.theme().foreground)
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.window_kind.title()),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("This window comes next."),
            )
    }
}
