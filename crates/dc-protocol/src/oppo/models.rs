// Ported from BudsLink (https://github.com/maniacx/BudsLink), opoBuds/opoBudsConfig.js (model list
// :10-17, feature ids :118-129, FEATURE_CONFIG_MAP :132-143), opoBuds/deviceConfigs/*.js and
// preferences/devices/opoBuds/configureWindow.js (preset labels :314-326), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.
// The OnePlus Nord Buds 4 and Nord Buds 4 Pro rows (`NORD4_MODELS`) are derived-private:
// PN-OPPO-26 to PN-OPPO-34 (the owner's private protocol notes). Facts only (ids, bits, preset
// ids).

//! The OPPO-family model table: one row per model, as data (rule A10).
//!
//! The service UUID names the family, not the model; the model comes from the product id the
//! earbuds report. No OPPO-branded model is in upstream's table. [`OPPO_MODELS`] holds BudsLink's
//! six models; [`NORD4_MODELS`] the two from the private protocol notes.

use dc_core::Brand;

mod added;
mod enco;
mod named;
mod not_ported;
mod oneplus;
mod realme;
mod sound;
mod speakers;
mod unconfirmed;

pub use added::ADDED_MODELS;
pub use enco::ENCO_MODELS;
pub use oneplus::ONEPLUS_MODELS;
pub use realme::REALME_MODELS;
pub use sound::{CUSTOM_EQ_MODELS, HEARING_PROFILE_MODELS, HEARING_PROFILE_QUERY};
pub use speakers::{
    SPEAKER_NOT_SUPPORTED, SPEAKERS, Speaker, speaker_by_label, speaker_by_product_id,
};
pub use unconfirmed::{
    DIZO_UNCONFIRMED, ONEPLUS_UNCONFIRMED, OPPO_UNCONFIRMED, REALME_UNCONFIRMED, unconfirmed_models,
};

/// What an OPPO-family device that has not told us its model is called (plan call 1).
pub const FAMILY_LABEL: &str = "OPPO, OnePlus, Realme or DIZO earbuds";

/// An ANC strength.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum AncLevel {
    /// Chosen by the earbuds.
    Auto,
    /// Low.
    Low,
    /// Medium.
    Mid,
    /// High.
    High,
}

/// A noise control mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum NoiseMode {
    /// Noise control off.
    Off,
    /// Transparency (ambient sound).
    Transparency,
    /// Noise cancelling; `level` is `None` on a model with no levels.
    NoiseCancelling {
        /// The strength, on a model that has levels.
        level: Option<AncLevel>,
    },
    /// Adaptive noise control (Buds 4).
    Adaptive,
}

/// An equaliser preset. The ids are the model's own (`eqPreset` in each config).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum OppoEqPreset {
    /// `originalSound` ("Balanced").
    Balanced,
    /// `deepBass`.
    DeepBass,
    /// `serenade` ("Vocal").
    Vocal,
    /// `clearBass`.
    ClearBass,
    /// `bass` (Buds 4).
    Bass,
    /// "Bold" (`OnePlus` Buds Pro).
    Bold,
    /// "Ultimate sound" (OPPO Enco X3).
    UltimateSound,
    /// "HD clarity" (the same).
    HdClarity,
    /// "Thundering bass" (the same).
    ThunderingBass,
    /// "Dynaudio featured" (the same).
    Dynaudio,
    /// "Bass boost" (several OPPO Enco).
    BassBoost,
    /// "Natural Inspiration" (OPPO Enco Air3 Pro and Free3).
    NaturalInspiration,
    /// "Classic" (OPPO Enco Free2).
    Classic,
    /// "Dynamic bass" (the same): a preset, not the switch [`Feature::DynamicBass`].
    DynamicBass,
    /// "Clear" (the same).
    Clear,
    /// "Vibrant" (OPPO Enco Clip2).
    Vibrant,
    /// "Crisp highs" (OPPO Enco X4).
    CrispHighs,
    /// "Dynaudio original sound" (the same).
    DynaudioOriginal,
    /// "Dynaudio high-resolution" (the same).
    DynaudioHighRes,
    /// "Default" (OPPO Enco X).
    Default,
    /// "Dynaudio Simple & Clear" (the same).
    DynaudioSimpleClear,
    /// "Dynaudio Warm & Soft" (the same).
    DynaudioWarmSoft,
    /// "Gentle" (the `OnePlus` Nord Buds CE and OPPO Enco R).
    Gentle,
    /// "Reno Featured (Dawn)" (OPPO Enco R Pro).
    RenoDawn,
    /// "Reno Featured (Sunrise Glow)" (OPPO Enco R2).
    RenoSunriseGlow,
    /// "Reno Featured (Purple Galaxy)" (OPPO Enco R3).
    RenoPurpleGalaxy,
    /// "Galactic Monologue" (OPPO Enco R3 Pro).
    GalacticMonologue,
    /// An id with no name: one the model's table does not list (a custom EQ, for example), or lists
    /// without a name.
    Unknown(u8),
}

/// An on/off feature switch (`FeatureId`, opoBudsConfig.js:118-129).
///
/// `FindMyPhone` (`0x26`) is not here: it makes the phone ring, so it is a sensitive action and
/// is left out of this port (owner ruling 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Feature {
    /// In-ear detection (`04`).
    InEarDetection,
    /// Low-latency game mode (`06`).
    GameMode,
    /// Dual connection (`11`).
    DualConnection,
    /// Wind noise reduction (`1A`).
    WindNoise,
    /// Vocal enhancement (`09`).
    VocalEnhancement,
    /// Spatial audio (`1B`).
    SpatialAudio,
    /// High-res audio, LHDC (`18`).
    HighRes,
    /// Dynamic bass (`1D`).
    DynamicBass,
    /// Auto answer (`08`).
    AutoAnswer,
    /// The hearing profile on or off (`0B`; derived-private: PN-OPPO-372): the earbuds apply the
    /// hearing record they hold. Not in a row's [`OppoModel::features`]: the rows that have it are
    /// their own list ([`OppoModel::has`]), and it is read with its own `0x010D` request.
    HearingProfile,
}

impl Feature {
    /// Every feature, in upstream's `FEATURE_CONFIG_MAP` order.
    pub const ALL: [Feature; 10] = [
        Feature::InEarDetection,
        Feature::GameMode,
        Feature::DualConnection,
        Feature::WindNoise,
        Feature::VocalEnhancement,
        Feature::SpatialAudio,
        Feature::HighRes,
        Feature::DynamicBass,
        Feature::AutoAnswer,
        Feature::HearingProfile,
    ];

    /// The id byte on the wire.
    #[must_use]
    pub const fn id(self) -> u8 {
        match self {
            Feature::InEarDetection => 0x04,
            Feature::GameMode => 0x06,
            Feature::AutoAnswer => 0x08,
            Feature::VocalEnhancement => 0x09,
            Feature::HearingProfile => 0x0B,
            Feature::DualConnection => 0x11,
            Feature::HighRes => 0x18,
            Feature::WindNoise => 0x1A,
            Feature::SpatialAudio => 0x1B,
            Feature::DynamicBass => 0x1D,
        }
    }

    /// The feature with this id byte, if it is one we handle.
    #[must_use]
    pub fn from_id(id: u8) -> Option<Feature> {
        Feature::ALL.into_iter().find(|f| f.id() == id)
    }

    /// The feature's name, lower case, for sentences.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Feature::InEarDetection => "in-ear detection",
            Feature::GameMode => "game mode",
            Feature::DualConnection => "dual connection",
            Feature::WindNoise => "wind noise reduction",
            Feature::VocalEnhancement => "vocal enhancement",
            Feature::SpatialAudio => "spatial audio",
            Feature::HighRes => "high-res audio",
            Feature::DynamicBass => "dynamic bass",
            Feature::AutoAnswer => "auto answer",
            Feature::HearingProfile => "hearing profile",
        }
    }
}

