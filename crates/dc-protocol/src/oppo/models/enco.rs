// Facts (product ids, noise bits, preset ids, switch ids) from a private source, cited by key as
// `derived-private: PN-OPPO-<n>`; no code copied.

//! The owner-confirmed OPPO (Enco) models: rows as data (rule A10).
//!
//! The same mapping as the `OnePlus` rows ([`super::ONEPLUS_MODELS`]). Most OPPO presets have
//! names of their own (PN-OPPO-95): the rows have them from two public sources ([`super::named`]).
//! The transparency with voice mode (6) and the Adaptive children (modes 11 to 13) have no mode of
//! ours and are left out (PN-OPPO-97).

use dc_core::Brand;

use super::Feature::{
    DualConnection, DynamicBass, GameMode, HighRes, InEarDetection, SpatialAudio,
};
use super::added::NOISE_FLAT;
use super::oneplus::NOISE_LIGHT_DEEP;
use super::{
    AncLevel, NOISE_NORD4, NoiseBytes, NoiseMode, NoiseReport, OppoModel, SessionRules, named,
};

/// Enco Air5 (`06D810`, firmware `116.116.101`): the Buds 4 style tree, and the buds report each mode
/// with the byte they were set with: Off `01`, Transparency `04`, Deep `10`, Medium `20`, Light `40`,
/// Smart `80`, one byte each (derived-private: PN-OPPO-426, owner-tested; PN-OPPO-62 for the tree).
/// Off does not come back as `08`, nor Transparency as `00 01`, as on the Buds 4 (PN-OPPO-28).
const NOISE_AIR5: [NoiseBytes; 6] = [
    NoiseBytes {
        mode: NoiseMode::Off,
        set: &[0x01],
        event: &[0x01],
    },
    NoiseBytes {
        mode: NoiseMode::Transparency,
        set: &[0x04],
        event: &[0x04],
    },
    air5_level(AncLevel::Auto, &[0x80]),
    air5_level(AncLevel::Low, &[0x40]),
    air5_level(AncLevel::Mid, &[0x20]),
    air5_level(AncLevel::High, &[0x10]),
];

/// A noise cancelling level of the Air5 whose set byte and report byte are the same.
const fn air5_level(level: AncLevel, bit: &'static [u8]) -> NoiseBytes {
    NoiseBytes {
        mode: NoiseMode::NoiseCancelling { level: Some(level) },
        set: bit,
        event: bit,
    }
}

