//! The Cambridge Audio part of a device snapshot (the Melomania A100): its readings, the settings a
//! front end can ask for, and how the snapshot is filled when no session reads the earbuds.
//!
//! Battery and parts are in the generic [`DeviceSnapshot`] fields. The firmware and every Sony field
//! are `Unsupported`.

use dc_core::{Part, PartReading, ReadError, Reading, Timestamp, WriteState};

pub use dc_protocol::cambridge::messages::NoiseControl;
pub use dc_protocol::cambridge::models::MODEL;
use dc_protocol::cambridge::models::OtherModel;

use crate::DeviceSnapshot;
use crate::session::reading::{time_out, update};

/// The readings only the Melomania A100 has.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CambridgeReadings {
    /// The noise control mode. The earbuds can be told to change it but never say which one is on,
    /// and their touch controls change it too, so this is always `Unsupported`.
    pub noise_control: Reading<NoiseControl>,
    /// Whether mono is on.
    pub mono: Reading<WriteState<bool>>,
}

/// A setting a front end can ask the earbuds to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CambridgeSetting {
    /// Set the noise control mode.
    NoiseControl(NoiseControl),
    /// Turn mono on or off.
    Mono(bool),
}

/// The batteries, in the order of the battery message.
pub(crate) const PARTS: &[Part] = &[Part::Left, Part::Right, Part::Case];

impl CambridgeReadings {
    /// Every value turns stale as of `since`. With `end_writes` a pending write is not confirmed.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        update(&mut self.mono, |old| {
            if end_writes { time_out(old) } else { old }.make_stale(since)
        });
    }
}

/// Why another Melomania shows nothing (`docs/cambridge-id-audit.md`, "Other models").
pub(crate) const NOT_SUPPORTED_YET: &str =
    "recognised, not supported yet: no message of this model has been checked on a real one";

/// The battery part of headphones.
const SINGLE: &[Part] = &[Part::Single];

/// Fills the snapshot of a Melomania that is recognised and never opened.
pub(crate) fn other_unsupported(s: &mut DeviceSnapshot, model: &OtherModel) {
    fn no<T>() -> Reading<T> {
        Reading::Unsupported {
            reason: NOT_SUPPORTED_YET.to_owned(),
        }
    }
    cambridge_unreadable(s, &ReadError::NotConnected);
    s.parts = if model.headphones { SINGLE } else { PARTS };
    s.battery = s
        .parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: no(),
        })
        .collect();
    s.firmware = no();
    s.cambridge = Some(CambridgeReadings {
        noise_control: no(),
        mono: no(),
    });
}

/// Every battery is `why`.
pub(crate) fn batteries(why: &ReadError) -> Vec<PartReading<dc_core::Battery>> {
    let reading = |part: &Part| PartReading {
        part: *part,
        reading: Reading::Error(why.clone()),
    };
    PARTS.iter().map(reading).collect()
}

/// Fills the snapshot of earbuds that no session is reading: what they report is `why`.
pub(crate) fn cambridge_unreadable(s: &mut DeviceSnapshot, why: &ReadError) {
    fn no<T>() -> Reading<T> {
        Reading::Unsupported {
            reason: format!("not available on {MODEL}"),
        }
    }
    s.parts = PARTS;
    s.battery = batteries(why);
    s.firmware = Reading::Unsupported {
        reason: format!("device-center does not read it on {MODEL}"),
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
    s.cambridge = Some(CambridgeReadings {
        noise_control: Reading::Unsupported {
            reason: "the earbuds do not say which mode is on".to_owned(),
        },
        mono: Reading::Error(why.clone()),
    });
}
