// Ported from BudsLink (https://github.com/maniacx/BudsLink), nothingBuds/nothingBudsConfig.js
// (NothingBudsModelList :26-49, BatteryType :180-185), nothingBuds/nothingBudsDevice.js
// (NothingBudsUUID :16, isNothingBuds :17-21), nothingBuds/nothingBudsSocket.js
// (_getModelByName :335-356) and nothingBuds/deviceConfigs/*.js, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Nothing and CMF model table: what each model reports and offers, as data (rule A10).
//!
//! One entry per model id upstream lists (22 ids, 19 names), in upstream's list order, which is
//! also the order the name fallback tries them in.

use std::sync::OnceLock;

use crate::model::Uuid128;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod upstream_rows;

/// The vendor RFCOMM service every Nothing and CMF device offers
/// (`nothingBudsDevice.js:16`, `aeac4a03-dff5-498f-843a-34487cf133eb`).
pub const NOTHING_UUID: Uuid128 = Uuid128([
    0xae, 0xac, 0x4a, 0x03, 0xdf, 0xf5, 0x49, 0x8f, 0x84, 0x3a, 0x34, 0x48, 0x7c, 0xf1, 0x33, 0xeb,
]);

/// Whether a device's advertised service UUIDs include the Nothing vendor service
/// (`isNothingBuds`, `nothingBudsDevice.js:17-21`).
#[must_use]
pub fn is_nothing(uuids: &[Uuid128]) -> bool {
    uuids.contains(&NOTHING_UUID)
}

/// Which battery parts a model reports (`batteryLR` + `batteryCase`, or `batterySingle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatteryLayout {
    /// Left bud, right bud and case.
    Buds,
    /// One battery (headphones, neckband).
    Single,
}

/// A noise control mode a model can be in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NoiseMode {
    /// Noise control off.
    Off,
    /// Transparency (ambient sound).
    Transparency,
    /// Noise cancelling with no levels (`noiseCancellation.byte`).
    NoiseCancelling,
    /// Noise cancelling, low level.
    AncLow,
    /// Noise cancelling, mid level.
    AncMid,
    /// Noise cancelling, high level.
    AncHigh,
    /// Adaptive noise cancelling.
    AncAdaptive,
}

/// A model's noise control bytes: raw byte and the mode it means on this model. Empty means the
/// model has no noise control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoiseTable(pub &'static [(u8, NoiseMode)]);

impl NoiseTable {
    /// The mode a raw byte means on this model, or `None` when the table does not list it.
    #[must_use]
    pub fn mode(&self, raw: u8) -> Option<NoiseMode> {
        self.0.iter().find(|(r, _)| *r == raw).map(|(_, m)| *m)
    }

    /// The raw byte of a mode on this model, or `None` when the model does not have the mode.
    #[must_use]
    pub fn raw(&self, mode: NoiseMode) -> Option<u8> {
        self.0.iter().find(|(_, m)| *m == mode).map(|(r, _)| *r)
    }

    /// Whether the model has no noise control at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// An equalizer preset a model can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EqPreset {
    /// Balanced.
    Balanced,
    /// Voice.
    Voice,
    /// More treble.
    MoreTreble,
    /// More bass.
    MoreBass,
    /// Custom curve (its bands are not read or written, see the plan).
    Custom,
    /// Advanced (offered by upstream's UI; the device sets it itself).
    Advanced,
    /// Dirac.
    Dirac,
    /// Pop.
    Pop,
    /// Rock.
    Rock,
    /// Electronic.
    Electronic,
    /// Enhance vocals.
    EnhanceVocals,
    /// Classical.
    Classical,
}

/// A model's equalizer bytes: raw byte and the preset it means. Empty means no equalizer preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EqTable(pub &'static [(u8, EqPreset)]);

impl EqTable {
    /// The preset a raw byte means on this model, or `None` when the table does not list it.
    #[must_use]
    pub fn mode(&self, raw: u8) -> Option<EqPreset> {
        self.0.iter().find(|(r, _)| *r == raw).map(|(_, p)| *p)
    }

    /// The raw byte of a preset on this model, or `None` when the model does not have it.
    #[must_use]
    pub fn raw(&self, preset: EqPreset) -> Option<u8> {
        self.0.iter().find(|(_, p)| *p == preset).map(|(r, _)| *r)
    }
}

