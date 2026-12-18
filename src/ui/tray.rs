use std::sync::Arc;

use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::actions::watch_status::WatchStatus;
use crate::jobs::check_assignments::PollCommand;
use crate::ui::handlers;
use crate::ui::with_context;

const MENU_STATUS: &str = "status";
const MENU_REVIEW: &str = "review";
const MENU_CHECK_NOW: &str = "check-now";
const MENU_PAUSE: &str = "pause";
const MENU_SETTINGS: &str = "settings";
const MENU_TEMPLATES: &str = "templates";
const MENU_QUIT: &str = "quit";

/// The menu bar icon and the menu items whose text or state follows the watch status.
pub struct Tray {
    icon: TrayIcon,
    status_item: MenuItem,
    review_item: MenuItem,
    check_now_item: MenuItem,
    pause_item: MenuItem,
}

impl Tray {
    pub fn build() -> Result<Tray, String> {
        let status_item = MenuItem::with_id(MENU_STATUS, "Starting", false, None);
        let review_item = MenuItem::with_id(MENU_REVIEW, "Review issues", true, None);
        let check_now_item = MenuItem::with_id(MENU_CHECK_NOW, "Check now", true, None);
        let pause_item = MenuItem::with_id(MENU_PAUSE, "Pause", true, None);
        let settings_item = MenuItem::with_id(MENU_SETTINGS, "Settings...", true, None);
        let templates_item = MenuItem::with_id(MENU_TEMPLATES, "Prompt templates...", true, None);
        let quit_item = MenuItem::with_id(MENU_QUIT, "Quit Bugbell", true, None);
        let menu = Menu::new();
        menu.append_items(&[
            &status_item,
            &PredefinedMenuItem::separator(),
            &review_item,
            &check_now_item,
            &pause_item,
            &PredefinedMenuItem::separator(),
            &templates_item,
            &settings_item,
            &PredefinedMenuItem::separator(),
            &quit_item,
        ])
        .map_err(|error| error.to_string())?;

        let icon = with_platform_icon(TrayIconBuilder::new(), tray_icon_image()?)
            .with_menu(Box::new(menu))
            .with_tooltip("Bugbell")
            .build()
            .map_err(|error| error.to_string())?;
        Ok(Tray {
            icon,
            status_item,
            review_item,
            check_now_item,
            pause_item,
        })
    }

    pub fn show_status(&self, watch_status: &WatchStatus) {
        self.status_item.set_text(watch_status.status_line());
        self.review_item.set_text(watch_status.review_label());
        self.check_now_item.set_enabled(!watch_status.is_paused);
        if watch_status.is_paused {
            self.pause_item.set_text("Resume");
        } else {
            self.pause_item.set_text("Pause");
        }
        self.icon.set_title(watch_status.tray_title());
        let _ = self.icon.set_tooltip(Some(watch_status.tooltip()));
    }
}

/// Menu events arrive on whatever thread the menu library uses; each one hops to the Slint UI thread.
pub fn forward_menu_events() {
    MenuEvent::set_event_handler(Some(Arc::new(|event: MenuEvent| {
        let menu_id = event.id.0.clone();
        let _ = slint::invoke_from_event_loop(move || handle_menu(&menu_id));
    })));
}

fn handle_menu(menu_id: &str) {
    with_context(|context| match menu_id {
        MENU_REVIEW => handlers::issues::open(context),
        MENU_CHECK_NOW => context.send_poll_command(PollCommand::CheckNow),
        MENU_PAUSE => context.toggle_pause(),
        MENU_SETTINGS => handlers::settings::open(context),
        MENU_TEMPLATES => handlers::templates::open(context),
        MENU_QUIT => {
            let _ = slint::quit_event_loop();
        }
        _ => {}
    });
}

/// The bell-shaped ladybug, 36 px so it is sharp on Retina menu bars.
fn tray_icon_image() -> Result<Icon, String> {
    let png_bytes = include_bytes!("../../resources/icons/tray-36.png");
    let image = image::load_from_memory_with_format(png_bytes, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?
        .into_rgba8();
    let (width, height) = image.dimensions();
    Icon::from_rgba(image.into_raw(), width, height).map_err(|error| error.to_string())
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
