//! One Device Center at a time: the app and `dcx` can run together, and each reads a mouse for seconds before it changes
//! anything. Without this one could give a button the macro that the other is about to delete, and each would hear answers
//! to questions of the other. A file in the app's data folder is locked while macros or keys are talked about; the system
//! lets go of it when the program ends, however that ends.
//!
//! A keyboard is never talked with outside a turn: its keys are read in dozens of questions, and many keyboards answer without
//! saying which question they answer, or answer every program that has them open. Seen with the built programs on 2026-12-27:
//! a page of keys had the bytes of another one, and keys that were right were written again.

use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

use dc_protocol::input::{Family, Kind, Model};

use super::Shared;
use super::keys::refused;
use crate::ApiError;

const FILE: &str = "input-devices.lock";
/// How long the other one is waited for: only a moment. It can be busy for half a minute, and this thread has other devices.
const PATIENCE: Duration = Duration::from_millis(300);
/// The same for a keyboard, which can be read for some seconds: the other one is nearly always done by then.
pub(super) const LONG_PATIENCE: Duration = Duration::from_secs(10);
pub(super) const AGAIN: Duration = Duration::from_millis(50);

/// Why nothing is done with macros while the other one has its turn.
pub(super) const OTHER: &str =
    "another Device Center, the app or dcx, reads or stores macros now; try again when it is done";
/// The same for a keyboard.
const TALKS: &str =
    "another Device Center, the app or dcx, talks with a device now; try again when it is done";
const NO_LOCK: &str = "the file input-devices.lock in Device Center's data folder cannot be opened, so nothing is done with macros. \
                       After \"sudo dcx\" it can belong to another user: delete that file, then try again";

/// The turn of this program. It ends when this is dropped.
#[derive(Debug)]
pub(super) struct Turn {
    _file: Option<File>,
    has: Arc<AtomicBool>,
}

impl Drop for Turn {
    fn drop(&mut self) {
        self.has.store(false, Ordering::Relaxed);
    }
}

/// Whether nobody else may ask it anything meanwhile. Mice of `RongYuan` answer as its
/// keyboards do. A mouse that stores macros has turns of its own.
pub(super) fn needs_a_turn(model: &Model) -> bool {
    model.kind == Kind::Keyboard
        || model.family == Family::RongYuan
        || dc_protocol::input::corsair::ironclaw::is_wired(model)
}

impl Shared {
    fn takes(&self, file: Option<File>) -> Turn {
        self.has_turn.store(true, Ordering::Relaxed);
        Turn {
            _file: file,
            has: Arc::clone(&self.has_turn),
        }
    }

    /// Whether this program has the turn already: then what is asked now belongs to it.
    pub(super) fn has_turn(&self) -> bool {
        self.has_turn.load(Ordering::Relaxed)
    }

    pub(super) fn take_turns_in(&self, dir: &Path) {
        let mut path = self.turns.lock().unwrap_or_else(PoisonError::into_inner);
        *path = Some(dir.join(FILE));
    }

    /// The same for what has nothing to do with macros, and to read them: where no file can be locked, it goes on without.
    pub(super) fn turn_if_there_is_one(&self) -> Result<Turn, ApiError> {
        match self.turn() {
            Err(error) if error == refused(NO_LOCK) => Ok(self.takes(None)),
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

    /// The turn for a talk with a device of `model`; `None` for one that needs none, and where one is held already.
    pub(super) fn turn_to_ask(&self, model: &Model) -> Result<Option<Turn>, ApiError> {
        if !needs_a_turn(model) || self.has_turn() {
            return Ok(None);
        }
        // A test that needs no waits needs this one neither.
        #[cfg(any(test, feature = "testing"))]
        let patience = if super::talk::QUICK.get() && !super::talk::PATIENT.get() {
            PATIENCE
        } else {
            LONG_PATIENCE
        };
        #[cfg(not(any(test, feature = "testing")))]
        let patience = LONG_PATIENCE;
        match self.turn_within(patience, TALKS) {
            Err(error)
                if error == refused(NO_LOCK)
                    && model.family == Family::Wooting
                    && super::keys::wired_60he_plus((model.vendor, model.product)) =>
            {
                Err(refused(
                    "Device Center could not lock input-devices.lock to read the keyboard safely",
                ))
            }
            Err(error)
                if error == refused(NO_LOCK)
                    && !dc_protocol::input::corsair::ironclaw::is_wired(model) =>
            {
                Ok(Some(self.takes(None)))
            }
            turn => turn.map(Some),
        }
    }

    /// A nonblocking attempt to finish an outstanding write. Even while stopping,
    /// a busy turn is distinct from a file that cannot be locked at all.
    pub(super) fn cleanup_turn(&self) -> Result<Option<Turn>, ApiError> {
        let file = self.lock_file()?.ok_or_else(|| refused(NO_LOCK))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(self.takes(Some(file)))),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(_)) => Err(refused(NO_LOCK)),
        }
    }

    /// Waits a moment for the turn of this program.
    pub(super) fn turn(&self) -> Result<Turn, ApiError> {
        if self.has_turn() {
            // Part of what holds it, which ends later.
            return Ok(Turn {
                _file: None,
                has: Arc::default(),
            });
        }
        self.turn_within(PATIENCE, OTHER)
    }

    fn turn_within(&self, patience: Duration, busy: &'static str) -> Result<Turn, ApiError> {
        let Some(file) = self.lock_file()? else {
            return Ok(self.takes(None));
        };
        let began = Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(self.takes(Some(file))),
                Err(TryLockError::WouldBlock) if self.stop.load(Ordering::Relaxed) => {
                    return Err(ApiError::Shutdown);
                }
                Err(TryLockError::WouldBlock) if began.elapsed() < patience => {
                    std::thread::sleep(AGAIN);
                }
                Err(TryLockError::WouldBlock) => return Err(refused(busy)),
                Err(TryLockError::Error(error)) => {
                    tracing::warn!(kind = ?error.kind(), "the lock file cannot be locked");
                    return Err(refused(NO_LOCK));
                }
            }
        }
    }
}
