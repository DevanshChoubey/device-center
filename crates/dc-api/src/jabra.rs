//! The Jabra part of a device snapshot: the readings only these devices have, the settings a front
//! end can ask for, and how the snapshot is filled when no session reads them.
//!
//! The model comes from the Bluetooth name. Most models speak GNP, and the session checks their product id
//! before anything else; seven have Qualcomm's frames and say which features they have
//! (`docs/jabra-id-audit.md`).
//!
//! Battery, parts and firmware are in the generic [`DeviceSnapshot`] fields; every Sony field is
//! `Unsupported`. This module is the only place a front end imports Jabra types from.

use std::collections::BTreeMap;

use dc_core::{DeviceClass, Part, PartReading, ReadError, Reading, Timestamp, WriteState};

pub use dc_protocol::jabra::bands::Bands;
pub use dc_protocol::jabra::extra::Extra;
pub use dc_protocol::jabra::messages::{
    EqPreset, Equalizer, GAIN_LIMITS, HearThroughLevel, NoiseMode, Switch,
};
use dc_protocol::jabra::models::Tried;
pub use dc_protocol::jabra::models::{Access, Body, JABRA_MODELS, JabraModel, model_by_name};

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
    /// The bands of the equalizer, from earbuds that say them; `None` for the five known ones.
    #[serde(default)]
    pub equalizer_bands: Option<Bands>,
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
    /// The music equalizer, turned on and set to own gains, low band to high, in sixtieths of a decibel inside
    /// [`JabraReadings::gain_limits`].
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

/// A frequency in words, such as "250 Hz" or "1.5 kHz".
fn hertz(value: u16) -> String {
    if value < 1000 {
        return format!("{value} Hz");
    }
    let (whole, tenths) = (value / 1000, value % 1000 / 100);
    if tenths == 0 {
        format!("{whole} kHz")
    } else {
        format!("{whole}.{tenths} kHz")
    }
}

/// The title of a setting with a few fixed values.
#[must_use]
pub const fn extra_title(extra: Extra) -> &'static str {
    match extra {
        Extra::HearThroughMusic => "Music during HearThrough",
        Extra::OneEarbudHearThrough => "HearThrough with one earbud",
        Extra::ButtonModes => "Noise control button",
        Extra::Sidetone | Extra::SmallSidetone | Extra::OwnVoice => "Hear your own voice in calls",
        Extra::CallSound => "Sound of calls",
        Extra::CallVolume => "Adaptive call volume",
        Extra::AnswerByWearing => "Answer by putting an earbud in",
        Extra::MuteByTakingOut => "Mute by taking an earbud out",
        Extra::MuteReminder => "Reminder while muted",
        Extra::SleepTimer | Extra::LongSleepTimer => "Turn off when not used",
        Extra::Announcements => "Announcements",
        Extra::OlderNoiseControl | Extra::NoiseModes => "Noise control",
        Extra::NoiseCancelling => "Noise cancelling",
        Extra::NoiseCancellingLevel => "Noise cancelling level",
        Extra::OlderHearThrough | Extra::HearThroughAlone => "HearThrough",
        Extra::PauseWhenApart => "Pause when the earbuds are apart",
        Extra::VoicePrompts => "Voice prompts",
        Extra::CallerName => "Say who is calling",
        Extra::Vibration => "Vibration",
        Extra::ButtonSounds => "Button sounds",
        Extra::BusyLight => "Busy light",
        Extra::Ringtone => "Ring in the headset",
        Extra::SixHearThroughLevels | Extra::SevenHearThroughLevels => "HearThrough level",
    }
}

