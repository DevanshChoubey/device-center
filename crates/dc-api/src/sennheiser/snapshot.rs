//! The Sennheiser part of a device snapshot: the readings only Sennheiser devices have, the
//! settings a front end can ask for, and how a Sennheiser device's snapshot is filled when no
//! session reads it.
//!
//! Battery, parts and firmware live in the generic [`DeviceSnapshot`] fields, so there is no
//! second battery anywhere. Every Sony-only field of a Sennheiser device is `Unsupported`.
//!
//! The model is learned from the device after the first connect, so a device that never
//! connected has no model: its readings say "not connected" (rule A1), and every feature gate
//! opens once the model is known.

use dc_core::{DeviceClass, Part, PartReading, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::sennheiser::model::{Caps, Form, MODELS, SennheiserModel};

use super::{AntiWind, AudioMode, AutoPowerOff, Codec, Crossfeed, Wear};
use crate::DeviceSnapshot;
use crate::session::reading::time_out;

/// The feature named when another brand's session is asked for a Sennheiser setting.
pub(crate) const FEATURE: &str = "Sennheiser settings";

/// The readings only Sennheiser devices have. Battery, parts and firmware are in the generic
/// [`DeviceSnapshot`] fields.
///
/// Every reading says why it has no value when it has none (rule A1). A setting that can be
/// changed is a [`WriteState`]: the value shown is the last one the device confirmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SennheiserReadings {
    /// Whether each part is worn: one for a headband, left and right for earbuds. Empty until
    /// the device has said which model it is.
    pub wear: Vec<PartReading<Wear>>,
    /// Noise cancelling on or off.
    pub anc: Reading<WriteState<bool>>,
    /// The anti-wind mode.
    pub anti_wind: Reading<WriteState<AntiWind>>,
    /// Adaptive noise cancelling.
    pub adaptive: Reading<WriteState<bool>>,
    /// The noise level, 0 to 100.
    pub noise_level: Reading<WriteState<u8>>,
    /// The audio mode.
    pub audio_mode: Reading<WriteState<AudioMode>>,
    /// The five equaliser band gains, in tenths of a dB.
    pub eq: Reading<WriteState<[i8; 5]>>,
    /// Bass boost.
    pub bass_boost: Reading<WriteState<bool>>,
    /// Crossfeed.
    pub crossfeed: Reading<WriteState<Crossfeed>>,
    /// The sidetone level.
    pub sidetone: Reading<WriteState<u8>>,
    /// Comfort calls.
    pub comfort_call: Reading<WriteState<bool>>,
    /// Pause on transparency.
    pub pause_on_transparency: Reading<WriteState<bool>>,
    /// On-head detection.
    pub on_head_detection: Reading<WriteState<bool>>,
    /// Smart pause.
    pub smart_pause: Reading<WriteState<bool>>,
    /// Auto answer.
    pub auto_answer: Reading<WriteState<bool>>,
    /// Auto power off.
    pub auto_power_off: Reading<WriteState<AutoPowerOff>>,
    /// The active codec.
    pub codec: Reading<Codec>,
}

/// A Sennheiser setting a front end can ask the device to change. One variant per writable
/// reading of [`SennheiserReadings`]; the equaliser is written one band at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SennheiserSetting {
    /// Noise cancelling on or off.
    Anc(bool),
    /// Adaptive noise cancelling on or off.
    Adaptive(bool),
    /// The anti-wind mode.
    AntiWind(AntiWind),
    /// The noise level, 0 to 100.
    NoiseLevel(u8),
    /// The audio mode.
    AudioMode(AudioMode),
    /// One equaliser band, gain in tenths of a dB (-60 to 60).
    EqBand {
        /// Band number, 0 to 4.
        index: u8,
        /// Gain in tenths of a dB.
        gain_tenths: i8,
    },
    /// Bass boost on or off.
    BassBoost(bool),
    /// Crossfeed.
    Crossfeed(Crossfeed),
    /// The sidetone level, 0 to 4.
    Sidetone(u8),
    /// Comfort calls on or off.
    ComfortCall(bool),
    /// Pause on transparency on or off.
    PauseOnTransparency(bool),
    /// On-head detection on or off.
    OnHeadDetection(bool),
    /// Smart pause on or off.
    SmartPause(bool),
    /// Auto answer on or off.
    AutoAnswer(bool),
    /// Auto power off.
    AutoPowerOff(AutoPowerOff),
}

const HEADBAND_PARTS: [Part; 1] = [Part::Single];
const EARBUD_PARTS: [Part; 3] = [Part::Left, Part::Right, Part::Case];

/// The battery parts a model reports: one for a headband, left, right and case for earbuds.
pub(crate) fn parts(model: &SennheiserModel) -> &'static [Part] {
    match model.form {
        Form::Headband => &HEADBAND_PARTS,
        Form::Earbuds => &EARBUD_PARTS,
    }
}

const HEADBAND_WEAR: [Part; 1] = [Part::Single];
const EARBUD_WEAR: [Part; 2] = [Part::Left, Part::Right];