/// What a model has: one field per upstream flag the socket uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per upstream capability, kept as upstream names them"
)]
pub struct NothingCaps {
    /// `eqListeningModeType`: the model reads and writes its preset through the listening-mode
    /// messages (0x4050, 0xF01D) rather than the EQ ones (0x401F, 0xF010).
    pub eq_listening_mode_type: bool,
    /// `bassEnhance` with `bassEnhanceLevel`: the highest level, `None` when the model has no
    /// enhanced bass.
    pub enhanced_bass: Option<u8>,
    /// `personalizeAnc`.
    pub personalized_anc: bool,
    /// `inEarDetection` (`inEar`).
    pub in_ear_detection: bool,
    /// `lowLatencyMode`.
    pub low_latency: bool,
    /// `spatialAudioSwitch`.
    pub spatial_audio: bool,
    /// `powerOffTime`: the timed power off.
    pub power_off: bool,
    /// `dualConnection`.
    pub dual_connection: bool,
    /// `dualConnectionReboot`: changing multipoint reboots the device.
    pub dual_connection_reboot: bool,
    /// `noUTCTimeUpdate`: recorded only; this app never sets the device clock.
    pub no_utc_time_update: bool,
}

/// One model: its upstream id and name, the parts it reports, its byte tables and its features.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NothingModel {
    /// The id the device reports (`modelId`), for example `0xB171`.
    pub id: u16,
    /// The model name as upstream writes it. Upstream's name pattern is "ends with this name".
    pub name: &'static str,
    /// The battery parts the model reports.
    pub battery: BatteryLayout,
    /// The noise control bytes; empty when the model has none.
    pub noise: NoiseTable,
    /// The equalizer preset bytes.
    pub eq: EqTable,
    /// The model's features.
    pub caps: NothingCaps,
}

use BatteryLayout::{Buds, Single};
use EqPreset::{
    Advanced, Balanced, Classical, Custom, Dirac, Electronic, EnhanceVocals, MoreBass, MoreTreble,
    Pop, Rock, Voice,
};
use NoiseMode::{AncAdaptive, AncHigh, AncLow, AncMid, NoiseCancelling, Off, Transparency};

/// Levels high/mid/low and adaptive, off 05, transparency 07 (most models' `noiseControl`).
///
/// The CMF Buds Neo, too, where upstream has one 04 for "noise cancelling": the vendor's list has high, mid, low, adaptive,
/// transparency and off (Omega-Destroyer/PairFree `data/nothing/devices.json`, commit 629c1344), and kbmod/earlink
/// (`earlink/earlink/protocol.py` L59-66, commit 2748530), written for a real pair, has the same six. Read 2026-12-24.
const NC_LEVELS: NoiseTable = NoiseTable(&[
    (0x01, AncHigh),
    (0x02, AncMid),
    (0x03, AncLow),
    (0x04, AncAdaptive),
    (0x05, Off),
    (0x07, Transparency),
]);
/// Buds Pro (`BudsPro.js`): levels without adaptive.
const NC_BUDS_PRO: NoiseTable = NoiseTable(&[
    (0x01, AncHigh),
    (0x02, AncMid),
    (0x03, AncLow),
    (0x05, Off),
    (0x07, Transparency),
]);
/// What a person may try on the first CMF Buds (`crate::buds_trial`): the two weaker strengths are in YTArmen/cmf-buds-linux alone
/// (`README.md` L134, 1e4dc03). 01 is the strongest one, which every pair has as "noise cancelling".
const NC_BUDS_TRIED: NoiseTable = NoiseTable(&[
    (0x01, NoiseCancelling),
    (0x02, AncMid),
    (0x03, AncLow),
    (0x05, Off),
    (0x07, Transparency),
]);
/// Nothing ear (1) (`NothingEar1.js`): high and low only.
const NC_EAR_1: NoiseTable = NoiseTable(&[
    (0x01, AncHigh),
    (0x03, AncLow),
    (0x05, Off),
    (0x07, Transparency),
]);
/// CMF Buds 2a. Not upstream's 04: on real ones the buds' own gesture reports 01, and 02 to 04 are
/// accepted and sound like no noise cancelling (abhinavbahadursingh/cmfBuds2 `CLAUDE.md` L91-92,
/// commit 9772e36, firmware 1.0.1.60; `goesbyabhi/cmf_buds_control` `README.md`, commit a0b81ea, has 01
/// too). Gadgetbridge and ear-web agree. Read 2026-12-21.
///
/// The first CMF Buds, too: YTArmen/cmf-buds-linux `README.md` L134 (commit 1e4dc03, a real pair, firmware 1.0.5.050) has 01
/// for the strongest, 05 and 07; the vendor's list has one strength (Omega-Destroyer/PairFree `data/nothing/devices.json`, commit 629c1344).
/// Its 02 and 03 are weaker ones by the first and none by the second, so they are not offered. Read 2026-12-24.
const NC_BUDS_2A: NoiseTable =
    NoiseTable(&[(0x01, NoiseCancelling), (0x05, Off), (0x07, Transparency)]);
