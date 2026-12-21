// Ported from BudsLink (https://github.com/maniacx/BudsLink), redmiBuds/redmiBudsConfig.js (model
// list order :36-69), redmiBuds/redmiBudsDevice.js (the service UUID) and redmiBuds/deviceConfigs/*.js
// (ids, parts and features), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Expressions also found in Gadgetbridge (AGPL-3.0); see NOTICE.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Xiaomi and Redmi model table, and how a device is recognised as one.
//!
//! The service UUID says "Xiaomi or Redmi earbuds"; the model comes from the vendor and product id
//! the earbuds report in their target info, never from the system's name for them.
//!
//! What each model reads is BudsLink's list. What it may write is narrower: only the Redmi Buds 6
//! Play, the one model seen on the wire by both second sources (`docs/xiaomi-id-audit.md`).

use dc_core::Part;

use crate::model::{DeviceFacts, Uuid128};

/// The service the control channel is on: `0000fd2d-0000-1000-8000-00805f9b34fb`
/// (`redmiBudsDevice.js`; also thetriu/OpenXia and creeperkafasi/redmi-buds-linux).
pub const XIAOMI_UUID: Uuid128 = Uuid128([
    0x00, 0x00, 0xfd, 0x2d, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0x80, 0x5f, 0x9b, 0x34, 0xfb,
]);

/// What this app reads from a model and what it may change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per setting read, as in BudsLink's model files"
)]
pub struct Caps {
    /// The noise control mode (config `0x0B`) is read.
    pub noise_control: bool,
    /// The equalizer presets the model offers, in BudsLink's order; empty: no equalizer is read.
    pub eq_presets: &'static [u8],
    /// Low latency (config `0x2F`) is read.
    pub low_latency: bool,
    /// The touch gestures (config `0x02`) are read.
    pub gestures: bool,
    /// What is read may also be changed. Only on the model seen on the wire by both second sources.
    pub writes: bool,
}

impl Caps {
    /// Battery and firmware only.
    pub const BATTERY_ONLY: Caps = Caps {
        noise_control: false,
        eq_presets: &[],
        low_latency: false,
        gestures: false,
        writes: false,
    };

    /// Whether any setting is read.
    #[must_use]
    pub fn reads_settings(&self) -> bool {
        self.noise_control || !self.eq_presets.is_empty() || self.low_latency || self.gestures
    }
}

/// One model.
#[derive(Debug, PartialEq, Eq)]
pub struct XiaomiModel {
    /// The model's name.
    pub name: &'static str,
    /// The vendor ids it reports.
    pub vid: &'static [u16],
    /// The product ids it reports.
    pub pids: &'static [u16],
    /// The parts whose battery it reports, in the order of the battery bytes.
    pub parts: &'static [Part],
    /// What is read and changed.
    pub caps: Caps,
}

const LRC: &[Part] = &[Part::Left, Part::Right, Part::Case];
const L_ONLY: &[Part] = &[Part::Left];

const fn plain(name: &'static str, vid: &'static [u16], pids: &'static [u16]) -> XiaomiModel {
    XiaomiModel {
        name,
        vid,
        pids,
        parts: LRC,
        caps: Caps::BATTERY_ONLY,
    }
}

const fn with(
    name: &'static str,
    vid: &'static [u16],
    pids: &'static [u16],
    caps: Caps,
) -> XiaomiModel {
    XiaomiModel {
        name,
        vid,
        pids,
        parts: LRC,
        caps,
    }
}

/// The presets of the Redmi Buds 6 Play (`RedmiBuds6Play.js` `eqPreset`).
pub const SIX_PLAY_PRESETS: &[u8] = &[0x00, 0x06, 0x05, 0x01, 0x07];

/// Redmi Buds 3 Pro (`RedmiBuds3Pro.js`): noise control only.
const CAPS_3_PRO: Caps = Caps {
    noise_control: true,
    ..Caps::BATTERY_ONLY
};
/// Redmi Buds 5 Pro and 6 Pro (`RedmiBuds5Pro.js`, `RedmiBuds6Pro.js`).
const CAPS_5_PRO: Caps = Caps {
    noise_control: true,
    eq_presets: &[0x00, 0x06, 0x05, 0x01, 0x0A],
    low_latency: true,
    ..Caps::BATTERY_ONLY
};
/// Redmi Buds 6 Play (`RedmiBuds6Play.js`): no noise control.
const CAPS_6_PLAY: Caps = Caps {
    noise_control: false,
    eq_presets: SIX_PLAY_PRESETS,
    low_latency: true,
    gestures: true,
    writes: true,
};
/// Redmi Buds 8 Lite (`RedmiBuds8Lite.js`).
const CAPS_8_LITE: Caps = Caps {
    noise_control: true,
    eq_presets: &[0x00, 0x06, 0x05, 0x01, 0x07, 0x0A],
    ..Caps::BATTERY_ONLY
};
/// Redmi Buds 8 Pro (`RedmiBuds8Pro.js`): as the 6 Pro without low latency.
const CAPS_8_PRO: Caps = Caps {
    noise_control: true,
    eq_presets: &[0x00, 0x06, 0x05, 0x01, 0x0A],
    ..Caps::BATTERY_ONLY
};