/// The parts whose in-ear state a model reports: the headband, or left and right.
pub(crate) fn wear_parts(model: &SennheiserModel) -> &'static [Part] {
    match model.form {
        Form::Headband => &HEADBAND_WEAR,
        Form::Earbuds => &EARBUD_WEAR,
    }
}

/// The device class of a model.
pub(crate) fn class(model: &SennheiserModel) -> DeviceClass {
    match model.form {
        Form::Headband => DeviceClass::Headphones,
        Form::Earbuds => DeviceClass::Earbuds,
    }
}

/// The table entry a snapshot's `model` names, if it names one.
pub(crate) fn table_entry(name: Option<&str>) -> Option<&'static SennheiserModel> {
    let name = name?;
    MODELS.iter().find(|model| model.name == name)
}

/// Why a Sennheiser reading has no value.
fn fill<T>(error: &ReadError) -> Reading<T> {
    Reading::Error(error.clone())
}

/// `fill`, unless the model lacks the feature.
fn gated<T>(has: bool, model: &SennheiserModel, error: &ReadError) -> Reading<T> {
    if has { fill(error) } else { unsupported(model) }
}

fn unsupported<T>(model: &SennheiserModel) -> Reading<T> {
    Reading::Unsupported {
        reason: format!("not available on {}", model.name),
    }
}

/// Which readings a model has, from its capability table. One definition for the snapshot a
/// model starts from and for the session that fills it, so the two cannot drift.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per reading; this is a capability table"
)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct Has {
    pub(crate) anc: bool,
    pub(crate) anti_wind: bool,
    pub(crate) adaptive: bool,
    pub(crate) noise_level: bool,
    pub(crate) audio_mode: bool,
    pub(crate) eq: bool,
    pub(crate) bass_boost: bool,
    pub(crate) crossfeed: bool,
    pub(crate) sidetone: bool,
    pub(crate) comfort_call: bool,
    pub(crate) pause_on_transparency: bool,
    pub(crate) on_head_detection: bool,
    pub(crate) smart_pause: bool,
    pub(crate) auto_answer: bool,
    pub(crate) auto_power_off: bool,
    pub(crate) codec: bool,
}

impl Has {
    pub(crate) fn of(caps: &Caps) -> Self {
        Self {
            anc: caps.noise_control,
            anti_wind: caps.anti_wind,
            adaptive: caps.adaptive,
            noise_level: caps.noise_control,
            audio_mode: !caps.audio_modes.is_empty(),
            eq: caps.eq.is_some(),
            bass_boost: caps.bass_boost,
            crossfeed: caps.crossfeed,
            sidetone: caps.sidetone_levels > 0,
            comfort_call: caps.comfort_call,
            pause_on_transparency: caps.pause_on_transparency,
            on_head_detection: caps.on_head_detection,
            smart_pause: caps.smart_pause,
            auto_answer: caps.auto_answer,
            auto_power_off: !caps.auto_power_off.is_empty(),
            codec: caps.codec,
        }
    }
}

impl SennheiserReadings {
    /// Every reading is `error`, except those the model lacks (rule A1).
    pub(crate) fn for_model(model: &SennheiserModel, error: &ReadError) -> Self {
        let has = Has::of(&model.caps);
        Self {
            wear: wear_parts(model)
                .iter()
                .map(|part| PartReading {
                    part: *part,
                    reading: fill(error),
                })
                .collect(),
            anc: gated(has.anc, model, error),
            anti_wind: gated(has.anti_wind, model, error),
            adaptive: gated(has.adaptive, model, error),
            noise_level: gated(has.noise_level, model, error),
            audio_mode: gated(has.audio_mode, model, error),
            eq: gated(has.eq, model, error),
            bass_boost: gated(has.bass_boost, model, error),
            crossfeed: gated(has.crossfeed, model, error),
            sidetone: gated(has.sidetone, model, error),
            comfort_call: gated(has.comfort_call, model, error),
            pause_on_transparency: gated(has.pause_on_transparency, model, error),
            on_head_detection: gated(has.on_head_detection, model, error),
            smart_pause: gated(has.smart_pause, model, error),
            auto_answer: gated(has.auto_answer, model, error),
            auto_power_off: gated(has.auto_power_off, model, error),
            codec: gated(has.codec, model, error),
        }
    }

    /// Every reading is `error`: the model is not known yet, so nothing can be said to be
    /// missing from it.
    pub(crate) fn all(error: &ReadError) -> Self {
        Self {
            wear: Vec::new(),
            anc: fill(error),
            anti_wind: fill(error),
            adaptive: fill(error),
            noise_level: fill(error),
            audio_mode: fill(error),
            eq: fill(error),
            bass_boost: fill(error),
            crossfeed: fill(error),
            sidetone: fill(error),
            comfort_call: fill(error),
            pause_on_transparency: fill(error),
            on_head_detection: fill(error),
            smart_pause: fill(error),
            auto_answer: fill(error),
            auto_power_off: fill(error),
            codec: fill(error),
        }
    }
}

