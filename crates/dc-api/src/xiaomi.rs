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

use dc_protocol::xiaomi::evidence::{Change, OPENED, opened};
use dc_protocol::xiaomi::levels::{Cancelling, levels};

use crate::DeviceSnapshot;
use crate::input_devices::NOT_TRIED_START;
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

/// The level inside the noise control mode in use (config `0x0B`, second byte). Of noise cancelling it can be changed; the type of
/// transparency is only shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NoiseLevel {
    /// Noise cancelling, light (`1`).
    Light,
    /// Noise cancelling, balanced (`0`).
    Balanced,
    /// Noise cancelling, deep (`2`).
    Deep,
    /// Noise cancelling, on a model that counts its levels.
    Step {
        /// Which, from 1, the lightest.
        step: u8,
        /// Of how many.
        of: u8,
    },
    /// Transparency, regular (`0`).
    Regular,
    /// Transparency, voices come through most (`1`).
    Voices,
    /// Transparency, the surroundings come through most (`2`).
    Surroundings,
    /// A level this app does not name.
    Unknown(u8),
}

impl NoiseLevel {
    /// The level `raw` of `mode` on `model`; `None` where that mode has none.
    #[must_use]
    pub fn of(model: &XiaomiModel, mode: NoiseControl, raw: u8) -> Option<NoiseLevel> {
        let levels = levels(model.name)?;
        match mode {
            NoiseControl::NoiseCancelling => Some(match (levels.cancelling?, raw) {
                (Cancelling::Named(_), 0) => NoiseLevel::Balanced,
                (Cancelling::Named(_), 1) => NoiseLevel::Light,
                (Cancelling::Named(_), 2) => NoiseLevel::Deep,
                (Cancelling::Steps(of), step) if step < of => NoiseLevel::Step {
                    step: step.saturating_add(1),
                    of,
                },
                (Cancelling::Named(_) | Cancelling::Steps(_), other) => NoiseLevel::Unknown(other),
            }),
            NoiseControl::Transparency => levels.transparency.then_some(match raw {
                0 => NoiseLevel::Regular,
                1 => NoiseLevel::Voices,
                2 => NoiseLevel::Surroundings,
                other => NoiseLevel::Unknown(other),
            }),
            NoiseControl::Off | NoiseControl::Unknown(_) => None,
        }
    }

    /// The wire byte of a level or transparency type; `None` for
    /// [`NoiseLevel::Unknown`].
    #[must_use]
    pub fn wire(self) -> Option<u8> {
        match self {
            NoiseLevel::Balanced => Some(0),
            NoiseLevel::Light => Some(1),
            NoiseLevel::Deep => Some(2),
            NoiseLevel::Step { step, .. } => step.checked_sub(1),
            NoiseLevel::Regular => Some(0),
            NoiseLevel::Voices => Some(1),
            NoiseLevel::Surroundings => Some(2),
            NoiseLevel::Unknown(_) => None,
        }
    }
}

/// The levels of noise cancelling the session accepts on `model`, from the lightest: those the maker's list gives.
#[must_use]
pub fn strengths(model: &XiaomiModel) -> Vec<NoiseLevel> {
    let Some(of) = levels(model.name).and_then(|l| l.cancelling) else {
        return Vec::new();
    };
    let named = |raw| NoiseLevel::of(model, NoiseControl::NoiseCancelling, raw);
    of.values().into_iter().filter_map(named).collect()
}

/// The transparency types in Xiaomi Earbuds 1.39.0's product list (PairFree
/// `data/xiaomi/products.json`, functions 1004 and 1005, commit 629c134).
#[must_use]
pub fn transparency_types(model: &XiaomiModel) -> Vec<NoiseLevel> {
    let count = match model.name {
        "Redmi Buds 4" | "Redmi Buds 4 Pro" | "Xiaomi Buds 3" | "Xiaomi Buds 3T Pro" => 2,
        "Redmi Buds 5" | "Redmi Buds 5 Pro" | "Redmi Buds 6" | "Redmi Buds 6 Pro"
        | "Redmi Buds 8" | "Redmi Buds 8 Pro" | "Xiaomi Buds 4 Pro" => 3,
        _ => 0,
    };
    [
        NoiseLevel::Regular,
        NoiseLevel::Voices,
        NoiseLevel::Surroundings,
    ]
    .into_iter()
    .take(count)
    .collect()
}

