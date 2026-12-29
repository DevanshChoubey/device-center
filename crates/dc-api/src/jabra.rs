//! The Jabra part of a device snapshot: the readings only these devices have, the settings a front
//! end can ask for, and how the snapshot is filled when no session reads them.
//!
//! The model comes from the Bluetooth name. Six models have a session, which checks the product id
//! before anything else; every other one is known by name only and nothing is sent to it
//! (`docs/jabra-id-audit.md`).
//!
//! Battery, parts and firmware are in the generic [`DeviceSnapshot`] fields; every Sony field is
//! `Unsupported`. This module is the only place a front end imports Jabra types from.

use std::collections::BTreeMap;

use dc_core::{DeviceClass, Part, PartReading, ReadError, Reading, Timestamp, WriteState};

pub use dc_protocol::jabra::extra::Extra;
pub use dc_protocol::jabra::messages::{
    EqPreset, Equalizer, GAIN_LIMITS, HearThroughLevel, NoiseMode, Switch,
};
use dc_protocol::jabra::models::{Access, NameOnly};
pub use dc_protocol::jabra::models::{Body, JABRA_MODELS, JabraModel, model_by_name};

use crate::DeviceSnapshot;
use crate::input_devices::NOT_TRIED_START;
use crate::session::reading::{time_out, update};
use crate::snapshot::SettingsSupport;

/// The model shown when the product id is not that of the model the name says.
pub const FAMILY_LABEL: &str = "Jabra headphones or earbuds";

/// The readings only Jabra devices have.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct JabraReadings {
    /// The noise mode.
    pub noise_mode: Reading<WriteState<NoiseMode>>,
    /// How much outside sound `HearThrough` lets in.
    pub hear_through_level: Reading<WriteState<HearThroughLevel>>,
    /// The music equalizer curve. The earbuds do not say whether the equalizer is on.
    pub equalizer: Reading<WriteState<Equalizer>>,
    /// Whether an earbud that is taken out is noticed.
    pub in_ear_detection: Reading<WriteState<bool>>,
    /// Whether music pauses when an earbud is taken out; it needs in-ear detection.
    pub auto_pause: Reading<WriteState<bool>>,
    /// Whether wind noise is reduced.
    pub reduce_wind: Reading<WriteState<bool>>,
    /// The settings with a few fixed values, for a model that has them: the place of the value in [`extra_choices`].
    #[serde(default)]
    pub extras: BTreeMap<Extra, Reading<WriteState<u8>>>,
}

/// A setting a front end can ask a Jabra device to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum JabraSetting {
    /// The noise mode.
    NoiseMode(NoiseMode),
    /// How much outside sound `HearThrough` lets in.
    HearThroughLevel(HearThroughLevel),
    /// The music equalizer, turned on and set to the curve of a preset.
    Equalizer(EqPreset),
    /// The music equalizer, turned on and set to own gains, low band to high, in sixtieths of a decibel inside [`GAIN_LIMITS`].
    Curve([i16; 5]),
    /// An on/off setting.
    Switch(Switch, bool),
    /// A setting with a few fixed values: the place in [`extra_choices`].
    Extra(Extra, u8),
}

impl JabraSetting {
    /// Which setting this changes.
    #[must_use]
    pub const fn feature(self) -> JabraFeature {
        match self {
            Self::NoiseMode(_) => JabraFeature::NoiseMode,
            Self::HearThroughLevel(_) => JabraFeature::HearThroughLevel,
            Self::Equalizer(_) => JabraFeature::Equalizer,
            Self::Curve(_) => JabraFeature::Curve,
            Self::Switch(switch, _) => JabraFeature::Switch(switch),
            Self::Extra(extra, _) => JabraFeature::Extra(extra),
        }
    }
}

/// A setting, without a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JabraFeature {
    /// The noise mode.
    NoiseMode,
    /// How much outside sound `HearThrough` lets in.
    HearThroughLevel,
    /// The music equalizer.
    Equalizer,
    /// Own gains of the music equalizer.
    Curve,
    /// An on/off setting.
    Switch(Switch),
    /// A setting with a few fixed values.
    Extra(Extra),
}

