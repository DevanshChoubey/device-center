//! The Edifier part of a device snapshot: the readings only these earbuds have, the settings a
//! front end can ask for, and how the snapshot is filled when no session reads them.
//!
//! The model is not known: the classic device lists Edifier's serial service only, so it is
//! listed as [`FAMILY_LABEL`]. Batteries (left, right, case) and the firmware are in the generic
//! [`DeviceSnapshot`] fields; every Sony field is `Unsupported`. This module is the only place a
//! front end imports Edifier types from.

use dc_core::{Part, PartReading, ReadError, Reading, Timestamp, WriteState};

pub use dc_protocol::edifier::messages::NoiseMode;

use crate::DeviceSnapshot;
use crate::session::reading::{time_out, update};

/// What an Edifier device is called while its model is not known.
pub const FAMILY_LABEL: &str = "Edifier headphones or earbuds";

/// The noise control modes a front end may ask for, in the order to show them.
pub const SETTABLE_MODES: [NoiseMode; 3] = [
    NoiseMode::NoiseCancelling,
    NoiseMode::Ambient,
    NoiseMode::Off,
];

/// The readings only Edifier earbuds have.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EdifierReadings {
    /// The noise control mode. A group other than the X5 Pro's is `Unsupported`.
    pub noise_control: Reading<WriteState<NoiseMode>>,
}

/// A setting a front end can ask Edifier earbuds to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EdifierSetting {
    /// Change the noise control mode.
    NoiseControl(NoiseMode),
}

/// The battery parts.
pub(crate) const PARTS: [Part; 3] = [Part::Left, Part::Right, Part::Case];

impl EdifierReadings {
    /// The readings when each is `why`.
    pub(crate) fn unread(why: &ReadError) -> Self {
        Self {
            noise_control: Reading::Error(why.clone()),
        }
    }

    /// Every value turns stale as of `since`. With `end_writes` a pending write is not confirmed.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        update(&mut self.noise_control, |old| {
            if end_writes { time_out(old) } else { old }.make_stale(since)
        });
    }
}

/// Fills the snapshot of a device that no session is reading: what it reports is `why`.
pub(crate) fn edifier_unreadable(s: &mut DeviceSnapshot, why: &ReadError) {
    fill_sony_fields(s);
    s.firmware = Reading::Error(why.clone());
    s.parts = &PARTS;
    s.battery = PARTS
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: Reading::Error(why.clone()),
        })
        .collect();
    s.edifier = Some(EdifierReadings::unread(why));
}

/// Every reading is `Unsupported` for `reason`: the device offers no control channel.
pub(crate) fn edifier_unsupported(s: &mut DeviceSnapshot, reason: &str) {
    fn no<T>(reason: &str) -> Reading<T> {
        Reading::Unsupported {
            reason: reason.to_owned(),
        }
    }
    fill_sony_fields(s);
    s.firmware = no(reason);
    s.parts = &PARTS;
    s.battery = PARTS
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: no(reason),
        })
        .collect();
    s.edifier = Some(EdifierReadings {
        noise_control: no(reason),
    });
}

/// Every Sony-only field is `Unsupported`.
fn fill_sony_fields(s: &mut DeviceSnapshot) {
    fn no<T>() -> Reading<T> {
        Reading::Unsupported {
            reason: "not available on Edifier devices".to_owned(),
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
