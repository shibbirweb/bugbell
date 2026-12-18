use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::support::errors::AppError;

/// A missing file gives the default value; an unreadable or invalid file is an error and is left as it is.
pub fn read_json_or_default<T: DeserializeOwned + Default>(path: &Path) -> Result<T, AppError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Ok(T::default());
        }
        Err(error) => {
            return Err(AppError::io(path, &error));
        }
    };
    serde_json::from_str(&text).map_err(|error| AppError::CorruptFile {
        path: path.to_path_buf(),
        message: error.to_string(),
    })
}

/// Writes to a temporary file next to `path`, then renames it over `path`, so readers never see half a file.
pub fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), AppError> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|error| AppError::io(folder, &error))?;
    }
    let mut text = serde_json::to_string_pretty(value).map_err(|error| AppError::CorruptFile {
        path: path.to_path_buf(),
        message: error.to_string(),
    })?;
    text.push('\n');
    let temp_path = temp_path_for(path);
    fs::write(&temp_path, text).map_err(|error| AppError::io(&temp_path, &error))?;
    fs::rename(&temp_path, path).map_err(|error| {
        let _ = fs::remove_file(&temp_path);
        AppError::io(path, &error)
    })
}

fn temp_path_for(path: &Path) -> PathBuf {
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    path.with_file_name(format!("{file_name}.{}.tmp", std::process::id()))
}