impl JabraFeature {
    /// Its name inside a sentence.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::NoiseMode => "noise control",
            Self::HearThroughLevel => "HearThrough level",
            Self::Equalizer | Self::Curve => "equalizer",
            Self::Switch(Switch::InEarDetection) => "in-ear detection",
            Self::Switch(Switch::AutoPause) => "pause when taken out",
            Self::Switch(Switch::ReduceWind) => "wind noise reduction",
            Self::Extra(_) => "this setting",
        }
    }
}

/// The names of the bands, low to high. The earbuds give the last one a centre above what people hear.
pub const BANDS: [&str; 5] = ["180 Hz", "750 Hz", "3 kHz", "12 kHz", "Highest"];
/// One step of a band's slider: half a decibel.
pub const GAIN_STEP: i16 = 30;

/// A gain in words, such as "+2.0 dB".
#[must_use]
pub fn gain_words(sixtieths: i32) -> String {
    if sixtieths == 0 {
        return "0 dB".to_owned();
    }
    // Rounded to a tenth.
    let tenths = sixtieths
        .unsigned_abs()
        .saturating_mul(10)
        .saturating_add(30)
        / 60;
    let sign = if sixtieths < 0 { '-' } else { '+' };
    format!("{sign}{}.{} dB", tenths / 10, tenths % 10)
}

/// The title of a setting with a few fixed values.
#[must_use]
pub const fn extra_title(extra: Extra) -> &'static str {
    match extra {
        Extra::HearThroughMusic => "Music during HearThrough",
        Extra::OneEarbudHearThrough => "HearThrough with one earbud",
        Extra::ButtonModes => "Noise control button",
        Extra::Sidetone => "Hear your own voice in calls",
        Extra::CallSound => "Sound of calls",
        Extra::CallVolume => "Adaptive call volume",
        Extra::AnswerByWearing => "Answer by putting an earbud in",
        Extra::MuteByTakingOut => "Mute by taking an earbud out",
        Extra::MuteReminder => "Reminder while muted",
        Extra::SleepTimer => "Turn off when not used",
        Extra::Announcements => "Announcements",
    }
}

/// Its values in words, in the order of their places. One that is off or on has these two.
#[must_use]
pub const fn extra_choices(extra: Extra) -> &'static [&'static str] {
    match extra {
        Extra::HearThroughMusic => &["Plays on", "Muted"],
        Extra::ButtonModes => &[
            "All three",
            "HearThrough and off",
            "HearThrough and noise cancelling",
        ],
        Extra::Sidetone => &["Off", "1", "2", "3", "4", "5", "6"],
        Extra::CallSound => &["Neutral", "Bass", "Treble"],
        Extra::SleepTimer => &["Never", "15 minutes", "30 minutes", "1 hour", "2 hours"],
        Extra::Announcements => &["Voice", "Tones", "None"],
        Extra::OneEarbudHearThrough
        | Extra::CallVolume
        | Extra::AnswerByWearing
        | Extra::MuteByTakingOut
        | Extra::MuteReminder => &["Off", "On"],
    }
}

/// Its name in the JSON of `dcx`, and with `-` for `_` in `dcx set`.
#[must_use]
pub const fn extra_key(extra: Extra) -> &'static str {
    match extra {
        Extra::HearThroughMusic => "hear_through_music",
        Extra::OneEarbudHearThrough => "one_earbud_hear_through",
        Extra::ButtonModes => "button_modes",
        Extra::Sidetone => "sidetone",
        Extra::CallSound => "call_sound",
        Extra::CallVolume => "call_volume",
        Extra::AnswerByWearing => "answer_by_wearing",
        Extra::MuteByTakingOut => "mute_by_taking_out",
        Extra::MuteReminder => "mute_reminder",
        Extra::SleepTimer => "sleep_timer",
        Extra::Announcements => "announcements",
    }
}

const NO_FRAMES: &str = "device-center knows this Jabra model by name only: it is not known what it \
                         answers over Bluetooth, so nothing is sent to it";