/// The same for headphones, where the words for earbuds do not fit.
#[must_use]
pub const fn extra_title_on(extra: Extra, body: Body) -> &'static str {
    let headphones = matches!(body, Body::Headband);
    if headphones && matches!(extra, Extra::AnswerByWearing) {
        "Answer by putting the headphones on"
    } else if headphones && matches!(extra, Extra::MuteByTakingOut) {
        "Mute by taking the headphones off"
    } else {
        extra_title(extra)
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
        Extra::Sidetone | Extra::SmallSidetone => &["Off", "1", "2", "3", "4", "5", "6"],
        Extra::CallSound => &["Neutral", "Bass", "Treble"],
        Extra::SleepTimer => &["Never", "15 minutes", "30 minutes", "1 hour", "2 hours"],
        Extra::Announcements => &["Voice", "Tones", "None"],
        Extra::OlderNoiseControl => &[
            "Off",
            "Noise cancelling",
            "HearThrough",
            "HearThrough with music",
        ],
        Extra::NoiseModes => &["Off", "Noise cancelling", "HearThrough"],
        Extra::NoiseCancellingLevel => &["1", "2", "3", "4", "5"],
        Extra::OlderHearThrough => &["Off", "With music", "Without music"],
        Extra::SixHearThroughLevels => &["1", "2", "3", "4", "5", "6"],
        Extra::SevenHearThroughLevels => &["1", "2", "3", "4", "5", "6", "7"],
        Extra::LongSleepTimer => &[
            "Never",
            "15 minutes",
            "30 minutes",
            "1 hour",
            "2 hours",
            "4 hours",
            "6 hours",
            "8 hours",
        ],
        Extra::OneEarbudHearThrough
        | Extra::CallVolume
        | Extra::AnswerByWearing
        | Extra::MuteByTakingOut
        | Extra::MuteReminder
        | Extra::NoiseCancelling
        | Extra::PauseWhenApart
        | Extra::VoicePrompts
        | Extra::CallerName
        | Extra::Vibration
        | Extra::ButtonSounds
        | Extra::BusyLight
        | Extra::HearThroughAlone
        | Extra::OwnVoice
        | Extra::Ringtone => &["Off", "On"],
    }
}

/// Its name in the JSON of `dcx`, and with `-` for `_` in `dcx set`. Two lists of values for the same setting have the same name:
/// no model has both.
#[must_use]
pub const fn extra_key(extra: Extra) -> &'static str {
    match extra {
        Extra::HearThroughMusic => "hear_through_music",
        Extra::OneEarbudHearThrough => "one_earbud_hear_through",
        Extra::ButtonModes => "button_modes",
        Extra::Sidetone | Extra::SmallSidetone | Extra::OwnVoice => "sidetone",
        Extra::CallSound => "call_sound",
        Extra::CallVolume => "call_volume",
        Extra::AnswerByWearing => "answer_by_wearing",
        Extra::MuteByTakingOut => "mute_by_taking_out",
        Extra::MuteReminder => "mute_reminder",
        Extra::SleepTimer | Extra::LongSleepTimer => "sleep_timer",
        Extra::Announcements => "announcements",
        Extra::OlderNoiseControl | Extra::NoiseModes => "older_noise_control",
        Extra::NoiseCancelling => "noise_cancelling",
        Extra::NoiseCancellingLevel => "noise_cancelling_level",
        Extra::OlderHearThrough | Extra::HearThroughAlone => "older_hear_through",
        Extra::PauseWhenApart => "pause_when_apart",
        Extra::VoicePrompts => "voice_prompts",
        Extra::CallerName => "caller_name",
        Extra::Vibration => "vibration",
        Extra::ButtonSounds => "button_sounds",
        Extra::BusyLight => "busy_light",
        Extra::Ringtone => "ringtone",
        Extra::SixHearThroughLevels | Extra::SevenHearThroughLevels => "older_hear_through_level",
    }
}

const OTHER_PROTOCOL: &str = "device-center knows this Jabra model by name only: it speaks another \
                              protocol, which is not known well enough, so nothing is sent to it";
const FIRMWARE_NOT_SEEN: &str = "it is not known how this model says its firmware version";
const OTHER_NOISE: &str = "this model does not have this noise control";
/// Why the equalizer of a device is not shown.
pub(crate) const OTHER_CURVE: &str =
    "the equalizer of this device is laid out in a way device-center does not know";
/// Why a noise mode of a model is not set.
pub(crate) const MODE_NOT_SEEN: &str = "it is not known whether this model has this noise mode";
const LEVEL_NOT_SEEN: &str = "it is not known how this model takes a HearThrough level";
const SWITCH_NOT_SEEN: &str = "it is not known how this model takes this setting";
const SIDE_NOT_SEEN: &str = "this model reports the level of the earbud that holds the link, and \
                             device-center cannot tell which of the two that is";