/// All 32 models in BudsLink's list order (`redmiBudsConfig.js:36-69`); the first match wins.
pub static XIAOMI_MODELS: [XiaomiModel; 32] = [
    plain("Xiaomi FlipBuds Pro", &[0x0001], &[0x0000, 0x0001]),
    plain("Redmi AirDots 3 Pro", &[0x5A4D], &[0xEA03, 0xEA0D]),
    plain("Redmi Buds 3", &[0x2717], &[0x5027, 0x502A, 0x5066]),
    with("Redmi Buds 3 Pro", &[0x5A4D], &[0xEA0A, 0xEA0B], CAPS_3_PRO),
    plain("Redmi Buds 4", &[0x2717], &[0x5037, 0x505D]),
    plain("Redmi Buds 4 Active", &[0x2717], &[0x5069, 0x505F]),
    plain("Redmi Buds 4 Pro", &[0x5A4D], &[0xEA0E, 0xEA0F]),
    plain("Redmi Buds 5", &[0x2717], &[0x506A, 0x506B, 0x5075]),
    with(
        "Redmi Buds 5 Pro",
        &[0x2717],
        &[0x506C, 0x506D, 0x506F],
        CAPS_5_PRO,
    ),
    plain("Redmi Buds 6", &[0x2717], &[0x509F, 0x50A0]),
    plain("Redmi Buds 6 Active", &[0x2717], &[0x5088, 0x5089]),
    plain("Redmi Buds 6 Lite", &[0x2717], &[0x508A, 0x508B]),
    with("Redmi Buds 6 Play", &[0x2717], &[0x509B], CAPS_6_PLAY),
    with(
        "Redmi Buds 6 Pro",
        &[0x2717],
        &[0x509D, 0x509E, 0x50AF],
        CAPS_5_PRO,
    ),
    plain("Redmi Buds 6s", &[0x2717], &[0x5095]),
    // BudsLink reads one battery for the 7s.
    XiaomiModel {
        name: "Redmi Buds 7s",
        vid: &[0x2717],
        pids: &[0x50B9],
        parts: L_ONLY,
        caps: Caps::BATTERY_ONLY,
    },
    plain("Redmi Buds 8", &[0x2717], &[0x50F2]),
    plain("Redmi Buds 8 Active", &[0x2717], &[0x50E1, 0x50E2]),
    with(
        "Redmi Buds 8 Lite",
        &[0x2717],
        &[0x50EE, 0x50EF],
        CAPS_8_LITE,
    ),
    // BudsLink's file names this model "Redmi Buds 6 Pro"; its file name and ids are the 8 Pro.
    with("Redmi Buds 8 Pro", &[0x2717], &[0x50E3, 0x50E5], CAPS_8_PRO),
    plain("Redmi Buds SE", &[0x2717], &[0x509A]),
    plain("Xiaomi Air SE", &[0x2717], &[0x509C]),
    plain(
        "Xiaomi Buds 3",
        &[0x2717],
        &[0x5026, 0x502B, 0x5066, 0x505E, 0x505A],
    ),
    plain("Xiaomi Buds 3 Pro", &[0x2717], &[0x5025]),
    plain("Xiaomi Buds 3T Pro", &[0x2717], &[0x502D]),
    plain("Xiaomi Buds 4", &[0x2717], &[0x5044]),
    plain("Xiaomi Buds 4 Pro", &[0x2717], &[0x5035, 0x2717, 0x503B]),
    plain("Xiaomi Buds 5", &[0x2717], &[0x5081, 0x5082]),
    plain(
        "Xiaomi Buds 5 Pro",
        &[0x2717],
        &[0x50AD, 0x50B4, 0x50AB, 0x50AC],
    ),
    plain("Xiaomi Buds 6", &[0x2717], &[0x50EA]),
    plain("Xiaomi OpenWear", &[0x2717], &[0x50B8]),
    // 0x50D7 is the Pro's, says the owner of one (BudsLink pull request 186, `583a2a9`).
    plain("Xiaomi OpenWear Pro", &[0x2717], &[0x507F, 0x5080, 0x50D7]),
];

/// The first model in list order whose vendor and product id lists both hold the pair
/// (`redmiBudsSocket.js` `_parseVidPID` :419-420).
#[must_use]
pub fn model_for(vid: u16, pid: u16) -> Option<&'static XiaomiModel> {
    XIAOMI_MODELS
        .iter()
        .find(|m| m.vid.contains(&vid) && m.pids.contains(&pid))
}

