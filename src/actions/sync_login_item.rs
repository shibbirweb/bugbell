use crate::services::login_item::LoginItem;
use crate::support::errors::AppError;

/// Makes the system login item match the "Start at login" setting. It changes nothing when they already match, and
/// when the current state cannot be read it applies the setting anyway.
pub fn sync_login_item(login_item: &dyn LoginItem, is_wanted: bool) -> Result<(), AppError> {
    if login_item.is_enabled().ok() == Some(is_wanted) {
        return Ok(());
    }
    login_item.set_enabled(is_wanted)
}
