use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui_kit::{App, Global, QuitMode, WindowingRequest};

use crate::actions::watch_status::WatchStatus;
use crate::config::paths::AppPaths;
use crate::jobs::check_assignments::{PollCommand, start_polling};
use crate::models::issue::Issue;
use crate::services::login_item::LoginItem;
use crate::services::sentry_details::DetailsSource;
use crate::services::watcher::{Watcher, WatcherServices};
use crate::support::errors::AppError;
use crate::ui::tray::Tray;
use crate::ui::windows::{WindowKind, WindowSlot};

pub mod theme;
pub mod tray;
pub mod windows;

/// Everything the UI thread owns, kept as a GPUI global so windows, menu clicks and poll results share it.
pub struct UiContext {
    pub paths: AppPaths,
    pub services: WatcherServices,
    /// Only the Issue window reads through it.
    pub details_source: Arc<dyn DetailsSource + Send + Sync>,
    pub login_item: Arc<dyn LoginItem + Send + Sync>,
    pub watcher: Watcher,
    pub poll_commands: Sender<PollCommand>,
    pub tray: Option<Tray>,
    pub watch_status: WatchStatus,
    pub windows: HashMap<WindowKind, WindowSlot>,
}

impl Global for UiContext {}

/// What other threads send to the UI thread.
pub enum UiEvent {
    PollFinished(Result<Vec<Issue>, AppError>),
    MenuClicked(String),
}

/// Runs the tray app until Quit: no window opens by itself, except Settings when no token is saved yet.
pub fn run(configured_app: crate::app::App) {
    let crate::app::App {
        paths,
        watcher,
        services,
        details_source,
        login_item,
        startup_error,
    } = configured_app;
    let (event_sender, events) = async_channel::unbounded();
    tray::forward_menu_events(event_sender.clone());
    let poll_commands = start_polling(
        services.issue_source.clone(),
        services.secret_store.clone(),
        watcher.settings().clone(),
        move |fetch_result| {
            let _ = event_sender.try_send(UiEvent::PollFinished(fetch_result));
        },
    );
    let context = UiContext {
        paths,
        services,
        details_source,
        login_item,
        watcher,
        poll_commands,
        tray: None,
        watch_status: WatchStatus {
            last_error: startup_error,
            ..WatchStatus::default()
        },
        windows: HashMap::new(),
    };
    // Headless means no Dock icon and no app menu; windows still open.
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .with_quit_mode(QuitMode::Explicit)
        .with_windowing(WindowingRequest::Headless)
        .run(move |cx| {
            install(context, cx);
            receive_events(events, cx);
            start(cx);
        });
}

/// Sets GPUI up with the UI context and the keys every window shares.
pub fn install(context: UiContext, cx: &mut App) {
    gpui_kit::init(cx);
    cx.set_global(context);
    windows::bind_keys(cx);
    // On macOS quitting ends the process inside the event loop, so nothing after it would run.
    cx.on_app_quit(|cx| {
        cx.global::<UiContext>().send_poll_command(PollCommand::Quit);
        async {}
    })
    .detach();
}

pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

fn receive_events(events: async_channel::Receiver<UiEvent>, cx: &mut App) {
    cx.spawn(async move |cx| {
        while let Ok(event) = events.recv().await {
            cx.update(|cx| match event {
                UiEvent::PollFinished(fetch_result) => cx.global_mut::<UiContext>().apply_poll(fetch_result),
                UiEvent::MenuClicked(menu_id) => tray::handle_menu(&menu_id, cx),
            });
        }
    })
    .detach();
}

fn start(cx: &mut App) {
    match Tray::build() {
        Ok(tray) => cx.global_mut::<UiContext>().tray = Some(tray),
        Err(message) => {
            eprintln!("bugbell: cannot create the menu bar icon: {message}");
            cx.quit();
            return;
        }
    }
    cx.global::<UiContext>().refresh_tray();
    if !cx.global::<UiContext>().has_token() {
        windows::settings::open(cx);
    }
}

impl UiContext {
    pub fn apply_poll(&mut self, fetch_result: Result<Vec<Issue>, AppError>) {
        let outcome = self.watcher.apply_poll(fetch_result, unix_now());
        self.watch_status.record_poll(outcome);
        self.refresh_tray();
    }

    pub fn set_pending_count(&mut self, pending_count: usize) {
        self.watch_status.pending_count = pending_count;
        self.refresh_tray();
    }

    pub fn toggle_pause(&mut self) {
        self.watch_status.is_paused = !self.watch_status.is_paused;
        if self.watch_status.is_paused {
            self.send_poll_command(PollCommand::Pause);
        } else {
            self.send_poll_command(PollCommand::Resume);
        }
        self.refresh_tray();
    }

    pub fn send_poll_command(&self, poll_command: PollCommand) {
        let _ = self.poll_commands.send(poll_command);
    }

    pub fn has_token(&self) -> bool {
        matches!(self.services.secret_store.get_token(), Ok(Some(token)) if !token.is_empty())
    }

    fn refresh_tray(&self) {
        if let Some(tray) = &self.tray {
            tray.show_status(&self.watch_status);
        }
    }
}
