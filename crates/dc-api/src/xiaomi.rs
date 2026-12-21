// The value numbers are ported from BudsLink (https://github.com/maniacx/BudsLink),
// redmiBuds/redmiBudsSocket.js (`_parseNoiseControl` :658-682, `_parseEqPreset` :711-725,
// `_parseGestures` :931, `setGesture`) and redmiBuds/deviceConfigs/*.js (features per model),
// commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Expressions also found in Gadgetbridge (AGPL-3.0); see NOTICE.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Xiaomi part of a device snapshot (Xiaomi and Redmi earbuds): the readings only these earbuds
//! have, the settings a front end can ask for, and how the snapshot is filled when no session reads
//! them.
//!
//! The family is recognised by its service UUID alone; the model comes from the vendor and product
//! id the earbuds report, so a snapshot starts as [`FAMILY_LABEL`] and the session fills in the
//! model and its parts once the earbuds have said which they are.
//!
//! Battery, parts and firmware are in the generic [`DeviceSnapshot`] fields, and every Sony field
//! is `Unsupported`. This module is the only place a front end imports Xiaomi types from.

use dc_core::{Part, PartReading, ReadError, Reading, Timestamp, WriteState};

pub use dc_protocol::xiaomi::messages::GestureKind;
pub use dc_protocol::xiaomi::models::{Caps, Changes, SlotActions, XIAOMI_MODELS, XiaomiModel};

use crate::DeviceSnapshot;
use crate::session::reading::{time_out, update};
use crate::snapshot::SettingsSupport;

/// The model name of earbuds that have not said which model they are.
pub const FAMILY_LABEL: &str = "Xiaomi or Redmi earbuds";

/// The noise control mode (config `0x0B`, first byte).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NoiseControl {
    /// Off.
    Off,
    /// Noise cancelling.
    NoiseCancelling,
    /// Transparency.
    Transparency,
    /// A mode no source names (the firmware stores `3`, which the vendor app does not show).
    Unknown(u8),
}

impl NoiseControl {
    /// The mode of a wire byte (BudsLink's `noiseControl`; creeperkafasi/redmi-buds-linux
    /// `PROTOCOL.md`).
    #[must_use]
    pub fn of(raw: u8) -> NoiseControl {
        match raw {
            0 => NoiseControl::Off,
            1 => NoiseControl::NoiseCancelling,
            2 => NoiseControl::Transparency,
            other => NoiseControl::Unknown(other),
        }
    }

    /// The wire byte; `None` for [`NoiseControl::Unknown`].
    #[must_use]
    pub fn wire(self) -> Option<u8> {
        match self {
            NoiseControl::Off => Some(0),
            NoiseControl::NoiseCancelling => Some(1),
            NoiseControl::Transparency => Some(2),
            NoiseControl::Unknown(_) => None,
        }
    }
}

/// An equalizer preset (config `0x07`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EqPreset {
    /// Standard (`0`).
    Standard,
    /// Voice (`1`).
    Voice,
    /// Bass (`5`).
    Bass,
    /// Treble (`6`).
    Treble,
    /// Boost volume (`7`).
    BoostVolume,
    /// The earbuds' own curve (`10`; the vendor app calls it Personalized).
    Custom,
    /// A preset this app does not name.
    Unknown(u8),
}

impl EqPreset {
    /// The preset of a wire byte.
    #[must_use]
    pub fn of(raw: u8) -> EqPreset {
        match raw {
            0 => EqPreset::Standard,
            1 => EqPreset::Voice,
            5 => EqPreset::Bass,
            6 => EqPreset::Treble,
            7 => EqPreset::BoostVolume,
            10 => EqPreset::Custom,
            other => EqPreset::Unknown(other),
        }
    }

    /// The wire byte; `None` for [`EqPreset::Unknown`].
    #[must_use]
    pub fn wire(self) -> Option<u8> {
        match self {
            EqPreset::Standard => Some(0),
            EqPreset::Voice => Some(1),
            EqPreset::Bass => Some(5),
            EqPreset::Treble => Some(6),
            EqPreset::BoostVolume => Some(7),
            EqPreset::Custom => Some(10),
            EqPreset::Unknown(_) => None,
        }
    }
}

/// What a gesture does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GestureAction {
    /// Play or pause (`1`).
    PlayPause,
    /// Previous track (`2`).
    Previous,
    /// Next track (`3`).
    Next,
    /// Volume up (`4`).
    VolumeUp,
    /// Volume down (`5`).
    VolumeDown,
    /// Nothing (`8`, on a tap; the sources disagree on `8` for touch and hold).
    NoAction,
    /// A value the sources do not agree on for this gesture, or do not name.
    Unknown(u8),
}

impl GestureAction {
    /// The action of a wire byte in slot `kind`.
    #[must_use]
    pub fn of(kind: GestureKind, raw: u8) -> GestureAction {
        match (raw, kind) {
            (1, _) => GestureAction::PlayPause,
            (2, _) => GestureAction::Previous,
            (3, _) => GestureAction::Next,
            (4, _) => GestureAction::VolumeUp,
            (5, _) => GestureAction::VolumeDown,
            (8, GestureKind::Single | GestureKind::Double | GestureKind::Triple) => {
                GestureAction::NoAction
            }
            (other, _) => GestureAction::Unknown(other),
        }
    }