/// Ear (Stick) (`EarStick.js`): off is 01.
const NC_STICK: NoiseTable = NoiseTable(&[(0x01, Off), (0x04, NoiseCancelling)]);
/// No noise control (`NothingEarOpen.js`).
const NC_NONE: NoiseTable = NoiseTable(&[]);

/// Balanced, voice, more treble, more bass, custom (`eqPreset` without `advance`).
const EQ_BASIC: EqTable = EqTable(&[
    (0x00, Balanced),
    (0x01, Voice),
    (0x02, MoreTreble),
    (0x03, MoreBass),
    (0x05, Custom),
]);
/// `EQ_BASIC` and advanced (`advance: 0x06`).
const EQ_ADVANCED: EqTable = EqTable(&[
    (0x00, Balanced),
    (0x01, Voice),
    (0x02, MoreTreble),
    (0x03, MoreBass),
    (0x05, Custom),
    (0x06, Advanced),
]);
/// Nothing ear (1) (`NothingEar1.js`): no custom.
const EQ_EAR_1: EqTable = EqTable(&[
    (0x00, Balanced),
    (0x01, Voice),
    (0x02, MoreTreble),
    (0x03, MoreBass),
]);
/// CMF Buds 2 Plus (`CMFBuds2Plus.js`): the listening-mode presets without Dirac.
const EQ_LMT_PLUS: EqTable = EqTable(&[
    (0x01, Rock),
    (0x02, Electronic),
    (0x03, Pop),
    (0x04, EnhanceVocals),
    (0x05, Classical),
    (0x06, Custom),
]);
/// The listening-mode presets with Dirac at 00 (`CMFBuds2.js`, `CMFBudsPro2.js`, ...).
const EQ_LMT_DIRAC_0: EqTable = EqTable(&[
    (0x00, Dirac),
    (0x01, Rock),
    (0x02, Electronic),
    (0x03, Pop),
    (0x04, EnhanceVocals),
    (0x05, Classical),
    (0x06, Custom),
]);
/// CMF Buds 2a (`CMFBuds2A.js`): Dirac at 07.
const EQ_LMT_DIRAC_7: EqTable = EqTable(&[
    (0x07, Dirac),
    (0x01, Rock),
    (0x02, Electronic),
    (0x03, Pop),
    (0x04, EnhanceVocals),
    (0x05, Classical),
    (0x06, Custom),
]);

/// A caps value with every feature off, to build entries from.
const NONE: NothingCaps = NothingCaps {
    eq_listening_mode_type: false,
    enhanced_bass: None,
    personalized_anc: false,
    in_ear_detection: false,
    low_latency: false,
    spatial_audio: false,
    power_off: false,
    dual_connection: false,
    dual_connection_reboot: false,
    no_utc_time_update: false,
};

