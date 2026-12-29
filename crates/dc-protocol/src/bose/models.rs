// Ported from BudsLink (https://github.com/maniacx/BudsLink), boseBuds/boseBudsConfig.js,
// boseBuds/boseBudsDevice.js (isBoseBuds), boseBuds/deviceConfigs/*.js,
// commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Bose model table, capability flags and detection.
//!
//! The first seven rows are `BudsLink`'s models, in its order. The others, and the settings of the
//! four models `BudsLink` lists without any, come from the sources named in `docs/bose-id-audit.md`
//! ("Models"), which also says what is only read on each. What the wire guard turns off is in
//! [`super::guard::OFF`], not here.

use dc_core::{DeviceClass, Part};

use crate::model::{BOSE_UUID, DeviceFacts, SPP_UUID, Uuid128};

/// A Bose model: the upstream ones in upstream list order (`boseBudsConfig.js:11-19`), then ours.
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
    /// Noise Cancelling Headphones 700 (`4024`).
    Nc700,
    /// `QuietComfort` 45 (`4039`).
    Qc45,
    /// `QuietComfort` Headphones (`4075`).
    QcHeadphones,
    /// `QuietComfort` Headphones (2nd Gen) (`4083`).
    QcHeadphones2,
    /// `QuietComfort` Earbuds of 2020 (`402F`).
    QcEarbuds,
    /// Sport Earbuds (`402D`).
    SportEarbuds,
    /// Ultra Open Earbuds (`4068`).
    UltraOpen,
    /// Sport Open Earbuds (`403A`).
    SportOpen,
    /// Ultra Open Earbuds (2nd Gen) (`4089`).
    UltraOpen2,
    /// Sport Open Earbuds of 2025 (`4097`).
    SportOpen2,
    /// `SoundSport` (`4012`). Recognised only.
    SoundSport,
    /// `SoundSport` Pulse (`4013`). Recognised only.
    SoundSportPulse,
    /// `QuietControl` 30 (`4014`). Recognised only.
    QuietControl30,
    /// `SoundSport` Free (`4018`). Recognised only.
    SoundSportFree,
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
    /// The init packet is sent although the battery is not the legacy one (`QuietComfort` 45).
    pub init: bool,
    /// The highest noise-cancelling level of a model without audio modes (ours, no upstream key).
    /// A model with modes has it in [`AudioModeCaps`]; ask [`BoseCaps::cnc`].
    pub cnc_without_modes: Option<u8>,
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

/// The noise-cancelling levels of a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CncRange {
    /// Highest level.
    pub max: u8,
    /// Level step.
    pub step: u8,
}

