use gpui_kit::prelude::*;
use gpui_kit::{
    AnyWindowHandle, App, Entity, KeyBinding, Pixels, Size, TitlebarOptions, Window, WindowBounds, WindowOptions,
};

use crate::ui::{UiContext, theme};

mod badge;
mod filter_panel;
mod issue_details;
mod issue_history;
pub mod issues;
pub mod settings;
mod sidebar;
mod status;
pub mod templates;
mod text_editor;
#[cfg(target_os = "linux")]
mod window_frame;

/// The key context every window's outer element sets, so Escape reaches it from any control.
const WINDOW_CONTEXT: &str = "BugbellWindow";

gpui_kit::actions!(bugbell, [CloseWindow]);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WindowKind {
    Settings,
    Issues,
    Templates,
}

/// Windows open a moment after they are asked for, so a second click must not open a second one.
#[derive(Clone, Copy)]
pub enum WindowSlot {
    Opening,
    Open(AnyWindowHandle),
}

impl WindowKind {
    pub fn title(self) -> &'static str {
        match self {
            WindowKind::Settings => "Bugbell Settings",
            WindowKind::Issues => "Review Issues",
            WindowKind::Templates => "Prompt Templates",
        }
    }
}

pub fn bind_keys(cx: &mut App) {
    let close_shortcut = if cfg!(target_os = "macos") { "cmd-w" } else { "ctrl-w" };
    cx.bind_keys([
        KeyBinding::new("escape", CloseWindow, Some(WINDOW_CONTEXT)),
        KeyBinding::new(close_shortcut, CloseWindow, Some(WINDOW_CONTEXT)),
    ]);
    sidebar::bind_keys(cx);
    issues::bind_keys(cx);
    issue_details::bind_keys(cx);
}

/// Brings the window of this kind to the front, or opens it when there is none.
fn show<V: Render>(
    window_kind: WindowKind,
    window_size: Size<Pixels>,
    minimum_size: Size<Pixels>,
    cx: &mut App,
    build_content: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) {
    match cx.global::<UiContext>().windows.get(&window_kind).copied() {
        Some(WindowSlot::Opening) => return,
        Some(WindowSlot::Open(window_handle)) => {
            cx.activate(true);
            if window_handle
                .update(cx, |_, window, _| window.activate_window())
                .is_ok()
            {
                return;
            }
        }
        None => cx.activate(true),
    }
    set_slot(window_kind, Some(WindowSlot::Opening), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, window_size, cx)),
        window_min_size: Some(minimum_size),
        titlebar: Some(TitlebarOptions {
            title: Some(window_kind.title().into()),
            ..TitlebarOptions::default()
        }),
        #[cfg(target_os = "linux")]
        app_id: Some(crate::config::paths::APP_ID.to_string()),
        ..WindowOptions::default()
    };
    let opening = gpui_kit::open_window(options, cx, move |window, cx| {
        theme::follow_system(window, cx);
        window
            .observe_window_appearance(|window, cx| theme::follow_system(window, cx))
            .detach();
        let content = build_content(window, cx);
        in_window_frame(window_kind, content, cx)
    });
    cx.spawn(async move |cx| {
        let window_slot = match opening.await {
            Ok((window_handle, _)) => Some(WindowSlot::Open(window_handle)),
            Err(error) => {
                eprintln!("bugbell: cannot open {}: {error}", window_kind.title());
                None
            }
        };
        cx.update(|cx| set_slot(window_kind, window_slot, cx));
    })
    .detach();
}

#[cfg(target_os = "linux")]
fn in_window_frame<V: Render>(
    window_kind: WindowKind,
    content: Entity<V>,
    cx: &mut App,
) -> Entity<window_frame::WindowFrame> {
    cx.new(|_| window_frame::WindowFrame::new(window_kind.title(), content.into()))
}

#[cfg(not(target_os = "linux"))]
fn in_window_frame<V: Render>(_: WindowKind, content: Entity<V>, _: &mut App) -> Entity<V> {
    content
}

fn set_slot(window_kind: WindowKind, window_slot: Option<WindowSlot>, cx: &mut App) {
    let windows = &mut cx.global_mut::<UiContext>().windows;
    match window_slot {
        Some(window_slot) => windows.insert(window_kind, window_slot),
        None => windows.remove(&window_kind),
    };
}
