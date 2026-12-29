//! View models: what a screen shows, worked out from a [`dc_api::DeviceSnapshot`] and the clock
//! and holding no egui types, so every line of copy can be tested without a window.
//!
//! Nothing here keeps a device's state. A screen asks again each frame, so a value is never drawn from
//! an earlier snapshot than the one it was handed. [`notices::Cleared`] keeps which notices the person
//! cleared, and no value.

pub mod add;
pub mod batteries;
pub mod brands;
pub mod buds_trial;
pub mod connection;
pub mod device;
pub mod galaxy;
pub mod headphones;
pub mod headset;
pub mod headset_trial;
pub mod home;
pub mod input;
pub mod kit;
pub mod labels;
pub mod loading;
pub mod microphone;
pub mod music;
pub mod nav;
pub mod notices;
pub mod oppo;
pub mod skeleton;
pub mod sony_touch;
pub mod sound_presets;
pub mod soundfix;
pub mod sub;
pub mod time;
pub mod tray;
pub mod tray_batteries;
pub mod updates;

#[cfg(test)]
pub(crate) mod fixtures {
    //! Snapshots and clocks the view tests share. Times follow the mock: now is 14:32 and a link
    //! was lost at 14:29 (plan, "Global Constraints", Tests).

    use dc_api::{DeviceSnapshot, NcAsmSetting};
    use dc_core::{
        Battery, Brand, DeviceClass, DeviceId, Freshness, LinkState, Part, PartReading, Percent,
        Reading, Timestamp, WriteState,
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
        // derived-upstream: deviceConfigs/WH-1000XM4.js, c7d169b (ambientSoundControl and
        // windNoiseReduction), in the model's order.
        s.brand = Some(Brand::Sony);
        s.listening_modes = &[
            dc_api::ListeningMode::NoiseCancelling,
            dc_api::ListeningMode::Wind,
            dc_api::ListeningMode::Ambient,
            dc_api::ListeningMode::Off,
        ];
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

    /// A device with its own id byte, parts and class, not connected and never read.
    fn device(
        id: u8,
        name: &str,
        model: &'static str,
        class: DeviceClass,
        parts: &'static [Part],
    ) -> DeviceSnapshot {
        let mut s = DeviceSnapshot::not_connected(
            DeviceId::from_bytes([id; 16]),
            Some(name.to_owned()),
            Some(model),
            Some(class),
        );
        s.parts = parts;
        // Both Galaxy devices of the mock carry the brand: "Samsung Galaxy Buds Pro" (design/mock/index.html:516, commit ad7aa27) and "Samsung Galaxy Buds FE" (:531).
        if model.starts_with("Galaxy") {
            s.brand = Some(Brand::Samsung);
        }
        s
    }

    /// Commute Buds (the mock's name): connected, left 64% and right 61% read live at 14:32, the
    /// case not reported, listening mode Ambient Sound confirmed.
    pub(crate) fn commute_buds() -> DeviceSnapshot {
        let mut s = device(
            3,
            "Commute Buds",
            "Galaxy Buds Pro",
            DeviceClass::Earbuds,
            &[Part::Left, Part::Right, Part::Case],
        );
        s.link = LinkState::Connected {
            since: at("2026-11-25T14:00:00Z"),
        };
        let live = |part, pct| PartReading {
            part,
            reading: Reading::Value {
                value: percent(pct, Some(false)),
                freshness: live_at("2026-11-25T14:32:00Z"),
            },
        };
        s.battery = vec![
            live(Part::Left, 64),
            live(Part::Right, 61),
            PartReading {
                part: Part::Case,
                reading: Reading::Error(dc_core::ReadError::NotReported),
            },
        ];
        s.listening = Reading::Value {
            value: WriteState::Confirmed(setting(dc_api::ListeningMode::Ambient)),
            freshness: live_at("2026-11-25T14:32:00Z"),
        };
        s
    }

    /// Gym Buds: not connected, last seen yesterday 19:05, nothing read on this run.
    pub(crate) fn gym_buds() -> DeviceSnapshot {
        let mut s = device(
            4,
            "Gym Buds",
            "Galaxy Buds FE",
            DeviceClass::Earbuds,
            &[Part::Left, Part::Right, Part::Case],
        );
        s.link = LinkState::NotConnected {
            last_seen: Some(at("2026-11-24T19:05:00Z")),
        };
        s
    }

    /// `studio_cans` after its link dropped at 14:29: every value is old as of then.
    pub(crate) fn lost(mut s: DeviceSnapshot) -> DeviceSnapshot {
        let since = at("2026-11-25T14:29:00Z");
        s.link = LinkState::Lost { at: since };
        for r in &mut s.battery {
            if let Reading::Value { freshness, .. } = &mut r.reading {
                *freshness = freshness.make_stale(since);
            }
        }
        if let Reading::Value { freshness, .. } = &mut s.listening {
            *freshness = freshness.make_stale(since);
        }
        s
    }
}
