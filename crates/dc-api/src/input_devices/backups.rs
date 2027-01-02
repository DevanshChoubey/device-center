//! The copies of key maps on disk, one for each device and profile.
//!
//! The first copy is what a person goes back to, so it is made once and its keys are never replaced. The same file
//! holds when the device was written to, so it is written again before every change. A file that cannot be read is
//! left as it is: nothing is changed on that device then.
//!
//! A file is named after the keyed id of the device and the profile. No serial number is in it or in its name. The id
//! changes with the USB port, and between cable and receiver, so a copy of the same device can be there under another
//! name ([`Backups::others`]). Which of them is the device's own only the person knows.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

#[cfg(feature = "desktop")]
use dc_core::input_keys::{KeyAction, KeyStroke};
use dc_core::{DeviceId, Timestamp};
use dc_protocol::input::keys::{self, KeyBackup, KeyReading, Layout, RawKey};

use super::{KeyPosition, OlderCopy};

/// The folder inside the app's data folder.
const FOLDER: &str = "key-backups";
/// More than the largest map needs.
const MAX_BYTES: u64 = 256 * 1024;
/// More files than anybody has; the rest is not looked at.
const MAX_FILES: usize = 256;
/// Beside what a copy has itself: when it was made, in milliseconds since 1970.
const MADE: &str = "made";
/// A check on the original and the last confirmed job list of this keyboard and profile.
const JOBS: &str = "wooting_jobs";

/// Why a copy could not be read or written. The reason is in the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Failure {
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

/// A copy and when it was made; `None` for one from before that was written down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Kept {
    pub(super) backup: KeyBackup,
    pub(super) made: Option<Timestamp>,
    pub(super) wooting_jobs: Option<[u8; 32]>,
}

/// What is noted beside the copy of a profile of the changes that were sent to it and that it did not say it stored. The
/// note is written before the change and goes with the answer to the command that stores it.
#[derive(Debug, Default, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct Unstored {
    /// Whose places these are. The id of a device behind a receiver is the receiver's, and another mouse can be paired
    /// with it: its note says nothing of that one. Two mice of one model cannot be told apart.
    pub(super) whose: Option<Layout>,
    /// What buttons were written to do; none when the note could not be read, and then it is only not known whether the
    /// profile is stored, and nothing is sent for it.
    pub(super) keys: Vec<RawKey>,
    /// The place that was asked about; `None` for all of them.
    pub(super) at: Option<u16>,
}

impl Unstored {
    /// Whether it says something of a device whose places are `whose`.
    pub(super) fn is_of(&self, whose: Option<Layout>) -> bool {
        self.keys.is_empty() || self.whose == whose
    }

    /// What still stands when the profile reads `now`: a button that does something else lost our change. `None` when
    /// nothing is left of it.
    pub(super) fn still(&self, now: &[RawKey]) -> Option<Self> {
        let keys: Vec<RawKey> = self
            .keys
            .iter()
            .copied()
            .filter(|k| now.contains(k))
            .collect();
        (self.keys.is_empty() || !keys.is_empty()).then_some(Self { keys, ..*self })
    }
}

/// The id and the profile in the name of a file.
fn named(name: &str) -> Option<(DeviceId, u8)> {
    let (id, profile) = name.strip_suffix(".json")?.split_once('-')?;
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let bytes = u128::from_str_radix(id, 16).ok()?.to_be_bytes();
    Some((DeviceId::from_bytes(bytes), profile.parse().ok()?))
}

/// Where the copies are.
#[derive(Debug, Clone)]
pub(super) struct Backups(PathBuf);

impl Backups {
    pub(super) fn in_data_dir(dir: &Path) -> Self {
        Self(dir.join(FOLDER))
    }

    /// Another folder of the app's data.
    pub(super) fn beside(&self, folder: &str) -> PathBuf {
        self.0.with_file_name(folder)
    }

