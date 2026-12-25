// Facts (product ids, noise bits, preset ids, switch ids) from a private source, cited by key as
// `derived-private: PN-OPPO-<n>`; no code copied.

//! The remaining owner-confirmed `OnePlus` models: rows as data (rule A10).
//!
//! The same mapping as [`super::ADDED_MODELS`]: only what [`OppoModel`] already expresses is kept.
//! Left out on every row: the hearing profile (`0B`), gestures, the hold's noise cycle, custom EQ,
//! codecs, the dual connection device list, find my earbuds, and the ids `0C`, `0F`, `13`, `16`,
//! `1C`, `1E`, `27`, `28`, `32`, `37`, `3A` and `3B`, which this family's code does not handle.
//! The rows with the hearing profile and custom EQ are listed apart (`super::sound`).
//! Presets other than Balanced (modes 11 and 17), Clear Vocals (3, 14, 32) and Bass (12) have no
//! preset of ours (PN-OPPO-95) and read as `Unknown`.

use dc_core::Brand;

use super::Feature::{
    DualConnection, DynamicBass, GameMode, HighRes, InEarDetection, SpatialAudio,
};
use super::added::NOISE_FLAT;
use super::{
    AncLevel, NOISE_NORD4, NoiseBytes, NoiseMode, NoiseReport, OppoEqPreset, OppoModel,
    SessionRules,
};

/// Nord Buds 2. The maker's data has noise cancelling `01` and Off `02` (chiragverma11/melodyctl, `whitelist.json`, `062414`); an owner's
/// program has them the other way round (himanshuxgit/NordBudsMacControl 6e40221, `Main.swift` L15-L21). So neither is named or
/// written, and one of them reads as a mode this app does not know. Both have Transparency `04`.
const NOISE_ONLY_TRANSPARENCY: [NoiseBytes; 1] = [NoiseBytes {
    mode: NoiseMode::Transparency,
    set: &[0x04],
    event: &[0x04],
}];

/// A flat tree of levels: Off slot 0, Transparency slot 1, Light (our Low) slot 2, Deep (our High)
/// slot 3, no parent and no report children, so a report is the mode's own bit (PN-OPPO-53,
/// PN-OPPO-71, PN-OPPO-97, PN-OPPO-13).
pub(super) const NOISE_LIGHT_DEEP: [NoiseBytes; 4] = [
    NoiseBytes {
        mode: NoiseMode::Off,
        set: &[0x01],
        event: &[0x01],
    },
    NoiseBytes {
        mode: NoiseMode::Transparency,
        set: &[0x02],
        event: &[0x02],
    },
    NoiseBytes {
        mode: NoiseMode::NoiseCancelling {
            level: Some(AncLevel::Low),
        },
        set: &[0x04],
        event: &[0x04],
    },
    NoiseBytes {
        mode: NoiseMode::NoiseCancelling {
            level: Some(AncLevel::High),
        },
        set: &[0x08],
        event: &[0x08],
    },
];

/// Balanced 0, Bass 1 (Buds Ace; PN-OPPO-49).
const PRESETS_BALANCED_0_BASS_1: [(OppoEqPreset, u8); 2] =
    [(OppoEqPreset::Balanced, 0x00), (OppoEqPreset::Bass, 0x01)];

/// Balanced 0, Vocal 2 (Buds Clip; PN-OPPO-50).
const PRESETS_CLIP: [(OppoEqPreset, u8); 2] =
    [(OppoEqPreset::Balanced, 0x00), (OppoEqPreset::Vocal, 0x02)];

/// Balanced 0, Vocal 2, Bass 3 (Buds Pro 4; PN-OPPO-51).
const PRESETS_PRO_4: [(OppoEqPreset, u8); 3] = [
    (OppoEqPreset::Balanced, 0x00),
    (OppoEqPreset::Vocal, 0x02),
    (OppoEqPreset::Bass, 0x03),
];

/// Balanced 0, Vocal 2, Bass 1 (Buds Pro 2R, Nord Buds 3r; PN-OPPO-52, PN-OPPO-58).
const PRESETS_VOCAL_2_BASS_1: [(OppoEqPreset, u8); 3] = [
    (OppoEqPreset::Balanced, 0x00),
    (OppoEqPreset::Vocal, 0x02),
    (OppoEqPreset::Bass, 0x01),
];

/// Balanced 0, Vocal 3, Bass 1 (Bullets Z2 ANC, Bullets Z3, Nord Buds 2; PN-OPPO-54, PN-OPPO-55,
/// PN-OPPO-56).
const PRESETS_VOCAL_3_BASS_1: [(OppoEqPreset, u8); 3] = [
    (OppoEqPreset::Balanced, 0x00),
    (OppoEqPreset::Vocal, 0x03),
    (OppoEqPreset::Bass, 0x01),
];

