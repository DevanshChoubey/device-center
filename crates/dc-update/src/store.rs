//! The app's private folder of downloads, and the few facts kept between runs.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};

use dc_core::Timestamp;

use crate::Version;

/// The downloads folder inside the state directory.
const DOWNLOADS: &str = "updates";
/// The file of facts inside the state directory.
const STATE: &str = "update-state";
const MAX_STATE: usize = 4096;

/// What is remembered between runs. No id, nothing about the computer or a device.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Stored {
    /// When GitHub was last asked.
    pub(crate) last_check: Option<Timestamp>,
    /// That time it could not be.
    pub(crate) failed: bool,
    /// The newer version it named.
    pub(crate) available: Option<Version>,
    /// The version a notification was shown for.
    pub(crate) told: Option<Version>,
}

impl Stored {
    /// Reads the file. It is untrusted: anything not understood is left out.
    pub(crate) fn load(dir: &Path) -> Self {
        let mut stored = Self::default();
        let Ok((_, bytes)) = open(&dir.join(STATE), MAX_STATE) else {
            return stored;
        };
        for line in String::from_utf8_lossy(&bytes).lines() {
            match line.split_once('=') {
                Some(("last-check", v)) => {
                    stored.last_check = v.parse().ok().map(Timestamp::from_millis);
                }
                Some(("failed", v)) => stored.failed = v == "yes",
                Some(("available", v)) => stored.available = Version::parse(v),
                Some(("told", v)) => stored.told = Version::parse(v),
                _ => {}
            }
        }
        stored
    }

    pub(crate) fn save(&self, dir: &Path) {
        let mut text = String::new();
        let mut line = |key: &str, value: String| {
            text.push_str(key);
            text.push('=');
            text.push_str(&value);
            text.push('\n');
        };
        if let Some(at) = self.last_check {
            line("last-check", at.as_millis().to_string());
        }
        if self.failed {
            line("failed", "yes".to_owned());
        }
        if let Some(v) = self.available {
            line("available", v.to_string());
        }
        if let Some(v) = self.told {
            line("told", v.to_string());
        }
        let written =
            fs::create_dir_all(dir).and_then(|()| replace(&dir.join(STATE), text.as_bytes()));
        if let Err(error) = written {
            tracing::warn!(%error, "the time of the update check was not saved");
        }
    }
}

/// The downloads folder of `state_dir`, made if needed and closed to other users (0700).
pub(crate) fn downloads(state_dir: &Path) -> io::Result<PathBuf> {
    let dir = state_dir.join(DOWNLOADS);
    fs::create_dir_all(state_dir)?;
    match private_builder().create(&dir) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    make_private(&dir)?;
    Ok(dir)
}

/// Makes folders closed to other users.
#[cfg(unix)]
pub(crate) fn private_builder() -> fs::DirBuilder {
    use std::os::unix::fs::DirBuilderExt as _;
    let mut builder = fs::DirBuilder::new();
    builder.mode(0o700);
    builder
}

#[cfg(not(unix))]
fn private_builder() -> fs::DirBuilder {
    fs::DirBuilder::new()
}

/// A real folder, not a link, owned by this user and closed to others. On Windows the data
/// directory is in the user's profile, which other users cannot read by default.
fn make_private(dir: &Path) -> io::Result<()> {
    if !fs::symlink_metadata(dir)?.is_dir() {
        return Err(io::Error::other("the downloads folder is not a folder"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::MetadataExt as _;
            if fs::metadata(dir)?.uid() != rustix::process::getuid().as_raw() {
                return Err(io::Error::other("the downloads folder is another user's"));
            }
        }
        // Changing the mode fails for a folder of another user on macOS too.
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Writes `bytes` to `path` through a new file only this user can read, then renames it.
pub(crate) fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(format!(".{}.tmp", std::process::id()));
    let temp = PathBuf::from(temp);
    let _ = fs::remove_file(&temp);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let written = options.open(&temp).and_then(|mut file| {
        file.write_all(bytes)?;
        file.sync_all()
    });
    let done = written.and_then(|()| fs::rename(&temp, path));
    if done.is_err() {
        let _ = fs::remove_file(&temp);
    }
    done
}

/// Opens a regular file (never a link) and reads it, at most `max` bytes. The handle is kept by
/// the caller: on Windows it stops others from changing or replacing the file.
pub(crate) fn open(path: &Path, max: usize) -> io::Result<(File, Vec<u8>)> {
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(io::Error::other("not a regular file"));
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt as _;
        // FILE_SHARE_READ only (winnt.h): nobody writes, renames or deletes it while open.
        options.share_mode(1);
    }
    let mut file = options.open(path)?;
    let mut bytes = Vec::new();
    let limit = u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1);
    (&mut file).take(limit).read_to_end(&mut bytes)?;
    if bytes.len() > max {
        return Err(io::Error::other("the file is too long"));
    }
    Ok((file, bytes))
}

/// Removes every download.
pub(crate) fn clear(downloads: &Path) {
    let Ok(entries) = fs::read_dir(downloads) else {
        return;
    };
    for entry in entries.flatten() {
        if let Err(error) = fs::remove_file(entry.path()) {
            tracing::warn!(%error, "an old download was not deleted");
        }
    }
}
