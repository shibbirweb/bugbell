use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, FocusHandle, KeyBinding, Pixels, Role, ScrollHandle, SharedString,
    TestSupportExt as _, Window, div, px, transparent_black,
};

use crate::ui::theme::SPACE_S;

/// The key context of the list, so the arrow keys move through it and not through text fields.
pub(super) const LIST_CONTEXT: &str = "BugbellList";

pub const SIDEBAR_WIDTH: Pixels = px(288.);

gpui_kit::actions!(bugbell, [SelectPrevious, SelectNext]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectPrevious, Some(LIST_CONTEXT)),
        KeyBinding::new("down", SelectNext, Some(LIST_CONTEXT)),
    ]);
}

/// The column on the left of a window.
pub fn sidebar(cx: &App) -> Div {
    v_flex()
        .w(SIDEBAR_WIDTH)
        .h_full()
        .flex_shrink_0()
        .bg(cx.theme().sidebar)
        .border_r_1()
        .border_color(cx.theme().border)
}

/// The list in a sidebar. The window handles `SelectPrevious` and `SelectNext`.
pub struct SidebarList {
    focus_handle: FocusHandle,
    scroll_handle: ScrollHandle,
}

impl SidebarList {
    pub fn new(cx: &App) -> SidebarList {
        SidebarList {
            focus_handle: cx.focus_handle().tab_stop(true),
            scroll_handle: ScrollHandle::new(),
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus_handle.focus(window, cx);
    }

    pub fn scroll_to_row(&self, row_position: usize) {
        self.scroll_handle.scroll_to_item(row_position);
    }

    pub fn render(&self, list_id: &'static str, label: &'static str, rows: Vec<AnyElement>, cx: &App) -> Div {
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                v_flex()
                    .id(list_id)
                    .test_support()
                    .role(Role::ListBox)
                    .aria_label(label)
                    .key_context(LIST_CONTEXT)
                    .track_focus(&self.focus_handle)
                    .size_full()
                    .p(SPACE_S)
                    .gap(px(2.))
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(transparent_black())
                    .focus_visible(|style| style.border_color(cx.theme().ring))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll_handle)
                    .children(rows),
            )
            .vertical_scrollbar(&self.scroll_handle)
    }
}

pub fn list_row(
    row_id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    is_selected: bool,
    content: impl IntoElement,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let hover_color = cx.theme().foreground.opacity(0.06);
    let selected_opacity = if cx.theme().is_dark() { 0.15 } else { 0.24 };
    let selected_color = cx.theme().primary.opacity(selected_opacity);
    div()
        .id(row_id)
        .test_support()
        .role(Role::ListBoxOption)
        .aria_label(label)
        .aria_selected(is_selected)
        .w_full()
        .flex_shrink_0()
        .px(px(10.))
        .py(SPACE_S)
        .rounded(cx.theme().radius)
        .map(|row| {
            if is_selected {
                row.bg(selected_color)
            } else {
                row.hover(move |style| style.bg(hover_color))
            }
        })
        .on_click(on_click)
        .child(content)
        .into_any_element()
}
