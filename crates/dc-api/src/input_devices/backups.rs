//! The copies of key maps on disk, one for each device and profile.
//!
//! The first copy is what a person goes back to, so it is made once and its keys are never replaced. The same file
//! holds when the device was written to, so it is written again before every change. A file that cannot be read is
//! left as it is: nothing is changed on that device then.
//!
//! A file is named after the keyed id of the device and the profile. No serial number is in it or in its name.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use dc_core::DeviceId;
use dc_protocol::input::keys::KeyBackup;

/// The folder inside the app's data folder.
const FOLDER: &str = "key-backups";
/// More than the largest map needs.
const MAX_BYTES: u64 = 256 * 1024;

/// Why a copy could not be read or written. The reason is in the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Failure {
    /// The file is there and is not a copy this version can read.
    Unreadable,
    /// The system reported an error.
    Io(ErrorKind),
}

impl From<std::io::Error> for Failure {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.kind())
    }
}

/// Where the copies are.
#[derive(Debug, Clone)]
pub(super) struct Backups(PathBuf);

impl Backups {
    pub(super) fn in_data_dir(dir: &Path) -> Self {
        Self(dir.join(FOLDER))
    }

    fn path(&self, id: DeviceId, profile: u8) -> PathBuf {
        self.0.join(format!("{id}-{profile}.json"))
    }

    /// The copy of this profile; `None` when there is none yet.
    pub(super) fn load(&self, id: DeviceId, profile: u8) -> Result<Option<KeyBackup>, Failure> {
        let file = match File::open(self.path(id, profile)) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES).read_to_end(&mut bytes)?;
        let backup: KeyBackup = serde_json::from_slice(&bytes).map_err(|_| Failure::Unreadable)?;
        if backup.profile() == profile {
            Ok(Some(backup))
        } else {
            Err(Failure::Unreadable)
        }
    }

    /// Keeps the first copy. When another program was faster, theirs is the first, and is returned.
    pub(super) fn keep_first(&self, id: DeviceId, new: KeyBackup) -> Result<KeyBackup, Failure> {
        let path = self.path(id, new.profile());
        let temp = self.write_beside(&new)?;
        // Unlike a rename, a link never takes the place of a file that is there.
        let linked = fs::hard_link(&temp, &path);
        let _ = fs::remove_file(&temp);
        match linked {
            Ok(()) => {
                #[cfg(unix)]
                self.sync();
                Ok(new)
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                self.load(id, new.profile())?.ok_or(Failure::Unreadable)
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Writes a copy that was loaded from here again, with the times of the changes since.
    pub(super) fn update(&self, id: DeviceId, backup: &KeyBackup) -> Result<(), Failure> {
        let temp = self.write_beside(backup)?;
        fs::rename(&temp, self.path(id, backup.profile())).inspect_err(|_| {
            let _ = fs::remove_file(&temp);
        })?;
        #[cfg(unix)]
        self.sync();
        Ok(())
    }

    /// Writes `backup` whole to a new file in the folder.
    fn write_beside(&self, backup: &KeyBackup) -> Result<PathBuf, Failure> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        fs::create_dir_all(&self.0)?;
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let temp = self.0.join(format!(".new-{}-{number}", std::process::id()));
        let bytes = serde_json::to_vec(backup).map_err(|_| Failure::Io(ErrorKind::InvalidData))?;
        let written = create(&temp).and_then(|mut file| {
            file.write_all(&bytes)?;
            file.sync_all()
        });
        written.inspect_err(|_| {
            let _ = fs::remove_file(&temp);
        })?;
        Ok(temp)
    }

    /// Makes the name last through a power cut, on systems where a folder can be synced.
    #[cfg(unix)]
    fn sync(&self) {
        if let Err(error) = File::open(&self.0).and_then(|dir| dir.sync_all()) {
            tracing::warn!(kind = ?error.kind(), "the folder of the key copies was not synced");
        }
    }
}

/// A file only this user can read: what a person put on their keys is theirs. One left by a program that ended
/// in the middle is written over.
fn create(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    options.open(path)
}
