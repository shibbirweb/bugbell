use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppError {
    Io { path: PathBuf, message: String },
    CorruptFile { path: PathBuf, message: String },
    UnknownIssue { issue_id: String },
    InvalidMapping { line_number: usize, message: String },
    NoHomeDir,
    NotSetUp,
    UnmappedProject { project: String },
    RepoFolderMissing { repo_path: PathBuf },
    NoTerminal,
    LaunchFailed { program: String, message: String },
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
            AppError::InvalidMapping { line_number, message } => write!(formatter, "line {line_number}: {message}"),
            AppError::NoHomeDir => write!(formatter, "cannot find the home folder for the app data"),
            AppError::NotSetUp => write!(formatter, "Set up in Settings: add the Sentry token and org slug"),
            AppError::UnmappedProject { project } => write!(formatter, "No repo folder mapped for project {project}"),
            AppError::RepoFolderMissing { repo_path } => {
                write!(formatter, "repo folder {} does not exist", repo_path.display())
            }
            AppError::NoTerminal => write!(formatter, "no supported terminal found on PATH"),
            AppError::LaunchFailed { program, message } => write!(formatter, "cannot start {program}: {message}"),
        }
    }
}

impl std::error::Error for AppError {}
