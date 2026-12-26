//! The file of what the lights showed before. The app and `dcx` have it together, so each change is made to what the
//! file has at that moment, and only one program at a time sends colours: it has a lock from the first change of its run
//! to the end of it. Else one could drop what the other goes back to between its note and its change.
//!
//! It is written before anything is sent. It has the hashed ids of this computer's devices and the names of their
//! models, as the file of the scenes has, and nothing else that is personal. One that cannot be read is left as it is,
//! and nothing is sent then: it may be the only place that knows what a device had.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{ErrorKind, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::kept::{Device, Edit, Kept};

/// Its name in the app's data folder.
pub const FILE: &str = "lights-before.json";
/// The file whose lock is held during a run, and while [`FILE`] is changed. It stays, empty.
const LOCK: &str = "lights-before.lock";
const FORMAT: &str = "device-center-lights-before";
const VERSION: u32 = 1;
/// More than all devices of a computer need.
const MAX_BYTES: u64 = 256 * 1024;
/// How long to wait for the lock: enough for a program that only gives up what is kept. A run can take minutes.
const LOCK_WAIT: Duration = Duration::from_millis(50);
const LOCK_LOOK: Duration = Duration::from_millis(5);
/// How long to try again when the system refuses a file. While Windows replaces or deletes one, it refuses it to everybody else
/// for a moment. Other systems never do that, so a refusal there is the answer.
const REFUSED_WAIT: Duration = Duration::from_millis(if cfg!(windows) { 500 } else { 0 });
/// What Windows says of a file that another program has open and does not share.
const SHARING_VIOLATION: i32 = 32;

/// Why what is kept could not be read or written. Without the path, which has the user's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum KeptError {
    /// The system reported an error.
    #[error(
        "What the lights showed before could not be read or written on this computer ({0}). Without that, nothing is sent."
    )]
    Io(ErrorKind),
    /// What is in it cannot be used.
    #[error(
        "The file lights-before.json in Device Center's data folder is damaged or from a newer version. Without it, nothing is sent."
    )]
    NotOurs,
    /// Another program has a run of its own.
    #[error("Device Center or dcx is changing lights at this moment. Try again when that is done.")]
    Busy,
}

impl From<std::io::Error> for KeptError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.kind())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    format: String,
    version: u32,
    devices: Vec<Device>,
}

/// The file, for one program. It has the lock from its first [`Store::edit`] until [`Store::end`], or until it is dropped.
#[derive(Debug)]
pub struct Store {
    dir: PathBuf,
    lock: Option<File>,
}

impl Store {
    /// The file in `dir`. Nothing is opened yet.
    #[must_use]
    pub const fn new(dir: PathBuf) -> Self {
        Self { dir, lock: None }
    }

    /// What it has now ([`Kept::load`]).
    ///
    /// # Errors
    /// [`KeptError`].
    pub fn load(&self) -> Result<Kept, KeptError> {
        Kept::load(&self.dir)
    }

    /// Makes `edits` to what the file has now, and says what it has then. Nobody else changes it before
    /// [`Store::end`].
    ///
    /// # Errors
    /// [`KeptError`]; the file is left as it is.
    pub fn edit(&mut self, edits: &[Edit]) -> Result<Kept, KeptError> {
        crate::ui_guard::may_block("one_colour::edit");
        if self.lock.is_none() {
            fs::create_dir_all(&self.dir)?;
            self.lock = Some(lock(&self.dir)?);
            clean(&self.dir);
        }
        let had = self.load()?;
        let mut kept = had.clone().with(edits);
        if kept != had {
            kept.save(&self.dir)?;
        }
        Ok(kept)
    }

    /// The run is over: another program can have its turn.
    pub fn end(&mut self) {
        self.lock = None;
    }
}