/// Balanced 0, Bass 2 (Nord Buds 2r; PN-OPPO-57).
const PRESETS_BALANCED_0_BASS_2: [(OppoEqPreset, u8); 2] =
    [(OppoEqPreset::Balanced, 0x00), (OppoEqPreset::Bass, 0x02)];

/// The models, in the order of the source's confirmed list (PN-OPPO-72 to PN-OPPO-81). Switches in
/// each entry's `statusQuery` order, only the ids we handle; game mode `06` is left out where the
/// entry has game sound, because there it may be `28` (PN-OPPO-18).
pub const ONEPLUS_MODELS: [OppoModel; 10] = [
    // PN-OPPO-49; owner line PN-OPPO-72.
    OppoModel {
        product_id: 0x06_2814,
        name: "Buds Ace",
        brand: Brand::OnePlus,
        left_right_case: true,
        noise: &NOISE_FLAT,
        noise_report: NoiseReport::Value,
        eq_presets: &PRESETS_BALANCED_0_BASS_1,
        features: &[GameMode, DynamicBass],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-50; owner line PN-OPPO-73. No noise control.
    OppoModel {
        product_id: 0x06_E410,
        name: "Buds Clip",
        brand: Brand::OnePlus,
        left_right_case: true,
        noise: &[],
        noise_report: NoiseReport::Value,
        eq_presets: &PRESETS_CLIP,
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
    // PN-OPPO-51; owner line PN-OPPO-74. Adaptive is left out: its report children are modes no
    // mode of ours names (PN-OPPO-97).
    OppoModel {
        product_id: 0x06_7814,
        name: "Buds Pro 4",
        brand: Brand::OnePlus,
        left_right_case: true,
        noise: &NOISE_NORD4,
        noise_report: NoiseReport::Value,
        eq_presets: &PRESETS_PRO_4,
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
    // PN-OPPO-52; owner line PN-OPPO-75.
    OppoModel {
        product_id: 0x06_3414,
        name: "Buds Pro 2R",
        brand: Brand::OnePlus,
        left_right_case: true,
        noise: &NOISE_NORD4,
        noise_report: NoiseReport::Value,
        eq_presets: &PRESETS_VOCAL_2_BASS_1,
        features: &[
            InEarDetection,
            DualConnection,
            HighRes,
            GameMode,
            DynamicBass,
        ],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-53; owner line PN-OPPO-76. `eqKind` null: no built-in preset row (PN-OPPO-96).
    OppoModel {
        product_id: 0x06_1014,
        name: "Buds Z2",
        brand: Brand::OnePlus,
        left_right_case: true,
        noise: &NOISE_LIGHT_DEEP,
        noise_report: NoiseReport::Value,
        eq_presets: &[],
        features: &[InEarDetection],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-54; owner line PN-OPPO-77.
    OppoModel {
        product_id: 0x05_0C14,
        name: "BulletsWireless Z2 ANC",
        brand: Brand::OnePlus,
        left_right_case: true,
        noise: &NOISE_FLAT,
        noise_report: NoiseReport::Value,
        eq_presets: &PRESETS_VOCAL_3_BASS_1,
        features: &[DynamicBass],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-55; owner line PN-OPPO-78. No noise control.
    OppoModel {
        product_id: 0x05_1014,
        name: "Bullets Wireless Z3",
        brand: Brand::OnePlus,
        left_right_case: true,
        noise: &[],
        noise_report: NoiseReport::Value,
        eq_presets: &PRESETS_VOCAL_3_BASS_1,
        features: &[SpatialAudio, DynamicBass],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-56; owner line PN-OPPO-79.
    OppoModel {
        product_id: 0x06_2414,
        name: "Nord Buds 2",
        brand: Brand::OnePlus,
        left_right_case: true,
        noise: &NOISE_ONLY_TRANSPARENCY,
        noise_report: NoiseReport::Value,
        eq_presets: &PRESETS_VOCAL_3_BASS_1,
        features: &[GameMode, DynamicBass],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-57; owner line PN-OPPO-80. No noise control.
    OppoModel {
        product_id: 0x06_2C14,
        name: "Nord Buds 2r",
        brand: Brand::OnePlus,
        left_right_case: true,
        noise: &[],
        noise_report: NoiseReport::Value,
        eq_presets: &PRESETS_BALANCED_0_BASS_2,
        features: &[GameMode],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-58; owner line PN-OPPO-81. No noise control.
    OppoModel {
        product_id: 0x06_5854,
        name: "Nord Buds 3r",
        brand: Brand::OnePlus,
        left_right_case: true,
        noise: &[],
        noise_report: NoiseReport::Value,
        eq_presets: &PRESETS_VOCAL_2_BASS_1,
        features: &[DualConnection, GameMode, SpatialAudio],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
];

#[cfg(test)]
mod tests;
