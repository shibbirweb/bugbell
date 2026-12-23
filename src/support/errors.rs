use std::fmt;
use std::path::{Path, PathBuf};

use jiff::tz::TimeZone;

use crate::actions::describe_issue::clock_time;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppError {
    Io { path: PathBuf, message: String },
    CorruptFile { path: PathBuf, message: String },
    UnknownIssue { issue_id: String },
    UnknownTemplate { template_id: String },
    InvalidMapping { line_number: usize, message: String },
    NoHomeDir,
    NotSetUp,
    UnmappedProject { project: String },
    RepoFolderMissing { repo_path: PathBuf },
    NoTerminal,
    LaunchFailed { program: String, message: String },
    MissingOrgSlug,
    SentryTokenRejected,
    SentryMissingScope,
    SentryOrgNotFound { org_slug: String },
    SentryIssueNotFound,
    SentryIssueMerged { short_id: String },
    SentryNoEvent,
    SentryEnvironmentNotFound,
    SentryQueryRefused { reason: String },
    SentryRateLimited { resets_at: Option<i64> },
    SentryStatus { status: u16 },
    SentryNetwork { message: String },
    SentryResponse { message: String },
    Keychain { message: String },
    InvalidSetting { setting: String, message: String },
    InvalidLink { link: String },
    LoginItem { message: String },
}

impl AppError {
    pub fn io(path: &Path, error: &std::io::Error) -> AppError {
        AppError::Io {
            path: path.to_path_buf(),
            message: error.to_string(),
        }
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::Io { path, message } => write!(formatter, "cannot access {}: {message}", path.display()),
            AppError::CorruptFile { path, message } => {
                write!(formatter, "{} is not valid: {message}", path.display())
            }
            AppError::UnknownIssue { issue_id } => write!(formatter, "issue {issue_id} is not tracked"),
            AppError::UnknownTemplate { template_id } => write!(formatter, "no prompt template with id {template_id}"),
            AppError::InvalidMapping { line_number, message } => write!(formatter, "line {line_number}: {message}"),
            AppError::NoHomeDir => write!(formatter, "cannot find the home folder for the app data"),
            AppError::NotSetUp => write!(formatter, "Set up in Settings: add the Sentry token and org slug"),
            AppError::UnmappedProject { project } => write!(formatter, "No repo folder mapped for project {project}"),
            AppError::RepoFolderMissing { repo_path } => {
                write!(formatter, "repo folder {} does not exist", repo_path.display())
            }
            AppError::NoTerminal => write!(formatter, "no supported terminal found on PATH"),
            AppError::LaunchFailed { program, message } => write!(formatter, "cannot start {program}: {message}"),
            AppError::MissingOrgSlug => write!(formatter, "set the Sentry organization slug in Settings"),
            AppError::SentryTokenRejected => {
                write!(
                    formatter,
                    "Sentry rejected the token (HTTP 401): check that it is valid and not expired"
                )
            }
            AppError::SentryMissingScope => write!(
                formatter,
                "the Sentry token has no access (HTTP 403): it needs the event:read scope in this organization"
            ),
            AppError::SentryOrgNotFound { org_slug } => write!(
                formatter,
                "Sentry organization \"{org_slug}\" was not found (HTTP 404): check the org slug and the Sentry URL"
            ),
            AppError::SentryIssueNotFound => write!(
                formatter,
                "Sentry does not have this issue any more (HTTP 404): it was deleted, or the token cannot read it"
            ),
            AppError::SentryIssueMerged { short_id } => {
                write!(formatter, "this issue was merged into {short_id} in Sentry")
            }
            AppError::SentryNoEvent => write!(formatter, "Sentry has no event for this issue (HTTP 404)"),
            AppError::SentryEnvironmentNotFound => write!(
                formatter,
                "Sentry found nothing to search (HTTP 404): check the environment in the filters, then the org slug"
            ),
            AppError::SentryQueryRefused { reason } if reason.is_empty() => {
                write!(formatter, "Sentry refused the request (HTTP 400)")
            }
            AppError::SentryQueryRefused { reason } => {
                write!(formatter, "Sentry refused the request (HTTP 400): {reason}")
            }
            AppError::SentryRateLimited { resets_at } => {
                write!(formatter, "Sentry got too many requests (HTTP 429): ")?;
                // The clock shows no seconds, so the next full minute is the first one that is surely late enough.
                match resets_at.map(|resets_at| clock_time(resets_at.saturating_add(59), TimeZone::system())) {
                    Some(clock_time) if !clock_time.is_empty() => write!(formatter, "try again at {clock_time}"),
                    _ => write!(formatter, "try again in a minute"),
                }
            }
            AppError::SentryStatus { status } => {
                write!(formatter, "Sentry answered with HTTP {status}, try again later")
            }
            AppError::SentryNetwork { message } => write!(formatter, "cannot reach Sentry: {message}"),
            AppError::SentryResponse { message } => {
                write!(formatter, "Sentry sent a response Bugbell cannot read: {message}")
            }
            AppError::Keychain { message } => write!(formatter, "keychain error: {message}"),
            AppError::InvalidSetting { setting, message } => write!(formatter, "{setting}: {message}"),
            AppError::InvalidLink { link } => write!(formatter, "not a web link: {link}"),
            AppError::LoginItem { message } => write!(formatter, "cannot change start at login: {message}"),
        }
    }
}

impl std::error::Error for AppError {}