impl Kept {
    /// What `dir` has; nothing when there is no file yet.
    ///
    /// # Errors
    /// [`KeptError`]; the file is left as it is.
    pub fn load(dir: &Path) -> Result<Self, KeptError> {
        crate::ui_guard::may_block("one_colour::load");
        let file = match patiently(REFUSED_WAIT, || File::open(dir.join(FILE))) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.into()),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES.saturating_add(1))
            .read_to_end(&mut bytes)?;
        let raw: Raw = serde_json::from_slice(&bytes).map_err(|_| KeptError::NotOurs)?;
        let sound = raw.devices.iter().all(Device::is_sound);
        if raw.format != FORMAT || raw.version != VERSION || !sound {
            return Err(KeptError::NotOurs);
        }
        Ok(Self(raw.devices))
    }

    /// Writes it to `dir`: whole to a new file, then over the old one. Without anything in it, the file goes.
    pub(super) fn save(&mut self, dir: &Path) -> Result<(), KeptError> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = dir.join(FILE);
        if self.is_empty() {
            return match patiently(REFUSED_WAIT, || fs::remove_file(&path)) {
                Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
                Ok(()) | Err(_) => {
                    sync(dir);
                    Ok(())
                }
            };
        }
        let text = self.text()?;
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let temp = dir.join(format!("{FILE}.{}.{number}.tmp", std::process::id()));
        let written = write_new(&temp, &text)
            .and_then(|()| patiently(REFUSED_WAIT, || fs::rename(&temp, &path)));
        written.inspect_err(|_| {
            let _ = fs::remove_file(&temp);
        })?;
        sync(dir);
        Ok(())
    }

    /// The file's text. One that [`Self::load`] would not read whole is never written: first fewer of our own colours
    /// are remembered.
    fn text(&mut self) -> Result<String, KeptError> {
        for most in [usize::MAX, 4, 2, 1] {
            self.shorten(most);
            let raw = Raw {
                format: FORMAT.to_owned(),
                version: VERSION,
                devices: self.0.clone(),
            };
            let text = serde_json::to_string(&raw).map_err(std::io::Error::other)?;
            if u64::try_from(text.len()).is_ok_and(|n| n <= MAX_BYTES) {
                return Ok(text);
            }
        }
        Err(KeptError::Io(ErrorKind::FileTooLarge))
    }
}

/// Does `what`, again for up to `wait` as long as the system refuses the file ([`REFUSED_WAIT`]).
pub(super) fn patiently<T>(
    wait: Duration,
    mut what: impl FnMut() -> std::io::Result<T>,
) -> std::io::Result<T> {
    let began = Instant::now();
    loop {
        match what() {
            Err(e) if is_refused(&e) && began.elapsed() < wait => std::thread::sleep(LOCK_LOOK),
            done => return done,
        }
    }
}

fn is_refused(error: &std::io::Error) -> bool {
    error.kind() == ErrorKind::PermissionDenied || error.raw_os_error() == Some(SHARING_VIOLATION)
}

/// Makes the name of the file last through a power cut, on systems where a folder can be synced.
fn sync(dir: &Path) {
    #[cfg(unix)]
    if let Err(error) = File::open(dir).and_then(|dir| dir.sync_all()) {
        tracing::warn!(kind = ?error.kind(), "the folder of the lights was not synced");
    }
    #[cfg(not(unix))]
    let _ = dir;
}

/// Whether `name` is one that [`Kept::save`] gives a file it has not finished.
fn is_unfinished(name: &str) -> bool {
    let numbers = name.strip_prefix(FILE).and_then(|n| n.strip_suffix(".tmp"));
    let numbers = numbers.and_then(|n| n.strip_prefix('.')?.split_once('.'));
    let number = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    numbers.is_some_and(|(process, count)| number(process) && number(count))
}

/// Removes what programs left that were ended while they wrote. Only with the lock: nobody writes then.
fn clean(dir: &Path) {
    let Ok(all) = fs::read_dir(dir) else { return };
    for file in all.flatten() {
        if file.file_name().to_str().is_some_and(is_unfinished) {
            let _ = fs::remove_file(file.path());
        }
    }
}

fn write_new(path: &Path, text: &str) -> std::io::Result<()> {
    let mut file = private(OpenOptions::new().truncate(true), path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

/// Opens a file that only this user can read, and makes it when there is none.
fn private(options: &mut OpenOptions, path: &Path) -> std::io::Result<File> {
    options.write(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    options.open(path)
}

/// The lock, until it is dropped. The system ends it with the program that has it.
fn lock(dir: &Path) -> Result<File, KeptError> {
    let file = private(OpenOptions::new().truncate(false), &dir.join(LOCK))?;
    let began = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::Error(e)) => return Err(e.into()),
            Err(TryLockError::WouldBlock) if began.elapsed() < LOCK_WAIT => {
                std::thread::sleep(LOCK_LOOK);
            }
            Err(TryLockError::WouldBlock) => return Err(KeptError::Busy),
        }
    }
}