    /// The wire byte in slot `kind`; `None` when this app does not send it there.
    #[must_use]
    pub fn wire(self, kind: GestureKind) -> Option<u8> {
        match (self, kind) {
            (GestureAction::PlayPause, _) => Some(1),
            (GestureAction::Previous, _) => Some(2),
            (GestureAction::Next, _) => Some(3),
            (GestureAction::VolumeUp, _) => Some(4),
            (GestureAction::VolumeDown, _) => Some(5),
            (
                GestureAction::NoAction,
                GestureKind::Single | GestureKind::Double | GestureKind::Triple,
            ) => Some(8),
            (GestureAction::NoAction, GestureKind::Hold) | (GestureAction::Unknown(_), _) => None,
        }
    }
}

/// An earbud.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Side {
    /// The left earbud.
    Left,
    /// The right earbud.
    Right,
}

/// What one gesture does on each earbud.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Gesture {
    /// The gesture.
    pub kind: GestureKind,
    /// On the left earbud.
    pub left: GestureAction,
    /// On the right earbud.
    pub right: GestureAction,
}

impl Gesture {
    /// The action on `side`.
    #[must_use]
    pub fn on(&self, side: Side) -> GestureAction {
        match side {
            Side::Left => self.left,
            Side::Right => self.right,
        }
    }
}

/// The readings only Xiaomi and Redmi earbuds have.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct XiaomiReadings {
    /// The noise control mode.
    pub noise_control: Reading<WriteState<NoiseControl>>,
    /// The equalizer preset.
    pub eq_preset: Reading<WriteState<EqPreset>>,
    /// Low latency on or off.
    pub low_latency: Reading<WriteState<bool>>,
    /// The touch gestures, in the order the earbuds report them.
    pub gestures: Reading<WriteState<Vec<Gesture>>>,
}

/// A setting a front end can ask the earbuds to change. [`Caps::changes`] says which a model takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum XiaomiSetting {
    /// Switch the noise control mode.
    NoiseControl(NoiseControl),
    /// Select an equalizer preset.
    EqPreset(EqPreset),
    /// Turn low latency on or off.
    LowLatency(bool),
    /// Give one gesture of one earbud an action.
    Gesture {
        /// The gesture.
        kind: GestureKind,
        /// The earbud.
        side: Side,
        /// The action.
        action: GestureAction,
    },
}

/// A setting of these earbuds, whether or not it can be changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum XiaomiFeature {
    /// The noise control mode.
    NoiseControl,
    /// The equalizer preset.
    EqPreset,
    /// Low latency.
    LowLatency,
    /// One touch gesture.
    Gesture(GestureKind),
}

/// Why nothing is changed on a model: two independent sources do not show how to change any of its
/// settings (`docs/xiaomi-id-audit.md`).
const READ_ONLY: &str = "Device Center only shows the settings of this model";
/// Why one setting is not changed on a model that takes others: two independent sources do not agree on
/// how (`docs/xiaomi-id-audit.md`).
const NOT_CHANGED: &str = "not confirmed on this model yet, so Device Center only shows it";

/// Whether `model` takes changes to nothing at all.
#[must_use]
pub fn reads_only(model: &XiaomiModel) -> bool {
    model.caps.changes == Changes::NONE
}

/// Why this app does not change `feature` on `model`, as a sentence fragment; `None` when it does.
/// The session refuses a change for the same reason, before anything is sent.
#[must_use]
pub fn read_only_reason(model: &XiaomiModel, feature: XiaomiFeature) -> Option<&'static str> {
    if reads_only(model) {
        return Some(READ_ONLY);
    }
    let changes = &model.caps.changes;
    let taken = match feature {
        XiaomiFeature::NoiseControl => changes.noise_control,
        XiaomiFeature::EqPreset => !changes.eq_presets.is_empty(),
        XiaomiFeature::LowLatency => changes.low_latency,
        XiaomiFeature::Gesture(kind) => !changes.gestures.of(kind).is_empty(),
    };
    (!taken).then_some(NOT_CHANGED)
}

/// The equalizer presets the session accepts on `model`, in the table's order.
#[must_use]
pub fn presets(model: &XiaomiModel) -> Vec<EqPreset> {
    let wire = model.caps.changes.eq_presets;
    wire.iter().map(|p| EqPreset::of(*p)).collect()
}

/// The actions the session accepts on `model` for the gesture `kind`, on either earbud.
#[must_use]
pub fn gesture_actions(model: &XiaomiModel, kind: GestureKind) -> Vec<GestureAction> {
    let wire = model.caps.changes.gestures.of(kind);
    wire.iter().map(|a| GestureAction::of(kind, *a)).collect()
}

const WITH_CASE: [Part; 3] = [Part::Left, Part::Right, Part::Case];