/// The models, in the order of the source's confirmed list (PN-OPPO-82 to PN-OPPO-94). Switches in
/// each entry's `statusQuery` order, only the ids we handle; game mode `06` is left out where the
/// entry has game sound (PN-OPPO-18).
pub const ENCO_MODELS: [OppoModel; 13] = [
    // PN-OPPO-59; owner line PN-OPPO-82.
    OppoModel {
        product_id: 0x06_3810,
        name: "Enco Air2 Pro",
        brand: Brand::Oppo,
        left_right_case: true,
        noise: &NOISE_FLAT,
        noise_report: NoiseReport::Value,
        eq_presets: &named::NATURE_BASS_VOCALS,
        features: &[InEarDetection, GameMode],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-60; owner line PN-OPPO-83 (its case level shows 0).
    OppoModel {
        product_id: 0x06_7010,
        name: "Enco Air3i",
        brand: Brand::Oppo,
        left_right_case: true,
        noise: &[],
        noise_report: NoiseReport::Value,
        eq_presets: &named::NATURE_BASS_VOCALS,
        features: &[GameMode, SpatialAudio],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-61; owner line PN-OPPO-84.
    OppoModel {
        product_id: 0x06_5C10,
        name: "Enco Air3 Pro",
        brand: Brand::Oppo,
        left_right_case: true,
        noise: &NOISE_NORD4,
        noise_report: NoiseReport::Value,
        eq_presets: &named::NATURE_BASS_INSPIRATION,
        features: &[
            InEarDetection,
            DualConnection,
            HighRes,
            GameMode,
            SpatialAudio,
        ],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-62; owner line PN-OPPO-85; noise bytes PN-OPPO-426. Its `28` and `37` switches read and
    // write (PN-OPPO-427), but this app has no setting for either: not added.
    OppoModel {
        product_id: 0x06_D810,
        name: "Enco Air5",
        brand: Brand::Oppo,
        left_right_case: true,
        noise: &NOISE_AIR5,
        noise_report: NoiseReport::Value,
        eq_presets: &named::ULTIMATE_VOCALS_BASS,
        features: &[InEarDetection, DualConnection, SpatialAudio],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-63; owner line PN-OPPO-86.
    OppoModel {
        product_id: 0x06_C410,
        name: "Enco Air5 Pro",
        brand: Brand::Oppo,
        left_right_case: true,
        noise: &NOISE_NORD4,
        noise_report: NoiseReport::Value,
        eq_presets: &named::ULTIMATE_BASS_VOCALS,
        features: &[
            InEarDetection,
            DualConnection,
            HighRes,
            SpatialAudio,
            DynamicBass,
        ],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-64; owner line PN-OPPO-87. Game mode `06` is left out: this model's game-mode push
    // has the state in byte 3, which this app's push decoder does not read (PN-OPPO-102).
    OppoModel {
        product_id: 0x06_2410,
        name: "Enco Buds",
        brand: Brand::Oppo,
        left_right_case: true,
        noise: &[],
        noise_report: NoiseReport::Value,
        eq_presets: &[],
        features: &[],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-65; owner line PN-OPPO-88.
    OppoModel {
        product_id: 0x06_4810,
        name: "Enco Buds2",
        brand: Brand::Oppo,
        left_right_case: true,
        noise: &[],
        noise_report: NoiseReport::Value,
        eq_presets: &named::NATURE_BASS_VOCALS,
        features: &[GameMode],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-66; owner line PN-OPPO-89.
    OppoModel {
        product_id: 0x06_8010,
        name: "Enco Buds2 Pro",
        brand: Brand::Oppo,
        left_right_case: true,
        noise: &[],
        noise_report: NoiseReport::Value,
        eq_presets: &named::BOLD_1,
        features: &[GameMode],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-67; owner line PN-OPPO-90. `1B` is hidden: no 3D audio is heard (PN-OPPO-99).
    OppoModel {
        product_id: 0x06_A850,
        name: "Enco Buds3 Pro",
        brand: Brand::Oppo,
        left_right_case: true,
        noise: &[],
        noise_report: NoiseReport::Value,
        eq_presets: &named::NATURE_VOCALS_BASS,
        features: &[DualConnection],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-68; owner line PN-OPPO-91.
    OppoModel {
        product_id: 0x06_2010,
        name: "Enco Free2",
        brand: Brand::Oppo,
        left_right_case: true,
        noise: &NOISE_FLAT,
        noise_report: NoiseReport::Value,
        eq_presets: &named::CLASSIC,
        features: &[InEarDetection, DualConnection, GameMode],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-69; owner line PN-OPPO-92.
    OppoModel {
        product_id: 0x06_6010,
        name: "Enco Free3",
        brand: Brand::Oppo,
        left_right_case: true,
        noise: &NOISE_NORD4,
        noise_report: NoiseReport::Value,
        eq_presets: &named::NATURE_BASS_INSPIRATION,
        features: &[
            InEarDetection,
            DualConnection,
            HighRes,
            GameMode,
            SpatialAudio,
        ],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-70; owner line PN-OPPO-93.
    OppoModel {
        product_id: 0x06_EC10,
        name: "Enco X4",
        brand: Brand::Oppo,
        left_right_case: true,
        noise: &NOISE_NORD4,
        noise_report: NoiseReport::Value,
        eq_presets: &named::X4,
        features: &[
            InEarDetection,
            DualConnection,
            HighRes,
            SpatialAudio,
            DynamicBass,
        ],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-71; owner line PN-OPPO-94.
    OppoModel {
        product_id: 0x06_1410,
        name: "Enco X",
        brand: Brand::Oppo,
        left_right_case: true,
        noise: &NOISE_LIGHT_DEEP,
        noise_report: NoiseReport::Value,
        eq_presets: &named::X,
        features: &[InEarDetection, HighRes],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
];

/// The realme Buds Air 3 Neo: the maker's data has "Balanced", "Bass Boost+" and "Bright" for it
/// (`Omega-Destroyer/PairFree` 629c134, `data/oneplus/realme.json` L11154-L11171), which this app does
/// not name.
const EQ_NOT_PORTED: [u32; 1] = [0x06_1812];

impl OppoModel {
    /// Whether the model has an equalizer whose presets this app cannot name yet. Such a model
    /// lists no preset, but the equalizer must not be called missing (rule A1).
    #[must_use]
    pub fn eq_not_ported(&self) -> bool {
        EQ_NOT_PORTED.contains(&self.product_id)
            || super::unconfirmed::eq_not_ported(self.product_id)
    }
}

#[cfg(test)]
mod tests;
