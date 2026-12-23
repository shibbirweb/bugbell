use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui_kit::{App, Global, QuitMode};

use crate::actions::describe_issue::clock_time;
use crate::actions::watch_status::WatchStatus;
use crate::config::paths::AppPaths;
use crate::jobs::check_assignments::{PollCommand, start_polling};
use crate::models::issue::Issue;
use crate::services::login_item::LoginItem;
use crate::services::notifier::NotificationTarget;
use crate::services::running_instance::RunningInstance;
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
    /// The desktop shows no tray icon, so the windows are all there is.
    pub has_no_tray: bool,
    pub watch_status: WatchStatus,
    pub windows: HashMap<WindowKind, WindowSlot>,
    /// What the user clicked in a notification, until the Issue window shows it.
    pub clicked_notification: Option<NotificationTarget>,
}

impl Global for UiContext {}

/// What other threads send to the UI thread.
pub enum UiEvent {
    PollFinished(Result<Vec<Issue>, AppError>),
    MenuClicked(String),
}

/// Runs the tray app until Quit: no window opens by itself, except Settings when no token is saved yet.
pub fn run(configured_app: crate::app::App, running_instance: Option<RunningInstance>) {
    let crate::app::App {
        paths,
        watcher,
        services,
        details_source,
        login_item,
        notification_clicks,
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
        has_no_tray: false,
        watch_status: WatchStatus {
            last_error: startup_error,
            ..WatchStatus::default()
        },
        windows: HashMap::new(),
        clicked_notification: None,
    };
    let application = gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .with_quit_mode(QuitMode::Explicit);
    // On macOS headless means no Dock icon and no app menu; windows still open. On other systems none would.
    #[cfg(target_os = "macos")]
    let application = application.with_windowing(gpui_kit::WindowingRequest::Headless);
    application.run(move |cx| {
        // The taskbar and the notifications then know the windows as one app.
        #[cfg(target_os = "windows")]
        cx.set_app_identity(crate::config::paths::APP_ID, "Bugbell");
        install(context, cx);
        receive_events(events, cx);
        receive_notification_clicks(notification_clicks, cx);
        start(cx);
        watch_quiet_hours(cx);
        if let Some(running_instance) = running_instance {
            follow_second_starts(running_instance, cx);
        }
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

fn receive_notification_clicks(clicks: async_channel::Receiver<NotificationTarget>, cx: &mut App) {
    cx.spawn(async move |cx| {
        while let Ok(target) = clicks.recv().await {
            cx.update(|cx| windows::issues::open_from_notification(target, cx));
        }
    })
    .detach();
}

/// Looks at the clock once a minute, because a timer until the end of the quiet hours stands still while the computer
/// sleeps. The windows hear of it only when the quiet hours begin or end.
fn watch_quiet_hours(cx: &mut App) {
    cx.spawn::<_, ()>(async move |cx| {
        loop {
            cx.background_executor().timer(Duration::from_secs(60)).await;
            cx.update(|cx| {
                let now = unix_now();
                if cx.global::<UiContext>().has_new_quiet_time(now) {
                    cx.global_mut::<UiContext>().follow_quiet_hours(now);
                }
            });
        }
    })
    .detach();
}

/// Starting Bugbell again brings up the one that runs, with what the user most likely wants to see.
fn follow_second_starts(running_instance: RunningInstance, cx: &mut App) {
    cx.spawn::<_, ()>(async move |cx| {
        loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            if running_instance.take_show_request() {
                cx.update(|cx| {
                    if cx.global::<UiContext>().has_token() {
                        windows::issues::open(cx);
                    } else {
                        windows::settings::open(cx);
                    }
                });
            }
        }
    })
    .detach();
}

fn start(cx: &mut App) {
    match Tray::build() {
        Ok(tray) => cx.global_mut::<UiContext>().tray = Some(tray),
        Err(message) => {
            eprintln!("bugbell: cannot create the menu bar icon: {message}");
            if cfg!(target_os = "macos") {
                cx.quit();
                return;
            }
            run_without_tray(cx);
        }
    }
    cx.global::<UiContext>().refresh_tray();
    if !cx.global::<UiContext>().has_token() {
        windows::settings::open(cx);
    }
    #[cfg(target_os = "linux")]
    if cx.global::<UiContext>().tray.is_some() {
        look_for_tray_host(cx);
    }
}

/// At login Bugbell may start before the part of the desktop that shows tray icons, so it gets a few seconds.
#[cfg(target_os = "linux")]
fn look_for_tray_host(cx: &mut App) {
    cx.spawn(async move |cx| {
        for _ in 0..5 {
            let has_tray_host = cx
                .background_executor()
                .spawn(async { crate::services::tray_host::has_tray_host() })
                .await;
            if has_tray_host {
                return;
            }
            cx.background_executor().timer(Duration::from_secs(1)).await;
        }
        cx.update(run_without_tray);
    })
    .detach();
}

/// Opens the Issue window, which says why it is there. Nothing else could bring a window back, so closing the last one
/// quits Bugbell.
pub fn run_without_tray(cx: &mut App) {
    cx.global_mut::<UiContext>().has_no_tray = true;
    cx.set_quit_mode(QuitMode::LastWindowClosed);
    windows::issues::open(cx);
}

impl UiContext {
    pub fn apply_poll(&mut self, fetch_result: Result<Vec<Issue>, AppError>) {
        let now = unix_now();
        let outcome = self.watcher.apply_poll(fetch_result, now);
        self.watch_status.record_poll(outcome);
        self.follow_quiet_hours(now);
    }

    pub fn has_new_quiet_time(&self, now: i64) -> bool {
        self.quiet_time(now) != self.watch_status.quiet_until
    }

    /// Shows in the tray whether it is quiet, and notifies what was held once it no longer is. Paused, nothing is
    /// notified; the check after Resume does it.
    pub fn follow_quiet_hours(&mut self, now: i64) {
        self.watch_status.quiet_until = self.quiet_time(now);
        if !self.watch_status.is_paused
            && let Err(error) = self.watcher.release_held_issues(now)
        {
            self.watch_status.last_error = Some(error.to_string());
        }
        self.refresh_tray();
    }

    fn quiet_time(&self, now: i64) -> Option<String> {
        let quiet_until = self.watcher.quiet_until(now)?;
        Some(clock_time(quiet_until, self.watcher.time_zone()))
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