/// What is said beside the strength of noise cancelling: a real Redmi Buds 6 Lite stored a value and sounded the same (it is not
/// offered there), so the earbuds' word is no proof of the sound. The second sentence where nobody is known to have tried it.
#[must_use]
pub fn strength_note(model: &XiaomiModel) -> Option<String> {
    let entry = opened(model.name, Change::Strength)?;
    let first = "The earbuds confirm this, but on one model the sound did not change.";
    Some(if entry.tried.is_some() {
        first.to_owned()
    } else {
        format!("{first} As far as we know nobody has tried it on yours.")
    })
}

/// Why the strength is not changed in another mode: the change carries the mode in use.
pub const STRENGTH_NEEDS_CANCELLING: &str =
    "the level can be changed only while noise cancelling is on";
/// Why it is not changed while the earbuds set it themselves.
pub const STRENGTH_IS_AUTOMATIC: &str =
    "the level can be changed only while automatic noise cancelling is off";

/// Why the type of transparency is only shown: the owner opened the strength of noise cancelling and nothing else of the setting that
/// carries both (`docs/xiaomi-id-audit.md`, "Never sent").
pub const LEVEL_ONLY_SHOWN: &str = "Device Center can't change it yet";
/// Why there is no level.
const NO_LEVEL: &str = "the noise control mode in use has no level";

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
    /// Harman (`0x0E`).
    Harman,
    /// Harman Master (`0x0F`).
    HarmanMaster,
    /// Balanced (`0x15`), the standard one of the models that have it.
    Balanced,
    /// Classic (`0x0B`).
    Classic,
    /// Audiophile (`0x0C`).
    Audiophile,
    /// Less bass (`0x0D`; the vendor app calls it Decrease bass).
    LessBass,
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
            0x0B => EqPreset::Classic,
            0x0C => EqPreset::Audiophile,
            0x0D => EqPreset::LessBass,
            0x0E => EqPreset::Harman,
            0x0F => EqPreset::HarmanMaster,
            0x15 => EqPreset::Balanced,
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
            EqPreset::Classic => Some(0x0B),
            EqPreset::Audiophile => Some(0x0C),
            EqPreset::LessBass => Some(0x0D),
            EqPreset::Harman => Some(0x0E),
            EqPreset::HarmanMaster => Some(0x0F),
            EqPreset::Balanced => Some(0x15),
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
    /// Nothing (`8`).
    NoAction,
    /// Start the voice assistant (`0`).
    VoiceAssistant,
    /// Go to the next noise control mode (`6`).
    NoiseControl,
    /// A value this app does not name.
    Unknown(u8),
}

impl GestureAction {
    /// The action of a wire byte, the same on every slot (the vendor app's `GestureType`).
    #[must_use]
    pub fn of(raw: u8) -> GestureAction {
        match raw {
            0 => GestureAction::VoiceAssistant,
            1 => GestureAction::PlayPause,
            2 => GestureAction::Previous,
            3 => GestureAction::Next,
            4 => GestureAction::VolumeUp,
            5 => GestureAction::VolumeDown,
            6 => GestureAction::NoiseControl,
            8 => GestureAction::NoAction,
            other => GestureAction::Unknown(other),
        }
    }

