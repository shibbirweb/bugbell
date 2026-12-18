use crate::config::settings::Settings;
use crate::services::keychain::SecretStore;
use crate::services::sentry::IssueSource;
use crate::services::watcher::fetch_assignments;
use crate::support::errors::AppError;

/// One fetch for the Settings window's Test connection button: with the token the user just typed, if any,
/// otherwise with the saved one. Returns how many issues are assigned.
pub fn check_connection(
    issue_source: &dyn IssueSource,
    secret_store: &dyn SecretStore,
    settings: &Settings,
    typed_token: Option<&str>,
) -> Result<usize, AppError> {
    let issues = match typed_token {
        Some(token) => {
            if settings.org_slug.trim().is_empty() {
                return Err(AppError::NotSetUp);
            }
            issue_source.fetch_assigned(settings, token)?
        }
        None => fetch_assignments(issue_source, secret_store, settings)?,
    };
    Ok(issues.len())
}

pub fn connection_message(result: &Result<usize, AppError>) -> String {
    match result {
        Ok(0) => "Connected. No unresolved issues are assigned to you.".to_string(),
        Ok(1) => "Connected. 1 unresolved issue is assigned to you.".to_string(),
        Ok(count) => format!("Connected. {count} unresolved issues are assigned to you."),
        Err(error) => error.to_string(),
    }
}
