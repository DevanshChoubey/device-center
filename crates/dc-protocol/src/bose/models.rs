// Ported from BudsLink (https://github.com/maniacx/BudsLink), boseBuds/boseBudsConfig.js,
// boseBuds/boseBudsDevice.js (isBoseBuds), boseBuds/deviceConfigs/*.js,
// commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Bose model table, capability flags and detection.

use dc_core::{DeviceClass, Part};

use crate::model::{BOSE_UUID, DeviceFacts, SPP_UUID};

/// A Bose model, in upstream list order (`boseBudsConfig.js:11-19`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BoseModelId {
    /// `QuietComfort` 35 (`400C`, `QC35.js`).
    Qc35,
    /// `QuietComfort` 35 II (`4020`, file `QC35SE.js`).
    Qc35Ii,
    /// `QuietComfort` Earbuds II (`4064`).
    QcEarbudsIi,
    /// `QuietComfort` Ultra Earbuds (2nd Gen) (`4062`).
    QcUltraEarbuds2,
    /// `QuietComfort` Ultra Headphones (2nd Gen) (`4082`).
    QcUltraHeadphones2,
    /// `QuietComfort` Ultra Earbuds (`4072`).
    QcUltraEarbuds,
    /// `QuietComfort` Ultra Headphones (`4066`).
    QcUltraHeadphones,
}

/// The raw ANR codes of a model (`anr`, `QC35.js:11-15`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnrValues {
    /// Code for off.
    pub off: u8,
    /// Code for low.
    pub low: u8,
    /// Code for high.
    pub high: u8,
}

/// The raw sidetone codes of a model (`sideTone`, `QC35SE.js:16-21`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SidetoneValues {
    /// Code for off.
    pub off: u8,
    /// Code for low.
    pub low: u8,
    /// Code for medium.
    pub mid: u8,
    /// Code for high.
    pub high: u8,
}

/// A named equalizer preset (client-side band sets, never sent as such).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EqPreset {
    /// `flat`.
    Flat,
    /// `bassBoost`.
    BassBoost,
    /// `bassReducer`.
    BassReducer,
    /// `trebleBoost`.
    TrebleBoost,
    /// `trebleReducer`.
    TrebleReducer,
}

/// The equalizer of a model (`eq`, `QCUltraEarbuds.js:11-22`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EqCaps {
    /// Number of bands (`eq.bands.length`).
    pub bands: u8,
    /// Gain range, plus or minus (`eq.range`).
    pub range: u8,
    /// Presets: band gains (bass, mid, treble).
    pub presets: &'static [(EqPreset, [i8; 3])],
}

/// A built-in audio mode (`audioModes.presets`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModePreset {
    /// Mode index (`index`).
    pub index: u8,
    /// Mode id (`id`).
    pub id: u8,
    /// Display name (`name`).
    pub name: &'static str,
}

/// The audio-mode capabilities of a model (`audioModes`).
///
/// `ancToggle`, `windToggle` and `autoNc` matter only to mode editing, which is not ported, so
/// they are not in the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioModeCaps {
    /// Built-in presets (`presets`).
    pub presets: &'static [ModePreset],
    /// Number of mode slots (`totalModes`).
    pub total_modes: u8,
    /// Highest noise-cancelling level (`nc.level`).
    pub cnc_max: u8,
    /// Level step (`nc.steps`).
    pub cnc_step: u8,
    /// Whether the noise-cancelling level is shown (`showNCInterface`).
    pub show_cnc: bool,
    /// Whether spatial audio is available (`spatialMode`).
    pub spatial: bool,
}

