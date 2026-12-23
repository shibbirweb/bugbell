use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Hsla, Role, SharedString, TestSupportExt as _, div, px};

/// A message for the user, drawn with an icon and a colour for its tone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    tone: Tone,
    message: SharedString,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Success,
    Warning,
    Error,
}

impl Status {
    pub fn new(tone: Tone, message: impl Into<SharedString>) -> Status {
        Status {
            tone,
            message: message.into(),
        }
    }

    pub fn render(&self, status_id: &'static str, cx: &App) -> AnyElement {
        let (icon_name, color): (IconName, Hsla) = match self.tone {
            Tone::Neutral => (IconName::Info, cx.theme().muted_foreground),
            Tone::Success => (IconName::CircleCheck, cx.theme().success),
            Tone::Warning => (IconName::TriangleAlert, cx.theme().warning),
            Tone::Error => (IconName::CircleX, cx.theme().danger),
        };
        h_flex()
            .id(status_id)
            .test_support()
            .role(Role::Status)
            .aria_label(self.message.clone())
            .w_full()
            .items_start()
            .gap(px(6.))
            .text_sm()
            .text_color(color)
            .child(Icon::new(icon_name).small().flex_shrink_0().mt(px(4.)))
            .child(div().flex_1().min_w_0().child(self.message.clone()))
            .into_any_element()
    }
}
