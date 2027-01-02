//! The file of the trials on earbuds: the one that is not over, with its old value, and what was opened.

use std::fs::File;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use dc_core::DeviceId;
use dc_protocol::buds_trial::{BudsTrial, Tried, retired, tried};
use serde::{Deserialize, Serialize};

use super::{BudsTrialView, BudsValue};
use crate::input_devices::{Failure, TrialStage, whole};

const FILE: &str = "buds-trials.json";
const LOCK: &str = "buds-trials.lock";

/// A setting that a person opened with a yes: for this model with this firmware.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudsOpened {
    /// What was tried.
    pub trial: BudsTrial,
    /// The model.
    pub model: String,
    /// The firmware, as the device says it.
    pub firmware: String,
}

impl BudsOpened {
    pub(super) fn is(&self, model: &str, trial: BudsTrial, firmware: &str) -> bool {
        (self.model.as_str(), self.trial, self.firmware.as_str()) == (model, trial, firmware)
    }
}

/// A trial that is not over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Running {
    pub(super) device: DeviceId,
    pub(super) is: BudsOpened,
    pub(super) old: BudsValue,
    pub(super) new: BudsValue,
}

impl Running {
    pub(super) fn view(&self, stage: TrialStage) -> BudsTrialView {
        BudsTrialView {
            device: self.device,
            model: self.is.model.clone(),
            trial: self.is.trial,
            value: self.new,
            old: self.old,
            stage,
            report: None,
        }
    }

    /// Its entry in the list, also one that an older version had; `None` for a file of another version.
    pub(super) fn tried(&self) -> Option<&'static Tried> {
        tried(&self.is.model)
            .or_else(|| retired(&self.is.model))
            .filter(|t| t.trial == self.is.trial)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct State {
    #[serde(default)]
    pub(super) running: Option<Running>,
    #[serde(default)]
    pub(super) opened: Vec<BudsOpened>,
}

#[derive(Debug, Clone)]
pub(super) struct Store(PathBuf);

impl Store {
    pub(super) fn in_data_dir(dir: &Path) -> Self {
        Self(dir.to_owned())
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
