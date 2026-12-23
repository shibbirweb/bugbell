use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{IndentInline, OutdentInline, Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Entity, div, relative};

/// A monospace editor that fills the space left in its column.
pub fn text_editor(text: &Entity<TextareaState>, label: &'static str, cx: &App) -> Div {
    text_editor_with(text, label, cx, |textarea| textarea)
}

/// Like `text_editor`, with changes to the text area itself, such as making it read-only.
pub fn text_editor_with(
    text: &Entity<TextareaState>,
    label: &'static str,
    cx: &App,
    adjust: impl FnOnce(Textarea) -> Textarea,
) -> Div {
    let textarea = Textarea::new(text)
        .aria_label(label)
        .h(relative(1.))
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(cx.theme().mono_font_size);
    // The text area would type a tab character, so Tab is taken before it gets there.
    div()
        .flex_1()
        .min_h_0()
        .capture_action(|_: &IndentInline, window, cx| {
            window.focus_next(cx);
            cx.stop_propagation();
        })
        .capture_action(|_: &OutdentInline, window, cx| {
            window.focus_prev(cx);
            cx.stop_propagation();
        })
        .child(adjust(textarea))
}