/// Every model upstream lists, in `NothingBudsModelList` order (`nothingBudsConfig.js:26-49`).
/// Each entry's source is `deviceConfigs/<file>.js` (named per row).
pub static NOTHING_MODELS: [NothingModel; 22] = [
    // CMFBuds2Plus.js
    NothingModel {
        id: 0xB184,
        name: "CMF Buds 2 Plus",
        battery: Buds,
        noise: NC_LEVELS,
        eq: EQ_LMT_PLUS,
        caps: NothingCaps {
            eq_listening_mode_type: true,
            enhanced_bass: Some(5),
            in_ear_detection: true,
            low_latency: true,
            spatial_audio: true,
            dual_connection: true,
            ..NONE
        },
    },
    // CMFBudsPro2.js
    NothingModel {
        id: 0xB172,
        name: "CMF Buds Pro 2",
        battery: Buds,
        noise: NC_LEVELS,
        eq: EQ_LMT_DIRAC_0,
        caps: NothingCaps {
            eq_listening_mode_type: true,
            enhanced_bass: Some(5),
            in_ear_detection: true,
            low_latency: true,
            spatial_audio: true,
            dual_connection: true,
            dual_connection_reboot: true,
            ..NONE
        },
    },
    // CMFBudspro2.js
    NothingModel {
        id: 0xB187,
        name: "CMF Buds Pro 2",
        battery: Buds,
        noise: NC_LEVELS,
        eq: EQ_LMT_DIRAC_0,
        caps: NothingCaps {
            eq_listening_mode_type: true,
            enhanced_bass: Some(5),
            in_ear_detection: true,
            low_latency: true,
            spatial_audio: true,
            dual_connection: true,
            dual_connection_reboot: true,
            ..NONE
        },
    },
    // CMFBuds2A.js
    NothingModel {
        id: 0xB185,
        name: "CMF Buds 2a",
        battery: Buds,
        noise: NC_BUDS_2A,
        eq: EQ_LMT_DIRAC_7,
        caps: NothingCaps {
            eq_listening_mode_type: true,
            enhanced_bass: Some(5),
            low_latency: true,
            dual_connection: true,
            ..NONE
        },
    },
    // CMFBuds2.js
    NothingModel {
        id: 0xB179,
        name: "CMF Buds 2",
        battery: Buds,
        noise: NC_LEVELS,
        eq: EQ_LMT_DIRAC_0,
        caps: NothingCaps {
            eq_listening_mode_type: true,
            enhanced_bass: Some(5),
            // Not upstream's: the maker's list has it (`guard::RESTS_ON`).
            in_ear_detection: true,
            low_latency: true,
            spatial_audio: true,
            dual_connection: true,
            ..NONE
        },
    },
    // BudsPro.js
    NothingModel {
        id: 0xB163,
        name: "Buds Pro",
        battery: Buds,
        noise: NC_BUDS_PRO,
        eq: EQ_BASIC,
        caps: NothingCaps {
            in_ear_detection: true,
            low_latency: true,
            ..NONE
        },
    },
    // CMFBuds.js
    NothingModel {
        id: 0xB168,
        name: "CMF Buds",
        battery: Buds,
        noise: NC_BUDS_2A,
        eq: EQ_LMT_DIRAC_0,
        caps: NothingCaps {
            eq_listening_mode_type: true,
            enhanced_bass: Some(5),
            in_ear_detection: true,
            low_latency: true,
            dual_connection: true,
            dual_connection_reboot: true,
            ..NONE
        },
    },
    // CMFBudsNeo.js
    NothingModel {
        id: 0xB193,
        name: "CMF Buds Neo",
        battery: Buds,
        noise: NC_LEVELS,
        eq: EQ_LMT_DIRAC_0,
        caps: NothingCaps {
            eq_listening_mode_type: true,
            enhanced_bass: Some(5),
            low_latency: true,
            spatial_audio: true,
            dual_connection: true,
            ..NONE
        },
    },
    // CMFHeadphonePro.js
    NothingModel {
        id: 0xB175,
        name: "CMF Headphone Pro",
        battery: Single,
        noise: NC_LEVELS,
        // Not upstream's (EQ_BASIC through `0xC01F`): an owner reports that upstream's commands do
        // nothing on it and that these work (Zyrecx/noctalia-plugins PROTOCOL.md L377-384 and
        // L408, commit 3018710, read 2026-12-21; ear-web has the same).
        eq: EQ_LMT_PLUS,
        caps: NothingCaps {
            eq_listening_mode_type: true,
            enhanced_bass: Some(5),
            in_ear_detection: true,
            low_latency: true,
            power_off: true,
            dual_connection: true,
            ..NONE
        },
    },
    // NeckbandPro.js
    NothingModel {
        id: 0xB164,
        name: "Neckband Pro",
        battery: Single,
        noise: NC_LEVELS,
        eq: EQ_BASIC,
        caps: NothingCaps {
            enhanced_bass: Some(5),
            low_latency: true,
            spatial_audio: true,
            dual_connection: true,
            dual_connection_reboot: true,
            ..NONE
        },
    },
    // NothingHeadphone1.js
    NothingModel {
        id: 0xB170,
        name: "Nothing Headphone (1)",
        battery: Single,
        noise: NC_LEVELS,
        eq: EQ_ADVANCED,
        caps: NothingCaps {
            enhanced_bass: Some(5),
            in_ear_detection: true,
            low_latency: true,
            dual_connection: true,
            ..NONE
        },
    },
    // NothingEarA.js
    NothingModel {
        id: 0xB162,
        name: "Nothing Ear (a)",
        battery: Buds,
        noise: NC_LEVELS,
        eq: EQ_BASIC,
        caps: NothingCaps {
            enhanced_bass: Some(5),
            in_ear_detection: true,
            low_latency: true,
            dual_connection: true,
            ..NONE
        },
    },
    // NothingEara.js
    NothingModel {
        id: 0xB183,
        name: "Nothing Ear (a)",
        battery: Buds,
        noise: NC_LEVELS,
        eq: EQ_BASIC,
        caps: NothingCaps {
            enhanced_bass: Some(5),
            in_ear_detection: true,
            low_latency: true,
            dual_connection: true,
            ..NONE
        },
    },
    // NothingEarOpen.js
    NothingModel {
        id: 0xB174,
        name: "Nothing Ear (open)",
        battery: Buds,
        noise: NC_NONE,
        eq: EQ_BASIC,
        caps: NothingCaps {
            low_latency: true,
            // Not upstream's: the maker's list has it, and a real one answers the reading (`guard::RESTS_ON`).
            dual_connection: true,
            ..NONE
        },
    },
    // NothingEar3a.js
    NothingModel {
        id: 0xB190,
        name: "Nothing Ear (3a)",
        battery: Buds,
        noise: NC_LEVELS,
        eq: EQ_ADVANCED,
        caps: NothingCaps {
            in_ear_detection: true,
            low_latency: true,
            spatial_audio: true,
            dual_connection: true,
            dual_connection_reboot: true,
            ..NONE
        },
    },
    // NothingEar3.js
    NothingModel {
        id: 0xB173,
        name: "Nothing Ear (3)",
        battery: Buds,
        noise: NC_LEVELS,
        eq: EQ_ADVANCED,
        caps: NothingCaps {
            // Not upstream's: a real one took it and reads it back (`guard::RESTS_ON`).
            enhanced_bass: Some(5),
            personalized_anc: true,
            in_ear_detection: true,
            low_latency: true,
            spatial_audio: true,
            dual_connection: true,
            ..NONE
        },
    },
    // Ear2.js
    NothingModel {
        id: 0xB155,
        name: "Ear (2)",
        battery: Buds,
        noise: NC_LEVELS,
        eq: EQ_ADVANCED,
        caps: NothingCaps {
            personalized_anc: true,
            in_ear_detection: true,
            low_latency: true,
            dual_connection: true,
            dual_connection_reboot: true,
            ..NONE
        },
    },
    // NothingEar1.js
    NothingModel {
        id: 0xB181,
        name: "Nothing ear (1)",
        battery: Buds,
        noise: NC_EAR_1,
        eq: EQ_EAR_1,
        caps: NothingCaps {
            // Not upstream's: the maker's list has it (`guard::RESTS_ON`).
            in_ear_detection: true,
            low_latency: true,
            no_utc_time_update: true,
            ..NONE
        },
    },
    // EarStick.js
    NothingModel {
        id: 0xB157,
        name: "Ear (Stick)",
        battery: Buds,
        noise: NC_STICK,
        eq: EQ_ADVANCED,
        caps: NothingCaps {
            in_ear_detection: true,
            low_latency: true,
            ..NONE
        },
    },
    // NothingEar.js
    NothingModel {
        id: 0xB171,
        name: "Nothing Ear",
        battery: Buds,
        noise: NC_LEVELS,
        eq: EQ_ADVANCED,
        caps: NothingCaps {
            enhanced_bass: Some(5),
            personalized_anc: true,
            in_ear_detection: true,
            low_latency: true,
            dual_connection: true,
            ..NONE
        },
    },
    // NothingHeadphonea.js
    NothingModel {
        id: 0xB198,
        name: "Nothing Headphone (a)",
        battery: Single,
        noise: NC_LEVELS,
        eq: EQ_ADVANCED,
        caps: NothingCaps {
            enhanced_bass: Some(3),
            low_latency: true,
            dual_connection: true,
            ..NONE
        },
    },
    // NothingHeadphoneA.js
    NothingModel {
        id: 0xB186,
        name: "Nothing Headphone (a)",
        battery: Single,
        noise: NC_LEVELS,
        eq: EQ_ADVANCED,
        caps: NothingCaps {
            enhanced_bass: Some(3),
            low_latency: true,
            dual_connection: true,
            ..NONE
        },
    },
];