/// The bytes of one noise mode: what we send and what the earbuds report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoiseBytes {
    /// The mode.
    pub mode: NoiseMode,
    /// The bytes after `[01 01]` in a SET (`set`).
    pub set: &'static [u8],
    /// The bytes the earbuds report (`event`); they differ from `set` on Buds 4.
    pub event: &'static [u8],
}

/// How a model's noise reports are compared with its table's event bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseReport {
    /// Byte for byte, as BudsLink compares them.
    Bytes,
    /// As one little-endian number of one to four bytes (derived-private: PN-OPPO-31; PN-OPPO-28:
    /// "`<mode LE, 1-4 bytes>`"). The sources
    /// do not say how many bytes these models report, so a report of any width counts.
    Value,
}

/// The rows whose battery parts come from the battery reply ([`OppoModel::parts_from_reply`]),
/// neckbands whose entries lack `oneButton` (derived-private: PN-OPPO-100): the confirmed `OnePlus`
/// Bullets Wireless Z2 ANC and Z3 (PN-OPPO-54, PN-OPPO-55) and realme Buds Wireless 3 `050812`
/// (PN-OPPO-147), and the unconfirmed `OnePlus` Bullets
/// Wireless Z2, OPPO Enco Quiet, M31, M32 and M33, realme Buds Wireless 2S, 2, 2 Neo and Pro, and
/// DIZO Wireless (PN-OPPO-156, PN-OPPO-172 to PN-OPPO-175, PN-OPPO-217, PN-OPPO-234 to
/// PN-OPPO-236, PN-OPPO-238).
const PARTS_FROM_REPLY: [u32; 13] = [
    0x05_0C14, 0x05_1014, 0x05_0812, 0x05_0414, 0x05_0010, 0x05_0410, 0x05_0810, 0x05_0C10,
    0x05_0412, 0xC1_E2B1, 0xC7_0A6D, 0xE3_009F, 0xC7_0A6E,
];

/// The rows the maker's catalog lists on the chip's RFCOMM service
/// ([`crate::model::OPPO_SHARED_UUID`]) and not on the family's own. Its 20 entries are 18 rows, two
/// of them with a second id.
///
/// derived-upstream: the catalog as Sony-Sound-Studio c089ec8 `src-tauri/src/oneplus_models.json`
/// and chiragverma11/melodyctl 9d15fc5 `whitelist.json` copy it (`uuid`). Seen on real earbuds: Enco
/// Buds2 Pro (Omega-Destroyer/PairFree 0ebba78,
/// `data/oneplus/reports/OPPOEncoBuds2Pro_068010_0.18.1.txt`), Nord Buds 2
/// (ashishsubedi/nord-buds-2-mac-battery c840c71, README), Nord Buds 2r
/// (kmvishn/nord-buds-companion d37930f, `linux/README.md`) and Buds Pro
/// (GazzasaurusRex/oneplus-buds-omarchy b85229d, `docs/protocols/OPOv1.md` L7).
const SHARED_SERVICE: [u32; 18] = [
    // OnePlus: Buds, Buds Z, Buds Pro, Buds Z2, Nord Buds, Buds N, Nord Buds 2, Buds Ace, Nord Buds
    // 2r, Buds V, BulletsWireless Z2 ANC, Bullets Wireless Z3.
    0x06_0414, 0x06_0814, 0x06_0C14, 0x06_1014, 0x06_1414, 0x06_1814, 0x06_2414, 0x06_2814,
    0x06_2C14, 0x06_4814, 0x05_0C14, 0x05_1014,
    // OPPO: Enco Free, Enco W31, Enco W51, Enco Buds2 Pro, Enco M31, Enco M33.
    0x06_0410, 0x06_0810, 0x06_0C10, 0x06_8010, 0x05_0410, 0x05_0C10,
];

/// The model a device on the chip's shared service is taken for: its Bluetooth name has to be,
/// letter for letter, one of a listed model (`SHARED_SERVICE`). Many makers' devices have that service, so
/// a renamed device is not taken for one, and the product id reply still decides the model.
#[must_use]
pub fn on_shared_service(name: &str) -> Option<&'static OppoModel> {
    all_models().find(|m| SHARED_SERVICE.contains(&m.product_id) && m.label() == name)
}

/// One OPPO-family model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OppoModel {
    /// The 3-byte product id the earbuds report.
    pub product_id: u32,
    /// The name without the brand (`config.name` minus its first word).
    pub name: &'static str,
    /// The maker.
    pub brand: Brand,
    /// Left and right buds and a case (`batteryLR`, `batteryCase`); false is one battery. Not used
    /// where [`OppoModel::parts_from_reply`] holds: there the reply gives the parts.
    pub left_right_case: bool,
    /// The noise modes, with their bytes.
    pub noise: &'static [NoiseBytes],
    /// How a noise report is compared with the `event` bytes of [`Self::noise`].
    pub noise_report: NoiseReport,
    /// The EQ presets and their ids.
    pub eq_presets: &'static [(OppoEqPreset, u8)],
    /// The feature switches, in `FEATURE_CONFIG_MAP` order; never the hearing profile, which
    /// [`OppoModel::has`] takes from its own list.
    pub features: &'static [Feature],
    /// The model has the bass level control (`dynamicBassOpo`).
    pub bass_level: bool,
    /// How the session talks to the model.
    pub session: SessionRules,
}

/// How the session talks to a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionRules {
    /// BudsLink's: one request at a time, each waiting for its reply.
    Lockstep,
    /// The paced session of the Nord rows (owner ruling 2026-12-17; derived-private:
    /// PN-OPPO-404 to PN-OPPO-408): 300 ms before the first frame and 200 ms between the init's
    /// frames, without waiting for replies; the event codes and the command bitmap decide what is
    /// subscribed and read; the reads go out in one batch when the bitmap lists it, but the gesture
    /// table, the custom equalizer list, the dual connection list and the hearing profile, which
    /// follow one at a time; the switch read uses sequence number `00` and the init's battery read
    /// `F0`; the battery is read again every 5 minutes; a link with no byte from the earbuds for 8 s
    /// after it opens is ended.
    Paced,
}

impl OppoModel {
    /// The earbuds answer with their own sequence number, not the request's (the realme Buds T100,
    /// T110 and T01; derived-private: PN-OPPO-144, PN-OPPO-150). A session pairs their reply with the
    /// one request in flight by its command.
    #[must_use]
    pub fn replies_with_own_seq(&self) -> bool {
        realme::OWN_SEQ.contains(&self.product_id)
    }

    /// No source gives the model's battery parts, so they come from what its battery reply
    /// carries (derived-private: PN-OPPO-241), not from [`Self::left_right_case`]: the neckbands
    /// whose entries lack `oneButton`, the one mark of a neckband's single battery (PN-OPPO-100).
    #[must_use]
    pub fn parts_from_reply(&self) -> bool {
        PARTS_FROM_REPLY.contains(&self.product_id)
    }

