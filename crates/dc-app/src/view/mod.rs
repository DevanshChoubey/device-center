//! View models: what a screen shows, worked out from a [`dc_api::DeviceSnapshot`] and the clock
//! and holding no egui types, so every line of copy can be tested without a window.
//!
//! Nothing here keeps state. A screen asks again each frame, so a value is never drawn from an
//! earlier snapshot than the one it was handed.

pub mod device;
pub mod labels;
pub mod time;

#[cfg(test)]
pub(crate) mod fixtures {
    //! Snapshots and clocks the view tests share. Times follow the mock: now is 14:32 and a link
    //! was lost at 14:29 (plan, "Global Constraints", Tests).

    use dc_api::{DeviceSnapshot, NcAsmSetting};
    use dc_core::{
        Battery, DeviceClass, DeviceId, Freshness, LinkState, Part, PartReading, Percent, Reading,
        Timestamp, WriteState,
    };
    use jiff::tz::TimeZone;

    use super::time::Now;

    /// The mock's "now": 2026-11-25 14:32:00 UTC.
    pub(crate) fn at(rfc3339: &str) -> Timestamp {
        let t: jiff::Timestamp = rfc3339.parse().unwrap();
        Timestamp::from_millis(t.as_millisecond())
    }

    pub(crate) fn now() -> Now {
        Now {
            at: at("2026-11-25T14:32:00Z"),
            tz: TimeZone::UTC,
        }
    }

    pub(crate) fn live_at(rfc3339: &str) -> Freshness {
        Freshness::Live {
            received_at: at(rfc3339),
        }
    }

    pub(crate) fn read_at(rfc3339: &str) -> Freshness {
        Freshness::Snapshot {
            read_at: at(rfc3339),
        }
    }

    pub(crate) fn percent(value: u8, charging: Option<bool>) -> Battery {
        Battery {
            percent: Percent::new(value).unwrap(),
            charging,
        }
    }

    /// A connected Studio Cans (the XM4's mock name) with one battery part at `pct`, read live
    /// at 14:32, and noise cancelling confirmed.
    pub(crate) fn studio_cans(pct: u8) -> DeviceSnapshot {
        let mut s = DeviceSnapshot::not_connected(
            DeviceId::from_bytes([2; 16]),
            Some("Studio Cans".to_owned()),
            Some("WH-1000XM4"),
            Some(DeviceClass::Headphones),
        );
        s.link = LinkState::Connected {
            since: at("2026-11-25T14:00:00Z"),
        };
        s.parts = &[Part::Single];
        s.battery = vec![PartReading {
            part: Part::Single,
            reading: Reading::Value {
                value: percent(pct, Some(false)),
                freshness: live_at("2026-11-25T14:32:00Z"),
            },
        }];
        s.listening = Reading::Value {
            value: WriteState::Confirmed(nc()),
            freshness: live_at("2026-11-25T14:32:00Z"),
        };
        s
    }

    pub(crate) fn nc() -> NcAsmSetting {
        setting(dc_api::ListeningMode::NoiseCancelling)
    }

    pub(crate) fn setting(mode: dc_api::ListeningMode) -> NcAsmSetting {
        NcAsmSetting {
            mode,
            focus_on_voice: false,
            ambient_level: 2,
        }
    }
}