/// Why nothing is sent to `model`; `None` for a model with a session.
#[must_use]
pub const fn nothing_sent(model: &JabraModel) -> Option<&'static str> {
    if model.readable() {
        None
    } else {
        Some(OTHER_PROTOCOL)
    }
}

/// Why `feature` of `model` cannot be changed, for a front end that must say so before the user
/// tries; `None` when the session takes the change. The session refuses with the same words.
#[must_use]
pub fn change_refused(model: &JabraModel, feature: JabraFeature) -> Option<&'static str> {
    if let Some(reason) = nothing_sent(model) {
        return Some(reason);
    }
    let (has, reason) = match feature {
        JabraFeature::NoiseMode => (!model.modes().is_empty(), OTHER_NOISE),
        JabraFeature::HearThroughLevel => (model.has_hear_through_level(), LEVEL_NOT_SEEN),
        // Every model has one; earbuds that list no equalizer say so themselves (`missing`).
        JabraFeature::Equalizer | JabraFeature::Curve => (true, OTHER_CURVE),
        JabraFeature::Switch(switch) => (model.switches().contains(&switch), SWITCH_NOT_SEEN),
        JabraFeature::Extra(extra) => (model.extras().contains(&extra), SWITCH_NOT_SEEN),
    };
    (!has).then_some(reason)
}

/// What nobody is known to have tried of the changes this app offers on `model`, where that is so.
#[must_use]
pub fn not_tried(model: &JabraModel) -> Option<String> {
    let but = match model.settings()?.tried {
        Tried::All => return None,
        Tried::Nothing => String::new(),
        Tried::Only(these) => format!(", except {these}"),
    };
    let device = match model.body {
        Body::Earbuds | Body::Neckband => "earbuds",
        Body::Headband => "headphones",
    };
    Some(format!(
        "{NOT_TRIED_START} a change on this model yet{but}. A change counts only when the {device} confirm it."
    ))
}

/// The Jabra model the snapshot names, if it names one.
#[must_use]
pub fn model_of(s: &DeviceSnapshot) -> Option<&'static JabraModel> {
    model_by_name(s.model?)
}

