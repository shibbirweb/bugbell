use crate::models::issue::Issue;
use crate::support::errors::AppError;

/// Tells the user about newly assigned issues: desktop notifications in the app, a recorder in tests.
pub trait Notifier {
    fn notify_new(&self, issues: &[Issue]) -> Result<(), AppError>;
}
