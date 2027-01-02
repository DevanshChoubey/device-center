// The commands and their names are derived from BudsLink (soundcoreConfig.js `Cmd` :21-32, `CmdDual` :34-40, and
// `flags` in deviceConfigs/Liberty-4-NC.js), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5: see guard/lists.rs.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Soundcore wire guard: which commands this app may send, and which it must never send.
//!
//! The lists are checked in production, not only in tests, at two places on the way out:
//! - [`super::frame::encode`] refuses a frame to the earbuds whose command is on [`NEVER_SENT`] or
//!   not on [`SENT_IDS`] or [`OTHER_SENT_IDS`].
//! - [`super::messages::Request::frame`], the only way the session builds a frame, also refuses
//!   every request to a model that is turned off ([`OFF_MODELS`]), every command a model is not
//!   listed for ([`MODEL_SENDS`]), an equalizer preset whose curve is disputed ([`OFF_PRESETS`]),
//!   a switch whose command has no second source ([`OFF_FLAGS`]), a part of noise control that one
//!   source alone has or a block with values that no source has ([`MODE_FIELDS`]), and a power off time or a touch action that the sources do
//!   not confirm ([`OFF_POWER_OFF`], [`OFF_ACTIONS`]).
//!
//! Both fail closed, for reads as for writes.

use thiserror::Error;

use super::eq::{EqChange, EqPreset};
use super::messages::{GestureAction, ModeField, NcMode, Request, SoundcoreAutoPowerOff};
use super::models::{Flag, Press, SoundcoreModel, SoundcoreModelId};
use crate::wire::Source;

mod lists;

pub use lists::{
    MODE_FIELDS, MODEL_SENDS, NEVER_SENT, NOT_BUILT, NOT_TRIED, OFF_ACTIONS, OFF_FLAGS, OFF_MODELS,
    OFF_NC_MODES, OFF_OWN_CURVES, OFF_POWER_OFF, OFF_PRESETS, OTHER_SENT_IDS, SENT_IDS,
};

/// One command id we deliberately send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SentId {
    /// The command id.
    pub id: u16,
    /// BudsLink's name for it (first source); `OpenSCQ30`'s on [`OTHER_SENT_IDS`].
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

/// What one model may be sent. A model without an entry is sent nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelSends {
    /// The model.
    pub model: SoundcoreModelId,
    /// The commands it may be sent.
    pub sends: Sends,
}

/// Which of [`SENT_IDS`] a model may be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sends {
    /// All of them: the sources of [`SENT_IDS`] are about this model.
    EveryListedId,
    /// Only these, each with its sources for this model.
    Only(&'static [ModelSend]),
}

/// One command a model may be sent, with the two sources that say so for this model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelSend {
    /// The command id; it must be on [`SENT_IDS`] or [`OTHER_SENT_IDS`] too.
    pub id: u16,
    /// Where the first source sends it to this model.
    pub first: &'static str,
    /// The second source, for this model.
    pub second: Source,
    /// What kind of evidence the two are.
    pub kind: SourceKind,
}

/// What a change of a model rests on (rule H2; `docs/soundcore-id-audit.md` has the same per row). The owner's rule of 2026-12-25: one official source is
/// enough, and where there is none two separate ones must agree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    /// The maker's app, read or recorded by somebody who names it and the place in it.
    Official {
        /// The app and its version.
        app: &'static str,
        /// The place in it.
        place: &'static str,
    },
    /// A run with a real device of the model: a recording in this repository, or a change that was read back.
    Seen,
    /// Two projects that do not take it from each other, or of which one saw a real device of the model take it.
    Separate,
}

/// The parts of noise control that a model listed by its commands (`Sends::Only`) may have changed. The command `06 81` carries the whole
/// block, so being listed for it is not enough: each field needs its own two sources for the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeFields {
    /// The model.
    pub model: SoundcoreModelId,
    /// The fields. A field that is not here is shown and not changed.
    pub fields: &'static [FieldSend],
    /// The bytes of the block that a write carries back only when they have a value the sources send. Empty for a model with a recording
    /// of the write, which shows the block going back as it was reported.
    pub carried: &'static [Carried],
}