    /// The model's name with its brand, as upstream writes it.
    #[must_use]
    pub fn label(&self) -> String {
        let brand = match self.brand {
            Brand::OnePlus => "OnePlus",
            Brand::Realme => "Realme",
            Brand::Sony => "Sony",
            Brand::Samsung => "Samsung",
            Brand::Google => "Google",
            Brand::Nothing => "Nothing",
            Brand::Soundcore => "Soundcore",
            Brand::Bose => "Bose",
            Brand::CambridgeAudio => "Cambridge Audio",
            Brand::Xiaomi => "Xiaomi",
            Brand::Sennheiser => "Sennheiser",
            Brand::Apple => "Apple",
            Brand::Edifier => "Edifier",
            Brand::Oppo => "OPPO",
            Brand::Dizo => "DIZO",
            Brand::Vivo => "vivo",
            Brand::Iqoo => "iQOO",
            Brand::Jbl => "JBL",
            Brand::Huawei => "Huawei",
            Brand::Honor => "Honor",
            Brand::Jabra => "Jabra",
            Brand::Soundpeats => "SOUNDPEATS",
            Brand::Truefree => "TRUEFREE",
            Brand::Earfun => "EarFun",
            Brand::OneMore => "1MORE",
            Brand::Technics => "Technics",
            Brand::Moondrop => "Moondrop",
            Brand::Motorola => "Motorola",
            Brand::Baseus => "Baseus",
            Brand::Haylou => "Haylou",
            Brand::Qcy => "QCY",
            Brand::Tozo => "TOZO",
        };
        format!("{brand} {}", self.name)
    }

    /// Whether the model has this feature switch: one of [`Self::features`], or the hearing
    /// profile where the row is on its list ([`Self::has_hearing_profile`]).
    #[must_use]
    pub fn has(&self, feature: Feature) -> bool {
        match feature {
            Feature::HearingProfile => self.has_hearing_profile(),
            Feature::InEarDetection
            | Feature::GameMode
            | Feature::DualConnection
            | Feature::WindNoise
            | Feature::VocalEnhancement
            | Feature::SpatialAudio
            | Feature::HighRes
            | Feature::DynamicBass
            | Feature::AutoAnswer => self.features.contains(&feature),
        }
    }

    /// The noise mode a reported event byte string means, if the table has it.
    #[must_use]
    pub fn mode_of_event(&self, event: &[u8]) -> Option<NoiseMode> {
        match self.noise_report {
            NoiseReport::Bytes => self.noise.iter().find(|n| n.event == event).map(|n| n.mode),
            NoiseReport::Value => {
                let value = le_value(event)?;
                self.noise
                    .iter()
                    .find(|n| le_value(n.event) == Some(value))
                    .or_else(|| self.noise.iter().find(|n| self.reports_own_bit(n, value)))
                    .map(|n| n.mode)
            }
        }
    }

    /// Whether `value` is the bit that sets this mode, on a model recorded reporting it that way.
    fn reports_own_bit(&self, noise: &NoiseBytes, value: u32) -> bool {
        OWN_BIT_REPORTS.contains(&self.product_id)
            && matches!(noise.mode, NoiseMode::Off | NoiseMode::Transparency)
            && le_value(noise.set) == Some(value)
    }

    /// The row of a noise mode, if the model has it.
    #[must_use]
    pub fn noise_of(&self, mode: NoiseMode) -> Option<&'static NoiseBytes> {
        self.noise.iter().find(|n| n.mode == mode)
    }

    /// The wire id of an EQ preset, if the model lists it.
    #[must_use]
    pub fn preset_id(&self, preset: OppoEqPreset) -> Option<u8> {
        self.eq_presets
            .iter()
            .find(|(p, _)| *p == preset)
            .map(|(_, id)| *id)
    }

    /// The preset a reported id means: the table's, else `Unknown(raw)`.
    #[must_use]
    pub fn preset_of(&self, id: u8) -> OppoEqPreset {
        self.eq_presets
            .iter()
            .find(|(_, i)| *i == id)
            .map_or(OppoEqPreset::Unknown(id), |(p, _)| *p)
    }
}

/// The models recorded reporting Off and Transparency by the bit that sets them, though their table
/// has a report bit of its own for each, by product id (`docs/oppo-id-audit.md`, "Owners'
/// recordings"). No other row reads that form: a read-back in it confirms nothing there (rule H5).
const OWN_BIT_REPORTS: &[u32] = &[
    // Nord Buds 3 Pro, firmware 155.155: S1M0N38/opnb3p c034d1b, docs/wire.md L54 and L72.
    0x06_4414,
];

/// One to four bytes as a little-endian number; `None` for none or more than four.
fn le_value(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() || bytes.len() > 4 {
        return None;
    }
    Some(
        bytes
            .iter()
            .rev()
            .fold(0_u32, |value, b| value << 8 | u32::from(*b)),
    )
}

use AncLevel::{Auto, High, Low, Mid};
use NoiseMode::{Adaptive, NoiseCancelling, Off, Transparency};

const fn nc(level: AncLevel, set: &'static [u8], event: &'static [u8]) -> NoiseBytes {
    NoiseBytes {
        mode: NoiseCancelling { level: Some(level) },
        set,
        event,
    }
}

/// Air 7, Air 7 Pro, Air 8 and Wireless 5 ANC: set equals event.
const NOISE_LEVELS: [NoiseBytes; 6] = [
    NoiseBytes {
        mode: Off,
        set: &[0x01],
        event: &[0x01],
    },
    NoiseBytes {
        mode: Transparency,
        set: &[0x02],
        event: &[0x02],
    },
    nc(Auto, &[0x20], &[0x20]),
    nc(Low, &[0x04], &[0x04]),
    nc(Mid, &[0x10], &[0x10]),
    nc(High, &[0x08], &[0x08]),
];

/// Buds 4: the set bytes and the event bytes differ.
const NOISE_BUDS4: [NoiseBytes; 7] = [
    NoiseBytes {
        mode: Off,
        set: &[0x01],
        event: &[0x08, 0x00],
    },
    NoiseBytes {
        mode: Transparency,
        set: &[0x04],
        event: &[0x00, 0x01],
    },
    nc(Auto, &[0x80], &[0x80, 0x00]),
    nc(Low, &[0x40], &[0x40, 0x00]),
    nc(Mid, &[0x20], &[0x20, 0x00]),
    nc(High, &[0x10], &[0x10, 0x00]),
    NoiseBytes {
        mode: Adaptive,
        set: &[0x00, 0x08],
        event: &[0x00, 0x08],
    },
];

/// Wireless 3: noise cancelling has no levels.
const NOISE_NO_LEVELS: [NoiseBytes; 3] = [
    NoiseBytes {
        mode: Off,
        set: &[0x01],
        event: &[0x01],
    },
    NoiseBytes {
        mode: Transparency,
        set: &[0x02],
        event: &[0x02],
    },
    NoiseBytes {
        mode: NoiseCancelling { level: None },
        set: &[0x08],
        event: &[0x08],
    },
];

/// Nord Buds 4 and Nord Buds 4 Pro (derived-private: PN-OPPO-26, PN-OPPO-27): set bits as Buds 4,
/// reports as Buds 4 (PN-OPPO-28), no Adaptive. The events are the
/// reported bits in the fewest bytes; they are compared by value ([`NoiseReport::Value`]).
const NOISE_NORD4: [NoiseBytes; 6] = [
    NoiseBytes {
        mode: Off,
        set: &[0x01],
        event: &[0x08],
    },
    NoiseBytes {
        mode: Transparency,
        set: &[0x04],
        event: &[0x00, 0x01],
    },
    nc(Auto, &[0x80], &[0x80]),
    nc(Low, &[0x40], &[0x40]),
    nc(Mid, &[0x20], &[0x20]),
    nc(High, &[0x10], &[0x10]),
];

const PRESETS_REALME: [(OppoEqPreset, u8); 4] = [
    (OppoEqPreset::Balanced, 0x00),
    (OppoEqPreset::DeepBass, 0x01),
    (OppoEqPreset::Vocal, 0x02),
    (OppoEqPreset::ClearBass, 0x03),
];
const PRESETS_BUDS4: [(OppoEqPreset, u8); 3] = [
    (OppoEqPreset::Balanced, 0x00),
    (OppoEqPreset::Vocal, 0x01),
    (OppoEqPreset::Bass, 0x02),
];

