// The commands and their names are derived from BudsLink (nothingBudsConfig.js, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5): see guard/lists.rs.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Nothing wire guard: which commands this app may send, and which it must never send.
//!
//! The lists are checked in production, not only in tests, at two places on the way out:
//! - [`super::frame::encode`] refuses a command id that is on [`NEVER_SENT`] or not on [`SENT_IDS`].
//! - [`super::message::Request::frame`], the only way the session builds a frame, also refuses a
//!   feature that is turned off on the connected model ([`OFF_ON_MODEL`], [`OFF_PRESETS`]), and a
//!   write whose bytes are not checked there ([`WRITES_BY_MODEL`]). It also refuses a read whose
//!   reply is not checked there ([`READS_BY_MODEL`]) and, on a model that came after upstream's list
//!   ([`EXTRA_MODELS`]), every write without a row in [`RESTS_ON`].
//!
//! Both fail closed. A Nothing command is one 16-bit id, but the bytes after it differ by model,
//! so an id two sources agree on can still be wrong for a model: that is what the per-model lists
//! are for. Reads follow the same rule as writes.

use thiserror::Error;

use super::custom_eq::Bands;
use super::message::{POWER_OFF_MINUTES, Request, kind};
use super::models::{EXTRA_MODELS, EqPreset, NothingModel};
use crate::wire::{Basis, Source};

mod lists;
mod rests_on;

pub use lists::{
    NEVER_SENT, OFF_ON_MODEL, OFF_PRESETS, ONE_BYTE, READS_BY_MODEL, SENT_IDS, WRITES_BY_MODEL,
    WRITES_OFF, not_tried,
};
pub use rests_on::RESTS_ON;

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

/// A write a model takes, and what that rests on: enough by itself to open it there, and its reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rests {
    /// The model id.
    pub model: u16,
    /// The command id of the write.
    pub id: u16,
    /// The source, official or not.
    pub on: Basis,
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
    /// The custom equalizer curve.
    CustomEq,
    /// What each press does.
    Gestures,
    /// The list of paired devices.
    PairedDevices,
    /// The timed power off.
    PowerOff,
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

/// A write that is off on one model. The setting is still read there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteOff {
    /// The model id.
    pub model: u16,
    /// The command id.
    pub id: u16,
    /// What the sources say, for the audit.
    pub others: &'static str,
    /// The reason shown to the user.
    pub reason: &'static str,
}

/// A feature whose reply is checked on some models only: neither read nor written on the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadByModel {
    /// The feature.
    pub feature: Feature,
    /// The model ids it is read on.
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
        .or_else(|| unchecked(model, feature))
}

/// Why `feature` is not supported on `model` yet, if no source shows it there. Unlike a row of
/// [`OFF_ON_MODEL`] this is not a dispute: nobody has looked.
#[must_use]
pub fn unchecked(model: &NothingModel, feature: Feature) -> Option<&'static str> {
    let write = match feature {
        Feature::CustomEq => Some(kind::CUSTOM_EQ_SET),
        Feature::Gestures => Some(kind::GESTURES_SET),
        Feature::Noise
        | Feature::PersonalizedAnc
        | Feature::Eq
        | Feature::Bass
        | Feature::Latency
        | Feature::InEar
        | Feature::Spatial
        | Feature::Multipoint
        | Feature::PairedDevices
        | Feature::PowerOff => None,
    };
    if write.is_some_and(|id| rests(model, id)) {
        return None;
    }
    READS_BY_MODEL
        .iter()
        .find(|r| r.feature == feature && !r.models.contains(&model.id))
        .map(|r| r.reason)
}

/// Whether [`RESTS_ON`] opens the write `id` on `model`.
fn rests(model: &NothingModel, id: u16) -> bool {
    RESTS_ON.iter().any(|r| r.model == model.id && r.id == id)
}

/// Whether `model` takes the command `id` with its first byte alone, where others take two.
pub(super) fn one_byte(model: &NothingModel, id: u16) -> bool {
    ONE_BYTE.contains(&(model.id, id))
}

