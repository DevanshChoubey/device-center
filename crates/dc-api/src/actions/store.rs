//! The actions on disk: one file in the app's data folder, which only this user can read.

use std::io::ErrorKind;
use std::path::Path;

use super::file::{FileError, Kind, MAX_BYTES, parse};
use super::library::Library;
use crate::disk;

/// Its name in the data folder.
pub const FILE: &str = "actions.json";

/// Why the actions, or a file, could not be read or written. Without the path, which has the user's name.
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

fn read(path: &Path) -> Result<Vec<u8>, StoreError> {
    crate::ui_guard::may_block("actions::read");
    disk::read(path, MAX_BYTES)?.ok_or(StoreError::File(FileError::NotOurs))
}

/// The actions this computer keeps in `dir`; none when there is no file yet.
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

/// Keeps the actions in `dir`: whole to a new file, then over the old one, so a crash leaves one of the two.
///
/// # Errors
/// [`StoreError::Io`], or [`FileError::TooLarge`] for more than [`load`] reads again. The old file stays then.
pub fn save(dir: &Path, library: &Library) -> Result<(), StoreError> {
    crate::ui_guard::may_block("actions::save");
    let text = library.to_text(Kind::Local);
    if text.len() > MAX_BYTES {
        return Err(FileError::TooLarge.into());
    }
    Ok(disk::replace(dir, FILE, &text)?)
}

/// Writes the file for others to `path`, never over one that is there.
///
/// # Errors
/// [`StoreError::Io`]; [`ErrorKind::AlreadyExists`] when there is a file.
pub fn export(path: &Path, library: &Library) -> Result<(), StoreError> {
    crate::ui_guard::may_block("actions::export");
    Ok(disk::write_new(path, &library.to_text(Kind::ForOthers))?)
}

/// Writes the file for others into `folder`, under a name with the day in it, and never over another one. Its name.
///
/// # Errors
/// [`StoreError::Io`].
pub fn export_into(folder: &Path, day: &str, library: &Library) -> Result<String, StoreError> {
    crate::ui_guard::may_block("actions::export");
    let text = library.to_text(Kind::ForOthers);
    Ok(disk::write_with_day(
        folder,
        "device-center-actions",
        day,
        &text,
    )?)
}

/// Reads and checks a file somebody made.
///
/// # Errors
/// [`StoreError`]; nothing of it is taken then.
pub fn import(path: &Path) -> Result<Library, StoreError> {
    Ok(parse(&read(path)?, Kind::ForOthers)?)
}