    fn path(&self, id: DeviceId, profile: u8) -> PathBuf {
        self.0.join(format!("{id}-{profile}.json"))
    }

    fn note(&self, id: DeviceId, profile: u8) -> PathBuf {
        self.0.join(format!("{id}-{profile}.unstored"))
    }

    /// The note of what this profile did not store; `None` when there is none. One that cannot be read says
    /// that something was not.
    pub(super) fn unstored(&self, id: DeviceId, profile: u8) -> Option<Unstored> {
        let mut bytes = Vec::new();
        let read = File::open(self.note(id, profile))
            .and_then(|file| file.take(MAX_BYTES).read_to_end(&mut bytes));
        match read {
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => {
                tracing::warn!(kind = ?e.kind(), "a note of what was not stored was not read");
                Some(Unstored::default())
            }
            Ok(_) => Some(serde_json::from_slice(&bytes).unwrap_or_default()),
        }
    }

    /// Writes or, with `None`, removes that note. With `was`, only while the note still says that: one that another
    /// program took away meanwhile does not come back. The app and `dcx` take no turns here, so one that changes between
    /// that look and the rename is written over.
    pub(super) fn note_unstored(
        &self,
        id: DeviceId,
        profile: u8,
        what: Option<&Unstored>,
        was: Option<&Unstored>,
    ) -> Result<(), Failure> {
        let stale = || was.is_some_and(|was| self.unstored(id, profile).as_ref() != Some(was));
        let path = self.note(id, profile);
        let Some(what) = what else {
            if stale() {
                return Ok(());
            }
            return match fs::remove_file(path) {
                Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
                Err(_) | Ok(()) => Ok(()),
            };
        };
        fs::create_dir_all(&self.0)?;
        let bytes = serde_json::to_vec(what).map_err(|_| Failure::Io(ErrorKind::InvalidData))?;
        let temp = path.with_extension(format!("unstored-{}", std::process::id()));
        let written = create(&temp).and_then(|mut file| {
            file.write_all(&bytes)?;
            file.sync_all()?;
            if stale() {
                return fs::remove_file(&temp);
            }
            fs::rename(&temp, &path)
        });
        written.inspect_err(|_| {
            let _ = fs::remove_file(&temp);
        })?;
        #[cfg(unix)]
        self.sync();
        Ok(())
    }

