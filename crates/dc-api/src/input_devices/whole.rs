//! Small files that hold old values: each is written whole beside the old one and then takes its place, so a power cut leaves one of the
//! two, and a lock that the system lets go of when the program ends, however that ends.

use std::fs::{self, File, TryLockError};
use std::io::{ErrorKind, Read as _, Write as _};
use std::path::Path;

use super::backups::{Failure, create};

/// More than any of these files needs.
const MAX_BYTES: u64 = 256 * 1024;

/// The right to change such a file, until it is dropped. `None` while another Device Center has it.
pub(crate) fn lock(dir: &Path, name: &str) -> Result<Option<File>, Failure> {
    fs::create_dir_all(dir)?;
    let mut options = File::options();
    let options = options.create(true).write(true).truncate(false);
    let file = options.open(dir.join(name))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

/// What is in it; `None` when there is no such file yet.
pub(crate) fn read(dir: &Path, name: &str) -> Result<Option<Vec<u8>>, Failure> {
    let file = match File::open(dir.join(name)) {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES).read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

/// Writes it, and returns only when it is on the disk.
pub(crate) fn write(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), Failure> {
    fs::create_dir_all(dir)?;
    let temp = dir.join(format!(".{name}-{}", std::process::id()));
    let written = create(&temp).and_then(|mut file| {
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temp, dir.join(name))
    });
    written.inspect_err(|_| {
        let _ = fs::remove_file(&temp);
    })?;
    #[cfg(unix)]
    File::open(dir).and_then(|dir| dir.sync_all())?;
    Ok(())
}
