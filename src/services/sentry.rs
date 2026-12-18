use crate::config::settings::Settings;
use crate::models::issue::Issue;
use crate::support::errors::AppError;

/// Where the assigned issues come from: the Sentry REST API in the app, a fake in tests.
pub trait IssueSource {
    fn fetch_assigned(&self, settings: &Settings, token: &str) -> Result<Vec<Issue>, AppError>;
}