/// A byte of the sound modes block that a write carries back, and the values both sources send there. The device reporting another one
/// means that the sources do not describe its block, so nothing is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carried {
    /// Offset in the block.
    pub at: usize,
    /// The values, each range with both ends.
    pub known: &'static [(u8, u8)],
}

/// One field of the sound modes block that a model may have changed, with the two sources that give its place and meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldSend {
    /// The field.
    pub field: ModeField,
    /// Where the first source has it for this model.
    pub first: &'static str,
    /// The second source, for this model.
    pub second: Source,
    /// What kind of evidence the two are.
    pub kind: SourceKind,
}

/// A model whose equalizer takes presets, and an own curve only in one source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffOwnCurve {
    /// The model.
    pub model: SoundcoreModelId,
    /// What the sources have.
    pub others: &'static str,
    /// Why it is off, as the start of a sentence for the user.
    pub reason: &'static str,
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
    /// The models for which a recording of the vendor's app has this curve, so it is not disputed for them.
    pub recorded_for: &'static [SoundcoreModelId],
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

/// A value of automatic power off that is shown and not set on a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffPowerOff {
    /// The model.
    pub model: SoundcoreModelId,
    /// The value.
    pub value: SoundcoreAutoPowerOff,
    /// What the sources say, for the audit.
    pub others: &'static str,
    /// The reason shown to the user.
    pub reason: &'static str,
}

/// A kind of noise cancelling that is shown and not set on a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffNcMode {
    /// The model.
    pub model: SoundcoreModelId,
    /// The kind.
    pub mode: NcMode,
    /// What the sources say, for the audit.
    pub others: &'static str,
    /// The reason shown to the user.
    pub reason: &'static str,
}

/// A command that this app has for a setting and does not build for the model, with a reason of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotBuilt {
    /// The model.
    pub model: SoundcoreModelId,
    /// The command id.
    pub id: u16,
    /// What the sources say, for the audit.
    pub others: &'static str,
    /// The reason shown to the user.
    pub reason: &'static str,
}

/// Actions that no source has for one kind of press on a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffActions {
    /// The model.
    pub model: SoundcoreModelId,
    /// The press.
    pub press: Press,
    /// The actions.
    pub actions: &'static [GestureAction],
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
    /// The model is not listed for the command ([`MODEL_SENDS`]). Fails closed.
    #[error("{reason}")]
    NotForModel {
        /// The command id.
        id: u16,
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
    if SENT_IDS.iter().chain(OTHER_SENT_IDS).any(|s| s.id == id) {
        Ok(())
    } else {
        Err(Refusal::NotListed { id })
    }
}

/// Why a command a model is not listed for is not sent to it: no two independent sources confirm it.
const NOT_FOR_MODEL: &str = "not confirmed on this model yet, so Device Center only shows it";

/// Why a model that takes the noise control mode takes nothing else. Some of the rest has two sources too (the Life Q30's equalizer), so
/// no source is named.
const MODE_ONLY: &str =
    "the noise control mode is the only setting of this model that this app changes yet";

/// The same for the host list request, without which the list is not read.
const HOSTS_NOT_FOR_MODEL: &str =
    "not confirmed on this model yet, so Device Center does not show it";
/// The host list request (`0b 01`).
const GET_HOSTS: u16 = 0x0B01;

/// Why a model with no entry in [`MODEL_SENDS`] is sent nothing: no published recording shows how it
/// answers.
const NOT_RECORDED: &str =
    "not confirmed on this model yet, so Device Center reads nothing from it";

fn sends(model: &SoundcoreModel) -> Option<Sends> {
    MODEL_SENDS
        .iter()
        .find(|m| m.model == model.id)
        .map(|m| m.sends)
}

