use gpui_kit::component::Sizable as _;
use gpui_kit::component::tag::Tag;
use gpui_kit::prelude::*;
use gpui_kit::{Hsla, SharedString, px, transparent_black};

/// A quiet badge: the text in `tint` on a light wash of the same colour.
pub fn badge(text: impl Into<SharedString>, tint: Hsla) -> Tag {
    shaped(Tag::custom(tint.opacity(0.14), tint, transparent_black()), text)
}

/// A badge in the accent colour, for what needs the user.
pub fn accent_badge(text: impl Into<SharedString>) -> Tag {
    shaped(Tag::primary(), text)
}

fn shaped(tag: Tag, text: impl Into<SharedString>) -> Tag {
    let text: SharedString = text.into();
    tag.small()
        .rounded_full()
        .flex_shrink_0()
        .text_size(px(11.))
        .child(text)
}