const OTHER_PROTOCOL: &str = "device-center knows this Jabra model by name only: it speaks another \
                              protocol, which is not known well enough, so nothing is sent to it";
const CHANGE_NOT_SEEN: &str =
    "device-center only reads this model: it is not known how it takes a change";
const EQ_NOT_SEEN: &str =
    "device-center only reads this setting: it is not known how this model takes a change of it";
const CURVE_NOT_SEEN: &str =
    "it is not known whether this model takes other gains than those of the presets";
const EQ_NOT_READ: &str = "it is not known how this model reports its equalizer";
/// Why a noise mode of a model is not set.
pub(crate) const MODE_NOT_SEEN: &str = "it is not known whether this model has this noise mode";
const LEVEL_NOT_SEEN: &str = "it is not known how this model takes a HearThrough level";
const SWITCH_NOT_SEEN: &str = "it is not known how this model takes this setting";
const SIDE_NOT_SEEN: &str = "this model reports the level of the earbud that holds the link, and \
                             device-center cannot tell which of the two that is";

/// Why nothing is sent to `model`; `None` for a model with a session.
#[must_use]
pub const fn nothing_sent(model: &JabraModel) -> Option<&'static str> {
    match model.access {
        Access::None(NameOnly::NoFrames) => Some(NO_FRAMES),
        Access::None(NameOnly::OtherProtocol) => Some(OTHER_PROTOCOL),
        Access::Reads | Access::Mode { .. } | Access::Settings { .. } => None,
    }
}

/// Why `feature` of `model` cannot be changed, for a front end that must say so before the user
/// tries; `None` when the session takes the change. The session refuses with the same words.
#[must_use]
pub const fn change_refused(model: &JabraModel, feature: JabraFeature) -> Option<&'static str> {
    match model.access {
        Access::None(NameOnly::NoFrames) => Some(NO_FRAMES),
        Access::None(NameOnly::OtherProtocol) => Some(OTHER_PROTOCOL),
        Access::Reads => Some(CHANGE_NOT_SEEN),
        Access::Mode { equalizer, .. } => match feature {
            JabraFeature::Equalizer if equalizer => None,
            JabraFeature::NoiseMode => None,
            JabraFeature::HearThroughLevel => Some(LEVEL_NOT_SEEN),
            JabraFeature::Equalizer | JabraFeature::Curve => Some(EQ_NOT_SEEN),
            JabraFeature::Switch(_) | JabraFeature::Extra(_) => Some(SWITCH_NOT_SEEN),
        },
        Access::Settings {
            hear_through_level,
            switches,
            extras,
            ..
        } => match feature {
            JabraFeature::HearThroughLevel if !hear_through_level => Some(LEVEL_NOT_SEEN),
            JabraFeature::Switch(switch) if !reads(switches, switch) => Some(SWITCH_NOT_SEEN),
            // All of them, or none.
            JabraFeature::Extra(_) if extras.is_empty() => Some(SWITCH_NOT_SEEN),
            // Own gains were seen on the same earbuds as those, and on no others.
            JabraFeature::Curve if extras.is_empty() => Some(CURVE_NOT_SEEN),
            JabraFeature::NoiseMode
            | JabraFeature::HearThroughLevel
            | JabraFeature::Equalizer
            | JabraFeature::Curve
            | JabraFeature::Switch(_)
            | JabraFeature::Extra(_) => None,
        },
    }
}

const fn reads(mut switches: &[Switch], switch: Switch) -> bool {
    while let [first, rest @ ..] = switches {
        if *first as u8 == switch as u8 {
            return true;
        }
        switches = rest;
    }
    false
}

/// That nobody has tried the change this app offers on `model`, where that is so.
#[must_use]
pub fn not_tried(model: &JabraModel) -> Option<String> {
    model.not_tried().then(|| {
        format!("{NOT_TRIED_START} a change on this model yet. A change counts only when the earbuds confirm it.")
    })
}

/// The Jabra model the snapshot names, if it names one.
#[must_use]
pub fn model_of(s: &DeviceSnapshot) -> Option<&'static JabraModel> {
    model_by_name(s.model?)
}

