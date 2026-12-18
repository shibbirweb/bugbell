use std::path::Path;

use crate::support::errors::AppError;

/// Opens Claude Code in a terminal in the repo folder with the prompt file: a real terminal in the app, a
/// recorder in tests.
pub trait Launcher {
    fn open(&self, repo_path: &Path, prompt_file: &Path, claude_command: &str) -> Result<(), AppError>;
}
