//! The scenes on disk: one file in the app's data folder, which only this user can read.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read as _, Write as _};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

use super::file::{FileError, Kind, MAX_BYTES, parse};
use super::library::Library;

/// Its name in the data folder.
pub const FILE: &str = "scenes.json";

/// Why the scenes, or a file, could not be read or written. Without the path, which has the user's name.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    /// The system reported an error.
    #[error("The file could not be read or written ({0}).")]
    Io(ErrorKind),
    /// What is in it cannot be used.
    #[error(transparent)]
    File(#[from] FileError),
}

impl From<std::io::Error> for StoreError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.kind())
    }
}

/// Reads `path`, but never more than a file of ours can have, and only a regular file: opening a pipe would wait.
fn read(path: &Path) -> Result<Vec<u8>, StoreError> {
    crate::ui_guard::may_block("scenes::read");
    if !fs::metadata(path)?.is_file() {
        return Err(FileError::NotOurs.into());
    }
    let limit = u64::try_from(MAX_BYTES).unwrap_or(u64::MAX);
    let mut bytes = Vec::new();
    File::open(path)?
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The scenes this computer keeps in `dir`; none when there is no file yet.
///
/// # Errors
/// [`StoreError`]. The file is left as it is, so nothing in it is lost.
pub fn load(dir: &Path) -> Result<Library, StoreError> {
    match read(&dir.join(FILE)) {
        Ok(bytes) => Ok(parse(&bytes, Kind::Local)?),
        Err(StoreError::Io(ErrorKind::NotFound)) => Ok(Library::default()),
        Err(error) => Err(error),
    }
}

/// Keeps the scenes in `dir`: whole to a new file, then over the old one, so a crash leaves one of the two.
///
/// # Errors
/// [`StoreError::Io`].
pub fn save(dir: &Path, library: &Library) -> Result<(), StoreError> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    crate::ui_guard::may_block("scenes::save");
    fs::create_dir_all(dir)?;
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let temp = dir.join(format!("{FILE}.{}.{number}.tmp", std::process::id()));
    let written = write_new(&temp, &library.to_text(Kind::Local), true)
        .and_then(|()| fs::rename(&temp, dir.join(FILE)));
    written.inspect_err(|_| {
        let _ = fs::remove_file(&temp);
    })?;
    Ok(())
}

fn write_new(path: &Path, text: &str, over: bool) -> std::io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true);
    if over {
        options.create(true).truncate(true);
    } else {
        options.create_new(true);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

/// Writes the file for others to `path`, never over one that is there.
///
/// # Errors
/// [`StoreError::Io`]; [`ErrorKind::AlreadyExists`] when there is a file.
pub fn export(path: &Path, library: &Library) -> Result<(), StoreError> {
    crate::ui_guard::may_block("scenes::export");
    Ok(write_new(path, &library.to_text(Kind::ForOthers), false)?)
}

/// Writes the file for others into `folder`, under a name with the day in it, and never over another one. Its name.
///
/// # Errors
/// [`StoreError::Io`].
pub fn export_into(folder: &Path, day: &str, library: &Library) -> Result<String, StoreError> {
    for number in 1..100_u32 {
        let name = if number == 1 {
            format!("device-center-scenes-{day}.json")
        } else {
            format!("device-center-scenes-{day}-{number}.json")
        };
        match export(&folder.join(&name), library) {
            Ok(()) => return Ok(name),
            Err(StoreError::Io(ErrorKind::AlreadyExists)) => {}
            Err(error) => return Err(error),
        }
    }
    Err(StoreError::Io(ErrorKind::AlreadyExists))
}

/// Reads and checks a file somebody made.
///
/// # Errors
/// [`StoreError`]; nothing of it is taken then.
pub fn import(path: &Path) -> Result<Library, StoreError> {
    Ok(parse(&read(path)?, Kind::ForOthers)?)
}