    /// The copy of this profile; `None` when there is none yet.
    pub(super) fn load(&self, id: DeviceId, profile: u8) -> Result<Option<Kept>, Failure> {
        let file = match File::open(self.path(id, profile)) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES).read_to_end(&mut bytes)?;
        let file: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|_| Failure::Unreadable)?;
        let made = file.get(MADE).and_then(serde_json::Value::as_i64);
        // An illegible check is a damaged copy, never a legacy copy.
        let wooting_jobs = file
            .get(JOBS)
            .map(serde::Deserialize::deserialize)
            .transpose()
            .map_err(|_| Failure::Unreadable)?;
        let backup: KeyBackup = serde_json::from_value(file).map_err(|_| Failure::Unreadable)?;
        if backup.profile() == profile {
            Ok(Some(Kept {
                backup,
                wooting_jobs,
                made: made.map(Timestamp::from_millis),
            }))
        } else {
            Err(Failure::Unreadable)
        }
    }

    /// The copies of this profile number under other names, in a stable order. One that cannot be read is left out.
    pub(super) fn others(&self, id: DeviceId, profile: u8) -> Vec<(DeviceId, Kept)> {
        let files = fs::read_dir(&self.0).into_iter().flatten().flatten();
        let names = files.filter_map(|f| f.file_name().into_string().ok());
        let mut ids: Vec<DeviceId> = names
            .filter_map(|n| named(&n))
            .filter(|(other, p)| *other != id && *p == profile)
            .map(|(other, _)| other)
            .take(MAX_FILES)
            .collect();
        ids.sort_unstable();
        ids.into_iter()
            .filter_map(|other| match self.load(other, profile) {
                Ok(kept) => Some((other, kept?)),
                Err(failure) => {
                    tracing::warn!(?failure, "another copy of the keys was not read");
                    None
                }
            })
            .collect()
    }

    /// The first copy of this profile, for a keyboard that keeps a copy for each of two layers of it and has that of the other one, or whose keys do the same in all profiles and that has a copy of another one: what they
    /// did before the first change is only in that. `None` when there is no such copy, or this one cannot be kept.
    pub(super) fn first_of_another_profile(
        &self,
        id: DeviceId,
        reading: &KeyReading,
    ) -> Option<Kept> {
        let mut backup = keys::back_up(reading)?;
        let profile = backup.profile();
        // Where each layer of a profile has its own copy, that of the other one is older for what the two share.
        if let Ok(Some(other)) = self.load(id, profile ^ 4)
            && backup.take_profile_of(&other.backup)
        {
            let new = Kept {
                backup,
                made: other.made,
                wooting_jobs: None,
            };
            let kept = self.keep_first(id, new);
            return kept
                .inspect_err(|failure| tracing::warn!(?failure, "a copy of the keys was not made"))
                .ok();
        }
        let files = fs::read_dir(&self.0).into_iter().flatten().flatten();
        let names = files.filter_map(|f| f.file_name().into_string().ok());
        let mut profiles: Vec<u8> = names
            .filter_map(|n| named(&n))
            .filter(|(of, p)| *of == id && *p != profile)
            .map(|(_, p)| p)
            .collect();
        profiles.sort_unstable();
        let others = profiles.into_iter().filter_map(|p| self.load(id, p).ok()?);
        let made = others
            .filter(|other| backup.takes_keys_of(&other.backup))
            .map(|other| other.made)
            .next()?;
        let kept = self.keep_first(
            id,
            Kept {
                backup,
                made,
                wooting_jobs: None,
            },
        );
        kept.inspect_err(|failure| tracing::warn!(?failure, "a copy of the keys was not made"))
            .ok()
    }

    /// Keeps the first copy. When another program was faster, theirs is the first, and is returned.
    pub(super) fn keep_first(&self, id: DeviceId, new: Kept) -> Result<Kept, Failure> {
        let profile = new.backup.profile();
        let path = self.path(id, profile);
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
                self.load(id, profile)?.ok_or(Failure::Unreadable)
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Gives the copy of this profile another name, under which nothing reads it: a new one can then be made, and nothing is lost.
    pub(super) fn set_aside(&self, id: DeviceId, profile: u8) -> Result<(), Failure> {
        let path = self.path(id, profile);
        for number in 1..=u8::MAX {
            let aside = path.with_extension(format!("json.before-{number}"));
            // A link never takes the place of a file that is there.
            match fs::hard_link(&path, &aside) {
                Ok(()) => {
                    fs::remove_file(&path)?;
                    return Ok(());
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
        }
        Err(Failure::Io(ErrorKind::AlreadyExists))
    }

    /// Writes a copy that was loaded from here again, with the times of the changes since.
    pub(super) fn update(&self, id: DeviceId, kept: &Kept) -> Result<(), Failure> {
        let temp = self.write_beside(kept)?;
        fs::rename(&temp, self.path(id, kept.backup.profile())).inspect_err(|_| {
            let _ = fs::remove_file(&temp);
        })?;
        #[cfg(unix)]
        self.sync();
        Ok(())
    }

    /// Writes `kept` whole to a new file in the folder.
    fn write_beside(&self, kept: &Kept) -> Result<PathBuf, Failure> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        fs::create_dir_all(&self.0)?;
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let temp = self.0.join(format!(".new-{}-{number}", std::process::id()));
        let failed = |_| Failure::Io(ErrorKind::InvalidData);
        let mut file = serde_json::to_value(&kept.backup).map_err(failed)?;
        if let (Some(made), Some(file)) = (kept.made, file.as_object_mut()) {
            file.insert(MADE.to_owned(), made.as_millis().into());
        }
        if let (Some(check), Some(file)) = (kept.wooting_jobs, file.as_object_mut()) {
            file.insert(
                JOBS.to_owned(),
                serde_json::to_value(check).map_err(failed)?,
            );
        }
        let bytes = serde_json::to_vec(&file).map_err(failed)?;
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

/// The keys that buttons and keys did in the copies in `data_dir`, some more than once. A copy that cannot be read is left
/// out.
#[cfg(feature = "desktop")]
pub(crate) fn keys_in_copies(data_dir: &Path) -> Vec<KeyStroke> {
    let backups = Backups::in_data_dir(data_dir);
    let files = fs::read_dir(&backups.0).into_iter().flatten().flatten();
    let names = files.filter_map(|f| f.file_name().into_string().ok());
    let copies = names.filter_map(|n| named(&n)).take(MAX_FILES);
    let kept = copies.filter_map(|(id, profile)| backups.load(id, profile).ok()?);
    kept.flat_map(|k| k.backup.actions())
        .filter_map(|action| match action {
            KeyAction::Key(stroke) => Some(stroke),
            KeyAction::Mouse(_)
            | KeyAction::Media(_)
            | KeyAction::Function(_)
            | KeyAction::Off
            | KeyAction::Other(_) => None,
        })
        .collect()
}

/// A file only this user can read: what a person put on their keys is theirs. One left by a program that ended
/// in the middle is written over.
pub(super) fn create(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    options.open(path)
}

/// The copies under other names that can be of this device, each different one once, the oldest first. None when the
/// keys are as in one of them: then a new copy is the same as that one.
pub(super) fn older(reading: &KeyReading, backups: &Backups, id: DeviceId) -> Vec<OlderCopy> {
    let Some(now) = keys::back_up(reading) else {
        return Vec::new();
    };
    let mut kept = backups.others(id, now.profile());
    // Of another model, or another version of it, whose places are not the same.
    kept.retain(|(_, k)| keys::plan(&k.backup, reading).is_ok());
    kept.sort_by_key(|(id, k)| (k.made.is_none(), k.made, *id));
    let mut seen: Vec<Kept> = Vec::new();
    let mut found = Vec::new();
    for (id, k) in kept {
        let same = |b: &KeyBackup| {
            let (one, other) = (b.depths(), k.backup.depths());
            // An explicit override and an inherited field can read the same
            // today but behave differently after changing the default.
            let same_profile = (!b.has_profile_default() && !k.backup.has_profile_default())
                || b.stored() == k.backup.stored();
            same_profile
                && b.keys() == k.backup.keys()
                && one.len() == other.len()
                && one.iter().zip(other).all(|(a, b)| a.agrees(b))
        };
        if same(&now) {
            return Vec::new();
        }
        if seen.iter().any(|s| same(&s.backup)) {
            continue;
        }
        let differing = differing(&k.backup, &now, reading);
        found.push(OlderCopy {
            id,
            made: k.made,
            differing,
        });
        seen.push(k);
    }
    found
}

fn differing(old: &KeyBackup, now: &KeyBackup, reading: &KeyReading) -> Vec<KeyPosition> {
    let keys = old.keys().iter().filter(|k| !now.keys().contains(k));
    let depths = old.depths().iter();
    let depths = depths.filter(|d| !now.depths().iter().any(|n| n.agrees(d)));
    let mut all = Vec::new();
    let keys = keys.map(|k| old.position_of(k));
    let overrides = reading.profile_keys(Some(old));
    let changed = overrides.iter().filter(|k| k.changed).map(|k| k.position);
    for position in keys.chain(depths.map(|d| d.position.into())).chain(changed) {
        if !all.contains(&position) {
            all.push(position);
        }
    }
    all
}