/// What a Bose model can do, as its upstream config enables it. A feature upstream comments out
/// is off here.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per upstream config switch; this is a capability table"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoseCaps {
    /// Legacy init and single-value battery (`legacy`).
    pub legacy: bool,
    /// ANR codes (`anr`).
    pub anr: Option<AnrValues>,
    /// Equalizer (`eq`).
    pub eq: Option<EqCaps>,
    /// Audio modes (`audioModes`).
    pub audio_modes: Option<AudioModeCaps>,
    /// Sidetone codes (`sideTone`).
    pub sidetone: Option<SidetoneValues>,
    /// Auto answer (`autoAnswer`).
    pub auto_answer: bool,
    /// Auto pause (`autoPause`).
    pub auto_pause: bool,
    /// Auto transparency (`autoTransparency`).
    pub auto_transparency: bool,
    /// Multipoint (`dualConnection`).
    pub dual_connection: bool,
    /// Voice prompts (`voicePrompt`).
    pub voice_prompt: bool,
    /// Auto-power-off choices in minutes (`automaticPowerOffTimer`).
    pub auto_power_off: Option<&'static [u8]>,
    /// Whether the config has button gestures (`gestureOptions`); recorded only, not ported.
    pub buttons: bool,
}

/// One Bose model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoseModel {
    /// Which model.
    pub id: BoseModelId,
    /// Display name (`name`).
    pub name: &'static str,
    /// Bluetooth product id (`id`, hex).
    pub product_id: u16,
    /// Headphones or earbuds (`type`).
    pub class: DeviceClass,
    /// Battery parts.
    pub parts: &'static [Part],
    /// Capabilities.
    pub caps: BoseCaps,
}

const SINGLE: &[Part] = &[Part::Single];
const BUDS: &[Part] = &[Part::Left, Part::Right, Part::Case];

const NONE: BoseCaps = BoseCaps {
    legacy: false,
    anr: None,
    eq: None,
    audio_modes: None,
    sidetone: None,
    auto_answer: false,
    auto_pause: false,
    auto_transparency: false,
    dual_connection: false,
    voice_prompt: false,
    auto_power_off: None,
    buttons: false,
};

const ANR: AnrValues = AnrValues {
    off: 0x00,
    low: 0x03,
    high: 0x01,
};
const SIDETONE: SidetoneValues = SidetoneValues {
    off: 0x00,
    low: 0x03,
    mid: 0x02,
    high: 0x01,
};
const AUTO_OFF: &[u8] = &[0, 5, 20, 40, 60, 180];

const EQ: EqCaps = EqCaps {
    bands: 3,
    range: 8,
    presets: &[
        (EqPreset::Flat, [0, 0, 0]),
        (EqPreset::BassBoost, [8, 0, 0]),
        (EqPreset::BassReducer, [-8, -2, 0]),
        (EqPreset::TrebleBoost, [0, 0, 6]),
        (EqPreset::TrebleReducer, [0, -2, -6]),
    ],
};

const MODES: AudioModeCaps = AudioModeCaps {
    presets: &[
        ModePreset {
            index: 0,
            id: 1,
            name: "Quiet",
        },
        ModePreset {
            index: 1,
            id: 2,
            name: "Aware",
        },
        ModePreset {
            index: 2,
            id: 34,
            name: "Immersion",
        },
    ],
    total_modes: 10,
    cnc_max: 10,
    cnc_step: 1,
    show_cnc: true,
    spatial: true,
};