/// Checks that `model` is listed for the command `id`.
///
/// # Errors
/// [`Refusal::NotForModel`] when it is not, or when the model has no entry at all.
pub fn check_model(model: &SoundcoreModel, id: u16) -> Result<(), Refusal> {
    let listed = match sends(model) {
        Some(Sends::EveryListedId) => SENT_IDS.iter().any(|s| s.id == id),
        Some(Sends::Only(list)) => list.iter().any(|s| s.id == id),
        None => false,
    };
    if listed || (model.tried.is_some() && id == SET_SOUND_MODES) {
        Ok(())
    } else {
        let general = if id == GET_HOSTS {
            HOSTS_NOT_FOR_MODEL
        } else {
            mode_only(model)
                .filter(|_| id & SET_BIT != 0)
                .unwrap_or(NOT_FOR_MODEL)
        };
        let reason = NOT_BUILT
            .iter()
            .find(|n| n.model == model.id && n.id == id)
            .map_or(general, |n| n.reason);
        Err(Refusal::NotForModel { id, reason })
    }
}

/// Bit 7 of the second byte of a command marks one that sets something.
const SET_BIT: u16 = 0x0080;

/// Why every setting of `model` but the noise control mode is refused, if that is the only one it takes: `06 81` is the one set command
/// it is listed for, and the mode the one field.
#[must_use]
pub fn mode_only(model: &SoundcoreModel) -> Option<&'static str> {
    let Some(Sends::Only(list)) = sends(model) else {
        return None;
    };
    let mut sets = list.iter().filter(|s| s.id & SET_BIT != 0).peekable();
    let one_command = sets.peek().is_some() && sets.all(|s| s.id == SET_SOUND_MODES);
    let one_field = MODE_FIELDS
        .iter()
        .filter(|m| m.model == model.id)
        .all(|m| m.fields.iter().all(|f| f.field == ModeField::Ambient));
    (one_command && one_field).then_some(MODE_ONLY)
}

/// Why no setting of `model` is changed, if it is not listed for any set command (bit 7 of the
/// second byte marks one).
#[must_use]
pub fn read_only(model: &SoundcoreModel) -> Option<&'static str> {
    if model.tried.is_some() {
        return None;
    }
    let writes = match sends(model) {
        Some(Sends::EveryListedId) => true,
        Some(Sends::Only(list)) => list.iter().any(|s| s.id & SET_BIT != 0),
        None => false,
    };
    (!writes).then_some(
        // Not every one of these models lacks a second source for every command (docs/soundcore-id-audit.md), so no source is named.
        "Device Center only shows the settings of this model",
    )
}

/// Whether no source says that a real one of this model took a change ([`NOT_TRIED`]).
#[must_use]
pub fn not_tried(model: &SoundcoreModel) -> bool {
    NOT_TRIED.contains(&model.id)
}

/// Why nothing is sent to `model`, if it is turned off.
#[must_use]
pub fn model_off(model: &SoundcoreModel) -> Option<&'static str> {
    OFF_MODELS
        .iter()
        .find(|o| o.model == model.id)
        .map(|o| o.reason)
}

/// Why nothing at all is sent to `model`, reads included: it is turned off, or [`MODEL_SENDS`] has no
/// entry for it. A session with it would wait for an answer to a question that is never asked.
#[must_use]
pub fn nothing_sent(model: &SoundcoreModel) -> Option<&'static str> {
    model_off(model).or_else(|| sends(model).is_none().then_some(NOT_RECORDED))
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

/// The command that sets the sound modes block.
const SET_SOUND_MODES: u16 = 0x0681;

/// Why a part of noise control is shown and not changed: only one source shows how to change it on the
/// model.
const ONE_SOURCE: &str = "not confirmed on this model yet, so Device Center only shows it";

/// Why noise control is not changed while the device reports a value the sources do not have.
const NOT_CARRIED: &str = "this device reports a noise control value that Device Center does not know, so it does not change its noise control";

