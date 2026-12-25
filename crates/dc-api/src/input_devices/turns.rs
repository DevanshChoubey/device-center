//! One Device Center at a time: the app and `dcx` can run together, and each reads a mouse for seconds before it changes
//! anything. Without this one could give a button the macro that the other is about to delete, and each would hear answers
//! to questions of the other. A file in the app's data folder is locked while macros or keys are talked about; the system
//! lets go of it when the program ends, however that ends.

use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::PoisonError;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use super::Shared;
use super::keys::refused;
use crate::ApiError;

const FILE: &str = "input-devices.lock";
/// How long the other one is waited for: longer than reading every button of a mouse takes.
#[cfg(not(test))]
const PATIENCE: Duration = Duration::from_secs(20);
#[cfg(test)]
const PATIENCE: Duration = Duration::from_millis(200);
const AGAIN: Duration = Duration::from_millis(50);

const OTHER: &str =
    "another Device Center, the app or dcx, is busy with a mouse or keyboard; try again";
const NO_LOCK: &str = "it could not be made sure that no other Device Center changes this device now, so nothing is changed";

/// The turn of this program. It ends when this is dropped.
#[derive(Debug)]
pub(super) struct Turn {
    _file: Option<File>,
}

impl Shared {
    pub(super) fn take_turns_in(&self, dir: &Path) {
        let mut path = self.turns.lock().unwrap_or_else(PoisonError::into_inner);
        *path = Some(dir.join(FILE));
    }

    /// The same to read only: where no file can be locked, reading goes on without.
    pub(super) fn turn_to_read(&self) -> Result<Turn, ApiError> {
        match self.turn() {
            Err(error) if error == refused(NO_LOCK) => Ok(Turn { _file: None }),
            turn => turn,
        }
    }

    /// Waits for the turn of this program. Without a data folder nothing is changed anyway, and reading needs none.
    pub(super) fn turn(&self) -> Result<Turn, ApiError> {
        let path: Option<PathBuf> = {
            let path = self.turns.lock();
            path.unwrap_or_else(PoisonError::into_inner).clone()
        };
        let Some(path) = path else {
            return Ok(Turn { _file: None });
        };
        let failed = |error: &std::io::Error| {
            tracing::warn!(kind = ?error.kind(), "the lock file cannot be used");
            refused(NO_LOCK)
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| failed(&e))?;
        }
        let file = File::options()
            .create(true)
            .write(true)
            .truncate(false)
            .open(&path)
            .map_err(|e| failed(&e))?;
        let began = Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(Turn { _file: Some(file) }),
                Err(TryLockError::WouldBlock) if self.stop.load(Ordering::Relaxed) => {
                    return Err(ApiError::Shutdown);
                }
                Err(TryLockError::WouldBlock) if began.elapsed() < PATIENCE => {
                    std::thread::sleep(AGAIN);
                }
                Err(TryLockError::WouldBlock) => return Err(refused(OTHER)),
                Err(TryLockError::Error(error)) => return Err(failed(&error)),
            }
        }
    }
}
