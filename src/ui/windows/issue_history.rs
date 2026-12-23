use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, ClickEvent, Role, SharedString, TestSupportExt as _, Window, div, px};

use crate::actions::describe_issue::count_text;
use crate::actions::describe_session::describe_session;
use crate::models::history::StartedSession;
use crate::ui::theme::SPACE_S;

/// The last time Claude was started for the issue. The times before it are folded, and scroll when there are many.
/// Nothing when Claude was never started.
pub fn render_history(
    sessions: &[StartedSession],
    is_open: bool,
    now: i64,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Option<AnyElement> {
    let (latest, earlier) = sessions.split_first()?;
    let latest_text: SharedString = describe_session(latest, now).into();
    let hover_color = cx.theme().foreground.opacity(0.06);
    let arrow = if is_open {
        IconName::ChevronDown
    } else {
        IconName::ChevronRight
    };
    let toggle_label = count_text(earlier.len() as u64, "earlier session", "earlier sessions");
    let toggle = (!earlier.is_empty()).then(|| {
        h_flex()
            .id("earlier-sessions")
            .test_support()
            .role(Role::Button)
            .aria_label(toggle_label)
            .aria_expanded(is_open)
            .flex_shrink_0()
            .px(px(4.))
            .gap(px(3.))
            .rounded(px(4.))
            .hover(move |style| style.bg(hover_color))
            .on_click(on_toggle)
            .child(Icon::new(arrow).xsmall())
            .child(format!("{} earlier", earlier.len()))
    });
    let earlier_list = (is_open && !earlier.is_empty()).then(|| {
        v_flex()
            .id("earlier-session-list")
            .max_h(px(88.))
            .overflow_y_scroll()
            .gap(px(2.))
            .children(earlier.iter().enumerate().map(|(position, session)| {
                let text: SharedString = describe_session(session, now).into();
                div()
                    .id(("earlier-session", position))
                    .test_support()
                    .role(Role::Label)
                    .aria_label(text.clone())
                    .flex_shrink_0()
                    .truncate()
                    .child(text)
            }))
    });
    Some(
        v_flex()
            .gap(px(4.))
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(
                h_flex()
                    .gap(SPACE_S)
                    .child(
                        div()
                            .id("latest-session")
                            .test_support()
                            .role(Role::Label)
                            .aria_label(latest_text.clone())
                            .min_w_0()
                            .truncate()
                            .child(latest_text),
                    )
                    .children(toggle),
            )
            .children(earlier_list)
            .into_any_element(),
    )
}
