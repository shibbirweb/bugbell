use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};

use crate::support::errors::AppError;

/// Held by the one Bugbell that runs, so a second start can tell and bring this one up instead. macOS does that itself.
pub struct RunningInstance {
    /// The system lets go of the lock when the program ends, also after a crash.
    _lock_file: File,
    show_request: PathBuf,
}

impl RunningInstance {
    /// `None` when Bugbell runs already. That one is then asked to show itself.
    pub fn claim(data_dir: &Path) -> Result<Option<RunningInstance>, AppError> {
        fs::create_dir_all(data_dir).map_err(|error| AppError::io(data_dir, &error))?;
        let lock_path = data_dir.join("running.lock");
        let show_request = data_dir.join("show.request");
        let lock_file = File::create(&lock_path).map_err(|error| AppError::io(&lock_path, &error))?;
        match lock_file.try_lock() {
            Ok(()) => {
                let _ = fs::remove_file(&show_request);
                Ok(Some(RunningInstance {
                    _lock_file: lock_file,
                    show_request,
                }))
            }
            Err(TryLockError::WouldBlock) => {
                fs::write(&show_request, "").map_err(|error| AppError::io(&show_request, &error))?;
                Ok(None)
            }
            Err(TryLockError::Error(error)) => Err(AppError::io(&lock_path, &error)),
        }
    }

    /// Whether Bugbell was started again since the last call.
    pub fn take_show_request(&self) -> bool {
        fs::remove_file(&self.show_request).is_ok()
    }
}
