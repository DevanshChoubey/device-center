// Facts (product ids, noise bits, preset ids, switch ids) from a private source, cited by key as
// `derived-private: PN-OPPO-<n>`; no code copied.

//! `OnePlus` models added from per-model facts: rows as data (rule A10).
//!
//! Only what [`OppoModel`] already expresses is kept. Left out on every row: the hearing profile
//! (`0B`), gestures, the hold's noise cycle, custom EQ, codecs, the dual connection device list and
//! find my earbuds; and the ids `0C`, `0F`, `13` and `1C`, which this family's code does not handle.
//! The rows with the hearing profile and custom EQ are listed apart (`super::sound`).

use dc_core::Brand;

use super::Feature::{
    DualConnection, DynamicBass, GameMode, HighRes, InEarDetection, SpatialAudio,
};
use super::{
    NOISE_NORD4, NoiseBytes, NoiseMode, NoiseReport, OppoEqPreset, OppoModel, SessionRules,
};

/// Nord Buds 3: a flat tree, noise reduction slot 0, Off slot 1, Transparency slot 2, no levels and
/// no report children, so a report is the mode's own bit (PN-OPPO-4, PN-OPPO-13). Buds 4's Off bit
/// turns noise cancelling on here (PN-OPPO-14).
pub(super) const NOISE_FLAT: [NoiseBytes; 3] = [
    NoiseBytes {
        mode: NoiseMode::NoiseCancelling { level: None },
        set: &[0x01],
        event: &[0x01],
    },
    NoiseBytes {
        mode: NoiseMode::Off,
        set: &[0x02],
        event: &[0x02],
    },
    NoiseBytes {
        mode: NoiseMode::Transparency,
        set: &[0x04],
        event: &[0x04],
    },
];

/// Balanced 0, Bass 1, Vocal 2 (Buds Pro 2 and Buds 3; PN-OPPO-5, PN-OPPO-1).
const PRESETS_0_BASS_1: [(OppoEqPreset, u8); 3] = [
    (OppoEqPreset::Balanced, 0x00),
    (OppoEqPreset::Vocal, 0x02),
    (OppoEqPreset::Bass, 0x01),
];

/// Buds Pro 3: Balanced 0, Vocal 2, Bass 3; Bold (1) and slot 7 have no preset of ours (PN-OPPO-2).
const PRESETS_BUDS_PRO_3: [(OppoEqPreset, u8); 3] = [
    (OppoEqPreset::Balanced, 0x00),
    (OppoEqPreset::Vocal, 0x02),
    (OppoEqPreset::Bass, 0x03),
];

/// Nord Buds 3: Balanced 3, Vocal 4, Bass 5 (PN-OPPO-4).
const PRESETS_3_4_5: [(OppoEqPreset, u8); 3] = [
    (OppoEqPreset::Balanced, 0x03),
    (OppoEqPreset::Vocal, 0x04),
    (OppoEqPreset::Bass, 0x05),
];

/// Nord Buds 3 Pro: Balanced 3, Bass 5 (PN-OPPO-3). Preset 4 is shown by its number: its owners call
/// it Serenade (GazzasaurusRex/oneplus-buds-omarchy `b85229d`) and Clear Vocals (S1M0N38/opnb3p
/// `c034d1b`).
const PRESETS_NORD_BUDS_3_PRO: [(OppoEqPreset, u8); 3] = [
    (OppoEqPreset::Balanced, 0x03),
    (OppoEqPreset::Unknown(0x04), 0x04),
    (OppoEqPreset::Bass, 0x05),
];

/// The Nord Buds 3 Pro (`064414`).
const NORD_BUDS_3_PRO: u32 = 0x06_4414;

/// What owners of the Nord Buds 3 Pro recorded about its link (docs/oppo-id-audit.md, "Owners'
/// recordings"); no other model is known to do so.
impl OppoModel {
    /// With Auto on, a read of the noise mode answers the level Auto chose; only a push names Auto.
    #[must_use]
    pub fn read_hides_auto(&self) -> bool {
        self.product_id == NORD_BUDS_3_PRO
    }

    /// A link that delivers nothing is known on this model, so a silent one is ended: the paced
    /// models, and the Nord Buds 3 Pro.
    #[must_use]
    pub fn ends_silent_link(&self) -> bool {
        self.session == SessionRules::Paced || self.product_id == NORD_BUDS_3_PRO
    }

    /// The first request on a link sometimes gets no answer, so it is sent once more.
    #[must_use]
    pub fn repeats_first_read(&self) -> bool {
        self.product_id == NORD_BUDS_3_PRO
    }
}

/// The added models, in the order of the source's list. Switches in its `statusQuery` order, only
/// the ids we handle. Game mode `06` is left out where the model has game sound, because there it
/// may be `28` (PN-OPPO-18).
pub const ADDED_MODELS: [OppoModel; 5] = [
    // PN-OPPO-5; owner line PN-OPPO-10.
    OppoModel {
        product_id: 0x06_2014,
        name: "Buds Pro 2",
        brand: Brand::OnePlus,
        left_right_case: true,
        noise: &NOISE_NORD4,
        noise_report: NoiseReport::Value,
        eq_presets: &PRESETS_0_BASS_1,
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
    // PN-OPPO-1; owner line PN-OPPO-6.
    OppoModel {
        product_id: 0x06_3C14,
        name: "Buds 3",
        brand: Brand::OnePlus,
        left_right_case: true,
        noise: &NOISE_NORD4,
        noise_report: NoiseReport::Value,
        eq_presets: &PRESETS_0_BASS_1,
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
    // PN-OPPO-2; owner line PN-OPPO-7. No `1B` (PN-OPPO-19); 3D audio is `0x0422` (PN-OPPO-20).
    OppoModel {
        product_id: 0x06_4014,
        name: "Buds Pro 3",
        brand: Brand::OnePlus,
        left_right_case: true,
        noise: &NOISE_NORD4,
        noise_report: NoiseReport::Value,
        eq_presets: &PRESETS_BUDS_PRO_3,
        features: &[InEarDetection, DualConnection, HighRes, DynamicBass],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-3; owner line PN-OPPO-8.
    OppoModel {
        product_id: 0x06_4414,
        name: "Nord Buds 3 Pro",
        brand: Brand::OnePlus,
        left_right_case: true,
        noise: &NOISE_NORD4,
        noise_report: NoiseReport::Value,
        eq_presets: &PRESETS_NORD_BUDS_3_PRO,
        features: &[
            InEarDetection,
            DualConnection,
            HighRes,
            GameMode,
            SpatialAudio,
            DynamicBass,
        ],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
    // PN-OPPO-4; owner line PN-OPPO-9.
    OppoModel {
        product_id: 0x06_5014,
        name: "Nord Buds 3",
        brand: Brand::OnePlus,
        left_right_case: true,
        noise: &NOISE_FLAT,
        noise_report: NoiseReport::Value,
        eq_presets: &PRESETS_3_4_5,
        features: &[DualConnection, GameMode, SpatialAudio, DynamicBass],
        bass_level: false,
        session: SessionRules::Lockstep,
    },
];

#[cfg(test)]
mod tests;
