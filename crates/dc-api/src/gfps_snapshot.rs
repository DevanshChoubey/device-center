//! The Google Fast Pair part of a device snapshot: the readings only Fast Pair devices have, the
//! setting a front end can ask for, and how a Fast Pair device's snapshot is filled when no
//! session reads it.
//!
//! Battery, parts, class and firmware of a Fast Pair device live in the generic
//! [`DeviceSnapshot`] fields, so there is no second battery anywhere. Every Sony-only field of a
//! Fast Pair device is `Unsupported`, and every Fast Pair reading of any other device is absent
//! ([`DeviceSnapshot::gfps`] is `None`).

use dc_core::{DeviceId, PartReading, ReadError, Reading, WriteState};
use dc_protocol::gfps::recognise::MODEL_LABEL;

pub use dc_protocol::gfps::messages::AncState;

use crate::DeviceSnapshot;
use crate::snapshot::SettingsSupport;

/// Why a Sony-only field of a Fast Pair device has no value.
const NOT_ON_FAST_PAIR: &str = "not available on Fast Pair devices";

/// The readings only Fast Pair devices have. Battery, parts, class and firmware are in the generic
/// [`DeviceSnapshot`] fields.
///
/// Every reading says why it has no value when it has none (rule A1). The noise control mode is
/// a [`WriteState`]: the value shown is the last one the device confirmed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GfpsReadings {
    /// The noise control mode.
    pub noise_control: Reading<WriteState<AncState>>,
    /// The modes the device offers, in upstream's button order.
    pub noise_modes: Reading<Vec<AncState>>,
    /// The modes among [`GfpsReadings::noise_modes`] that the device says it accepts at this moment.
    /// Empty, for example, while earbuds are not worn.
    pub noise_modes_now: Reading<Vec<AncState>>,
    /// The 3-byte Fast Pair model ID.
    pub model_id: Reading<u32>,
}

/// A Fast Pair setting a front end can ask the device to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GfpsSetting {
    /// Set the noise control mode.
    NoiseControl(AncState),
}

impl GfpsReadings {
    /// Every reading is `error`.
    fn all(error: &ReadError) -> Self {
        Self {
            noise_control: Reading::Error(error.clone()),
            noise_modes: Reading::Error(error.clone()),
            noise_modes_now: Reading::Error(error.clone()),
            model_id: Reading::Error(error.clone()),
        }
    }
}

fn unsupported<T>() -> Reading<T> {
    Reading::Unsupported {
        reason: NOT_ON_FAST_PAIR.to_owned(),
    }
}

/// The snapshot of a Fast Pair device that no session is reading: the fixed model label, no
/// brand, no class and no parts (all learned from the first battery message on a link), no
/// settings until the device reports noise control, and every reading `NotConnected`.
pub(crate) fn gfps_snapshot(id: DeviceId, name: Option<String>) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(id, name, Some(MODEL_LABEL), None);
    s.listening = unsupported();
    s.equalizer = unsupported();
    s.speak_to_chat = unsupported();
    s.speak_to_chat_config = unsupported();
    s.touch_functions = unsupported();
    s.nc_cycle = unsupported();
    s.dsee = unsupported();
    s.pause_when_taken_off = unsupported();
    s.auto_power_off = unsupported();
    s.voice_notifications = unsupported();
    s.paired_hosts = unsupported();
    s.settings = SettingsSupport::ReadingsOnly;
    s.gfps = Some(GfpsReadings::all(&ReadError::NotConnected));
    s
}

/// Every reading of a Fast Pair device becomes `error`: the parts it has learned (they describe
/// the device and stay), its firmware and the Fast Pair readings. Used while no session can run:
/// the control channel is busy, the device went away, or nothing has connected yet.
pub(crate) fn gfps_unreadable(s: &mut DeviceSnapshot, error: &ReadError) {
    s.battery = s
        .parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: Reading::Error(error.clone()),
        })
        .collect();
    s.firmware = Reading::Error(error.clone());
    s.gfps = Some(GfpsReadings::all(error));
}

#[cfg(test)]
mod tests {
    use dc_core::{LinkState, Part};

    use super::*;

    fn snapshot() -> DeviceSnapshot {
        gfps_snapshot(DeviceId::from_bytes([1; 16]), None)
    }

    // plan call 9 and Task 5: fixed label, no brand, no setting known yet, nothing read
    #[test]
    fn a_fast_pair_snapshot_lists_without_a_session() {
        let s = snapshot();
        assert_eq!(s.model, Some("Fast Pair device"));
        assert_eq!(s.brand, None);
        assert_eq!(s.class, None);
        assert_eq!(s.parts.len(), 0);
        assert_eq!(s.settings, SettingsSupport::ReadingsOnly);
        assert_eq!(s.link, LinkState::NotConnected { last_seen: None });
        assert_eq!(s.firmware, Reading::Error(ReadError::NotConnected));
        assert_eq!(s.gfps, Some(GfpsReadings::all(&ReadError::NotConnected)));
        assert!(matches!(
            &s.listening,
            Reading::Unsupported { reason } if reason == "not available on Fast Pair devices"
        ));
    }

    #[test]
    fn unreadable_keeps_the_parts_and_errors_the_readings() {
        let mut s = snapshot();
        s.parts = &[Part::Single];
        gfps_unreadable(&mut s, &ReadError::ControlChannelBusy);
        assert_eq!(s.parts, &[Part::Single]);
        assert_eq!(s.battery.len(), 1);
        assert_eq!(
            s.battery[0].reading,
            Reading::Error(ReadError::ControlChannelBusy)
        );
        assert_eq!(s.firmware, Reading::Error(ReadError::ControlChannelBusy));
    }
}
