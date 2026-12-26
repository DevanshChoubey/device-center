//! The copies of the macros this app stored in mice, one file for each.
//!
//! A copy is written before anything of its macro is sent. It is how a macro of ours is known later, byte for byte, and so
//! what decides whether it may be taken from a button or deleted. It is removed only with its macro: what a mouse says can be
//! of the moment, or of another mouse. A file that cannot be read is left as it is: its macro
//! counts as one of another program then.
//!
//! What a macro presses is the person's own. Only this user can read the files, and nothing of them reaches the log.

use std::fmt;
use std::fs::{self, File};
use std::io::{ErrorKind, Read as _, Write as _};
use std::path::{Path, PathBuf};

use dc_core::{DeviceId, Timestamp};
use dc_protocol::input::macros::MacroCopy;
use serde::{Deserialize, Serialize};

use super::backups::{Failure, create};

/// The folder inside the app's data folder.
const FOLDER: &str = "macro-copies";
/// More than the longest macro needs.
const MAX_BYTES: u64 = 256 * 1024;
/// More files than all macros of a few mice; the rest is not looked at.
const MAX_FILES: usize = 1024;

/// Names a macro of ours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct MacroId([u8; 8]);

impl fmt::Display for MacroId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

impl From<MacroId> for String {
    fn from(id: MacroId) -> Self {
        id.to_string()
    }
}

impl TryFrom<String> for MacroId {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let plain = text.len() == 16 && text.bytes().all(|b| b.is_ascii_hexdigit());
        let number = plain.then(|| u64::from_str_radix(&text, 16).ok()).flatten();
        number
            .map(|n| Self(n.to_be_bytes()))
            .ok_or("not the id of a macro")
    }
}

/// A macro of ours in its file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Kept {
    pub(super) id: MacroId,
    /// What the person calls it. The mouse does not have it.
    pub(super) name: String,
    /// The mouse it was stored in, as it was plugged in then.
    pub(super) device: DeviceId,
    pub(super) made: Timestamp,
    pub(super) copy: MacroCopy,
    /// Taken from the list by the person, or because its place got another macro of ours. It stays here: when the macro turns up
    /// in a mouse again, it is known.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) hidden: bool,
}

/// Where the copies are.
#[derive(Debug, Clone)]
pub(super) struct MacroCopies(PathBuf);

impl MacroCopies {
    pub(super) fn in_data_dir(dir: &Path) -> Self {
        Self(dir.join(FOLDER))
    }

    /// A name no other macro has.
    pub(super) fn new_id() -> Result<MacroId, Failure> {
        let mut id = [0; 8];
        getrandom::fill(&mut id).map_err(|_| Failure::Io(ErrorKind::Other))?;
        Ok(MacroId(id))
    }

    fn path(&self, id: MacroId) -> PathBuf {
        self.0.join(format!("{id}.json"))
    }

    /// Every copy that can be read, the oldest first.
    pub(super) fn all(&self) -> Vec<Kept> {
        let files = fs::read_dir(&self.0).into_iter().flatten().flatten();
        let names = files.filter_map(|f| f.file_name().into_string().ok());
        let ids = names.filter_map(|n| MacroId::try_from(n.strip_suffix(".json")?.to_owned()).ok());
        let mut all: Vec<Kept> = ids
            .take(MAX_FILES)
            .filter_map(|id| match self.load(id) {
                Ok(kept) => Some(kept),
                Err(failure) => {
                    tracing::warn!(?failure, "the copy of a macro was not read");
                    None
                }
            })
            .collect();
        all.sort_by_key(|k| (k.made, k.id));
        all
    }

    fn load(&self, id: MacroId) -> Result<Kept, Failure> {
        let mut bytes = Vec::new();
        let file = File::open(self.path(id))?;
        file.take(MAX_BYTES).read_to_end(&mut bytes)?;
        let kept: Kept = serde_json::from_slice(&bytes).map_err(|_| Failure::Unreadable)?;
        if kept.id == id {
            Ok(kept)
        } else {
            Err(Failure::Unreadable)
        }
    }

    /// Writes a copy whole, in place of an older state of the same one. It is on the disk when this returns.
    pub(super) fn keep(&self, kept: &Kept) -> Result<(), Failure> {
        fs::create_dir_all(&self.0)?;
        let bytes = serde_json::to_vec(kept).map_err(|_| Failure::Io(ErrorKind::InvalidData))?;
        let temp = self
            .0
            .join(format!(".new-{}-{}", std::process::id(), kept.id));
        let written = create(&temp).and_then(|mut file| {
            file.write_all(&bytes)?;
            file.sync_all()
        });
        let moved = written.and_then(|()| fs::rename(&temp, self.path(kept.id)));
        moved.inspect_err(|_| {
            let _ = fs::remove_file(&temp);
        })?;
        #[cfg(unix)]
        File::open(&self.0).and_then(|dir| dir.sync_all())?;
        Ok(())
    }

    /// The place of `new` holds that macro now, so no older record of that place in the same mouse is shown any more.
    pub(super) fn took_over(&self, new: &Kept) {
        let same = |k: &Kept| {
            k.id != new.id
                && k.device == new.device
                && k.copy.layout() == new.copy.layout()
                && k.copy.place() == new.copy.place()
        };
        for old in self.all().into_iter().filter(same) {
            if let Err(failure) = self.hide(old.id) {
                // It is shown as gone then.
                tracing::warn!(?failure, "the copy of a macro was not hidden");
            }
        }
    }

    /// Takes a macro from the list. Its copy stays.
    pub(super) fn hide(&self, id: MacroId) -> Result<(), Failure> {
        let kept = self.load(id)?;
        self.keep(&Kept {
            hidden: true,
            ..kept
        })
    }

    /// Forgets a macro that was just deleted from its mouse, or of which nothing was ever sent. Never because of what a reading
    /// says.
    pub(super) fn forget(&self, id: MacroId) {
        if let Err(error) = fs::remove_file(self.path(id)) {
            tracing::warn!(kind = ?error.kind(), "the copy of a macro was not removed");
        }
    }
}
