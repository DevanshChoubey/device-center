// The commands and their names are derived from BudsLink (nothingBudsConfig.js, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5): see guard/lists.rs.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Nothing wire guard: which commands this app may send, and which it must never send.
//!
//! The lists are checked in production, not only in tests, at two places on the way out:
//! - [`super::frame::encode`] refuses a command id that is on [`NEVER_SENT`] or not on [`SENT_IDS`].
//! - [`super::message::Request::frame`], the only way the session builds a frame, also refuses a
//!   feature that is turned off on the connected model ([`OFF_ON_MODEL`], [`OFF_PRESETS`]), and a
//!   write whose bytes are not checked there ([`WRITES_BY_MODEL`]).
//!
//! Both fail closed. A Nothing command is one 16-bit id, but the bytes after it differ by model,
//! so an id two sources agree on can still be wrong for a model: that is what the per-model lists
//! are for. Reads follow the same rule as writes.

use thiserror::Error;

use super::message::Request;
use super::models::{EqPreset, NothingModel};
use crate::wire::Source;

mod lists;

pub use lists::{NEVER_SENT, OFF_ON_MODEL, OFF_PRESETS, SENT_IDS, WRITES_BY_MODEL};

/// One command id we deliberately send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SentId {
    /// The command id.
    pub id: u16,
    /// BudsLink's name for it (`PayloadType`, first source).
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

/// A feature whose bytes or presence depend on the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Feature {
    /// Noise control.
    Noise,
    /// Personalised noise cancelling.
    PersonalizedAnc,
    /// The equalizer preset.
    Eq,
    /// Enhanced bass.
    Bass,
    /// Low latency mode.
    Latency,
    /// In-ear detection.
    InEar,
    /// Spatial audio.
    Spatial,
    /// Multipoint (dual connection).
    Multipoint,
}

/// A feature turned off on one model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffOnModel {
    /// The model id.
    pub model: u16,
    /// The feature.
    pub feature: Feature,
    /// What the sources say, for the audit (`docs/nothing-id-audit.md`).
    pub others: &'static str,
    /// The reason shown to the user.
    pub reason: &'static str,
}

/// Equalizer presets whose number is disputed on some models: not written there, and not shown as
/// the current preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffPreset {
    /// The model ids.
    pub models: &'static [u16],
    /// The presets.
    pub presets: &'static [EqPreset],
    /// What the sources say, for the audit.
    pub others: &'static str,
    /// The reason shown to the user.
    pub reason: &'static str,
}

/// A write whose payload layout is disputed: it goes only to the models where a second source
/// uses the bytes we send. The setting is still read on the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteByModel {
    /// The command id.
    pub id: u16,
    /// The model ids it may be sent to.
    pub models: &'static [u16],
    /// What the sources say, for the audit.
    pub others: &'static str,
    /// The reason shown to the user on every other model.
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
    /// The feature or preset is turned off on this model.
    #[error("{reason}")]
    Disabled {
        /// The reason shown to the user.
        reason: &'static str,
    },
    /// The request depends on the model, and the model is not known.
    #[error("command {id:#06x} needs a known model")]
    ModelNotKnown {
        /// The command id.
        id: u16,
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

/// Why `feature` is turned off on `model`, if it is.
#[must_use]
pub fn off(model: &NothingModel, feature: Feature) -> Option<&'static str> {
    OFF_ON_MODEL
        .iter()
        .find(|o| o.model == model.id && o.feature == feature)
        .map(|o| o.reason)
}

/// Why `preset` is neither written nor shown on `model`, if it is not.
#[must_use]
pub fn preset_off(model: &NothingModel, preset: EqPreset) -> Option<&'static str> {
    OFF_PRESETS
        .iter()
        .find(|o| o.models.contains(&model.id) && o.presets.contains(&preset))
        .map(|o| o.reason)
}

/// Why the command `id` is not written on `model`, if it is not.
fn write_off(model: &NothingModel, id: u16) -> Option<&'static str> {
    WRITES_BY_MODEL
        .iter()
        .find(|w| w.id == id && !w.models.contains(&model.id))
        .map(|w| w.reason)
}

/// Why `feature` can be read but not changed on `model`, if its write is not checked there.
#[must_use]
pub fn read_only(model: &NothingModel, feature: Feature) -> Option<&'static str> {
    let write = match feature {
        Feature::Eq => Request::SetEq {
            listening_mode: model.caps.eq_listening_mode_type,
            raw: 0,
        },
        Feature::Latency => Request::SetLatency(true),
        Feature::Noise
        | Feature::PersonalizedAnc
        | Feature::Bass
        | Feature::InEar
        | Feature::Spatial
        | Feature::Multipoint => return None,
    };
    write_off(model, write.kind())
}

/// The feature a request reads or writes; `None` for one every model answers alike.
fn feature(request: Request) -> Option<Feature> {
    match request {
        Request::Protocol
        | Request::ProtocolSet
        | Request::Model
        | Request::Battery
        | Request::Firmware => None,
        Request::Anc | Request::SetAnc(_) => Some(Feature::Noise),
        Request::PersonalizedAnc | Request::SetPersonalizedAnc(_) => Some(Feature::PersonalizedAnc),
        Request::Eq { .. } | Request::SetEq { .. } => Some(Feature::Eq),
        Request::Bass | Request::SetBass { .. } => Some(Feature::Bass),
        Request::Latency | Request::SetLatency(_) => Some(Feature::Latency),
        Request::InEar | Request::SetInEar(_) => Some(Feature::InEar),
        Request::Spatial | Request::SetSpatial(_) => Some(Feature::Spatial),
        Request::Dual | Request::SetDual(_) => Some(Feature::Multipoint),
    }
}

/// Checks a request for the connected model: its id, and that the feature (and preset) is not
/// turned off there.
///
/// # Errors
/// [`Refusal`] when the request must not be sent to this model.
pub fn check_request(request: Request, model: Option<&NothingModel>) -> Result<(), Refusal> {
    let id = request.kind();
    check(id)?;
    let Some(feature) = feature(request) else {
        return Ok(());
    };
    let model = model.ok_or(Refusal::ModelNotKnown { id })?;
    let preset = if let Request::SetEq { raw, .. } = request {
        model.eq.mode(raw)
    } else {
        None
    };
    match off(model, feature)
        .or_else(|| write_off(model, id))
        .or_else(|| preset.and_then(|p| preset_off(model, p)))
    {
        Some(reason) => Err(Refusal::Disabled { reason }),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests;
