//! Part 1 spike: tray icon, Slint event loop with no window, a window shown and hidden from
//! the tray, a desktop notification and a keychain round trip. Part 5 replaces this file.

use std::cell::RefCell;
use std::sync::Arc;
use std::time::Duration;

use slint::ComponentHandle;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

slint::include_modules!();

const MENU_SHOW: &str = "show";
const MENU_NOTIFY: &str = "notify";
const MENU_KEYCHAIN: &str = "keychain";
const MENU_QUIT: &str = "quit";

const SPIKE_SERVICE: &str = "bugbell-spike";
const SPIKE_ACCOUNT: &str = "sentry-token";

thread_local! {
    static TRAY: RefCell<Option<TrayIcon>> = const { RefCell::new(None) };
    static WINDOW: RefCell<Option<SpikeWindow>> = const { RefCell::new(None) };
}

fn main() -> Result<(), slint::PlatformError> {
    let window = SpikeWindow::new()?;
    let weak_window = window.as_weak();
    window.on_close_clicked(move || {
        if let Some(spike_window) = weak_window.upgrade() {
            let _ = spike_window.hide();
        }
    });
    WINDOW.with(|cell| *cell.borrow_mut() = Some(window));

    // Menu events arrive on whatever thread muda uses; hop to the Slint UI thread.
    MenuEvent::set_event_handler(Some(Arc::new(|event: MenuEvent| {
        let menu_id = event.id.0.clone();
        let _ = slint::invoke_from_event_loop(move || handle_menu(&menu_id));
    })));

    // tray-icon on macOS must be created on the main thread after the event loop runs.
    slint::Timer::single_shot(Duration::from_millis(0), || match build_tray() {
        Ok(tray) => {
            TRAY.with(|cell| *cell.borrow_mut() = Some(tray));
            println!("tray ok (pid {})", std::process::id());
        }
        Err(error) => {
            eprintln!("tray failed: {error}");
            let _ = slint::quit_event_loop();
        }
    });

    slint::run_event_loop_until_quit()
}

fn build_tray() -> Result<TrayIcon, String> {
    let menu = Menu::new();
    let show_item = MenuItem::with_id(MENU_SHOW, "Show window", true, None);
    let notify_item = MenuItem::with_id(MENU_NOTIFY, "Notify", true, None);
    let keychain_item = MenuItem::with_id(MENU_KEYCHAIN, "Keychain test", true, None);
    let quit_item = MenuItem::with_id(MENU_QUIT, "Quit", true, None);
    menu.append_items(&[
        &show_item,
        &notify_item,
        &keychain_item,
        &PredefinedMenuItem::separator(),
        &quit_item,
    ])
    .map_err(|error| error.to_string())?;

    let icon = circle_icon(32).map_err(|error| error.to_string())?;
    with_platform_icon(TrayIconBuilder::new(), icon)
        .with_menu(Box::new(menu))
        .with_tooltip("Bugbell spike")
        .build()
        .map_err(|error| error.to_string())
}

/// macOS draws the icon as a template so it follows the light or dark menu bar.
#[cfg(target_os = "macos")]
fn with_platform_icon(builder: TrayIconBuilder, icon: Icon) -> TrayIconBuilder {
    builder.with_icon_templated(icon)
}

#[cfg(not(target_os = "macos"))]
fn with_platform_icon(builder: TrayIconBuilder, icon: Icon) -> TrayIconBuilder {
    builder.with_icon(icon)
}

/// A filled black circle with transparent corners; template mode lets macOS tint it.
fn circle_icon(size: u32) -> Result<Icon, tray_icon::BadIcon> {
    let center = (size as f32 - 1.0) / 2.0;
    let radius = size as f32 / 2.0 - 2.0;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let alpha = if (dx * dx + dy * dy).sqrt() <= radius { 255 } else { 0 };
            rgba.extend_from_slice(&[0, 0, 0, alpha]);
        }
    }
    Icon::from_rgba(rgba, size, size)
}

fn handle_menu(menu_id: &str) {
    match menu_id {
        MENU_SHOW => WINDOW.with(|cell| {
            if let Some(spike_window) = cell.borrow().as_ref() {
                match spike_window.show() {
                    Ok(()) => println!("window shown"),
                    Err(error) => eprintln!("window show failed: {error}"),
                }
            }
        }),
        MENU_NOTIFY => send_notification(),
        MENU_KEYCHAIN => keychain_round_trip(),
        MENU_QUIT => {
            println!("quit");
            let _ = slint::quit_event_loop();
        }
        other => eprintln!("unknown menu item: {other}"),
    }
}

fn send_notification() {
    // Off the UI thread, in case the platform call blocks.
    std::thread::spawn(|| {
        let result = notify_rust::Notification::new()
            .summary("Bugbell spike")
            .body("WEB-1A TypeError: example issue assigned to you")
            .show();
        match result {
            Ok(_) => println!("notification sent"),
            Err(error) => eprintln!("notification failed: {error}"),
        }
    });
}

/// Writes a fake token, reads it back, compares and deletes it. Never prints the value.
fn keychain_round_trip() {
    let outcome = (|| -> Result<bool, keyring::Error> {
        let entry = keyring::Entry::new(SPIKE_SERVICE, SPIKE_ACCOUNT)?;
        let fake_token = "test-token";
        entry.set_password(fake_token)?;
        let read_back = entry.get_password()?;
        entry.delete_credential()?;
        Ok(read_back == fake_token)
    })();
    match outcome {
        Ok(true) => println!("keychain ok"),
        Ok(false) => eprintln!("keychain mismatch"),
        Err(error) => eprintln!("keychain error: {}", keychain_error_kind(&error)),
    }
}

fn keychain_error_kind(error: &keyring::Error) -> &'static str {
    match error {
        keyring::Error::NoEntry => "no entry",
        keyring::Error::NoDefaultStore => "no default store",
        keyring::Error::PlatformFailure(_) => "platform failure",
        keyring::Error::NoStorageAccess(_) => "no storage access",
        _ => "other",
    }
}