/// Every value in `r` turns stale as of `since`; a pending write is not confirmed (rule A5).
pub(crate) fn make_stale(r: &mut SennheiserReadings, since: Timestamp) {
    fn stale<T>(reading: &mut Reading<T>, since: Timestamp) {
        let old = std::mem::replace(reading, Reading::Error(ReadError::LinkDropped));
        *reading = old.make_stale(since);
    }
    fn stale_write<T>(reading: &mut Reading<WriteState<T>>, since: Timestamp) {
        let old = std::mem::replace(reading, Reading::Error(ReadError::LinkDropped));
        *reading = time_out(old).make_stale(since);
    }
    for part in &mut r.wear {
        stale(&mut part.reading, since);
    }
    stale_write(&mut r.anc, since);
    stale_write(&mut r.anti_wind, since);
    stale_write(&mut r.adaptive, since);
    stale_write(&mut r.noise_level, since);
    stale_write(&mut r.audio_mode, since);
    stale_write(&mut r.eq, since);
    stale_write(&mut r.bass_boost, since);
    stale_write(&mut r.crossfeed, since);
    stale_write(&mut r.sidetone, since);
    stale_write(&mut r.comfort_call, since);
    stale_write(&mut r.pause_on_transparency, since);
    stale_write(&mut r.on_head_detection, since);
    stale_write(&mut r.smart_pause, since);
    stale_write(&mut r.auto_answer, since);
    stale_write(&mut r.auto_power_off, since);
    stale(&mut r.codec, since);
}

/// Fills the snapshot of a Sennheiser device that no session is reading: every reading becomes
/// `error`, except those the model lacks. With the model known (the snapshot names it) the
/// parts and class follow it; with none, nothing is invented. Every Sony-only field is
/// `Unsupported`.
pub(crate) fn sennheiser_unreadable(s: &mut DeviceSnapshot, error: &ReadError) {
    let unsupported_sony = || "not available on Sennheiser devices".to_owned();
    s.listening = Reading::Unsupported {
        reason: unsupported_sony(),
    };
    s.equalizer = Reading::Unsupported {
        reason: unsupported_sony(),
    };
    s.speak_to_chat = Reading::Unsupported {
        reason: unsupported_sony(),
    };
    s.speak_to_chat_config = Reading::Unsupported {
        reason: unsupported_sony(),
    };
    s.dsee = Reading::Unsupported {
        reason: unsupported_sony(),
    };
    s.pause_when_taken_off = Reading::Unsupported {
        reason: unsupported_sony(),
    };
    s.auto_power_off = Reading::Unsupported {
        reason: unsupported_sony(),
    };
    s.voice_notifications = Reading::Unsupported {
        reason: unsupported_sony(),
    };
    s.paired_hosts = Reading::Unsupported {
        reason: unsupported_sony(),
    };
    s.firmware = fill(error);
    if let Some(model) = table_entry(s.model) {
        s.class = Some(class(model));
        s.parts = parts(model);
        s.battery = s
            .parts
            .iter()
            .map(|part| PartReading {
                part: *part,
                reading: fill(error),
            })
            .collect();
        s.sennheiser = Some(SennheiserReadings::for_model(model, error));
    } else {
        s.battery = Vec::new();
        s.sennheiser = Some(SennheiserReadings::all(error));
    }
}

/// The name of the equaliser preset whose five gains (tenths of a dB) these are, on the model
/// named `model`. `None` when the model has no equaliser or the gains match no preset.
#[must_use]
pub fn eq_preset_name(model: &str, bands: [i8; 5]) -> Option<&'static str> {
    let eq = table_entry(Some(model))?.caps.eq?;
    eq.presets
        .iter()
        .find(|(_, gains)| *gains == bands)
        .map(|(name, _)| *name)
}

/// The centre of each of the five equaliser bands of the model named `model`, in hertz, as the
/// model's own app shows them. `None` when the model has no equaliser.
#[must_use]
pub fn eq_band_centres(model: &str) -> Option<[u16; 5]> {
    Some(table_entry(Some(model))?.caps.eq?.displayed_hz)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_found_by_their_five_gains() {
        // derived-upstream: deviceConfigs/MomentumWireless4.js:25-32 (the presets), :21 (the
        // displayed bands), c7d169b
        assert_eq!(
            eq_preset_name("Momentum Wireless 4", [0, 20, 25, 15, -20]),
            Some("rock")
        );
        assert_eq!(eq_preset_name("HDB 630", [0, 0, 0, 0, 0]), Some("flat"));
        assert_eq!(
            eq_preset_name("Momentum Wireless 4", [0, 20, 25, 15, -25]),
            None
        );
        assert_eq!(
            eq_band_centres("Momentum Wireless 4"),
            Some([63, 250, 1000, 4000, 8000])
        );
    }

    #[test]
    fn a_model_without_an_equaliser_has_no_presets() {
        assert_eq!(
            eq_preset_name("Momentum True Wireless 4", [0, 0, 0, 0, 0]),
            None
        );
        assert_eq!(eq_band_centres("Momentum True Wireless 4"), None);
        assert_eq!(eq_band_centres("not a model"), None);
    }
}
