use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::actions::watch_status::WatchStatus;
use crate::app::App;
use crate::config::paths::AppPaths;
use crate::jobs::check_assignments::{PollCommand, start_polling};
use crate::models::issue::{Issue, IssueRecord};
use crate::services::login_item::LoginItem;
use crate::services::watcher::{Watcher, WatcherServices};
use crate::support::errors::AppError;
use crate::ui::tray::Tray;

pub mod handlers;
pub mod tray;

slint::include_modules!();

/// Everything the UI thread owns. Tray menu events and poll results reach it through `invoke_from_event_loop`
/// closures, which must be `Send`, so it lives in a thread local instead of being captured.
pub struct UiContext {
    pub paths: AppPaths,
    pub services: WatcherServices,
    pub login_item: Arc<dyn LoginItem + Send + Sync>,
    pub watcher: RefCell<Watcher>,
    pub poll_commands: Sender<PollCommand>,
    pub settings_window: SettingsWindow,
    pub issue_window: IssueWindow,
    pub templates_window: TemplatesWindow,
    pub tray: RefCell<Option<Tray>>,
    pub watch_status: RefCell<WatchStatus>,
    pub listed_issues: RefCell<Vec<(String, IssueRecord)>>,
    pub shown_limit: Cell<usize>,
}

thread_local! {
    static CONTEXT: RefCell<Option<Rc<UiContext>>> = const { RefCell::new(None) };
}

/// Runs the tray app until Quit: no window opens by itself, except Settings when no token is saved yet.
pub fn run(configured_app: App) -> Result<(), slint::PlatformError> {
    let App {
        paths,
        watcher,
        services,
        login_item,
        startup_error,
    } = configured_app;
    let settings_window = SettingsWindow::new()?;
    let issue_window = IssueWindow::new()?;
    let templates_window = TemplatesWindow::new()?;
    let poll_commands = start_polling(
        services.issue_source.clone(),
        services.secret_store.clone(),
        watcher.settings().clone(),
        |fetch_result| {
            let _ = slint::invoke_from_event_loop(move || with_context(|context| context.apply_poll(fetch_result)));
        },
    );
    let context = Rc::new(UiContext {
        paths,
        services,
        login_item,
        watcher: RefCell::new(watcher),
        poll_commands,
        settings_window,
        issue_window,
        templates_window,
        tray: RefCell::new(None),
        watch_status: RefCell::new(WatchStatus {
            last_error: startup_error,
            ..WatchStatus::default()
        }),
        listed_issues: RefCell::new(Vec::new()),
        shown_limit: Cell::new(0),
    });
    install(context);
    tray::forward_menu_events();
    // The macOS tray must be created on the main thread once the event loop runs.
    slint::Timer::single_shot(Duration::from_millis(0), || with_context(|context| context.start()));

    let run_result = slint::run_event_loop_until_quit();
    with_context(|context| context.send_poll_command(PollCommand::Quit));
    run_result
}

/// Keeps the UI context for this thread and wires the windows' callbacks to their handlers.
pub fn install(context: Rc<UiContext>) {
    CONTEXT.with(|cell| *cell.borrow_mut() = Some(context));
    with_context(|context| {
        handlers::settings::wire(context);
        handlers::issues::wire(context);
        handlers::templates::wire(context);
    });
}

/// Runs `action` with the UI context. The `Rc` is cloned out first, so `action` may call `with_context` again.
pub fn with_context(action: impl FnOnce(&UiContext)) {
    let context = CONTEXT.with(|cell| cell.borrow().clone());
    if let Some(context) = context {
        action(&context);
    }
}

pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

impl UiContext {
    fn start(&self) {
        match Tray::build() {
            Ok(tray) => *self.tray.borrow_mut() = Some(tray),
            Err(message) => {
                eprintln!("bugbell: cannot create the menu bar icon: {message}");
                let _ = slint::quit_event_loop();
                return;
            }
        }
        self.refresh_tray();
        if !self.has_token() {
            handlers::settings::open(self);
        }
    }

    pub fn apply_poll(&self, fetch_result: Result<Vec<Issue>, AppError>) {
        let outcome = self.watcher.borrow_mut().apply_poll(fetch_result, unix_now());
        self.watch_status.borrow_mut().record_poll(outcome);
        self.refresh_tray();
    }

    pub fn set_pending_count(&self, pending_count: usize) {
        self.watch_status.borrow_mut().pending_count = pending_count;
        self.refresh_tray();
    }

    pub fn toggle_pause(&self) {
        let is_paused = !self.watch_status.borrow().is_paused;
        self.watch_status.borrow_mut().is_paused = is_paused;
        if is_paused {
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
        if let Some(tray) = self.tray.borrow().as_ref() {
            tray.show_status(&self.watch_status.borrow());
        }
    }
}
