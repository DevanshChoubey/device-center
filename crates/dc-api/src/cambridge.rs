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
    /// Ambient mode, including ANC and transparency strength (vendor mode 0 through 6).
    pub ambient_mode: Reading<WriteState<u8>>,
    /// Low-latency gaming mode.
    pub game_mode: Reading<WriteState<bool>>,
    /// In-ear or on-head detection.
    pub wear_detect: Reading<WriteState<bool>>,
    /// Sleep mode, where supported.
    pub sleep_mode: Reading<WriteState<bool>>,
    /// Dynamic equalizer, where supported.
    pub loudness: Reading<WriteState<bool>>,
    /// Own voice in calls, where supported.
    pub side_tone: Reading<WriteState<bool>>,
    /// Automatic power-off timeout in seconds, with zero meaning never.
    pub auto_power_off: Reading<WriteState<u32>>,
}

/// A setting a front end can ask the earbuds to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CambridgeSetting {
    /// Set the noise control mode.
    NoiseControl(NoiseControl),
    /// Turn mono on or off.
    Mono(bool),
    /// Select a vendor ambient mode, including ANC strength.
    AmbientMode(u8),
    /// Set gaming mode.
    GameMode(bool),
    /// Set wear detection.
    WearDetect(bool),
    /// Set sleep mode.
    SleepMode(bool),
    /// Set dynamic equalizer.
    Loudness(bool),
    /// Set side tone.
    SideTone(bool),
    /// Set automatic power-off timeout in seconds; zero means never.
    AutoPowerOff(u32),
}

/// The batteries, in the order of the battery message.
pub(crate) const PARTS: &[Part] = &[Part::Left, Part::Right, Part::Case];

impl CambridgeReadings {
    /// Every value turns stale as of `since`. With `end_writes` a pending write is not confirmed.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        macro_rules! stale {
            ($field:ident) => {
                update(&mut self.$field, |old| {
                    if end_writes { time_out(old) } else { old }.make_stale(since)
                });
            };
        }
        stale!(mono);
        stale!(ambient_mode);
        stale!(game_mode);
        stale!(wear_detect);
        stale!(sleep_mode);
        stale!(loudness);
        stale!(side_tone);
        stale!(auto_power_off);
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
        ambient_mode: no(),
        game_mode: no(),
        wear_detect: no(),
        sleep_mode: no(),
        loudness: no(),
        side_tone: no(),
        auto_power_off: no(),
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
    fn no<T>(model: &str) -> Reading<T> {
        Reading::Unsupported {
            reason: format!("not available on {model}"),
        }
    }
    let model = s.model.unwrap_or(MODEL);
    let caps = s
        .model
        .and_then(dc_protocol::cambridge::models::connect_caps);
    let headphones = matches!(s.model, Some("Melomania P100" | "Melomania P100 SE"));
    s.parts = if headphones { SINGLE } else { PARTS };
    s.battery = s
        .parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: Reading::Error(why.clone()),
        })
        .collect();
    s.firmware = if caps.is_some() {
        Reading::Error(why.clone())
    } else {
        Reading::Unsupported {
            reason: format!("device-center does not read it on {model}"),
        }
    };
    s.listening = no(model);
    s.equalizer = no(model);
    s.speak_to_chat = no(model);
    s.speak_to_chat_config = no(model);
    s.touch_functions = no(model);
    s.nc_cycle = no(model);
    s.dsee = no(model);
    s.pause_when_taken_off = no(model);
    s.auto_power_off = no(model);
    s.voice_notifications = no(model);
    s.paired_hosts = no(model);
    s.cambridge = Some(unreadable_readings(model, why, caps));
}

fn unreadable_readings(
    model: &str,
    why: &ReadError,
    caps: Option<dc_protocol::cambridge::models::ConnectCaps>,
) -> CambridgeReadings {
    fn no<T>(model: &str) -> Reading<T> {
        Reading::Unsupported {
            reason: format!("not available on {model}"),
        }
    }
    CambridgeReadings {
        noise_control: Reading::Unsupported {
            reason: "the earbuds do not say which mode is on".to_owned(),
        },
        mono: if caps.is_none_or(|c| c.mono) {
            Reading::Error(why.clone())
        } else {
            no(model)
        },
        ambient_mode: if caps.is_some() {
            Reading::Error(why.clone())
        } else {
            no(model)
        },
        game_mode: if caps.is_some() {
            Reading::Error(why.clone())
        } else {
            no(model)
        },
        wear_detect: if caps.is_some() {
            Reading::Error(why.clone())
        } else {
            no(model)
        },
        sleep_mode: if caps.is_some_and(|c| c.sleep) {
            Reading::Error(why.clone())
        } else {
            no(model)
        },
        loudness: if caps.is_some_and(|c| c.loudness) {
            Reading::Error(why.clone())
        } else {
            no(model)
        },
        side_tone: if caps.is_some_and(|c| c.side_tone) {
            Reading::Error(why.clone())
        } else {
            no(model)
        },
        auto_power_off: if caps.is_some() {
            Reading::Error(why.clone())
        } else {
            no(model)
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connect_readings_follow_model_capabilities() {
        for (model, parts, mono, sleep, loudness, side_tone) in [
            ("Melomania A100 SE", 3, true, true, true, false),
            ("Melomania M100", 3, true, true, false, false),
            ("Melomania P100", 1, false, false, false, true),
            ("Melomania P100 SE", 1, false, false, true, true),
            ("Melomania X100", 3, false, false, false, false),
        ] {
            let mut s = DeviceSnapshot::not_connected(
                dc_core::DeviceId::from_bytes([1; 16]),
                None,
                Some(model),
                None,
            );
            cambridge_unreadable(&mut s, &ReadError::NotConnected);
            assert_eq!(s.battery.len(), parts, "{model}");
            let c = s.cambridge.unwrap();
            assert!(matches!(c.ambient_mode, Reading::Error(_)), "{model}");
            assert!(matches!(c.game_mode, Reading::Error(_)), "{model}");
            assert!(matches!(c.wear_detect, Reading::Error(_)), "{model}");
            assert!(matches!(c.auto_power_off, Reading::Error(_)), "{model}");
            assert_eq!(matches!(c.mono, Reading::Error(_)), mono, "{model}");
            assert_eq!(matches!(c.sleep_mode, Reading::Error(_)), sleep, "{model}");
            assert_eq!(matches!(c.loudness, Reading::Error(_)), loudness, "{model}");
            assert_eq!(
                matches!(c.side_tone, Reading::Error(_)),
                side_tone,
                "{model}"
            );
        }
    }
}
