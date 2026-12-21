//! The AirPods and Beats part of a device snapshot: the readings only these devices have, the
//! settings a front end can ask for, and how the snapshot is filled when no session reads them.
//!
//! The model comes from the Apple product id in the modalias, so it is known when the device is
//! listed. Battery and parts are in the generic [`DeviceSnapshot`] fields; the firmware and every
//! Sony field are `Unsupported`. This module is the only place a front end imports AirPods types
//! from.

use dc_core::{DeviceClass, Part, PartReading, ReadError, Reading, Timestamp, WriteState};

pub use dc_protocol::airpods::messages::{NoiseMode, Placement};
pub use dc_protocol::airpods::models::{AIRPODS_MODELS, AirpodsModel, Body, Off};

use crate::DeviceSnapshot;
use crate::session::reading::{time_out, update};
use crate::snapshot::SettingsSupport;

/// Why conversational awareness is not shown on a model that has it.
const CONVERSATIONAL_AWARENESS: &str =
    "the earbuds report it only when they connect, not when it changes";

/// The readings only AirPods and Beats have.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AirpodsReadings {
    /// The noise control mode. Adaptive is read, never set.
    pub noise_control: Reading<WriteState<NoiseMode>>,
    /// Conversational awareness: always `Unsupported`. The device reports it once, when reports
    /// are asked for, and never when it changes, so a value read at connect could be shown as
    /// current after it changed (rule A1).
    pub conversational_awareness: Reading<bool>,
    /// Where the two earbuds are, the most worn first. The device does not say which of them is the
    /// left one, so neither does this. It is reported on a change; until the first report it is
    /// `NotReadYet`.
    pub ear_detection: Reading<[Placement; 2]>,
}

/// A setting a front end can ask AirPods or Beats to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AirpodsSetting {
    /// Change the noise control mode: off, noise cancelling or transparency.
    NoiseControl(NoiseMode),
}

const SINGLE: [Part; 1] = [Part::Single];
const EARBUDS: [Part; 3] = [Part::Left, Part::Right, Part::Case];

/// The model the snapshot names, if it names one of the table.
#[must_use]
pub fn model_of(s: &DeviceSnapshot) -> Option<&'static AirpodsModel> {
    let name = s.model?;
    AIRPODS_MODELS.iter().find(|m| m.name == name)
}

/// The noise control modes a front end may ask `model` for, in the order to show them.
#[must_use]
pub fn settable_modes(model: &AirpodsModel) -> &'static [NoiseMode] {
    match model.noise_control {
        Some(Off::Offered) => &[
            NoiseMode::Off,
            NoiseMode::NoiseCancelling,
            NoiseMode::Transparency,
        ],
        Some(Off::NeedsListeningMode) => &[NoiseMode::NoiseCancelling, NoiseMode::Transparency],
        None => &[],
    }
}

/// What a front end can do with the settings of `model`: noise control in `dcx`, or only the
/// readings.
pub(crate) fn settings_support(model: &AirpodsModel) -> SettingsSupport {
    match model.noise_control {
        Some(Off::Offered | Off::NeedsListeningMode) => SettingsSupport::CliOnly,
        None => SettingsSupport::ReadingsOnly,
    }
}

/// The battery parts of a model.
pub(crate) fn parts(model: &AirpodsModel) -> &'static [Part] {
    match model.body {
        Body::Earbuds => &EARBUDS,
        Body::Headphones | Body::Neckband => &SINGLE,
    }
}

/// The class of a model.
pub(crate) fn class(model: &AirpodsModel) -> DeviceClass {
    match model.body {
        Body::Headphones => DeviceClass::Headphones,
        Body::Earbuds => DeviceClass::Earbuds,
        Body::Neckband => DeviceClass::Other,
    }
}

/// Every battery of `parts` is `why`.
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

impl AirpodsReadings {
    /// The readings of `model` when each is `why`; what the model lacks is `Unsupported`.
    pub(crate) fn for_model(model: &AirpodsModel, why: &ReadError) -> Self {
        fn lacks<T>(model: &AirpodsModel, what: &str) -> Reading<T> {
            Reading::Unsupported {
                reason: format!("{} has no {what}", model.name),
            }
        }
        Self {
            noise_control: match model.noise_control {
                Some(Off::Offered | Off::NeedsListeningMode) => Reading::Error(why.clone()),
                None if model.unread_noise_control() => Reading::Unsupported {
                    reason: format!(
                        "no source shows that {} reports its noise control mode",
                        model.name
                    ),
                },
                None => lacks(model, "noise control"),
            },
            conversational_awareness: if model.conversational_awareness {
                Reading::Unsupported {
                    reason: CONVERSATIONAL_AWARENESS.to_owned(),
                }
            } else {
                lacks(model, "conversational awareness")
            },
            ear_detection: if model.ear_detection {
                Reading::Error(why.clone())
            } else {
                Reading::Unsupported {
                    reason: format!("{} is not known to report ear detection", model.name),
                }
            },
        }
    }

    /// Every value turns stale as of `since`. With `end_writes` a pending write is not confirmed.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        update(&mut self.noise_control, |old| {
            if end_writes { time_out(old) } else { old }.make_stale(since)
        });
        update(&mut self.ear_detection, |old| old.make_stale(since));
    }
}

/// Fills the snapshot of a device that no session is reading: what it reports is `why`.
pub(crate) fn airpods_unreadable(s: &mut DeviceSnapshot, model: &AirpodsModel, why: &ReadError) {
    fill_sony_fields(s);
    s.parts = parts(model);
    s.battery = batteries(s.parts, why);
    s.airpods = Some(AirpodsReadings::for_model(model, why));
}

/// The firmware and every Sony-only field are `Unsupported`.
pub(crate) fn fill_sony_fields(s: &mut DeviceSnapshot) {
    fn no<T>() -> Reading<T> {
        Reading::Unsupported {
            reason: "not available on AirPods and Beats".to_owned(),
        }
    }
    s.firmware = Reading::Unsupported {
        reason: "device-center does not read it on AirPods and Beats".to_owned(),
    };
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