/// The seven upstream models, in upstream order (`boseBudsConfig.js:11-19`). Four have every
/// setting commented out upstream and so read battery, charging, in-ear and firmware only.
pub static BOSE_MODELS: [BoseModel; 7] = [
    BoseModel {
        id: BoseModelId::Qc35,
        name: "QuietComfort 35",
        product_id: 0x400C,
        class: DeviceClass::Headphones,
        parts: SINGLE,
        caps: BoseCaps {
            legacy: true,
            anr: Some(ANR),
            dual_connection: true,
            voice_prompt: true,
            auto_power_off: Some(AUTO_OFF),
            ..NONE
        },
    },
    BoseModel {
        id: BoseModelId::Qc35Ii,
        name: "QuietComfort 35 II",
        product_id: 0x4020,
        class: DeviceClass::Headphones,
        parts: SINGLE,
        caps: BoseCaps {
            legacy: true,
            anr: Some(ANR),
            sidetone: Some(SIDETONE),
            dual_connection: true,
            voice_prompt: true,
            auto_power_off: Some(AUTO_OFF),
            buttons: true,
            ..NONE
        },
    },
    BoseModel {
        id: BoseModelId::QcEarbudsIi,
        name: "QuietComfort Earbuds II",
        product_id: 0x4064,
        class: DeviceClass::Earbuds,
        parts: BUDS,
        caps: NONE,
    },
    BoseModel {
        id: BoseModelId::QcUltraEarbuds2,
        name: "QuietComfort Ultra Earbuds (2nd Gen)",
        product_id: 0x4062,
        class: DeviceClass::Earbuds,
        parts: BUDS,
        caps: NONE,
    },
    BoseModel {
        id: BoseModelId::QcUltraHeadphones2,
        name: "QuietComfort Ultra Headphones (2nd Gen)",
        product_id: 0x4082,
        class: DeviceClass::Headphones,
        parts: SINGLE,
        caps: NONE,
    },
    BoseModel {
        id: BoseModelId::QcUltraEarbuds,
        name: "QuietComfort Ultra Earbuds",
        product_id: 0x4072,
        class: DeviceClass::Earbuds,
        parts: BUDS,
        caps: BoseCaps {
            eq: Some(EQ),
            audio_modes: Some(MODES),
            sidetone: Some(SIDETONE),
            auto_answer: true,
            auto_pause: true,
            auto_transparency: true,
            dual_connection: true,
            voice_prompt: true,
            buttons: true,
            ..NONE
        },
    },
    BoseModel {
        id: BoseModelId::QcUltraHeadphones,
        name: "QuietComfort Ultra Headphones",
        product_id: 0x4066,
        class: DeviceClass::Headphones,
        parts: SINGLE,
        caps: NONE,
    },
];

/// The model with this id.
#[must_use]
pub fn model_by_id(id: BoseModelId) -> &'static BoseModel {
    // The table lists every id once, in `BoseModelId` order, and a test checks it.
    match id {
        BoseModelId::Qc35 => &BOSE_MODELS[0],
        BoseModelId::Qc35Ii => &BOSE_MODELS[1],
        BoseModelId::QcEarbudsIi => &BOSE_MODELS[2],
        BoseModelId::QcUltraEarbuds2 => &BOSE_MODELS[3],
        BoseModelId::QcUltraHeadphones2 => &BOSE_MODELS[4],
        BoseModelId::QcUltraEarbuds => &BOSE_MODELS[5],
        BoseModelId::QcUltraHeadphones => &BOSE_MODELS[6],
    }
}

/// What detection decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoseMatch {
    /// A known Bose model.
    Model(&'static BoseModel),
    /// Bose UUIDs but no modalias yet (upstream `'pending'`): check again later.
    NeedsModalias,
}

/// Decides whether a device is a Bose model (`isBoseBuds`, `boseBudsDevice.js:21-44`).
///
/// Needs both the Bose and the serial-port UUID. A missing or empty modalias is
/// [`BoseMatch::NeedsModalias`]. Otherwise the first `v009Ep` (case-sensitive) followed by four
/// hex digits and a `d` picks the model by product id.
#[must_use]
pub fn match_bose(facts: &DeviceFacts<'_>) -> Option<BoseMatch> {
    if !facts.uuids.contains(&BOSE_UUID) || !facts.uuids.contains(&SPP_UUID) {
        return None;
    }
    let modalias = match facts.modalias {
        None | Some("") => return Some(BoseMatch::NeedsModalias),
        Some(m) => m,
    };
    let product = product_id(modalias)?;
    BOSE_MODELS
        .iter()
        .find(|m| m.product_id == product)
        .map(BoseMatch::Model)
}

const VENDOR: &str = "v009Ep";

