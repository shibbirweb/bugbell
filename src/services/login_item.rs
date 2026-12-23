use auto_launch::{AutoLaunch, AutoLaunchBuilder};

use crate::support::errors::AppError;

/// Starts Bugbell when the user logs in: the system login item in the app, a recorder in tests.
pub trait LoginItem {
    fn is_enabled(&self) -> Result<bool, AppError>;
    fn set_enabled(&self, is_enabled: bool) -> Result<(), AppError>;
}

/// On macOS the running `Bugbell.app` registers itself with `SMAppService` (macOS 13 and later), so it shows under
/// Login Items, Open at Login, and follows the app if it moves. Other systems start the running binary.
pub struct SystemLoginItem;

impl LoginItem for SystemLoginItem {
    fn is_enabled(&self) -> Result<bool, AppError> {
        system_auto_launch()?.is_enabled().map_err(login_item_error)
    }

    fn set_enabled(&self, is_enabled: bool) -> Result<(), AppError> {
        let auto_launch = system_auto_launch()?;
        if is_enabled {
            auto_launch.enable().map_err(login_item_error)
        } else {
            auto_launch.disable().map_err(login_item_error)
        }
    }
}

#[cfg(target_os = "macos")]
fn system_auto_launch() -> Result<AutoLaunch, AppError> {
    AutoLaunchBuilder::new()
        .set_macos_launch_mode(auto_launch::MacOSLaunchMode::SMAppService)
        .build()
        .map_err(login_item_error)
}

#[cfg(not(target_os = "macos"))]
fn system_auto_launch() -> Result<AutoLaunch, AppError> {
    let binary_path = std::env::current_exe().map_err(|error| AppError::LoginItem {
        message: format!("cannot find the Bugbell program: {error}"),
    })?;
    AutoLaunchBuilder::new()
        .set_app_name("Bugbell")
        .set_app_path(&binary_path.to_string_lossy())
        .set_windows_enable_mode(auto_launch::WindowsEnableMode::CurrentUser)
        .build()
        .map_err(login_item_error)
}

fn login_item_error(error: auto_launch::Error) -> AppError {
    AppError::LoginItem {
        message: error.to_string(),
    }
}
