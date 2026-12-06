//! The Sennheiser part of a device snapshot: the readings only these devices have, the settings a
//! front end can ask for, and how the snapshot is filled when no session reads them.
//!
//! The family is recognised by its control service alone; the model comes from the model id the
//! device reports, so a snapshot starts as [`FAMILY_LABEL`] and the session fills in the model, its
//! class and its parts once the device has said which it is.
//!
//! Battery and parts are in the generic [`DeviceSnapshot`] fields; the firmware and every Sony field
//! are `Unsupported`. This module is the only place a front end imports Sennheiser types from.

use dc_core::{DeviceClass, Part, PartReading, ReadError, Reading, Timestamp, WriteState};

pub use dc_protocol::sennheiser::messages::AntiWind;
pub use dc_protocol::sennheiser::models::{Body, SENNHEISER_MODELS, SennheiserModel};

use crate::DeviceSnapshot;
use crate::session::reading::{time_out, update};
use crate::snapshot::SettingsSupport;

/// The model name of a device that has not said which model it is.
pub const FAMILY_LABEL: &str = "Sennheiser headphones or earbuds";

/// The readings only Sennheiser devices have.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SennheiserReadings {
    /// Whether noise cancelling is on.
    pub noise_cancelling: Reading<WriteState<bool>>,
    /// Whether adaptive noise cancelling is on.
    pub adaptive: Reading<WriteState<bool>>,
    /// The anti-wind setting. It is read, never changed: no second source saw it changed.
    pub anti_wind: Reading<AntiWind>,
}

/// A setting a front end can ask a Sennheiser device to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SennheiserSetting {
    /// Turn noise cancelling on or off.
    NoiseCancelling(bool),
    /// Turn adaptive noise cancelling on or off.
    Adaptive(bool),
}

const HEADBAND: [Part; 1] = [Part::Single];
const EARBUDS: [Part; 3] = [Part::Left, Part::Right, Part::Case];

/// The model the snapshot names, if it names one of the table.
#[must_use]
pub fn model_of(s: &DeviceSnapshot) -> Option<&'static SennheiserModel> {
    let name = s.model?;
    SENNHEISER_MODELS.iter().find(|m| m.name == name)
}

/// What a front end can do with the settings of `model`: the Momentum 4 has them in `dcx`; the
/// others, and devices of no known model, only report their batteries.
pub(crate) fn settings_support(model: Option<&SennheiserModel>) -> SettingsSupport {
    match model {
        Some(m) if m.noise_control => SettingsSupport::CliOnly,
        Some(_) | None => SettingsSupport::ReadingsOnly,
    }
}

/// The battery parts of a model; one battery while the model is not known.
pub(crate) fn parts(model: Option<&SennheiserModel>) -> &'static [Part] {
    match model.map(|m| m.body) {
        Some(Body::Earbuds) => &EARBUDS,
        Some(Body::Headband) | None => &HEADBAND,
    }
}

/// The class of a model.
pub(crate) fn class(model: Option<&SennheiserModel>) -> Option<DeviceClass> {
    model.map(|m| match m.body {
        Body::Headband => DeviceClass::Headphones,
        Body::Earbuds => DeviceClass::Earbuds,
    })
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

impl SennheiserReadings {
    /// The readings of `model` when each is `why`. A model without noise control has every reading
    /// `Unsupported`; while the model is not known yet, every reading is `why`.
    pub(crate) fn for_model(model: Option<&SennheiserModel>, why: &ReadError) -> Self {
        match model {
            Some(m) if !m.noise_control => {
                Self::unsupported(&format!("device-center does not read it on {}", m.name))
            }
            Some(_) | None => Self {
                noise_cancelling: Reading::Error(why.clone()),
                adaptive: Reading::Error(why.clone()),
                anti_wind: Reading::Error(why.clone()),
            },
        }
    }

    /// Every reading is `Unsupported` for `reason`.
    pub(crate) fn unsupported(reason: &str) -> Self {
        fn no<T>(reason: &str) -> Reading<T> {
            Reading::Unsupported {
                reason: reason.to_owned(),
            }
        }
        Self {
            noise_cancelling: no(reason),
            adaptive: no(reason),
            anti_wind: no(reason),
        }
    }

    /// Every value turns stale as of `since`. With `end_writes` a pending write is not confirmed.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        stale_write(&mut self.noise_cancelling, since, end_writes);
        stale_write(&mut self.adaptive, since, end_writes);
        update(&mut self.anti_wind, |old| old.make_stale(since));
    }
}

fn stale_write<T: Clone>(r: &mut Reading<WriteState<T>>, since: Timestamp, end_writes: bool) {
    update(r, |old| {
        if end_writes { time_out(old) } else { old }.make_stale(since)
    });
}

/// Fills the snapshot of a device that no session is reading: what it reports is `why`.
pub(crate) fn sennheiser_unreadable(s: &mut DeviceSnapshot, why: &ReadError) {
    let model = model_of(s);
    fill_sony_fields(s);
    s.parts = parts(model);
    s.battery = batteries(s.parts, why);
    s.sennheiser = Some(SennheiserReadings::for_model(model, why));
}

/// The firmware and every Sony-only field are `Unsupported`.
pub(crate) fn fill_sony_fields(s: &mut DeviceSnapshot) {
    fn no<T>() -> Reading<T> {
        Reading::Unsupported {
            reason: "not available on Sennheiser devices".to_owned(),
        }
    }
    s.firmware = Reading::Unsupported {
        reason: "device-center does not read it on Sennheiser devices".to_owned(),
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