/// What a front end can do with the settings of `model`.
pub(crate) const fn settings_support(model: &JabraModel) -> SettingsSupport {
    match model.access {
        Access::None(_) => SettingsSupport::NotSupported,
        Access::Reads => SettingsSupport::ReadingsOnly,
        Access::Mode { .. } | Access::Settings { .. } => SettingsSupport::CliOnly,
    }
}

/// The class of a model.
pub(crate) const fn class(model: &JabraModel) -> DeviceClass {
    match model.body {
        Body::Earbuds | Body::Neckband => DeviceClass::Earbuds,
        Body::Headband => DeviceClass::Headphones,
    }
}

/// The battery parts of a model.
pub(crate) const fn parts(model: &JabraModel) -> &'static [Part] {
    match model.body {
        Body::Earbuds => &[Part::Left, Part::Right, Part::Case],
        Body::Headband | Body::Neckband => &[Part::Single],
    }
}

fn unsupported<T>(reason: &str) -> Reading<T> {
    Reading::Unsupported {
        reason: reason.to_owned(),
    }
}

/// Every battery of `model` is `why`, or unsupported where the model cannot say.
pub(crate) fn batteries(model: &JabraModel, why: &ReadError) -> Vec<PartReading<dc_core::Battery>> {
    let reading = |part| match (nothing_sent(model), part) {
        (Some(reason), _) => unsupported(reason),
        // Without the event subscription the earbuds never say which of them holds the link.
        (None, Part::Left | Part::Right) if !model.has_settings() => unsupported(SIDE_NOT_SEEN),
        (None, Part::Left | Part::Right | Part::Case | Part::Single) => Reading::Error(why.clone()),
    };
    parts(model)
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: reading(*part),
        })
        .collect()
}

impl JabraReadings {
    /// The readings of `model` when each is `why`, except those it cannot have.
    pub(crate) fn for_model(model: &JabraModel, why: &ReadError) -> Self {
        if let Some(reason) = nothing_sent(model) {
            return Self::unsupported(reason);
        }
        let switch = |switch| {
            if model.switches().contains(&switch) {
                Reading::Error(why.clone())
            } else {
                unsupported(SWITCH_NOT_SEEN)
            }
        };
        Self {
            in_ear_detection: switch(Switch::InEarDetection),
            auto_pause: switch(Switch::AutoPause),
            reduce_wind: switch(Switch::ReduceWind),
            extras: model
                .extras()
                .iter()
                .map(|extra| (*extra, Reading::Error(why.clone())))
                .collect(),
            noise_mode: Reading::Error(why.clone()),
            hear_through_level: if model.has_hear_through_level() {
                Reading::Error(why.clone())
            } else {
                unsupported(LEVEL_NOT_SEEN)
            },
            equalizer: if model.reads_equalizer() {
                Reading::Error(why.clone())
            } else {
                unsupported(EQ_NOT_READ)
            },
        }
    }

    /// Every reading is `Unsupported` for `reason`.
    pub(crate) fn unsupported(reason: &str) -> Self {
        Self {
            noise_mode: unsupported(reason),
            hear_through_level: unsupported(reason),
            equalizer: unsupported(reason),
            in_ear_detection: unsupported(reason),
            auto_pause: unsupported(reason),
            reduce_wind: unsupported(reason),
            extras: BTreeMap::new(),
        }
    }

    /// The reading of an on/off setting.
    #[must_use]
    pub const fn switch(&self, switch: Switch) -> &Reading<WriteState<bool>> {
        match switch {
            Switch::InEarDetection => &self.in_ear_detection,
            Switch::AutoPause => &self.auto_pause,
            Switch::ReduceWind => &self.reduce_wind,
        }
    }

    pub(crate) const fn switch_mut(&mut self, switch: Switch) -> &mut Reading<WriteState<bool>> {
        match switch {
            Switch::InEarDetection => &mut self.in_ear_detection,
            Switch::AutoPause => &mut self.auto_pause,
            Switch::ReduceWind => &mut self.reduce_wind,
        }
    }