    /// The wire byte; `None` for [`GestureAction::Unknown`]. Which slot of a model takes it is in
    /// [`Changes::gestures`].
    #[must_use]
    pub fn wire(self) -> Option<u8> {
        match self {
            GestureAction::VoiceAssistant => Some(0),
            GestureAction::PlayPause => Some(1),
            GestureAction::Previous => Some(2),
            GestureAction::Next => Some(3),
            GestureAction::VolumeUp => Some(4),
            GestureAction::VolumeDown => Some(5),
            GestureAction::NoiseControl => Some(6),
            GestureAction::NoAction => Some(8),
            GestureAction::Unknown(_) => None,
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
    /// The level of the mode in use; `Unsupported` where it has none.
    pub noise_level: Reading<WriteState<NoiseLevel>>,
    /// Automatic noise cancelling on or off: the earbuds set the level themselves.
    pub auto_noise: Reading<WriteState<bool>>,
    /// Auto answer on or off.
    pub auto_answer: Reading<WriteState<bool>>,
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
    /// Set how strong noise cancelling is, while it is the mode in use.
    Strength(NoiseLevel),
    /// Turn automatic noise cancelling on or off.
    AutoNoise(bool),
    /// Turn auto answer on or off: the earbuds take a call without a press.
    AutoAnswer(bool),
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
    /// How strong noise cancelling is.
    Strength,
    /// Automatic noise cancelling.
    AutoNoise,
    /// Auto answer.
    AutoAnswer,
    /// One touch gesture.
    Gesture(GestureKind),
}

/// Why nothing is changed on a model: nothing official and no two sources show how, or a real pair did
/// not take it (`docs/xiaomi-id-audit.md`).
const READ_ONLY: &str = "Device Center only shows the settings of this model";
/// Why one setting is not changed on a model that takes others: neither the vendor's list for it nor
/// two independent sources show how (`docs/xiaomi-id-audit.md`).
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
        XiaomiFeature::NoiseControl => !changes.noise_modes.is_empty(),
        XiaomiFeature::EqPreset => !changes.eq_presets.is_empty(),
        XiaomiFeature::LowLatency => changes.low_latency,
        XiaomiFeature::Strength => {
            !strengths(model).is_empty() || !transparency_types(model).is_empty()
        }
        XiaomiFeature::AutoNoise => model.auto_noise(),
        XiaomiFeature::AutoAnswer => model.auto_answer(),
        XiaomiFeature::Gesture(kind) => !changes.gestures.of(kind).is_empty(),
    };
    (!taken).then_some(NOT_CHANGED)
}

/// Why a change is refused while the earbuds hold another value than this app can set.
const NO_WAY_BACK: &str =
    "the earbuds use a value device-center could not set again, so it does not replace it";

/// Why `feature` cannot be changed while the earbuds report these readings, or `None`. A change of
/// `evidence::OPENED` is made only from a value this app can also put back. `side` is the earbud
/// whose gesture is to change.
#[must_use]
pub fn no_way_back(
    model: &XiaomiModel,
    feature: XiaomiFeature,
    side: Side,
    readings: &XiaomiReadings,
) -> Option<&'static str> {
    let changes = &model.caps.changes;
    let (change, back) = match feature {
        XiaomiFeature::NoiseControl => (
            Change::NoiseControl,
            settled(&readings.noise_control)
                .map(|m| m.wire().unwrap_or(0xFF))
                .is_none_or(|m| changes.noise_modes.contains(&m)),
        ),
        XiaomiFeature::EqPreset => (
            Change::EqPreset,
            settled(&readings.eq_preset)
                .map(|p| p.wire().unwrap_or(0xFF))
                .is_none_or(|p| changes.eq_presets.contains(&p)),
        ),
        XiaomiFeature::Strength => (
            Change::Strength,
            settled(&readings.noise_level).is_none_or(|l| strengths(model).contains(l)),
        ),
        // On and off are both there.
        XiaomiFeature::LowLatency | XiaomiFeature::AutoNoise | XiaomiFeature::AutoAnswer => {
            return None;
        }
        XiaomiFeature::Gesture(kind) => (
            match kind {
                GestureKind::Hold => Change::Hold,
                GestureKind::Single | GestureKind::Double | GestureKind::Triple => Change::Taps,
            },
            settled(&readings.gestures)
                .and_then(|g| g.iter().find(|g| g.kind == kind))
                .map(|g| g.on(side).wire().unwrap_or(0xFF))
                .is_none_or(|a| changes.gestures.of(kind).contains(&a)),
        ),
    };
    (!back && opened(model.name, change).is_some()).then_some(NO_WAY_BACK)
}

fn settled<T>(reading: &Reading<WriteState<T>>) -> Option<&T> {
    reading.value().map(WriteState::shown)
}