/// The model the snapshot names, if it names one of the table.
#[must_use]
pub fn model_of(s: &DeviceSnapshot) -> Option<&'static XiaomiModel> {
    let name = s.model?;
    XIAOMI_MODELS.iter().find(|m| m.name == name)
}

/// Whether this app reads any setting of `model`.
pub(crate) fn has_settings(model: &XiaomiModel) -> bool {
    let caps = model.caps;
    caps.noise_control || !caps.eq_presets.is_empty() || caps.low_latency || caps.gestures
}

/// What a front end can do with the settings of `model`: the models with settings have them
/// in `dcx`; the others, and earbuds in no table, only report what they have.
pub(crate) fn settings_support(model: Option<&XiaomiModel>) -> SettingsSupport {
    match model {
        Some(m) if has_settings(m) => SettingsSupport::CliOnly,
        Some(_) | None => SettingsSupport::ReadingsOnly,
    }
}

/// The battery parts of a model; both earbuds and the case while the model is not known.
pub(crate) fn parts(model: Option<&XiaomiModel>) -> &'static [Part] {
    model.map_or(&WITH_CASE, |m| m.parts)
}

/// The battery readings of `model` while they are `why`; `Unsupported` where they are not read.
pub(crate) fn model_batteries(
    model: &XiaomiModel,
    why: &ReadError,
) -> Vec<PartReading<dc_core::Battery>> {
    let Some(reason) = model.battery_unread else {
        return batteries(model.parts, why);
    };
    let unread = |part: &Part| PartReading {
        part: *part,
        reading: Reading::Unsupported {
            reason: reason.to_owned(),
        },
    };
    model.parts.iter().map(unread).collect()
}

/// Every battery of the snapshot's parts is `why`.
pub(crate) fn batteries(
    parts: &'static [Part],
    why: &ReadError,
) -> Vec<PartReading<dc_core::Battery>> {
    parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: Reading::Error(why.clone()),
        })
        .collect()
}

impl XiaomiReadings {
    /// The readings of `model` when each is `why`; what the model has not is `Unsupported`. While
    /// the model is not known yet, every reading is `why`.
    pub(crate) fn for_model(model: Option<&XiaomiModel>, why: &ReadError) -> Self {
        fn one<T>(
            model: Option<&XiaomiModel>,
            has: fn(&Caps) -> bool,
            why: &ReadError,
            name: &str,
        ) -> Reading<T> {
            match model {
                Some(m) if !has(&m.caps) => Reading::Unsupported {
                    reason: format!("device-center does not read {name} on {}", m.name),
                },
                Some(_) | None => Reading::Error(why.clone()),
            }
        }
        Self {
            noise_control: one(model, |c| c.noise_control, why, "noise control"),
            eq_preset: one(model, |c| !c.eq_presets.is_empty(), why, "the equalizer"),
            low_latency: one(model, |c| c.low_latency, why, "low latency"),
            gestures: one(model, |c| c.gestures, why, "the gestures"),
        }
    }

    /// The readings of earbuds whose ids are in no table: nothing but the battery is read.
    pub(crate) fn unrecognised(reason: &str) -> Self {
        fn no<T>(reason: &str) -> Reading<T> {
            Reading::Unsupported {
                reason: reason.to_owned(),
            }
        }
        Self {
            noise_control: no(reason),
            eq_preset: no(reason),
            low_latency: no(reason),
            gestures: no(reason),
        }
    }

    /// Every value turns stale as of `since`. With `end_writes` a pending write is not confirmed.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        stale_write(&mut self.noise_control, since, end_writes);
        stale_write(&mut self.eq_preset, since, end_writes);
        stale_write(&mut self.low_latency, since, end_writes);
        stale_write(&mut self.gestures, since, end_writes);
    }
}

fn stale_write<T: Clone>(r: &mut Reading<WriteState<T>>, since: Timestamp, end_writes: bool) {
    update(r, |old| {
        if end_writes { time_out(old) } else { old }.make_stale(since)
    });
}

/// Fills the snapshot of earbuds that no session is reading: what they report is `why`.
pub(crate) fn xiaomi_unreadable(s: &mut DeviceSnapshot, why: &ReadError) {
    let model = model_of(s);
    fill_sony_fields(s);
    s.parts = parts(model);
    s.battery = model.map_or_else(|| batteries(s.parts, why), |m| model_batteries(m, why));
    s.firmware = Reading::Error(why.clone());
    s.xiaomi = Some(XiaomiReadings::for_model(model, why));
}

/// Every Sony-only field is `Unsupported`.
pub(crate) fn fill_sony_fields(s: &mut DeviceSnapshot) {
    fn no<T>() -> Reading<T> {
        Reading::Unsupported {
            reason: "not available on Xiaomi or Redmi earbuds".to_owned(),
        }
    }
    s.listening = no();
    s.equalizer = no();
    s.speak_to_chat = no();
    s.speak_to_chat_config = no();
    s.touch_functions = no();
    s.nc_cycle = no();
    s.dsee = no();
    s.pause_when_taken_off = no();
    s.auto_power_off = no();
    s.voice_notifications = no();
    s.paired_hosts = no();
}

#[cfg(test)]
mod tests;