impl BoseCaps {
    /// The noise-cancelling levels, if the model reports one we show.
    #[must_use]
    pub fn cnc(&self) -> Option<CncRange> {
        self.audio_modes
            .filter(|m| m.show_cnc)
            .map(|m| CncRange {
                max: m.cnc_max,
                step: m.cnc_step,
            })
            .or_else(|| self.cnc_without_modes.map(|max| CncRange { max, step: 1 }))
    }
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

impl BoseModel {
    /// The serial service the control channel is on. The `QuietComfort` Earbuds of 2020 list no
    /// standard serial port, only Bose's own service (`docs/bose-id-audit.md`).
    #[must_use]
    pub fn service(&self) -> Uuid128 {
        if self.id == BoseModelId::QcEarbuds {
            BOSE_UUID
        } else {
            SPP_UUID
        }
    }
}

const SINGLE: &[Part] = &[Part::Single];
const BUDS: &[Part] = &[Part::Left, Part::Right, Part::Case];

const NONE: BoseCaps = BoseCaps {
    legacy: false,
    init: false,
    cnc_without_modes: None,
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

/// The equalizer of the models that report gains of -10 to 10 (the range each device reports is
/// checked too). The presets are upstream's.
const EQ_10: EqCaps = EqCaps { range: 10, ..EQ };

const QUIET: ModePreset = ModePreset {
    index: 0,
    id: 1,
    name: "Quiet",
};
const AWARE: ModePreset = ModePreset {
    index: 1,
    id: 2,
    name: "Aware",
};
const IMMERSION: ModePreset = ModePreset {
    index: 2,
    id: 34,
    name: "Immersion",
};
const CINEMA: ModePreset = ModePreset {
    index: 3,
    id: 36,
    name: "Cinema",
};

/// Quiet, Aware and two slots of the user's own.
const MODES_4: AudioModeCaps = AudioModeCaps {
    presets: &[QUIET, AWARE],
    total_modes: 4,
    spatial: false,
    ..MODES
};

/// The second generation of the `QuietComfort` Headphones: the three modes two owners switched to; the
/// noise cancelling level cannot be read, and the user's own modes are not offered.
const MODES_QC_2: AudioModeCaps = AudioModeCaps {
    presets: &[QUIET, AWARE, IMMERSION],
    total_modes: 11,
    show_cnc: false,
    spatial: false,
    ..MODES
};

/// The second Ultra generation: four presets, seven slots, and no spatial audio switch of its own.
const MODES_ULTRA_2: AudioModeCaps = AudioModeCaps {
    presets: &[QUIET, AWARE, IMMERSION, CINEMA],
    total_modes: 11,
    spatial: false,
    ..MODES
};

/// Open earbuds: two modes whose names no source gives, and no noise cancelling.
const MODES_OPEN: AudioModeCaps = AudioModeCaps {
    presets: &[],
    total_modes: 2,
    show_cnc: false,
    spatial: false,
    ..MODES
};

/// What both second-generation Ultra models report.
const ULTRA_2: BoseCaps = BoseCaps {
    eq: Some(EQ_10),
    audio_modes: Some(MODES_ULTRA_2),
    sidetone: Some(SIDETONE),
    auto_answer: true,
    auto_pause: true,
    dual_connection: true,
    voice_prompt: true,
    ..NONE
};

/// Every model: the seven upstream ones in upstream order (`boseBudsConfig.js:11-19`), then ours.
pub static BOSE_MODELS: [BoseModel; 21] = [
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
        caps: BoseCaps {
            eq: Some(EQ_10),
            audio_modes: Some(MODES_4),
            sidetone: Some(SIDETONE),
            auto_answer: true,
            auto_pause: true,
            auto_transparency: true,
            dual_connection: true,
            voice_prompt: true,
            ..NONE
        },
    },
    BoseModel {
        id: BoseModelId::QcUltraEarbuds2,
        name: "QuietComfort Ultra Earbuds (2nd Gen)",
        product_id: 0x4062,
        class: DeviceClass::Earbuds,
        parts: BUDS,
        caps: ULTRA_2,
    },
    BoseModel {
        id: BoseModelId::QcUltraHeadphones2,
        name: "QuietComfort Ultra Headphones (2nd Gen)",
        product_id: 0x4082,
        class: DeviceClass::Headphones,
        parts: SINGLE,
        caps: ULTRA_2,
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
        caps: BoseCaps {
            eq: Some(EQ_10),
            audio_modes: Some(MODES),
            sidetone: Some(SIDETONE),
            auto_answer: true,
            auto_pause: true,
            dual_connection: true,
            voice_prompt: true,
            // Read 2026-12-25: airvzxf/audiovek e8ec809 `docs/protocol.md` L440-452 (its own: 5, 20, 40, 180 and
            // never) and the vendor's list (earshot 2da98aa `docs/bose-models.md` L307).
            auto_power_off: Some(AUTO_OFF),
            ..NONE
        },
    },
    BoseModel {
        id: BoseModelId::Nc700,
        name: "Noise Cancelling Headphones 700",
        product_id: 0x4024,
        class: DeviceClass::Headphones,
        parts: SINGLE,
        caps: BoseCaps {
            cnc_without_modes: Some(10),
            eq: Some(EQ_10),
            sidetone: Some(SIDETONE),
            dual_connection: true,
            auto_power_off: Some(AUTO_OFF),
            ..NONE
        },
    },
    BoseModel {
        id: BoseModelId::Qc45,
        name: "QuietComfort 45",
        product_id: 0x4039,
        class: DeviceClass::Headphones,
        parts: SINGLE,
        caps: BoseCaps {
            init: true,
            eq: Some(EQ_10),
            audio_modes: Some(MODES_4),
            sidetone: Some(SIDETONE),
            dual_connection: true,
            voice_prompt: true,
            ..NONE
        },
    },
    BoseModel {
        id: BoseModelId::QcHeadphones,
        name: "QuietComfort Headphones",
        product_id: 0x4075,
        class: DeviceClass::Headphones,
        parts: SINGLE,
        caps: BoseCaps {
            eq: Some(EQ_10),
            audio_modes: Some(MODES_4),
            sidetone: Some(SIDETONE),
            dual_connection: true,
            voice_prompt: true,
            auto_power_off: Some(AUTO_OFF),
            ..NONE
        },
    },
    BoseModel {
        id: BoseModelId::QcHeadphones2,
        name: "QuietComfort Headphones (2nd Gen)",
        product_id: 0x4083,
        class: DeviceClass::Headphones,
        parts: SINGLE,
        // Read 2026-12-25: airvzxf/audiovek e8ec809 `docs/protocol.md` L1860-1870 (firmware 10.12.14) and
        // aaronsb/bosectl pull request 37 (another owner's, firmware 8.3.0; `catalog.py` L52, 67386bf). Its
        // multipoint and voice prompt changes are ignored. audiovek changed its equalizer and self voice, and since
        // 2026-12-28 the vendor's app is their source (`guard::RESTS_ON`).
        caps: BoseCaps {
            eq: Some(EQ_10),
            sidetone: Some(SIDETONE),
            audio_modes: Some(MODES_QC_2),
            ..NONE
        },
    },
    BoseModel {
        id: BoseModelId::QcEarbuds,
        name: "QuietComfort Earbuds",
        product_id: 0x402F,
        class: DeviceClass::Earbuds,
        parts: BUDS,
        caps: BoseCaps {
            eq: Some(EQ_10),
            audio_modes: Some(MODES_4),
            sidetone: Some(SIDETONE),
            dual_connection: true,
            voice_prompt: true,
            ..NONE
        },
    },
    BoseModel {
        id: BoseModelId::SportEarbuds,
        name: "Sport Earbuds",
        product_id: 0x402D,
        class: DeviceClass::Earbuds,
        parts: BUDS,
        caps: BoseCaps {
            eq: Some(EQ_10),
            dual_connection: true,
            voice_prompt: true,
            ..NONE
        },
    },
    BoseModel {
        id: BoseModelId::UltraOpen,
        name: "Ultra Open Earbuds",
        product_id: 0x4068,
        class: DeviceClass::Earbuds,
        parts: BUDS,
        caps: BoseCaps {
            eq: Some(EQ_10),
            audio_modes: Some(MODES_OPEN),
            dual_connection: true,
            voice_prompt: true,
            ..NONE
        },
    },
    BoseModel {
        id: BoseModelId::SportOpen,
        name: "Sport Open Earbuds",
        product_id: 0x403A,
        class: DeviceClass::Earbuds,
        parts: BUDS,
        caps: NONE,
    },
    BoseModel {
        id: BoseModelId::UltraOpen2,
        name: "Ultra Open Earbuds (2nd Gen)",
        product_id: 0x4089,
        class: DeviceClass::Earbuds,
        parts: BUDS,
        caps: NONE,
    },
    BoseModel {
        id: BoseModelId::SportOpen2,
        name: "Sport Open Earbuds (2025)",
        product_id: 0x4097,
        class: DeviceClass::Earbuds,
        parts: BUDS,
        caps: NONE,
    },
    BoseModel {
        id: BoseModelId::SoundSport,
        name: "SoundSport",
        product_id: 0x4012,
        class: DeviceClass::Earbuds,
        parts: SINGLE,
        caps: NONE,
    },
    BoseModel {
        id: BoseModelId::SoundSportPulse,
        name: "SoundSport Pulse",
        product_id: 0x4013,
        class: DeviceClass::Earbuds,
        parts: SINGLE,
        caps: NONE,
    },
    BoseModel {
        id: BoseModelId::QuietControl30,
        name: "QuietControl 30",
        product_id: 0x4014,
        class: DeviceClass::Earbuds,
        parts: SINGLE,
        caps: NONE,
    },
    BoseModel {
        id: BoseModelId::SoundSportFree,
        name: "SoundSport Free",
        product_id: 0x4018,
        class: DeviceClass::Earbuds,
        parts: BUDS,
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
        BoseModelId::Nc700 => &BOSE_MODELS[7],
        BoseModelId::Qc45 => &BOSE_MODELS[8],
        BoseModelId::QcHeadphones => &BOSE_MODELS[9],
        BoseModelId::QcHeadphones2 => &BOSE_MODELS[10],
        BoseModelId::QcEarbuds => &BOSE_MODELS[11],
        BoseModelId::SportEarbuds => &BOSE_MODELS[12],
        BoseModelId::UltraOpen => &BOSE_MODELS[13],
        BoseModelId::SportOpen => &BOSE_MODELS[14],
        BoseModelId::UltraOpen2 => &BOSE_MODELS[15],
        BoseModelId::SportOpen2 => &BOSE_MODELS[16],
        BoseModelId::SoundSport => &BOSE_MODELS[17],
        BoseModelId::SoundSportPulse => &BOSE_MODELS[18],
        BoseModelId::QuietControl30 => &BOSE_MODELS[19],
        BoseModelId::SoundSportFree => &BOSE_MODELS[20],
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
/// Needs both the Bose and the serial-port UUID (ours: only the Bose one for a model that has no
/// serial port, see [`BoseModel::service`]). A missing or empty modalias is
/// [`BoseMatch::NeedsModalias`]. Otherwise the first `v009Ep` (case-sensitive) followed by four
/// hex digits and a `d` picks the model by product id.
#[must_use]
pub fn match_bose(facts: &DeviceFacts<'_>) -> Option<BoseMatch> {
    if !facts.uuids.contains(&BOSE_UUID) {
        return None;
    }
    let serial_port = facts.uuids.contains(&SPP_UUID);
    let modalias = match facts.modalias {
        None | Some("") => return serial_port.then_some(BoseMatch::NeedsModalias),
        Some(m) => m,
    };
    let product = product_id(modalias)?;
    BOSE_MODELS
        .iter()
        .find(|m| m.product_id == product)
        .filter(|m| serial_port || m.service() == BOSE_UUID)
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
    // The flags of the four models upstream lists without settings are observed on real devices:
    // 4064 and 4066 by bose-rfcomm (docs/PROTOCOL.md, the tables at :222-299, :427-447 and
    // :1422-1445, bb97860), 4062 and 4082 by bosectl (NOTES.md :24-52 and :515-540, 67386bf) and
    // the 4082 report of PairFree (data/bose/reports/4082_10.12.14_usb.txt, 0ebba78); read 2026-12-21.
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
                [
                    false, false, true, true, true, true, true, true, true, true, false, false,
                ],
            ),
            (
                M::QcUltraEarbuds2,
                "QuietComfort Ultra Earbuds (2nd Gen)",
                0x4062,
                b,
                BUDS,
                [
                    false, false, true, true, true, true, true, false, true, true, false, false,
                ],
            ),
            (
                M::QcUltraHeadphones2,
                "QuietComfort Ultra Headphones (2nd Gen)",
                0x4082,
                h,
                SINGLE,
                [
                    false, false, true, true, true, true, true, false, true, true, false, false,
                ],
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
                [
                    false, false, true, true, true, true, true, false, true, true, true, false,
                ],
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

    // derived-doc: the product ids and names of the vendor's app 13.3.4 (bose-rfcomm docs/BMAP.md
    // :82-174, bb97860, and PairFree data/bose/devices.json, 0ebba78), read 2026-12-21. Typed out.
    #[test]
    fn the_models_upstream_lacks_are_picked_by_product_id() {
        use BoseModelId as M;
        for (product, id, name) in [
            ("4024", M::Nc700, "Noise Cancelling Headphones 700"),
            ("4039", M::Qc45, "QuietComfort 45"),
            ("4075", M::QcHeadphones, "QuietComfort Headphones"),
            (
                "4083",
                M::QcHeadphones2,
                "QuietComfort Headphones (2nd Gen)",
            ),
            ("402F", M::QcEarbuds, "QuietComfort Earbuds"),
            ("402D", M::SportEarbuds, "Sport Earbuds"),
            ("4068", M::UltraOpen, "Ultra Open Earbuds"),
            ("403A", M::SportOpen, "Sport Open Earbuds"),
            ("4089", M::UltraOpen2, "Ultra Open Earbuds (2nd Gen)"),
            ("4097", M::SportOpen2, "Sport Open Earbuds (2025)"),
            ("4012", M::SoundSport, "SoundSport"),
            ("4013", M::SoundSportPulse, "SoundSport Pulse"),
            ("4014", M::QuietControl30, "QuietControl 30"),
            ("4018", M::SoundSportFree, "SoundSport Free"),
        ] {
            assert_eq!(
                model_of(detect(&format!("bluetooth:v009Ep{product}d0100"))),
                Some(id)
            );
            assert_eq!((model_by_id(id).id, model_by_id(id).name), (id, name));
        }
        for (i, m) in BOSE_MODELS.iter().enumerate() {
            let rest = &BOSE_MODELS[i + 1..];
            assert!(
                rest.iter()
                    .all(|o| o.product_id != m.product_id && o.name != m.name)
            );
        }
    }

    // derived-doc: PairFree docs/bose/PROTOCOL.md :23 (0ebba78) and bosectl NOTES.md (67386bf): the
    // QuietComfort Earbuds list no standard serial port. Every other model still needs both.
    #[test]
    fn only_the_earbuds_without_a_serial_port_match_on_the_bose_service_alone() {
        for m in &BOSE_MODELS {
            let modalias = format!("bluetooth:v009Ep{:04X}d0100", m.product_id);
            let found = match_bose(&facts(&[BOSE_UUID], Some(&modalias)));
            assert_eq!(
                found.is_some(),
                m.id == BoseModelId::QcEarbuds,
                "{}",
                m.name
            );
            let service = if found.is_some() { BOSE_UUID } else { SPP_UUID };
            assert_eq!(m.service(), service, "{}", m.name);
        }
        assert_eq!(match_bose(&facts(&[BOSE_UUID], None)), None);
    }

    // observed: the mode tables of a QuietComfort Ultra Headphones 2 (PairFree
    // 4082_10.12.14_usb.txt: indices 0 to 10, prompt ids 1, 2, 22 and 24 hex, 0ebba78) and of a
    // QuietComfort 45 (bosectl docs/quietcomfort-45-duran.md: Quiet, Aware and two empty slots,
    // 67386bf); read 2026-12-21.
    #[test]
    fn mode_tables_of_the_newer_models() {
        let table = |id: BoseModelId| {
            let m = model_by_id(id).caps.audio_modes.expect("modes");
            let presets: Vec<_> = m.presets.iter().map(|p| (p.index, p.id, p.name)).collect();
            (presets, m.total_modes, m.spatial)
        };
        let four = vec![
            (0, 0x01, "Quiet"),
            (1, 0x02, "Aware"),
            (2, 0x22, "Immersion"),
            (3, 0x24, "Cinema"),
        ];
        let two = four[..2].to_vec();
        for id in [
            BoseModelId::QcUltraHeadphones2,
            BoseModelId::QcUltraEarbuds2,
        ] {
            assert_eq!(table(id), (four.clone(), 11, false));
        }
        for id in [
            BoseModelId::Qc45,
            BoseModelId::QcHeadphones,
            BoseModelId::QcEarbuds,
            BoseModelId::QcEarbudsIi,
        ] {
            assert_eq!(table(id), (two.clone(), 4, false));
        }
        assert_eq!(table(BoseModelId::UltraOpen), (vec![], 2, false));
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
