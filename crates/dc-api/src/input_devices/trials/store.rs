//! The file of the trials: the one that is not over, with its old value, and what was opened. It is written whole beside the
//! old one and then takes its place, so a power cut leaves one of the two.

use std::fs::File;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use dc_core::{DeviceId, Timestamp};
use dc_protocol::input::trial::{Before, Opened};
use serde::{Deserialize, Serialize};

use super::super::backups::Failure;
use super::super::whole;
use super::{TrialStage, TrialView};

const FILE: &str = "trials.json";
/// Locked while a trial runs, or while the file is changed: the app and `dcx` can run together. The system lets go of it when the
/// program ends, however that ends.
const LOCK: &str = "trials.lock";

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

    pub(super) fn dir(&self) -> &Path {
        &self.0
    }

    /// The right to change the file, until it is dropped. `None` while another Device Center has it.
    pub(super) fn lock(&self) -> Result<Option<File>, Failure> {
        whole::lock(&self.0, LOCK)
    }

    /// What is kept; nothing when there is no file yet.
    pub(super) fn load(&self) -> Result<State, Failure> {
        let bytes = whole::read(&self.0, FILE)?;
        bytes.map_or_else(
            || Ok(State::default()),
            |bytes| serde_json::from_slice(&bytes).map_err(|_| Failure::Unreadable),
        )
    }

    /// Writes it, and returns only when it is on the disk.
    pub(super) fn save(&self, state: &State) -> Result<(), Failure> {
        let failed = |_| Failure::Io(ErrorKind::InvalidData);
        let bytes = serde_json::to_vec(state).map_err(failed)?;
        whole::write(&self.0, FILE, &bytes)
    }
}