/// Nord Buds 4 Pro: Bass and Vocal swap places (derived-private: PN-OPPO-26).
const PRESETS_NORD4_PRO: [(OppoEqPreset, u8); 3] = [
    (OppoEqPreset::Balanced, 0x00),
    (OppoEqPreset::Vocal, 0x02),
    (OppoEqPreset::Bass, 0x01),
];

use Feature::{
    AutoAnswer, DualConnection, DynamicBass, GameMode, HighRes, InEarDetection, SpatialAudio,
    VocalEnhancement, WindNoise,
};

/// The six models upstream lists.
pub const OPPO_MODELS: [OppoModel; 6] = [
    // deviceConfigs/RealmeBudsAir7.js
    OppoModel {
        product_id: 0x06_4812,
        name: "Buds Air 7",
        brand: Brand::Realme,
        left_right_case: true,
        noise: &NOISE_LEVELS,
        noise_report: NoiseReport::Bytes,
        eq_presets: &PRESETS_REALME,
        features: &[
            InEarDetection,
            GameMode,
            DualConnection,
            WindNoise,
            VocalEnhancement,
            SpatialAudio,
            HighRes,
            DynamicBass,
            AutoAnswer,
        ],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // deviceConfigs/RealmeBudsAir7Pro.js
    OppoModel {
        product_id: 0x06_4C12,
        name: "Buds Air 7 Pro",
        brand: Brand::Realme,
        left_right_case: true,
        noise: &NOISE_LEVELS,
        noise_report: NoiseReport::Bytes,
        eq_presets: &PRESETS_REALME,
        features: &[
            InEarDetection,
            GameMode,
            DualConnection,
            WindNoise,
            VocalEnhancement,
            SpatialAudio,
            HighRes,
            DynamicBass,
            AutoAnswer,
        ],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // deviceConfigs/RealmeBudsAir8.js: `volumeEnhancer: false`, no `dynamicBass`.
    OppoModel {
        product_id: 0x06_6812,
        name: "Buds Air 8",
        brand: Brand::Realme,
        left_right_case: true,
        noise: &NOISE_LEVELS,
        noise_report: NoiseReport::Bytes,
        eq_presets: &PRESETS_REALME,
        features: &[
            InEarDetection,
            GameMode,
            DualConnection,
            WindNoise,
            SpatialAudio,
            HighRes,
            AutoAnswer,
        ],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // deviceConfigs/RealmeBudsWireless3.js
    OppoModel {
        product_id: 0x20_0005,
        name: "Buds Wireless 3",
        brand: Brand::Realme,
        left_right_case: false,
        noise: &NOISE_NO_LEVELS,
        noise_report: NoiseReport::Bytes,
        eq_presets: &PRESETS_REALME,
        features: &[GameMode, SpatialAudio, DynamicBass],
        bass_level: true,
        session: SessionRules::Lockstep,
    },
    // deviceConfigs/RealmeBudsWireless5ANC.js
    OppoModel {
        product_id: 0x05_1412,
        name: "Buds Wireless 5 ANC",
        brand: Brand::Realme,
        left_right_case: false,
        noise: &NOISE_LEVELS,
        noise_report: NoiseReport::Bytes,
        eq_presets: &PRESETS_REALME,
        features: &[
            GameMode,
            DualConnection,
            WindNoise,
            VocalEnhancement,
            SpatialAudio,
            DynamicBass,
            AutoAnswer,
        ],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // deviceConfigs/OnePlusBuds4.js
    OppoModel {
        product_id: 0x06_5414,
        name: "Buds 4",
        brand: Brand::OnePlus,
        left_right_case: true,
        noise: &NOISE_BUDS4,
        noise_report: NoiseReport::Bytes,
        eq_presets: &PRESETS_BUDS4,
        features: &[
            InEarDetection,
            GameMode,
            DualConnection,
            SpatialAudio,
            HighRes,
            DynamicBass,
        ],
        bass_level: true,
        session: SessionRules::Lockstep,
    },
];

/// The two models from the private protocol notes (PN-OPPO-26, PN-OPPO-27), in their order there.
///
/// Left out on both, as not handled by this family's code or not shown by the source: game mode
/// (`06` or `28` by the bitmap), the bass level, hearing profile (`0B`), game sound (`27`), Swift
/// Pair (`37`), log collection (`1E`), gestures, the ANC hold cycle, custom EQ, codecs, the dual
/// connection device list and find my earbuds (not model data: `guard::FIND_WRITES` and the link's
/// bitmap decide find). The hearing profile and custom EQ are listed apart (`sound`).
pub const NORD4_MODELS: [OppoModel; 2] = [
    // derived-private: PN-OPPO-26; PN-OPPO-34, confirmed by its owner on Android and Windows.
    OppoModel {
        product_id: 0x06_6814,
        name: "Nord Buds 4 Pro",
        brand: Brand::OnePlus,
        left_right_case: true,
        noise: &NOISE_NORD4,
        noise_report: NoiseReport::Value,
        eq_presets: &PRESETS_NORD4_PRO,
        features: &[
            InEarDetection,
            DualConnection,
            HighRes,
            SpatialAudio,
            DynamicBass,
        ],
        bass_level: false,
        session: SessionRules::Paced,
    },
    // derived-private: PN-OPPO-27; PN-OPPO-34, confirmed by its owner on Windows.
    OppoModel {
        product_id: 0x06_7014,
        name: "Nord Buds 4",
        brand: Brand::OnePlus,
        left_right_case: true,
        noise: &NOISE_NORD4,
        noise_report: NoiseReport::Value,
        eq_presets: &PRESETS_BUDS4,
        features: &[InEarDetection, DualConnection, SpatialAudio, DynamicBass],
        bass_level: false,
        session: SessionRules::Paced,
    },
];

/// Every model: BudsLink's, then the two Nord Buds 4 rows, then [`ADDED_MODELS`],
/// [`ONEPLUS_MODELS`], [`ENCO_MODELS`], [`REALME_MODELS`] and the unconfirmed rows
/// ([`unconfirmed_models`]).
pub fn all_models() -> impl Iterator<Item = &'static OppoModel> {
    OPPO_MODELS
        .iter()
        .chain(NORD4_MODELS.iter())
        .chain(ADDED_MODELS.iter())
        .chain(ONEPLUS_MODELS.iter())
        .chain(ENCO_MODELS.iter())
        .chain(REALME_MODELS.iter())
        .chain(unconfirmed_models())
}

/// The model with this product id. A model's second id finds the model's row.
#[must_use]
pub fn model_by_product_id(id: u32) -> Option<&'static OppoModel> {
    let id = realme::row_id(id);
    let id = unconfirmed::SECOND_IDS
        .iter()
        .find(|(second, _)| *second == id)
        .map_or(id, |(_, row)| *row);
    all_models().find(|m| m.product_id == id)
}

/// A model whose real earbuds answer with another model's product id: that id, the exact Bluetooth name
/// that tells them apart, and the id of their own row.
///
/// derived-upstream: OPPO Enco Buds2 answer `060C12`, the realme Buds Q2s' id:
/// JASSIJAWA/oppo-enco-buds2-windows-dashboard 345bf5c, `opov1_client.py` L41, and seen on a real pair by an owner, in another
/// public project.
const ANSWERS_ANOTHER_ID: [(u32, &str, u32); 1] = [(0x06_0C12, "OPPO Enco Buds2", 0x06_4810)];

/// The model of earbuds that answered with product id `id` and whose Bluetooth name is `name`: the model
/// of the id, but for the one model whose earbuds answer with another's (`ANSWERS_ANOTHER_ID`).
#[must_use]
pub fn model_by_answer(id: u32, name: Option<&str>) -> Option<&'static OppoModel> {
    let own = ANSWERS_ANOTHER_ID
        .iter()
        .find(|(answered, full, _)| *answered == id && name == Some(*full))
        .map_or(id, |(.., row)| *row);
    model_by_product_id(own)
}

/// The model with this brand and name (the snapshot's `brand` and `model`). `None` when two rows
/// share them: the name alone cannot tell which model it is, so the caller needs the product id
/// ([`model_by_product_id`]).
#[must_use]
pub fn model_by_label(brand: Brand, name: &str) -> Option<&'static OppoModel> {
    by_label(all_models(), brand, name)
}

