// The commands and their names are derived from BudsLink (soundcoreConfig.js `Cmd` :21-32, `CmdDual` :34-40, and
// `flags` in deviceConfigs/Liberty-4-NC.js), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5: see guard/lists.rs.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Soundcore wire guard: which commands this app may send, and which it must never send.
//!
//! The lists are checked in production, not only in tests, at two places on the way out:
//! - [`super::frame::encode`] refuses a frame to the earbuds whose command is on [`NEVER_SENT`] or
//!   not on [`SENT_IDS`].
//! - [`super::messages::Request::frame`], the only way the session builds a frame, also refuses
//!   every request to a model that is turned off ([`OFF_MODELS`]) and an equalizer preset whose
//!   curve is disputed ([`OFF_PRESETS`]), and a switch whose command has no second source
//!   ([`OFF_FLAGS`]).
//!
//! Both fail closed, for reads as for writes.

use thiserror::Error;

use super::eq::EqPreset;
use super::messages::Request;
use super::models::{Flag, SoundcoreModel, SoundcoreModelId};
use crate::wire::Source;

mod lists;

pub use lists::{NEVER_SENT, OFF_FLAGS, OFF_MODELS, OFF_PRESETS, SENT_IDS};

/// One command id we deliberately send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SentId {
    /// The command id.
    pub id: u16,
    /// BudsLink's name for it (first source).
    pub budslink: &'static str,
    /// The second source that agrees on the same id.
    pub second: Source,
}

/// Command ids that must never be sent: `first` to `last`, both included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeverSentRange {
    /// The first id.
    pub first: u16,
    /// The last id.
    pub last: u16,
    /// The vendor's name for it.
    pub name: &'static str,
    /// What it does.
    pub what: &'static str,
}

/// A model that is recognised but sent nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffModel {
    /// The model.
    pub model: SoundcoreModelId,
    /// What the sources say, for the audit (`docs/soundcore-id-audit.md`).
    pub others: &'static str,
    /// The reason shown to the user.
    pub reason: &'static str,
}

/// An equalizer preset whose curve is disputed. Its name is shown; it is not written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffPreset {
    /// The preset.
    pub preset: EqPreset,
    /// What the sources say, for the audit.
    pub others: &'static str,
    /// The reason shown to the user.
    pub reason: &'static str,
}

/// An on/off setting that is shown but not written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffFlag {
    /// The setting.
    pub flag: Flag,
    /// What the sources say, for the audit.
    pub others: &'static str,
    /// The reason shown to the user.
    pub reason: &'static str,
}

/// Why the guard refused a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Refusal {
    /// The id is on [`NEVER_SENT`].
    #[error("command {id:#06x} ({name}) is never sent")]
    NeverSent {
        /// The command id.
        id: u16,
        /// The vendor's name for it.
        name: &'static str,
    },
    /// The model, the preset or the setting is turned off.
    #[error("{reason}")]
    Disabled {
        /// The reason shown to the user.
        reason: &'static str,
    },
    /// The id is on no list, so it is not one we send. Fails closed.
    #[error("command {id:#06x} is not one this app sends")]
    NotListed {
        /// The command id.
        id: u16,
    },
}

/// Checks a command id against the lists: never sent, then sent, else refused.
///
/// # Errors
/// [`Refusal`] for anything that is not a command we send.
pub fn check(id: u16) -> Result<(), Refusal> {
    if let Some(never) = NEVER_SENT.iter().find(|n| (n.first..=n.last).contains(&id)) {
        return Err(Refusal::NeverSent {
            id,
            name: never.name,
        });
    }
    if SENT_IDS.iter().any(|s| s.id == id) {
        Ok(())
    } else {
        Err(Refusal::NotListed { id })
    }
}

/// Why nothing is sent to `model`, if it is turned off.
#[must_use]
pub fn model_off(model: &SoundcoreModel) -> Option<&'static str> {
    OFF_MODELS
        .iter()
        .find(|o| o.model == model.id)
        .map(|o| o.reason)
}

/// Why `preset` is not written, if it is not.
#[must_use]
pub fn preset_off(preset: EqPreset) -> Option<&'static str> {
    OFF_PRESETS
        .iter()
        .find(|o| o.preset == preset)
        .map(|o| o.reason)
}

/// Why `flag` is not written, if it is not.
#[must_use]
pub fn flag_off(flag: Flag) -> Option<&'static str> {
    OFF_FLAGS.iter().find(|o| o.flag == flag).map(|o| o.reason)
}

/// Checks a request for the connected model: that the model, an equalizer preset or an on/off
/// setting is not turned off. The command id is checked by [`check`].
///
/// # Errors
/// [`Refusal::Disabled`] when the request must not be sent.
pub fn check_request(request: &Request, model: &SoundcoreModel) -> Result<(), Refusal> {
    let off = match request {
        Request::SetEqualizer(block) => preset_off(EqPreset::from_id(block.preset_id)),
        Request::SetFlag(flag, _) => flag_off(*flag),
        Request::GetState
        | Request::GetLdac
        | Request::GetHosts
        | Request::SetSoundModes(_)
        | Request::SetAutoPowerOff(_)
        | Request::SetGesture { .. }
        | Request::SetCycle { .. } => None,
    };
    match model_off(model).or(off) {
        Some(reason) => Err(Refusal::Disabled { reason }),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests;