/// Whether the device offers the Xiaomi control service.
#[must_use]
pub fn is_xiaomi(facts: &DeviceFacts<'_>) -> bool {
    facts.uuids.contains(&XIAOMI_UUID)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn by_name(name: &str) -> Option<&'static XiaomiModel> {
        XIAOMI_MODELS.iter().find(|m| m.name == name)
    }

    // derived-upstream: redmiBudsConfig.js:36-69 and each deviceConfigs/*.js `id`, c7d169b
    #[test]
    fn ids_and_order() {
        assert_eq!(
            model_for(0x2717, 0x509B).map(|m| m.name),
            Some("Redmi Buds 6 Play")
        );
        assert_eq!(
            model_for(0x5A4D, 0xEA0B).map(|m| m.name),
            Some("Redmi Buds 3 Pro")
        );
        assert_eq!(
            model_for(0x2717, 0x50E5).map(|m| m.name),
            Some("Redmi Buds 8 Pro")
        );
        // 0x5066 is in two lists; the earlier one wins.
        assert_eq!(
            model_for(0x2717, 0x5066).map(|m| m.name),
            Some("Redmi Buds 3")
        );
        assert_eq!(model_for(0x5A4D, 0x509B), None);
        assert_eq!(model_for(0x2717, 0x0001), None);
    }

    // provenance: derived-upstream, BudsLink 583a2a9 (pull request 186): the owner of an OpenWear
    // Stereo Pro reports 0x50D7 and moved it there; read 2026-12-21
    #[test]
    fn the_open_wear_pro_an_owner_named() {
        let name = |pid| model_for(0x2717, pid).map(|m| m.name);
        assert_eq!(name(0x50D7), Some("Xiaomi OpenWear Pro"));
        assert_eq!(name(0x50B8), Some("Xiaomi OpenWear"));
    }

    // derived-doc: thetriu/OpenXia README.md:76 and docs/auth-validation-results.md:388 (vid 0x2717,
    // pid 0x509b), creeperkafasi/redmi-buds-linux PROTOCOL.md:166 (`2717 509b`), read 2026-12-05
    #[test]
    fn the_six_play_ids_agree_with_both_second_sources() {
        assert_eq!(
            model_for(0x2717, 0x509b).map(|m| m.name),
            Some("Redmi Buds 6 Play")
        );
    }

    // Only the model seen on the wire by both second sources may change a setting.
    #[test]
    fn only_the_six_play_writes() {
        let writers: Vec<&str> = XIAOMI_MODELS
            .iter()
            .filter(|m| m.caps.writes)
            .map(|m| m.name)
            .collect();
        assert_eq!(writers, ["Redmi Buds 6 Play"]);
        let gestures: Vec<&str> = XIAOMI_MODELS
            .iter()
            .filter(|m| m.caps.gestures)
            .map(|m| m.name)
            .collect();
        assert_eq!(gestures, ["Redmi Buds 6 Play"]);
    }

    // derived-upstream: RedmiBuds3Pro.js, RedmiBuds5Pro.js, RedmiBuds6Play.js, RedmiBuds6Pro.js,
    // RedmiBuds8Lite.js, RedmiBuds8Pro.js (`noiseControl`, `eqPreset`, `lowLatencyMode`), c7d169b
    #[test]
    fn features_per_model() {
        let caps = |name: &str| by_name(name).map(|m| m.caps);
        assert_eq!(caps("Redmi Buds 3 Pro"), Some(CAPS_3_PRO));
        assert_eq!(caps("Redmi Buds 6 Pro"), caps("Redmi Buds 5 Pro"));
        assert_eq!(
            caps("Redmi Buds 6 Play").map(|c| (c.noise_control, c.eq_presets, c.low_latency)),
            Some((false, &[0x00, 0x06, 0x05, 0x01, 0x07][..], true))
        );
        assert_eq!(
            caps("Redmi Buds 8 Pro").map(|c| (c.low_latency, c.eq_presets)),
            Some((false, &[0x00, 0x06, 0x05, 0x01, 0x0A][..]))
        );
        let with_settings = XIAOMI_MODELS
            .iter()
            .filter(|m| m.caps.reads_settings())
            .count();
        assert_eq!(with_settings, 6);
    }

    // derived-doc: thetriu/OpenXia docs/auth-validation-results.md:267-276 and
    // creeperkafasi/redmi-buds-linux PROTOCOL.md:21-27 (the control channel is the `fd2d` service),
    // read 2026-12-05
    #[test]
    fn recognised_by_the_service() {
        let uuid = Uuid128::parse("0000fd2d-0000-1000-8000-00805f9b34fb");
        assert_eq!(uuid, Some(XIAOMI_UUID));
        let facts = |uuids| DeviceFacts {
            name: Some("Anything"),
            modalias: None,
            uuids,
        };
        assert!(is_xiaomi(&facts(&[XIAOMI_UUID])));
        assert!(!is_xiaomi(&facts(&[])));
    }
}
