//! What was in the slot before, kept on this computer so it can be put back after a restart.
//!
//! One small file for each device, named after its keyed id: no address and no name is in it.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use dc_core::DeviceId;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::EqPreset;

const FOLDER: &str = "sound-originals";
/// Many times what a file needs.
const MAX_BYTES: u64 = 4096;
/// More curves of ours than there are presets.
const MAX_OURS: usize = 16;

/// Why a copy could not be read or written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum OriginalsError {
    /// The file is there and this version cannot read it. It is left as it is.
    #[error("the copy of the old values on this computer cannot be read")]
    Unreadable,
    /// The system reported an error.
    #[error("the old values could not be kept on this computer ({0})")]
    Io(ErrorKind),
}

impl From<std::io::Error> for OriginalsError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.kind())
    }
}

/// What a slot had, and what we put there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replaced {
    /// The person's own values.
    pub bands: [i8; 6],
    /// Every curve of ours sent since.
    ours: Vec<[i8; 6]>,
}

/// What to go back to on one device.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Original {
    /// The preset that was in use before the slot was chosen here.
    pub before: Option<EqPreset>,
    /// The slot's own values; `None` until something is stored there.
    pub replaced: Option<Replaced>,
}

impl Original {
    /// Notes that the slot, with `now` in it, is about to get `new`. What we stored there ourselves
    /// is not the person's, so the first original stays.
    pub fn replace(&mut self, now: [i8; 6], new: [i8; 6]) {
        let kept = self
            .replaced
            .take()
            .filter(|r| r.bands == now || r.ours.contains(&now));
        let mut replaced = kept.unwrap_or(Replaced {
            bands: now,
            ours: Vec::new(),
        });
        if !replaced.ours.contains(&new) {
            replaced.ours.push(new);
        }
        self.replaced = Some(replaced);
    }
}

fn valid(original: &Original) -> bool {
    let steps = |b: &[i8; 6]| b.iter().all(|g| (-10..=10).contains(g));
    let preset = !matches!(original.before, Some(EqPreset::Unknown(_)));
    preset
        && original
            .replaced
            .as_ref()
            .is_none_or(|r| steps(&r.bands) && r.ours.len() <= MAX_OURS && r.ours.iter().all(steps))
}

/// The copies.
#[derive(Debug, Clone)]
pub struct Originals(PathBuf);

impl Originals {
    /// The copies inside the app's data folder. The folder is made with the first copy.
    #[must_use]
    pub fn in_data_dir(dir: &Path) -> Self {
        Self(dir.join(FOLDER))
    }

    fn path(&self, id: DeviceId) -> PathBuf {
        self.0.join(format!("{id}.json"))
    }

    /// The copy of `id`; an empty one when there is none.
    ///
    /// # Errors
    /// [`OriginalsError`].
    pub fn load(&self, id: DeviceId) -> Result<Original, OriginalsError> {
        crate::ui_guard::may_block("Originals::load");
        let file = match File::open(self.path(id)) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Original::default()),
            Err(e) => return Err(e.into()),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES).read_to_end(&mut bytes)?;
        serde_json::from_slice(&bytes)
            .ok()
            .filter(valid)
            .ok_or(OriginalsError::Unreadable)
    }

    /// Keeps `original` as the copy of `id`: whole and on disk when this returns.
    ///
    /// # Errors
    /// [`OriginalsError`]; the copy before is still there then.
    pub fn save(&self, id: DeviceId, original: &Original) -> Result<(), OriginalsError> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        crate::ui_guard::may_block("Originals::save");
        let bytes =
            serde_json::to_vec(original).map_err(|_| OriginalsError::Io(ErrorKind::InvalidData))?;
        fs::create_dir_all(&self.0)?;
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let temp = self.0.join(format!(".new-{}-{number}", std::process::id()));
        let written = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&temp)
            .and_then(|mut file| {
                file.write_all(&bytes)?;
                file.sync_all()
            })
            .and_then(|()| fs::rename(&temp, self.path(id)));
        written.inspect_err(|_| {
            let _ = fs::remove_file(&temp);
        })?;
        Ok(())
    }

    /// Drops the copy of `id`, once its values are back in the headphones.
    ///
    /// # Errors
    /// [`OriginalsError`].
    pub fn forget(&self, id: DeviceId) -> Result<(), OriginalsError> {
        crate::ui_guard::may_block("Originals::forget");
        match fs::remove_file(self.path(id)) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
            Ok(()) | Err(_) => Ok(()),
        }
    }
}