    /// Every value turns stale as of `since`. With `end_writes` a pending write is not confirmed.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        stale_write(&mut self.noise_mode, since, end_writes);
        stale_write(&mut self.hear_through_level, since, end_writes);
        stale_write(&mut self.equalizer, since, end_writes);
        for switch in Switch::ALL {
            stale_write(self.switch_mut(switch), since, end_writes);
        }
        for reading in self.extras.values_mut() {
            stale_write(reading, since, end_writes);
        }
    }
}

fn stale_write<T>(r: &mut Reading<WriteState<T>>, since: Timestamp, end_writes: bool) {
    update(r, |old| {
        if end_writes { time_out(old) } else { old }.make_stale(since)
    });
}

/// Fills the snapshot of a device of `model` that no session is reading: what it reports is `why`.
pub(crate) fn jabra_unreadable(s: &mut DeviceSnapshot, model: &JabraModel, why: &ReadError) {
    s.model = Some(model.name);
    s.class = Some(class(model));
    s.settings = settings_support(model);
    s.parts = parts(model);
    s.battery = batteries(model, why);
    s.firmware = match nothing_sent(model) {
        Some(reason) => unsupported(reason),
        None => Reading::Error(why.clone()),
    };
    s.jabra = Some(JabraReadings::for_model(model, why));
    fill_sony_fields(s);
}

/// Nothing can be read from a device whose product id is not that of its model, for `reason`.
pub(crate) fn jabra_unrecognised(s: &mut DeviceSnapshot, reason: &str) {
    s.model = Some(FAMILY_LABEL);
    s.settings = SettingsSupport::ReadingsOnly;
    for part in &mut s.battery {
        part.reading = unsupported(reason);
    }
    s.firmware = unsupported(reason);
    s.jabra = Some(JabraReadings::unsupported(reason));
}

/// Every Sony-only field is `Unsupported`.
fn fill_sony_fields(s: &mut DeviceSnapshot) {
    fn no<T>() -> Reading<T> {
        unsupported("not available on Jabra devices")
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
mod tests {
    use super::*;

    fn named(name: &str) -> &'static JabraModel {
        model_by_name(name).unwrap()
    }

    // provenance: docs/jabra-id-audit.md, "Models"
    #[test]
    fn what_can_be_changed_follows_the_evidence() {
        use JabraFeature::{Equalizer, HearThroughLevel, NoiseMode};
        let open = |name| {
            [
                NoiseMode,
                HearThroughLevel,
                Equalizer,
                JabraFeature::Switch(Switch::InEarDetection),
                JabraFeature::Switch(Switch::AutoPause),
                JabraFeature::Switch(Switch::ReduceWind),
            ]
            .map(|f| change_refused(named(name), f).is_none())
        };
        assert_eq!(open("Jabra Elite 8 Active"), [true; 6]);
        assert_eq!(
            open("Jabra Elite 10"),
            [true, true, true, false, true, false]
        );
        assert_eq!(
            open("Jabra Elite 85t"),
            [true, false, true, false, false, false]
        );
        for name in ["Jabra Elite Active 75t", "Jabra Evolve2 55"] {
            assert_eq!(open(name), [true, false, false, false, false, false]);
        }
        assert_eq!(open("Jabra Elite 7 Active"), [false; 6]);
        assert_eq!(open("Jabra Elite 5"), [false; 6]);
        assert_eq!(open("Jabra Evolve2 85"), [false; 6]);
    }

    // rule A1: a reading that is never asked for says why, and has no error that promises a value
    #[test]
    fn unasked_readings_say_why() {
        for model in JABRA_MODELS {
            let readings = JabraReadings::for_model(model, &ReadError::NotReadYet);
            let quiet = nothing_sent(model).is_some();
            assert_eq!(
                matches!(readings.noise_mode, Reading::Unsupported { .. }),
                quiet,
                "{}",
                model.name
            );
            for part in batteries(model, &ReadError::NotReadYet) {
                let side = matches!(part.part, Part::Left | Part::Right);
                assert_eq!(
                    matches!(part.reading, Reading::Unsupported { .. }),
                    quiet || (side && !model.has_settings()),
                    "{} {:?}",
                    model.name,
                    part.part
                );
            }
        }
    }
}
