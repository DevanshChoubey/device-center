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
/// How long the other one is waited for: only a moment. It can be busy for half a minute, and this thread has other devices.
const PATIENCE: Duration = Duration::from_millis(300);
const AGAIN: Duration = Duration::from_millis(50);

const OTHER: &str =
    "another Device Center, the app or dcx, reads or stores macros now; try again when it is done";
const NO_LOCK: &str = "the file input-devices.lock in Device Center's data folder cannot be opened, so nothing is done with macros. \
                       After \"sudo dcx\" it can belong to another user: delete that file, then try again";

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

    /// The same for what has nothing to do with macros, and to read them: where no file can be locked, it goes on without.
    pub(super) fn turn_if_there_is_one(&self) -> Result<Turn, ApiError> {
        match self.turn() {
            Err(error) if error == refused(NO_LOCK) => Ok(Turn { _file: None }),
            turn => turn,
        }
    }

    /// Whether the file can be opened and locked: only then no other Device Center can come in between. One that is locked
    /// already, also by this program, is one that works.
    pub(super) fn can_take_turns(&self) -> Result<(), ApiError> {
        let file = self.lock_file()?;
        match file.map(|f| f.try_lock()) {
            None | Some(Ok(()) | Err(TryLockError::WouldBlock)) => Ok(()),
            Some(Err(TryLockError::Error(_))) => Err(refused(NO_LOCK)),
        }
    }

    /// `None` without a data folder: then nothing is changed anyway, and reading needs none.
    fn lock_file(&self) -> Result<Option<File>, ApiError> {
        let path: Option<PathBuf> = {
            let path = self.turns.lock();
            path.unwrap_or_else(PoisonError::into_inner).clone()
        };
        let Some(path) = path else { return Ok(None) };
        let failed = |error: std::io::Error| {
            tracing::warn!(kind = ?error.kind(), "the lock file cannot be used");
            refused(NO_LOCK)
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(failed)?;
        }
        let mut options = File::options();
        let file = options.create(true).write(true).truncate(false).open(&path);
        file.map(Some).map_err(failed)
    }

    /// Waits a moment for the turn of this program.
    pub(super) fn turn(&self) -> Result<Turn, ApiError> {
        let Some(file) = self.lock_file()? else {
            return Ok(Turn { _file: None });
        };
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
                Err(TryLockError::Error(error)) => {
                    tracing::warn!(kind = ?error.kind(), "the lock file cannot be locked");
                    return Err(refused(NO_LOCK));
                }
            }
        }
    }
}