/// The one model whose full name ([`OppoModel::label`]) a device's Bluetooth name is, letter for
/// letter. `None` for a renamed device, for a name two rows share and for one a speaker has too: a
/// name is only what somebody wrote, so nothing is guessed from a part of it. The earbuds have not
/// said that they are this model: the caller must not name it as theirs, and may change only what they
/// answered themselves, on a model an owner has confirmed (`dc-api`, `oppo::changed_by_name`).
#[must_use]
pub fn model_by_full_name(name: &str) -> Option<&'static OppoModel> {
    if SPEAKERS.iter().any(|s| s.label == name) {
        return None;
    }
    let mut found = all_models().filter(|m| m.label() == name);
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

/// The one row of `rows` with this brand and name; `None` for none or more than one.
fn by_label<'a>(
    rows: impl Iterator<Item = &'a OppoModel>,
    brand: Brand,
    name: &str,
) -> Option<&'a OppoModel> {
    let mut found = rows.filter(|m| m.brand == brand && m.name == name);
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: u32) -> &'static OppoModel {
        model_by_product_id(id).unwrap()
    }

    // provenance: derived-upstream: the entries with `uuid` 00001107 of the maker's catalog as
    // chiragverma11/melodyctl 9d15fc5 whitelist.json copies it: ids and names, written out here from
    // that file.
    #[test]
    fn the_shared_service_is_taken_only_for_the_names_the_catalog_lists_on_it() {
        let listed = [
            (0x06_0414, "OnePlus Buds"),
            (0x06_0814, "OnePlus Buds Z"),
            (0x06_0C14, "OnePlus Buds Pro"),
            (0x06_1014, "OnePlus Buds Z2"),
            (0x06_1414, "OnePlus Nord Buds"),
            (0x06_1814, "OnePlus Buds N"),
            (0x06_2414, "OnePlus Nord Buds 2"),
            (0x06_2814, "OnePlus Buds Ace"),
            (0x06_2C14, "OnePlus Nord Buds 2r"),
            (0x06_4814, "OnePlus Buds V"),
            (0x05_0C14, "OnePlus BulletsWireless Z2 ANC"),
            (0x05_1014, "OnePlus Bullets Wireless Z3"),
            (0x06_0410, "OPPO Enco Free"),
            (0x06_0810, "OPPO Enco W31"),
            (0x06_0C10, "OPPO Enco W51"),
            (0x06_8010, "OPPO Enco Buds2 Pro"),
            (0x05_0410, "OPPO Enco M31"),
            (0x05_0C10, "OPPO Enco M33"),
        ];
        for (id, name) in listed {
            assert_eq!(
                on_shared_service(name).map(|m| m.product_id),
                Some(id),
                "{name}"
            );
        }
        for m in all_models() {
            let label = m.label();
            let on_it = listed.iter().any(|(_, name)| *name == label);
            assert_eq!(on_shared_service(&label).is_some(), on_it, "{label}");
        }
        // Another case, a space, a part of the name or a name of the owner's own is not the model.
        for name in [
            "",
            "oneplus buds z2",
            "OnePlus Buds Z2 ",
            "Buds Z2",
            "OnePlus Buds 4",
            "Jabra Elite 85t",
            "Studio Buds",
        ] {
            assert_eq!(on_shared_service(name), None, "{name}");
        }
    }

    // provenance: our rule (docs/oppo-id-audit.md, "Earbuds that never name their model"): the names are
    // the table's own, and the shared one is its two rows "Buds Wireless 3" (200005 and 050812).
    #[test]
    fn a_full_name_finds_a_model_only_when_it_is_the_only_one() {
        for (name, id) in [
            ("OnePlus Nord Buds 4", 0x06_7014),
            ("OnePlus Nord Buds 4 Pro", 0x06_6814),
        ] {
            assert_eq!(
                model_by_full_name(name).map(|m| m.product_id),
                Some(id),
                "{name}"
            );
        }
        for name in [
            "",
            "Nord Buds 4",
            "OnePlus Nord Buds",
            "OnePlus Nord Buds 4 ",
            "oneplus nord buds 4",
            "Someone's OnePlus Nord Buds 4",
            "Realme Buds Wireless 3",
            "Realme Cobble Speaker",
        ] {
            // "OnePlus Nord Buds" is a model of its own, never one of the longer names.
            let found = model_by_full_name(name).map(OppoModel::label);
            let own = (name == "OnePlus Nord Buds").then(|| name.to_owned());
            assert_eq!(found, own, "{name}");
        }
    }

    fn ids(m: &OppoModel) -> Vec<u8> {
        m.features.iter().map(|f| f.id()).collect()
    }

    // derived-upstream: opoBuds/deviceConfigs/<file>.js `modelId`, c7d169b (RealmeBudsAir7.js:4
    // '064812', RealmeBudsAir7Pro.js '064C12', RealmeBudsAir8.js '066812',
    // RealmeBudsWireless3.js '200005', RealmeBudsWireless5ANC.js '051412', OnePlusBuds4.js
    // '065414').
    #[test]
    fn product_ids_match_upstream() {
        let want = [
            (0x06_4812, Brand::Realme, "Buds Air 7"),
            (0x06_4C12, Brand::Realme, "Buds Air 7 Pro"),
            (0x06_6812, Brand::Realme, "Buds Air 8"),
            (0x20_0005, Brand::Realme, "Buds Wireless 3"),
            (0x05_1412, Brand::Realme, "Buds Wireless 5 ANC"),
            (0x06_5414, Brand::OnePlus, "Buds 4"),
        ];
        assert_eq!(OPPO_MODELS.len(), want.len());
        for (id, brand, name) in want {
            let m = model(id);
            assert_eq!((m.brand, m.name), (brand, name));
        }
        assert!(model_by_product_id(0x12_3456).is_none());
        // derived-private: PN-OPPO-5 (`062014`), PN-OPPO-1 (`063C14`), PN-OPPO-2 (`064014`),
        // PN-OPPO-3 (`064414`), PN-OPPO-4 (`065014`): `id` and `name` of each entry; the 3-byte
        // little-endian product id layout is PN-OPPO-11.
        let added = [
            (0x06_2014, Brand::OnePlus, "Buds Pro 2"),
            (0x06_3C14, Brand::OnePlus, "Buds 3"),
            (0x06_4014, Brand::OnePlus, "Buds Pro 3"),
            (0x06_4414, Brand::OnePlus, "Nord Buds 3 Pro"),
            (0x06_5014, Brand::OnePlus, "Nord Buds 3"),
        ];
        assert_eq!(ADDED_MODELS.len(), added.len());
        for (id, brand, name) in added {
            let m = model(id);
            assert_eq!((m.brand, m.name), (brand, name));
        }
        // derived-private: PN-OPPO-49 to PN-OPPO-58: `id` and `name` of each entry.
        let oneplus = [
            (0x06_2814, Brand::OnePlus, "Buds Ace"),
            (0x06_E410, Brand::OnePlus, "Buds Clip"),
            (0x06_7814, Brand::OnePlus, "Buds Pro 4"),
            (0x06_3414, Brand::OnePlus, "Buds Pro 2R"),
            (0x06_1014, Brand::OnePlus, "Buds Z2"),
            (0x05_0C14, Brand::OnePlus, "BulletsWireless Z2 ANC"),
            (0x05_1014, Brand::OnePlus, "Bullets Wireless Z3"),
            (0x06_2414, Brand::OnePlus, "Nord Buds 2"),
            (0x06_2C14, Brand::OnePlus, "Nord Buds 2r"),
            (0x06_5854, Brand::OnePlus, "Nord Buds 3r"),
        ];
        assert_eq!(ONEPLUS_MODELS.len(), oneplus.len());
        for (id, brand, name) in oneplus {
            let m = model(id);
            assert_eq!((m.brand, m.name), (brand, name));
        }
        // derived-private: PN-OPPO-59 to PN-OPPO-71: `id` and `name` of each entry; the brand is
        // written `OPPO` (PN-OPPO-48).
        let enco = [
            (0x06_3810, Brand::Oppo, "Enco Air2 Pro"),
            (0x06_7010, Brand::Oppo, "Enco Air3i"),
            (0x06_5C10, Brand::Oppo, "Enco Air3 Pro"),
            (0x06_D810, Brand::Oppo, "Enco Air5"),
            (0x06_C410, Brand::Oppo, "Enco Air5 Pro"),
            (0x06_2410, Brand::Oppo, "Enco Buds"),
            (0x06_4810, Brand::Oppo, "Enco Buds2"),
            (0x06_8010, Brand::Oppo, "Enco Buds2 Pro"),
            (0x06_A850, Brand::Oppo, "Enco Buds3 Pro"),
            (0x06_2010, Brand::Oppo, "Enco Free2"),
            (0x06_6010, Brand::Oppo, "Enco Free3"),
            (0x06_EC10, Brand::Oppo, "Enco X4"),
            (0x06_1410, Brand::Oppo, "Enco X"),
        ];
        assert_eq!(ENCO_MODELS.len(), enco.len());
        for (id, brand, name) in enco {
            let m = model(id);
            assert_eq!((m.brand, m.name), (brand, name));
        }
    }

    // The fifth list, the realme rows (split from `product_ids_match_upstream` for length).
    #[test]
    fn realme_product_ids_match_upstream() {
        // derived-private: PN-OPPO-106 to PN-OPPO-123 and PN-OPPO-147: `id` and `name` of each
        // entry, the brand word `realme` dropped; the T100's second id (PN-OPPO-115) maps to the same row.
        let realme = [
            (0x06_1812, Brand::Realme, "Buds Air 3 Neo"),
            (0x06_1012, Brand::Realme, "Buds Air 3S"),
            (0x06_2012, Brand::Realme, "Buds Air 5"),
            (0x06_1C12, Brand::Realme, "Buds Air 5 Pro"),
            (0x06_3412, Brand::Realme, "Buds Air6"),
            (0x06_3012, Brand::Realme, "Buds Air6 Pro"),
            (0x06_6C12, Brand::Realme, "Buds Air8 Pro"),
            (0x06_5C12, Brand::Realme, "Buds Clip"),
            (0x06_4412, Brand::Realme, "Buds T01"),
            (0x06_0020, Brand::Realme, "Buds T100"),
            (0x06_2812, Brand::Realme, "Buds T110"),
            (0x06_5452, Brand::Realme, "Buds T200"),
            (0x06_5852, Brand::Realme, "Buds T200x"),
            (0x06_5052, Brand::Realme, "Buds T200 Lite"),
            (0x06_2412, Brand::Realme, "Buds T300"),
            (0x06_3C12, Brand::Realme, "Buds T310"),
            (0x06_7052, Brand::Realme, "Buds T500"),
            (0x06_6452, Brand::Realme, "Buds T500 Pro"),
            (0x05_0812, Brand::Realme, "Buds Wireless 3"),
        ];
        assert_eq!(REALME_MODELS.len(), realme.len());
        for (id, brand, name) in realme {
            let m = model(id);
            assert_eq!((m.brand, m.name), (brand, name));
        }
        let t100 = model(0x06_1412);
        assert_eq!((t100.brand, t100.name), (Brand::Realme, "Buds T100"));
    }

    // derived-upstream: opoBudsConfig.js FEATURE_CONFIG_MAP (:132-143) order and FeatureId
    // (:118-129), RealmeBudsAir7.js / RealmeBudsAir7Pro.js feature flags, c7d169b. Find my phone
    // (0x26) is left out on purpose (owner ruling 3).
    #[test]
    fn air7_features_in_upstream_order() {
        let want = vec![0x04, 0x06, 0x11, 0x1a, 0x09, 0x1b, 0x18, 0x1d, 0x08];
        assert_eq!(ids(model(0x06_4812)), want);
        assert_eq!(ids(model(0x06_4C12)), want);
    }

    // derived-upstream: deviceConfigs/RealmeBudsAir8.js (`volumeEnhancer: false`, no
    // `dynamicBass`), c7d169b.
    #[test]
    fn air8_features() {
        assert_eq!(
            ids(model(0x06_6812)),
            vec![0x04, 0x06, 0x11, 0x1a, 0x1b, 0x18, 0x08]
        );
    }

    // derived-upstream: deviceConfigs/RealmeBudsWireless5ANC.js :52-58, c7d169b.
    #[test]
    fn wireless5_features() {
        assert_eq!(
            ids(model(0x05_1412)),
            vec![0x06, 0x11, 0x1a, 0x09, 0x1b, 0x1d, 0x08]
        );
    }

    // derived-upstream: deviceConfigs/RealmeBudsWireless3.js :33-37, c7d169b.
    #[test]
    fn wireless3_features() {
        assert_eq!(ids(model(0x20_0005)), vec![0x06, 0x1b, 0x1d]);
    }

    // derived-upstream: deviceConfigs/RealmeBudsWireless3.js noiseControl (:19-31), c7d169b.
    #[test]
    fn wireless3_noise_has_no_levels() {
        let m = model(0x20_0005);
        assert_eq!(m.noise.len(), 3);
        let nc = m
            .noise_of(NoiseMode::NoiseCancelling { level: None })
            .unwrap();
        assert_eq!((nc.set, nc.event), (&[0x08][..], &[0x08][..]));
        assert_eq!(m.noise_of(Off).unwrap().set, &[0x01]);
        assert_eq!(m.noise_of(Transparency).unwrap().set, &[0x02]);
    }

    // derived-upstream: deviceConfigs/OnePlusBuds4.js `dynamicBass`, `highResAudio`,
    // `spatialAudio`, `dualConnection`, `lowLatencyMode`, `inEarDetection`, c7d169b.
    #[test]
    fn buds4_features() {
        assert_eq!(
            ids(model(0x06_5414)),
            vec![0x04, 0x06, 0x11, 0x1b, 0x18, 0x1d]
        );
    }

    // derived-upstream: deviceConfigs/RealmeBudsAir7.js noiseControl (:25-55), c7d169b.
    #[test]
    fn air7_noise_bytes() {
        let m = model(0x06_4812);
        let row = |mode| {
            let n = m.noise_of(mode).unwrap();
            (n.set.to_vec(), n.event.to_vec())
        };
        let level = |l| NoiseMode::NoiseCancelling { level: Some(l) };
        assert_eq!(row(Off), (vec![0x01], vec![0x01]));
        assert_eq!(row(Transparency), (vec![0x02], vec![0x02]));
        assert_eq!(row(level(Auto)), (vec![0x20], vec![0x20]));
        assert_eq!(row(level(Low)), (vec![0x04], vec![0x04]));
        assert_eq!(row(level(Mid)), (vec![0x10], vec![0x10]));
        assert_eq!(row(level(High)), (vec![0x08], vec![0x08]));
        assert!(m.noise_of(Adaptive).is_none());
    }

    // derived-upstream: deviceConfigs/OnePlusBuds4.js noiseControl (:26-61), c7d169b.
    #[test]
    fn buds4_noise_bytes() {
        let m = model(0x06_5414);
        let row = |mode| {
            let n = m.noise_of(mode).unwrap();
            (n.set.to_vec(), n.event.to_vec())
        };
        let level = |l| NoiseMode::NoiseCancelling { level: Some(l) };
        assert_eq!(row(Off), (vec![0x01], vec![0x08, 0x00]));
        assert_eq!(row(Transparency), (vec![0x04], vec![0x00, 0x01]));
        assert_eq!(row(level(Auto)), (vec![0x80], vec![0x80, 0x00]));
        assert_eq!(row(level(Low)), (vec![0x40], vec![0x40, 0x00]));
        assert_eq!(row(level(Mid)), (vec![0x20], vec![0x20, 0x00]));
        assert_eq!(row(level(High)), (vec![0x10], vec![0x10, 0x00]));
        assert_eq!(row(Adaptive), (vec![0x00, 0x08], vec![0x00, 0x08]));
    }

    // derived-upstream: deviceConfigs/*.js `eqPreset` and configureWindow.js presetLabels
    // (:314-326: originalSound Balanced, deepBass Deep Bass, serenade Vocal, clearBass Clear
    // Bass, bass Bass), c7d169b.
    #[test]
    fn realme_presets() {
        for id in [0x06_4812, 0x06_4C12, 0x06_6812, 0x20_0005, 0x05_1412] {
            let m = model(id);
            assert_eq!(m.preset_id(OppoEqPreset::Balanced), Some(0));
            assert_eq!(m.preset_id(OppoEqPreset::DeepBass), Some(1));
            assert_eq!(m.preset_id(OppoEqPreset::Vocal), Some(2));
            assert_eq!(m.preset_id(OppoEqPreset::ClearBass), Some(3));
            assert_eq!(m.preset_id(OppoEqPreset::Bass), None);
        }
    }

    #[test]
    fn buds4_presets() {
        let m = model(0x06_5414);
        assert_eq!(m.preset_id(OppoEqPreset::Balanced), Some(0));
        assert_eq!(m.preset_id(OppoEqPreset::Vocal), Some(1));
        assert_eq!(m.preset_id(OppoEqPreset::Bass), Some(2));
        assert_eq!(m.preset_id(OppoEqPreset::DeepBass), None);
        assert_eq!(m.preset_of(2), OppoEqPreset::Bass);
        assert_eq!(m.preset_of(9), OppoEqPreset::Unknown(9));
    }

    // derived-upstream: `dynamicBassOpo: true` in OnePlusBuds4.js:65 and RealmeBudsWireless3.js:37,
    // c7d169b; no other config sets it.
    #[test]
    fn bass_level_models() {
        let with: Vec<u32> = OPPO_MODELS
            .iter()
            .filter(|m| m.bass_level)
            .map(|m| m.product_id)
            .collect();
        assert_eq!(with, vec![0x20_0005, 0x06_5414]);
    }

    // derived-upstream: `batteryLR` and `batteryCase` in each config, c7d169b.
    #[test]
    fn lr_case_models() {
        let with: Vec<&str> = OPPO_MODELS
            .iter()
            .filter(|m| m.left_right_case)
            .map(|m| m.name)
            .collect();
        assert_eq!(
            with,
            vec!["Buds Air 7", "Buds Air 7 Pro", "Buds Air 8", "Buds 4"]
        );
    }

    // Two rows with one brand and name (two models the maker names alike) make the name useless as a
    // key: the lookup by name refuses it rather than pick one of them.
    #[test]
    fn a_name_two_rows_share_finds_neither() {
        let first = OPPO_MODELS[3];
        let second = OppoModel {
            product_id: 0x12_3456,
            ..first
        };
        let rows = [first, second];
        assert!(by_label(rows.iter(), first.brand, first.name).is_none());
        let one = [first];
        assert_eq!(
            by_label(one.iter(), first.brand, first.name).map(|m| m.product_id),
            Some(first.product_id)
        );
        assert!(by_label(one.iter(), Brand::OnePlus, first.name).is_none());
    }

    #[test]
    fn feature_ids_round_trip_and_find_my_phone_is_not_one() {
        for f in Feature::ALL {
            assert_eq!(Feature::from_id(f.id()), Some(f));
        }
        assert_eq!(Feature::from_id(0x26), None);
    }

    #[test]
    fn labels_carry_the_brand() {
        assert_eq!(model(0x06_4812).label(), "Realme Buds Air 7");
        assert_eq!(model(0x06_5414).label(), "OnePlus Buds 4");
        assert_eq!(
            model_by_label(Brand::Realme, "Buds Air 8").map(|m| m.product_id),
            Some(0x06_6812)
        );
        assert!(model_by_label(Brand::OnePlus, "Buds Air 8").is_none());
    }

    // derived-private: PN-OPPO-155: the brand word is written `DIZO`.
    #[test]
    fn a_dizo_row_is_labelled_dizo() {
        let row = OppoModel {
            brand: Brand::Dizo,
            name: "GoPods",
            ..OPPO_MODELS[0]
        };
        assert_eq!(row.label(), "DIZO GoPods");
    }

    #[test]
    fn event_bytes_map_back_to_modes() {
        let m = model(0x06_5414);
        assert_eq!(m.mode_of_event(&[0x00, 0x01]), Some(Transparency));
        assert_eq!(m.mode_of_event(&[0x04]), None);
    }

    // BudsLink's six rows keep comparing reports byte for byte: [08] is not Buds 4's [08 00].
    #[test]
    fn budslink_rows_compare_bytes() {
        for m in &OPPO_MODELS {
            assert_eq!(m.noise_report, NoiseReport::Bytes, "{}", m.name);
        }
        assert_eq!(model(0x06_5414).mode_of_event(&[0x08]), None);
        assert_eq!(model(0x06_4812).mode_of_event(&[0x02, 0x00]), None);
    }

    const NORD4: u32 = 0x06_7014;
    const NORD4_PRO: u32 = 0x06_6814;

    // derived-private: PN-OPPO-27 `"id":"067014","name":"OnePlus Nord Buds 4"` and PN-OPPO-26
    // `"id":"066814","name":"OnePlus Nord Buds 4 Pro"`. The product id is the 3-byte little-endian
    // reply of 0x0103 (PN-OPPO-28, [CAPTURE]), read as six hex digits (PN-OPPO-30). The ids are
    // [VENDOR] (HeyMelody's model list).
    #[test]
    fn nord_product_ids() {
        let m = model(NORD4);
        assert_eq!((m.brand, m.name), (Brand::OnePlus, "Nord Buds 4"));
        assert_eq!(m.label(), "OnePlus Nord Buds 4");
        let m = model(NORD4_PRO);
        assert_eq!((m.brand, m.name), (Brand::OnePlus, "Nord Buds 4 Pro"));
        assert_eq!(m.label(), "OnePlus Nord Buds 4 Pro");
        assert_eq!(
            model_by_label(Brand::OnePlus, "Nord Buds 4").map(|m| m.product_id),
            Some(NORD4)
        );
        assert_eq!(
            model_by_label(Brand::OnePlus, "Nord Buds 4 Pro").map(|m| m.product_id),
            Some(NORD4_PRO)
        );
        assert_eq!(NORD4_MODELS.len(), 2);
        // Neither id is one of BudsLink's: the two tables do not overlap.
        for q in &NORD4_MODELS {
            assert!(OPPO_MODELS.iter().all(|m| m.product_id != q.product_id));
        }
    }

    // derived-private: PN-OPPO-27 (067014) switch list "05 04 0B 11 06 1B 1D 1E 27 28 37" and
    // PN-OPPO-26 (066814) "05 04 0B 11 18 06 1B 1D 27 28 37", [VENDOR]: the ids we handle, in that
    // order. The switch ids are [CAPTURE] (PN-OPPO-38); the Pro's firmware sets and reads all five,
    // [FIRMWARE] (PN-OPPO-29). `05` is never written (PN-OPPO-38), `0B` hearing profile, `1E`, `27`,
    // `28` and `37` are not in our switch list. Game mode `06` is left out: on models with game sound
    // (`27 28`) the switch is `28` or `06` by the 0x0100 bitmap (PN-OPPO-39), which we do not
    // read.
    #[test]
    fn nord_features_in_upstream_order() {
        assert_eq!(ids(model(NORD4)), vec![0x04, 0x11, 0x1b, 0x1d]);
        assert_eq!(ids(model(NORD4_PRO)), vec![0x04, 0x11, 0x18, 0x1b, 0x1d]);
        for id in [NORD4, NORD4_PRO] {
            assert!(!model(id).has(Feature::GameMode));
        }
    }

    // derived-private: PN-OPPO-26 and PN-OPPO-27 noise modes, [VENDOR] (the same tree on both;
    // a second extraction of HeyMelody's data, Omega-Destroyer/PairFree docs/oneplus/MODELS.md
    // :1353 and :1384 at 46e760b, gives the same `noiseReductionMode`):
    // Off (mode 1) slot 0 with report child slot 3; noise reduction (5) slot 1 with children Smart
    // (7) slot 7, Deep (4) slot 4, Medium (8) slot 5, Light (3) slot 6; Transparency (2) slot 2 with
    // report child slot 8; no Adaptive (10). Mode names: PN-OPPO-32. A SET sends the mode's slot as
    // one bit in `bit / 8 + 1` bytes, low byte first (PN-OPPO-30; PN-OPPO-28, [CAPTURE]); a report is
    // the child's bit (PN-OPPO-28, [CAPTURE] on Buds 4). For the Pro the bits match its firmware,
    // [FIRMWARE] (PN-OPPO-29).
    #[test]
    fn nord_noise_bytes() {
        let level = |l| NoiseMode::NoiseCancelling { level: Some(l) };
        for id in [NORD4, NORD4_PRO] {
            let m = model(id);
            let row = |mode| {
                let n = m.noise_of(mode).unwrap();
                (n.set.to_vec(), n.event.to_vec())
            };
            assert_eq!(m.noise.len(), 6, "{}", m.name);
            assert_eq!(row(Off), (vec![0x01], vec![0x08]));
            assert_eq!(row(Transparency), (vec![0x04], vec![0x00, 0x01]));
            assert_eq!(row(level(Auto)), (vec![0x80], vec![0x80]));
            assert_eq!(row(level(High)), (vec![0x10], vec![0x10]));
            assert_eq!(row(level(Mid)), (vec![0x20], vec![0x20]));
            assert_eq!(row(level(Low)), (vec![0x40], vec![0x40]));
            assert!(m.noise_of(Adaptive).is_none());
            assert!(
                m.noise_of(NoiseMode::NoiseCancelling { level: None })
                    .is_none()
            );
        }
    }

    // derived-private: the reported mode is a little-endian number of 1 to 4 bytes (PN-OPPO-31), so
    // the width does not matter.
    // Local design, narrower than the source: it also reads a parent's slot as a report (PN-OPPO-32:
    // 0x01 Off, 0x04 Transparency, 0x02 noise cancelling with no level). Only a model with a
    // recording of that form reads it (`OWN_BIT_REPORTS`, `owner_frames_tests.rs`), and there is none
    // of these two, so a parent bit is an invalid value here, never a guessed mode.
    #[test]
    fn nord_reports_compare_by_value() {
        let level = |l| NoiseMode::NoiseCancelling { level: Some(l) };
        for id in [NORD4, NORD4_PRO] {
            let m = model(id);
            assert_eq!(m.noise_report, NoiseReport::Value);
            assert_eq!(m.mode_of_event(&[0x08]), Some(Off));
            assert_eq!(m.mode_of_event(&[0x08, 0x00]), Some(Off));
            assert_eq!(m.mode_of_event(&[0x00, 0x01]), Some(Transparency));
            assert_eq!(
                m.mode_of_event(&[0x00, 0x01, 0x00, 0x00]),
                Some(Transparency)
            );
            assert_eq!(m.mode_of_event(&[0x80, 0x00]), Some(level(Auto)));
            assert_eq!(m.mode_of_event(&[0x40]), Some(level(Low)));
            assert_eq!(m.mode_of_event(&[0x20, 0x00]), Some(level(Mid)));
            assert_eq!(m.mode_of_event(&[0x10]), Some(level(High)));
            for parent in [0x01, 0x02, 0x04] {
                assert_eq!(m.mode_of_event(&[parent]), None);
                assert_eq!(m.mode_of_event(&[parent, 0x00]), None);
            }
            assert_eq!(m.mode_of_event(&[0x00, 0x08]), None);
            assert_eq!(m.mode_of_event(&[]), None);
            assert_eq!(m.mode_of_event(&[0x08, 0, 0, 0, 0]), None);
        }
    }

    // derived-private: presets, [VENDOR]: 067014 (PN-OPPO-27) {mode 11, slot 0}, {14, 1}, {12, 2};
    // 066814 (PN-OPPO-26) {11, 0}, {14, 2}, {12, 1}; PairFree docs/oneplus/MODELS.md :1352 and :1383
    // at 46e760b give the same `equalizerMode`. The slot is the 0x0406 id (PN-OPPO-29, [VENDOR]);
    // mode 11 is Balanced, 14 Clear Vocals, 12 Bass (PN-OPPO-33).
    #[test]
    fn nord_presets() {
        let m = model(NORD4);
        assert_eq!(
            m.eq_presets,
            &[
                (OppoEqPreset::Balanced, 0),
                (OppoEqPreset::Vocal, 1),
                (OppoEqPreset::Bass, 2)
            ]
        );
        assert_eq!(m.preset_of(1), OppoEqPreset::Vocal);
        // The Pro swaps Bass and Vocal.
        let m = model(NORD4_PRO);
        assert_eq!(
            m.eq_presets,
            &[
                (OppoEqPreset::Balanced, 0),
                (OppoEqPreset::Vocal, 2),
                (OppoEqPreset::Bass, 1)
            ]
        );
        assert_eq!(m.preset_of(1), OppoEqPreset::Bass);
        assert_eq!(m.preset_of(2), OppoEqPreset::Vocal);
        assert_eq!(m.preset_id(OppoEqPreset::DeepBass), None);
        assert_eq!(m.preset_of(4), OppoEqPreset::Unknown(4));
    }

    // Two buds and a case: neither model has `oneButton` (derived-private: PN-OPPO-26, PN-OPPO-27;
    // the key for a neckband with one battery, PN-OPPO-41). The bass level (`bassEngine`,
    // 0x0124 / 0x041B) is left out: no owner confirmation or firmware note covers it on these models.
    #[test]
    fn nord_battery_and_bass() {
        for id in [NORD4, NORD4_PRO] {
            assert!(model(id).left_right_case);
            assert!(!model(id).bass_level);
        }
    }
}
