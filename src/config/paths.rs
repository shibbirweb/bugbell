use std::path::PathBuf;

use directories::ProjectDirs;

use crate::support::errors::AppError;

/// The system folders Bugbell keeps its files in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
}

impl AppPaths {
    pub fn resolve() -> Result<AppPaths, AppError> {
        let project_dirs = ProjectDirs::from("io.github", "shibbirweb", "bugbell").ok_or(AppError::NoHomeDir)?;
        Ok(AppPaths {
            config_dir: project_dirs.config_dir().to_path_buf(),
            data_dir: project_dirs.data_dir().to_path_buf(),
        })
    }

    pub fn prompts_dir(&self) -> PathBuf {
        self.data_dir.join("prompts")
    }
}