/// Models that came out after upstream's list. What they have is the maker's own list, and each change that is offered has its
/// row in [`super::guard::RESTS_ON`]; without one it is refused.
// derived-doc: two lists of the vendor app's models agree on the id and the name: ear-web
// `res/js/control.js` (B189 L586, B192 L618, commit 108c854) and
// bestK1ngArthur/swift-nothing-ear `Sources/SwiftNothingEar/DeviceModel.swift` (L174-214, commit 24f3891),
// both read 2026-12-21. The features: Nothing X 3.10.5 `ear_white_list.json`, in Omega-Destroyer/PairFree
// `data/nothing/devices.json` L4140 (B192), L4286 (B189), commit 629c1344, read 2026-12-25.
pub static EXTRA_MODELS: [NothingModel; 2] = [
    NothingModel {
        id: 0xB189,
        name: "CMF Clip Pro",
        battery: Buds,
        noise: NC_NONE,
        eq: EQ_LMT_DIRAC_0,
        caps: NothingCaps {
            eq_listening_mode_type: true,
            enhanced_bass: Some(5),
            low_latency: true,
            spatial_audio: true,
            dual_connection: true,
            ..NONE
        },
    },
    NothingModel {
        id: 0xB192,
        name: "Nothing Headphone (1) Pro",
        battery: Single,
        noise: NC_LEVELS,
        eq: EQ_ADVANCED,
        caps: NothingCaps {
            in_ear_detection: true,
            low_latency: true,
            spatial_audio: true,
            dual_connection: true,
            ..NONE
        },
    },
];

