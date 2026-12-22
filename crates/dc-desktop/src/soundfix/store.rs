//! The imported profiles: our own rewrite of each (numbers only, never the file as it came), in
//! the app's data directory.

use std::fs;
use std::io::{ErrorKind, Read as _};
use std::path::{Path, PathBuf};

use super::SoundFixError;
use super::profile::{MAX_PROFILE_BYTES, Parsed, Profile, ProfileError, parse};
use super::response::safe_preamp;
use crate::DesktopError;

/// The longest profile name.
const MAX_NAME: usize = 60;

fn valid(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME
        && !name.starts_with(['.', ' '])
        && !name.ends_with(' ')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " .-_".contains(c))
}

/// A profile name from a file's name: `Some Headphone ParametricEQ.txt` gives `Some Headphone`.
pub fn name_from_file(file: &Path) -> String {
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    let stem = stem.strip_suffix("ParametricEQ").unwrap_or(&stem);
    let name: String = stem
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || " .-_".contains(*c))
        .take(MAX_NAME)
        .collect();
    let name = name.trim_matches([' ', '.']);
    if name.is_empty() {
        "profile".to_owned()
    } else {
        name.to_owned()
    }
}

/// Reads at most one byte past the limit, so a huge file (or a device) is not read whole.
pub(crate) fn read_bounded(file: &Path) -> Result<Vec<u8>, SoundFixError> {
    let io = |e: std::io::Error| SoundFixError::Sound(DesktopError::from(e));
    // Only a regular file: opening a pipe would wait for a writer.
    if !fs::metadata(file).map_err(io)?.is_file() {
        return Err(ProfileError::NotText.into());
    }
    let mut bytes = Vec::new();
    let limit = u64::try_from(MAX_PROFILE_BYTES).unwrap_or(u64::MAX);
    fs::File::open(file)
        .map_err(io)?
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(io)?;
    Ok(bytes)
}

/// The profiles kept under one directory.
#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    /// The store in `dir` (made on the first import).
    #[must_use]
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// The user's store: `$XDG_DATA_HOME/device-center/soundfix`, else under `~/.local/share`.
    /// `None` when neither is set to an absolute path.
    #[must_use]
    pub fn for_user() -> Option<Self> {
        let absolute = |name: &str| {
            std::env::var_os(name)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
        };
        let data = absolute("XDG_DATA_HOME")
            .or_else(|| absolute("HOME").map(|h| h.join(".local/share")))?;
        Some(Self::new(data.join("device-center/soundfix")))
    }

    fn path(&self, name: &str) -> Result<PathBuf, SoundFixError> {
        if !valid(name) {
            return Err(SoundFixError::BadName);
        }
        Ok(self.dir.join(format!("{name}.txt")))
    }

    /// Reads `file`, checks it can be applied, and keeps it as `name`, replacing one of that
    /// name.
    ///
    /// # Errors
    /// [`SoundFixError`]; nothing is kept then.
    pub fn import(&self, file: &Path, name: &str) -> Result<Profile, SoundFixError> {
        let target = self.path(name)?;
        let profile = match parse(&read_bounded(file)?)? {
            Parsed::Parametric(profile) => profile,
            Parsed::Graphic(_) => return Err(ProfileError::GraphicNotApplied.into()),
        };
        safe_preamp(&profile)?;
        let io = |e: std::io::Error| SoundFixError::Sound(DesktopError::from(e));
        fs::create_dir_all(&self.dir).map_err(io)?;
        fs::write(target, profile.text()).map_err(io)?;
        Ok(profile)
    }

    /// The kept profile `name`.
    ///
    /// # Errors
    /// [`SoundFixError::NoProfile`] and the errors of reading it.
    pub fn load(&self, name: &str) -> Result<Profile, SoundFixError> {
        let path = self.path(name)?;
        if !path.is_file() {
            return Err(SoundFixError::NoProfile);
        }
        match parse(&read_bounded(&path)?)? {
            Parsed::Parametric(profile) => Ok(profile),
            Parsed::Graphic(_) => Err(ProfileError::GraphicNotApplied.into()),
        }
    }

    /// The names of the kept profiles, sorted.
    ///
    /// # Errors
    /// When the directory cannot be read.
    pub fn names(&self) -> Result<Vec<String>, SoundFixError> {
        let io = |e: std::io::Error| SoundFixError::Sound(DesktopError::from(e));
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(io(e)),
        };
        let mut names = Vec::new();
        for entry in entries {
            let file = entry.map_err(io)?.file_name();
            if let Some(name) = file.to_str().and_then(|f| f.strip_suffix(".txt"))
                && valid(name)
            {
                names.push(name.to_owned());
            }
        }
        names.sort();
        Ok(names)
    }
}