fn product_id(modalias: &str) -> Option<u16> {
    let mut rest = modalias;
    while let Some(at) = rest.find(VENDOR) {
        let after = rest.get(at.saturating_add(VENDOR.len())..)?;
        let digits = after.get(..4)?;
        let tail = after.get(4..)?;
        if digits.bytes().all(|b| b.is_ascii_hexdigit()) && tail.starts_with('d') {
            return u16::from_str_radix(digits, 16).ok();
        }
        // Upstream's regex finds the first full match; keep scanning past a partial one.
        rest = after;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Uuid128;

    fn facts<'a>(uuids: &'a [Uuid128], modalias: Option<&'a str>) -> DeviceFacts<'a> {
        DeviceFacts {
            name: Some("Pocket Buds"),
            modalias,
            uuids,
        }
    }

    const BOTH: [Uuid128; 2] = [BOSE_UUID, SPP_UUID];

    fn detect(modalias: &str) -> Option<BoseMatch> {
        match_bose(&facts(&BOTH, Some(modalias)))
    }

    fn model_of(m: Option<BoseMatch>) -> Option<BoseModelId> {
        match m {
            Some(BoseMatch::Model(m)) => Some(m.id),
            Some(BoseMatch::NeedsModalias) | None => None,
        }
    }

    // derived-upstream: boseBudsConfig.js BoseBudsModelList (:11-19) and deviceConfigs/*.js
    // (name, id, type, battery flags, the keys not commented out), c7d169b. Hand-read.
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one row per model of the upstream table"
    )]
    fn every_model_matches_upstream_config() {
        use BoseModelId as M;
        let b = DeviceClass::Earbuds;
        let h = DeviceClass::Headphones;
        // (id, name, product, class, parts, legacy, anr, eq, modes, sidetone, answer, pause,
        //  transparency, multipoint, voice, auto_off, buttons)
        #[allow(clippy::type_complexity, reason = "one readable table row per model")]
        let rows: [(M, &str, u16, DeviceClass, &[Part], [bool; 12]); 7] = [
            (
                M::Qc35,
                "QuietComfort 35",
                0x400C,
                h,
                SINGLE,
                [
                    true, true, false, false, false, false, false, false, true, true, true, false,
                ],
            ),
            (
                M::Qc35Ii,
                "QuietComfort 35 II",
                0x4020,
                h,
                SINGLE,
                [
                    true, true, false, false, true, false, false, false, true, true, true, true,
                ],
            ),
            (
                M::QcEarbudsIi,
                "QuietComfort Earbuds II",
                0x4064,
                b,
                BUDS,
                [false; 12],
            ),
            (
                M::QcUltraEarbuds2,
                "QuietComfort Ultra Earbuds (2nd Gen)",
                0x4062,
                b,
                BUDS,
                [false; 12],
            ),
            (
                M::QcUltraHeadphones2,
                "QuietComfort Ultra Headphones (2nd Gen)",
                0x4082,
                h,
                SINGLE,
                [false; 12],
            ),
            (
                M::QcUltraEarbuds,
                "QuietComfort Ultra Earbuds",
                0x4072,
                b,
                BUDS,
                [
                    false, false, true, true, true, true, true, true, true, true, false, true,
                ],
            ),
            (
                M::QcUltraHeadphones,
                "QuietComfort Ultra Headphones",
                0x4066,
                h,
                SINGLE,
                [false; 12],
            ),
        ];
        for (i, (id, name, product, class, parts, flags)) in rows.iter().enumerate() {
            let m = &BOSE_MODELS[i];
            assert_eq!(m.id, *id);
            assert_eq!(model_by_id(*id).id, *id);
            assert_eq!(m.name, *name);
            assert_eq!(m.product_id, *product);
            assert_eq!(m.class, *class);
            assert_eq!(m.parts, *parts);
            let c = &m.caps;
            let got = [
                c.legacy,
                c.anr.is_some(),
                c.eq.is_some(),
                c.audio_modes.is_some(),
                c.sidetone.is_some(),
                c.auto_answer,
                c.auto_pause,
                c.auto_transparency,
                c.dual_connection,
                c.voice_prompt,
                c.auto_power_off.is_some(),
                c.buttons,
            ];
            assert_eq!(&got, flags, "{name}");
        }
    }

    // derived-upstream: deviceConfigs/QCUltraEarbuds.js (:11-22 eq, :24-88 audioModes,
    // :90-95 sideTone), c7d169b.
    #[test]
    fn qc_ultra_earbuds_caps_are_translated() {
        let c = model_by_id(BoseModelId::QcUltraEarbuds).caps;
        let eq = c.eq.expect("eq");
        assert_eq!((eq.bands, eq.range), (3, 8));
        assert_eq!(
            eq.presets,
            &[
                (EqPreset::Flat, [0, 0, 0]),
                (EqPreset::BassBoost, [8, 0, 0]),
                (EqPreset::BassReducer, [-8, -2, 0]),
                (EqPreset::TrebleBoost, [0, 0, 6]),
                (EqPreset::TrebleReducer, [0, -2, -6]),
            ]
        );
        let m = c.audio_modes.expect("modes");
        let got: Vec<_> = m.presets.iter().map(|p| (p.index, p.id, p.name)).collect();
        assert_eq!(
            got,
            [(0, 1, "Quiet"), (1, 2, "Aware"), (2, 34, "Immersion")]
        );
        assert_eq!((m.total_modes, m.cnc_max, m.cnc_step), (10, 10, 1));
        assert!(m.show_cnc && m.spatial);
        let s = c.sidetone.expect("sidetone");
        assert_eq!((s.off, s.low, s.mid, s.high), (0, 3, 2, 1));
        assert!(c.anr.is_none() && c.auto_power_off.is_none());
    }

    // derived-upstream: deviceConfigs/QC35.js (:11-15 anr, :20 automaticPowerOffTimer),
    // QC35SE.js (:10-14 anr, :16-21 sideTone, :23 automaticPowerOffTimer), c7d169b.
    #[test]
    fn qc35_family_caps_are_translated() {
        for id in [BoseModelId::Qc35, BoseModelId::Qc35Ii] {
            let c = model_by_id(id).caps;
            let a = c.anr.expect("anr");
            assert_eq!((a.off, a.low, a.high), (0, 3, 1));
            assert_eq!(c.auto_power_off, Some(&[0u8, 5, 20, 40, 60, 180][..]));
        }
        assert!(model_by_id(BoseModelId::Qc35).caps.sidetone.is_none());
        assert!(model_by_id(BoseModelId::Qc35Ii).caps.sidetone.is_some());
    }

    // derived-upstream: boseBudsDevice.js isBoseBuds (:21-44), regex :34, c7d169b.
    #[test]
    fn modalias_picks_the_model() {
        assert_eq!(
            model_of(detect("bluetooth:v009Ep4072d0100")),
            Some(BoseModelId::QcUltraEarbuds)
        );
        assert_eq!(
            model_of(detect("bluetooth:v009Ep400cd0001")),
            Some(BoseModelId::Qc35)
        );
    }

    // derived-upstream: boseBudsDevice.js:34 regex `/v009Ep([0-9A-Fa-f]{4})d/`, c7d169b.
    #[test]
    fn modalias_needs_the_d() {
        assert_eq!(detect("bluetooth:v009Ep4072"), None);
    }

    // derived-upstream: boseBudsDevice.js:34 (the regex has no `i` flag), c7d169b.
    #[test]
    fn vendor_literal_is_case_sensitive() {
        assert_eq!(detect("bluetooth:V009EP4072D0100"), None);
    }

    // derived-upstream: boseBudsDevice.js:34, c7d169b (another vendor id does not match).
    #[test]
    fn other_vendor_is_none() {
        assert_eq!(detect("bluetooth:v054Cp4072d0100"), None);
    }

    // derived-upstream: boseBudsDevice.js:40-41 (id must be in the list), c7d169b.
    #[test]
    fn unknown_product_is_none() {
        assert_eq!(detect("bluetooth:v009Ep9999d0100"), None);
    }

    // derived-upstream: boseBudsDevice.js:28-32 (`pending` for no modalias), c7d169b.
    #[test]
    fn missing_modalias_needs_modalias() {
        for m in [None, Some("")] {
            assert_eq!(match_bose(&facts(&BOTH, m)), Some(BoseMatch::NeedsModalias));
        }
    }

    // derived-upstream: boseBudsDevice.js:25-26, c7d169b.
    #[test]
    fn needs_both_uuids() {
        let m = Some("bluetooth:v009Ep4072d0100");
        assert_eq!(match_bose(&facts(&[BOSE_UUID], m)), None);
        assert_eq!(match_bose(&facts(&[SPP_UUID], m)), None);
    }

    // derived-upstream: boseBudsDevice.js:20 BoseBudsUUID, c7d169b.
    #[test]
    fn bose_uuid_parses() {
        assert_eq!(
            Uuid128::parse("00000000-deca-fade-deca-deafdecacaff"),
            Some(BOSE_UUID)
        );
    }
}
