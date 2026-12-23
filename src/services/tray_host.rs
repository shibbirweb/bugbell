//! Whether a Linux desktop shows tray icons. The tray library accepts an icon either way, because the part of the
//! desktop that shows it may start later.

use zbus::blocking::Connection;
use zbus::blocking::fdo::DBusProxy;
use zbus::names::BusName;

/// Asks over D-Bus for the service every tray registers with. Can block; not for the UI thread.
pub fn has_tray_host() -> bool {
    find_tray_host().unwrap_or(false)
}

fn find_tray_host() -> zbus::Result<bool> {
    let connection = Connection::session()?;
    let tray_service = BusName::try_from("org.kde.StatusNotifierWatcher")?;
    Ok(DBusProxy::new(&connection)?.name_has_owner(tray_service)?)
}