/// Why the values of a write are not checked on `model`, if they are not.
fn value_off(model: &NothingModel, request: Request) -> Option<&'static str> {
    let fits = match request {
        Request::SetCustomEq { curve, bands } => {
            curve.in_range() && Bands::of(model.id) == Some(bands)
        }
        Request::SetGesture(write) => write.fits(model.id),
        Request::SetAnc(raw) => model.noise.mode(raw).is_some(),
        Request::SetPowerOff { minutes, .. } => {
            model.caps.power_off && POWER_OFF_MINUTES.contains(&minutes)
        }
        Request::PowerOff => model.caps.power_off,
        Request::Protocol
        | Request::ProtocolSet
        | Request::Model
        | Request::Battery
        | Request::Firmware
        | Request::Anc
        | Request::PersonalizedAnc
        | Request::Eq { .. }
        | Request::Bass
        | Request::Latency
        | Request::InEar
        | Request::Spatial
        | Request::Dual
        | Request::CustomEq
        | Request::Gestures
        | Request::PairedDevices
        | Request::SetPersonalizedAnc(_)
        | Request::SetEq { .. }
        | Request::SetBass { .. }
        | Request::SetLatency(_)
        | Request::SetInEar(_)
        | Request::SetSpatial(_)
        | Request::SetDual(_) => true,
    };
    (!fits).then_some(lists::VALUE_OFF)
}

/// Why `preset` is neither written nor shown on `model`, if it is not.
#[must_use]
pub fn preset_off(model: &NothingModel, preset: EqPreset) -> Option<&'static str> {
    OFF_PRESETS
        .iter()
        .find(|o| o.models.contains(&model.id) && o.presets.contains(&preset))
        .map(|o| o.reason)
}

/// Every command that changes a setting.
const SETS: [u16; 12] = [
    kind::POWER_OFF_SET,
    kind::ANC_SET,
    kind::PERSONALIZED_ANC_SET,
    kind::EQ_SET,
    kind::LISTENING_MODE_SET,
    kind::BASS_SET,
    kind::LATENCY_SET,
    kind::IN_EAR_SET,
    kind::SPATIAL_SET,
    kind::DUAL_SET,
    kind::CUSTOM_EQ_SET,
    kind::GESTURES_SET,
];

/// Why the command `id` is not written on `model`, if it is not.
fn write_off(model: &NothingModel, id: u16) -> Option<&'static str> {
    if rests(model, id) {
        return None;
    }
    if EXTRA_MODELS.iter().any(|m| m.id == model.id) && SETS.contains(&id) {
        return Some(lists::NEW_MODEL);
    }
    WRITES_BY_MODEL
        .iter()
        .find(|w| w.id == id && !w.models.contains(&model.id))
        .map(|w| w.reason)
        .or_else(|| {
            WRITES_OFF
                .iter()
                .find(|w| w.id == id && w.model == model.id)
                .map(|w| w.reason)
        })
}

/// Whether the sources disagree on what the enhanced bass level byte means on `model`: no level may
/// be shown there. They agree on the byte before it, on or off.
#[must_use]
pub fn bass_level_disputed(model: &NothingModel) -> bool {
    WRITES_OFF
        .iter()
        .any(|w| w.model == model.id && w.id == kind::BASS_SET)
}

/// Why `feature` can be read but not changed on `model`, if its write is not checked there.
#[must_use]
pub fn read_only(model: &NothingModel, feature: Feature) -> Option<&'static str> {
    let write = match feature {
        Feature::Eq if model.caps.eq_listening_mode_type => kind::LISTENING_MODE_SET,
        Feature::Eq => kind::EQ_SET,
        Feature::Latency => kind::LATENCY_SET,
        Feature::Bass => kind::BASS_SET,
        Feature::CustomEq => kind::CUSTOM_EQ_SET,
        Feature::Gestures => kind::GESTURES_SET,
        Feature::Noise
        | Feature::PersonalizedAnc
        | Feature::InEar
        | Feature::Spatial
        | Feature::Multipoint
        // A list, not a setting.
        | Feature::PairedDevices
        // Only the model that has it is asked at all.
        | Feature::PowerOff => return None,
    };
    write_off(model, write)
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
        Request::PowerOff | Request::SetPowerOff { .. } => Some(Feature::PowerOff),
        Request::InEar | Request::SetInEar(_) => Some(Feature::InEar),
        Request::Spatial | Request::SetSpatial(_) => Some(Feature::Spatial),
        Request::Dual | Request::SetDual(_) => Some(Feature::Multipoint),
        Request::CustomEq | Request::SetCustomEq { .. } => Some(Feature::CustomEq),
        Request::Gestures | Request::SetGesture(_) => Some(Feature::Gestures),
        Request::PairedDevices => Some(Feature::PairedDevices),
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
        .or_else(|| value_off(model, request))
    {
        Some(reason) => Err(Refusal::Disabled { reason }),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests;