/// That nobody has tried some changes on this model; `None` where a project made each of them.
#[must_use]
pub fn settings_not_tried(model: &XiaomiModel) -> Option<String> {
    let names: Vec<&str> = OPENED
        .iter()
        .filter(|a| a.model == model.name && a.tried.is_none())
        .map(|a| match a.change {
            Change::NoiseControl => "noise control",
            Change::EqPreset => "EQ preset",
            Change::Taps => "taps",
            Change::NothingOnDouble => "nothing on the double tap",
            Change::Hold => "touch and hold",
            Change::LowLatency => "low latency",
            Change::Strength => "noise cancelling level",
            Change::AutoNoise => "automatic noise cancelling",
            Change::AutoAnswer => "auto answer",
        })
        .collect();
    (!names.is_empty()).then(|| {
        format!(
            "{NOT_TRIED_START} these changes on this model yet: {}. They come from Xiaomi's own \
             list for this model. A change counts only when the earbuds confirm it.",
            names.join(", ")
        )
    })
}

/// The noise control modes the session accepts on `model`.
#[must_use]
pub fn noise_modes(model: &XiaomiModel) -> Vec<NoiseControl> {
    let wire = model.caps.changes.noise_modes;
    wire.iter().map(|m| NoiseControl::of(*m)).collect()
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
    wire.iter().map(|a| GestureAction::of(*a)).collect()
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
            has: fn(&XiaomiModel) -> bool,
            why: &ReadError,
            name: &str,
        ) -> Reading<T> {
            match model {
                Some(m) if !has(m) => Reading::Unsupported {
                    reason: format!("device-center does not read {name} on {}", m.name),
                },
                Some(_) | None => Reading::Error(why.clone()),
            }
        }
        Self {
            noise_control: one(model, |m| m.caps.noise_control, why, "noise control"),
            noise_level: one(
                model,
                |m| levels(m.name).is_some(),
                why,
                "the noise control level",
            ),
            auto_noise: one(
                model,
                XiaomiModel::auto_noise,
                why,
                "automatic noise cancelling",
            ),
            auto_answer: one(model, XiaomiModel::auto_answer, why, "auto answer"),
            eq_preset: one(
                model,
                |m| !m.caps.eq_presets.is_empty(),
                why,
                "the equalizer",
            ),
            low_latency: one(model, |m| m.caps.low_latency, why, "low latency"),
            gestures: one(model, |m| m.caps.gestures, why, "the gestures"),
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
            noise_level: no(reason),
            auto_noise: no(reason),
            auto_answer: no(reason),
            eq_preset: no(reason),
            low_latency: no(reason),
            gestures: no(reason),
        }
    }

    /// Keeps the level that came with the mode, `bytes` of config `0x0B`: both are of the same report. `waits`: a
    /// change of the level goes on waiting, whatever the earbuds report now.
    pub(crate) fn level_said(
        &mut self,
        model: &XiaomiModel,
        bytes: &[u8],
        freshness: dc_core::Freshness,
        waits: bool,
    ) {
        if levels(model.name).is_none() {
            return;
        }
        let Some((mode, rest)) = bytes.split_first() else {
            return;
        };
        let mode = NoiseControl::of(*mode);
        let said = rest
            .first()
            .and_then(|raw| NoiseLevel::of(model, mode, *raw));
        if waits
            && let Some(reported) = said
            && let Reading::Value {
                value: WriteState::Pending { last_confirmed, .. },
                freshness: at,
            } = &mut self.noise_level
        {
            *last_confirmed = reported;
            *at = freshness;
            return;
        }
        self.noise_level = match rest.first() {
            None => Reading::Error(ReadError::NotReported),
            Some(_) => match said {
                Some(level) => Reading::Value {
                    value: WriteState::Confirmed(level),
                    freshness,
                },
                None => Reading::Unsupported {
                    reason: NO_LEVEL.to_owned(),
                },
            },
        };
    }

    /// Every value turns stale as of `since`. With `end_writes` a pending write is not confirmed.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        stale_write(&mut self.noise_control, since, end_writes);
        stale_write(&mut self.noise_level, since, end_writes);
        stale_write(&mut self.auto_noise, since, end_writes);
        stale_write(&mut self.auto_answer, since, end_writes);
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