/// Upstream's models, then ours.
fn all_models() -> impl Iterator<Item = &'static NothingModel> {
    NOTHING_MODELS.iter().chain(&EXTRA_MODELS)
}

/// The row of the model with this id: the one everybody has, or the one a trial uses.
#[must_use]
pub fn row(id: u16, tried: bool) -> Option<&'static NothingModel> {
    static BUDS: OnceLock<Option<NothingModel>> = OnceLock::new();
    let plain = model_by_id(id)?;
    if !tried {
        return Some(plain);
    }
    let buds = BUDS.get_or_init(|| {
        let noise = NC_BUDS_TRIED;
        model_by_id(0xB168).map(|m| NothingModel { noise, ..*m })
    });
    buds.as_ref().filter(|m| m.id == id)
}

/// The model with this id, or `None` (`NothingBudsModelList.find(m => m.modelId === id)`,
/// `nothingBudsSocket.js:358-377`).
#[must_use]
pub fn model_by_id(id: u16) -> Option<&'static NothingModel> {
    all_models().find(|m| m.id == id)
}

/// The first model, in list order, whose name the device name ends with (case-sensitive), as
/// upstream's `pattern.test(name)` does (`nothingBudsSocket.js:335-356`).
///
/// Upstream's Ear (3a) pattern has unescaped parentheses and so matches "Nothing Ear 3a" and never
/// "Nothing Ear (3a)"; this matches the literal name (deviation, plan call 7).
#[must_use]
pub fn model_by_name(name: &str) -> Option<&'static NothingModel> {
    all_models().find(|m| name.ends_with(m.name))
}

/// [`model_by_name`] for a device not yet connected, where nothing but the name is known: the
/// name must also contain "Nothing" or "CMF", or start with "Ear (", so that another maker's
/// "Pixel Buds Pro" never hints "Buds Pro" (plan call 7).
#[must_use]
pub fn hint_by_name(name: &str) -> Option<&'static NothingModel> {
    let branded = name.contains("Nothing") || name.contains("CMF") || name.starts_with("Ear (");
    if branded { model_by_name(name) } else { None }
}