/// What a front end can do with the settings of `model`.
pub(crate) const fn settings_support(model: &JabraModel) -> SettingsSupport {
    if model.readable() {
        SettingsSupport::CliOnly
    } else {
        SettingsSupport::NotSupported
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
        (None, Part::Left | Part::Right) if !model.names_sides() => unsupported(SIDE_NOT_SEEN),
        (
            None,
            Part::Left
            | Part::Right
            | Part::Case
            | Part::Single
            | Part::FirstEarbud
            | Part::SecondEarbud,
        ) => Reading::Error(why.clone()),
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
            noise_mode: if model.modes().is_empty() {
                unsupported(OTHER_NOISE)
            } else {
                Reading::Error(why.clone())
            },
            hear_through_level: if model.has_hear_through_level() {
                Reading::Error(why.clone())
            } else {
                unsupported(LEVEL_NOT_SEEN)
            },
            equalizer: Reading::Error(why.clone()),
            equalizer_bands: None,
        }
    }

    /// Every reading is `Unsupported` for `reason`.
    pub(crate) fn unsupported(reason: &str) -> Self {
        Self {
            noise_mode: unsupported(reason),
            hear_through_level: unsupported(reason),
            equalizer: unsupported(reason),
            equalizer_bands: None,
            in_ear_detection: unsupported(reason),
            auto_pause: unsupported(reason),
            reduce_wind: unsupported(reason),
            extras: BTreeMap::new(),
        }
    }

    /// The names of the bands, low to high.
    #[must_use]
    pub fn band_names(&self) -> [String; 5] {
        self.equalizer_bands.map_or_else(
            || BANDS.map(str::to_owned),
            |bands| bands.hertz().map(hertz),
        )
    }

    /// The most each band can be raised or lowered, in sixtieths of a decibel.
    #[must_use]
    pub fn gain_limits(&self) -> [i16; 5] {
        self.equalizer_bands.map_or(GAIN_LIMITS, Bands::limits)
    }

    /// The gain of each band of `curve`, in sixtieths of a decibel.
    #[must_use]
    pub fn gains(&self, curve: Equalizer) -> [i16; 5] {
        self.equalizer_bands
            .map_or_else(|| curve.gains(), |bands| bands.gains(curve))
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

/// Takes away what the device says it does not have: `extra` has no row, and an on/off setting or level has the reason.
pub(crate) fn missing(j: &mut JabraReadings, feature: JabraFeature) {
    const REASON: &str = "the device does not have this setting";
    match feature {
        JabraFeature::Extra(extra) => {
            j.extras.remove(&extra);
        }
        JabraFeature::Switch(switch) => *j.switch_mut(switch) = unsupported(REASON),
        JabraFeature::HearThroughLevel => j.hear_through_level = unsupported(REASON),
        JabraFeature::NoiseMode => j.noise_mode = unsupported(REASON),
        JabraFeature::Equalizer | JabraFeature::Curve => j.equalizer = unsupported(REASON),
    }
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
        None if model.is_gaia() => unsupported(FIRMWARE_NOT_SEEN),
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
            [true, true, true, true, true, false]
        );
        for name in [
            "Jabra Elite 85t",
            "Jabra Elite Active 75t",
            "Jabra Evolve2 55",
        ] {
            assert_eq!(open(name), [true, false, true, false, false, false]);
        }
        for name in ["Jabra Elite 7 Active", "Jabra Elite 7 Pro"] {
            assert_eq!(open(name), [true, false, true, true, true, false]);
        }
        assert_eq!(
            open("Jabra Evolve2 85"),
            [false, false, true, true, true, false]
        );
        // Qualcomm's frames: the noise modes are in `extras`.
        for name in ["Jabra Elite 3", "Jabra Elite 5"] {
            assert_eq!(open(name), [false, true, true, true, true, false]);
        }
    }

    // rule B3 and the owner's rule: what nobody is known to have tried is said, and what somebody did is not called untried
    #[test]
    fn the_sentence_says_what_somebody_did_try() {
        let said = |name| not_tried(named(name));
        assert_eq!(said("Jabra Elite 8 Active"), None);
        assert!(!said("Jabra Elite 5").unwrap().contains("except"));
        let elite_10 = said("Jabra Elite 10").unwrap();
        assert!(elite_10.contains("except noise control, the HearThrough level"));
        let headset = said("Jabra Evolve2 85").unwrap();
        assert!(!headset.contains("except") && headset.ends_with("the headphones confirm it."));
    }

    #[test]
    fn frequencies_in_words() {
        for (value, words) in [
            (60, "60 Hz"),
            (999, "999 Hz"),
            (1000, "1 kHz"),
            (1550, "1.5 kHz"),
            (16_000, "16 kHz"),
        ] {
            assert_eq!(hertz(value), words);
        }
    }

    #[test]
    fn a_setting_has_as_many_words_as_values() {
        for extra in Extra::ALL {
            assert_eq!(
                extra_choices(extra).len(),
                usize::from(extra.places()),
                "{extra:?}"
            );
        }
        // Two lists for one setting share a name, and no model has both.
        for model in JABRA_MODELS {
            let keys: std::collections::BTreeSet<_> =
                model.extras().iter().map(|e| extra_key(*e)).collect();
            assert_eq!(keys.len(), model.extras().len(), "{}", model.name);
        }
    }

    // rule A1: a reading that is never asked for says why, and has no error that promises a value
    #[test]
    fn unasked_readings_say_why() {
        for model in JABRA_MODELS {
            let readings = JabraReadings::for_model(model, &ReadError::NotReadYet);
            let quiet = nothing_sent(model).is_some();
            assert_eq!(
                matches!(readings.noise_mode, Reading::Unsupported { .. }),
                model.modes().is_empty(),
                "{}",
                model.name
            );
            for part in batteries(model, &ReadError::NotReadYet) {
                let side = matches!(part.part, Part::Left | Part::Right);
                assert_eq!(
                    matches!(part.reading, Reading::Unsupported { .. }),
                    quiet || (side && !model.names_sides()),
                    "{} {:?}",
                    model.name,
                    part.part
                );
            }
        }
    }
}
