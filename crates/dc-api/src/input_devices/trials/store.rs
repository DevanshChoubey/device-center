//! The file of the trials: the one that is not over, with its old value, and what was opened. It is written whole beside the
//! old one and then takes its place, so a power cut leaves one of the two.

use std::fs::{self, File, TryLockError};
use std::io::{ErrorKind, Read as _, Write as _};
use std::path::{Path, PathBuf};

use dc_core::{DeviceId, Timestamp};
use dc_protocol::input::trial::{Before, Opened};
use serde::{Deserialize, Serialize};

use super::super::backups::{Failure, create};
use super::{TrialStage, TrialView};

const FILE: &str = "trials.json";
/// Locked while a trial runs, or while the file is changed: the app and `dcx` can run together. The system lets go of it when the
/// program ends, however that ends.
const LOCK: &str = "trials.lock";
/// More than one old value and every setting that can be opened need.
const MAX_BYTES: u64 = 256 * 1024;

/// A trial that is not over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Running {
    pub(super) device: DeviceId,
    /// The USB ids of what was plugged in.
    pub(super) ids: (u16, u16),
    pub(super) name: String,
    pub(super) way: u8,
    /// The old value in words.
    pub(super) old: String,
    pub(super) made: Timestamp,
    pub(super) before: Before,
}

impl Running {
    pub(super) fn view(&self, stage: TrialStage) -> TrialView {
        TrialView {
            device: self.device,
            name: self.name.clone(),
            trial: self.before.trial,
            way: self.way,
            old: self.old.clone(),
            stage,
            report: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct State {
    #[serde(default)]
    pub(super) running: Option<Running>,
    #[serde(default)]
    pub(super) opened: Vec<Opened>,
}

#[derive(Debug, Clone)]
pub(super) struct Store(PathBuf);

impl Store {
    pub(super) fn in_data_dir(dir: &Path) -> Self {
        Self(dir.to_owned())
    }

    /// The right to change the file, until it is dropped. `None` while another Device Center has it.
    pub(super) fn lock(&self) -> Result<Option<File>, Failure> {
        fs::create_dir_all(&self.0)?;
        let mut options = File::options();
        let options = options.create(true).write(true).truncate(false);
        let file = options.open(self.0.join(LOCK))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(file)),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(error.into()),
        }
    }

    /// What is kept; nothing when there is no file yet.
    pub(super) fn load(&self) -> Result<State, Failure> {
        let file = match File::open(self.0.join(FILE)) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(State::default()),
            Err(e) => return Err(e.into()),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES).read_to_end(&mut bytes)?;
        serde_json::from_slice(&bytes).map_err(|_| Failure::Unreadable)
    }

    /// Writes it, and returns only when it is on the disk.
    pub(super) fn save(&self, state: &State) -> Result<(), Failure> {
        fs::create_dir_all(&self.0)?;
        let failed = |_| Failure::Io(ErrorKind::InvalidData);
        let bytes = serde_json::to_vec(state).map_err(failed)?;
        let temp = self.0.join(format!(".trials-{}", std::process::id()));
        let written = create(&temp).and_then(|mut file| {
            file.write_all(&bytes)?;
            file.sync_all()?;
            fs::rename(&temp, self.0.join(FILE))
        });
        written.inspect_err(|_| {
            let _ = fs::remove_file(&temp);
        })?;
        #[cfg(unix)]
        File::open(&self.0).and_then(|dir| dir.sync_all())?;
        Ok(())
    }
}