/// Why the block that `model` reported is not sent back, if it is not ([`ModeFields::carried`]).
#[must_use]
pub fn carried_off(model: &SoundcoreModel, reported: &[u8]) -> Option<&'static str> {
    let known = |c: &Carried| {
        reported
            .get(c.at)
            .is_some_and(|b| c.known.iter().any(|(low, high)| (low..=high).contains(&b)))
    };
    MODE_FIELDS
        .iter()
        .filter(|m| m.model == model.id)
        .any(|m| !m.carried.iter().all(known))
        .then_some(NOT_CARRIED)
}

/// Why this part of noise control is not changed on `model`, if it is not ([`MODE_FIELDS`]). Fails closed for a model that has the command.
/// `None` for a part the model does not have and for a model that is not sent `06 81` at all: those have their own refusals.
#[must_use]
pub fn mode_field_off(model: &SoundcoreModel, field: ModeField) -> Option<&'static str> {
    let has = model
        .layout
        .sound_modes
        .is_some_and(|(_, format)| format.has(field));
    let two_sources = match sends(model) {
        Some(Sends::EveryListedId) => true,
        Some(Sends::Only(_)) | None => MODE_FIELDS
            .iter()
            .filter(|m| m.model == model.id)
            .any(|m| m.fields.iter().any(|f| f.field == field)),
    };
    let sent = check_model(model, SET_SOUND_MODES).is_ok();
    let sure = two_sources || model.tried == Some(field);
    (has && sent && !sure).then_some(mode_only(model).unwrap_or(ONE_SOURCE))
}

/// Checks a request for the connected model: that the model, an equalizer preset or an on/off
/// setting is not turned off. The command id is checked by [`check`].
///
/// # Errors
/// [`Refusal::Disabled`] when the request must not be sent.
pub fn check_request(request: &Request, model: &SoundcoreModel) -> Result<(), Refusal> {
    let off = match request {
        Request::SetEqualizer(block) => preset_off(EqPreset::from_id(block.preset_id)),
        Request::SetEqualizerDrc(EqChange::Preset(preset))
        | Request::SetEqualizerWithHearing {
            change: EqChange::Preset(preset),
            ..
        } => OFF_PRESETS
            .iter()
            .find(|o| o.preset == *preset && !o.recorded_for.contains(&model.id))
            .map(|o| o.reason),
        Request::SetEqualizerDrc(EqChange::Custom(_))
        | Request::SetEqualizerWithHearing {
            change: EqChange::Custom(_),
            ..
        } => OFF_OWN_CURVES
            .iter()
            .find(|o| o.model == model.id)
            .map(|o| o.reason),
        Request::SetSoundModes(block) => block
            .changed()
            .into_iter()
            .find_map(|field| {
                mode_field_off(model, field).or_else(|| {
                    // a kind the device is in already goes back with a change of the mode
                    let new = block.nc_mode.filter(|_| field == ModeField::NcMode);
                    OFF_NC_MODES
                        .iter()
                        .find(|o| o.model == model.id && Some(o.mode) == new)
                        .map(|o| o.reason)
                })
            })
            .or_else(|| carried_off(model, &block.raw)),
        Request::SetFlag(flag, _) => flag_off(*flag),
        Request::SetAutoPowerOff(value) => OFF_POWER_OFF
            .iter()
            .find(|o| o.model == model.id && o.value == *value)
            .map(|o| o.reason),
        Request::SetGesture { button, action, .. } => OFF_ACTIONS
            .iter()
            .filter(|o| o.model == model.id && o.press == button.press)
            .find(|o| o.actions.contains(action))
            .map(|o| o.reason),
        Request::GetState
        | Request::GetLdac
        | Request::GetHosts
        | Request::SetCycle { .. }
        // The values are checked where the frame is built.
        | Request::SetImmersive(_) => None,
    };
    match model_off(model).or(off) {
        Some(reason) => Err(Refusal::Disabled { reason }),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests;
