// Facts (product ids, noise bits, preset ids, switch ids) from a private source, cited by key as
// `derived-private: PN-OPPO-<n>`; no code copied.

//! The models no owner has confirmed (PN-OPPO-151): recognised, named and read, never written.
//!
//! Every row here is unconfirmed: [`OppoModel::is_unconfirmed`] says so, the guard turns every
//! change off for it ([`crate::oppo::guard::NOT_CONFIRMED`]), and a write is refused before a byte
//! is built. A row reads only what the source's entry says, with the mapping of the confirmed rows
//! ([`super::ONEPLUS_MODELS`], [`super::REALME_MODELS`]):
//!
//! - Switches: the entry's `statusQuery`, then `1A` for `windMode`, `09` for `voiceBoost` and `1D`
//!   for `bassBands` 3 (PN-OPPO-143), once each, only the ids this family's code handles. Game mode
//!   `06` is left out where the entry has game sound (PN-OPPO-18) or the product id puts the
//!   game-mode state in byte 3 (PN-OPPO-102); high-res `18` is left out where the entry has `hiRes`,
//!   whose row picks a codec, not a switch (PN-OPPO-101). No `statusQuery`, no switch.
//! - Noise: each mode's slot is its SET bit; a report child's slot is its report bit, else the
//!   mode's own (PN-OPPO-12, PN-OPPO-13). Transparency with voice (mode 6) has no mode of ours
//!   (PN-OPPO-97).
//! - Presets: Balanced (11, 17), Clear Vocals (3, 14, 32), Bass (12) and realme Link's four (101 to
//!   104) map (PN-OPPO-95, PN-OPPO-142); the firmware-gated ones are left out (PN-OPPO-152). An entry
//!   with presets of which none maps has an equalizer that is not ported yet; `eqKind` null has
//!   none (PN-OPPO-96).
//! - Battery: one where the entry has `oneButton`, else two buds and a case (PN-OPPO-100), except a
//!   neckband without `oneButton`, whose parts come from its battery reply
//!   ([`OppoModel::parts_from_reply`], PN-OPPO-241). The bass level is not read on any row.

use dc_core::Brand;

use super::{
    AncLevel, Feature, NOISE_NORD4, NoiseBytes, NoiseMode, NoiseReport, OppoEqPreset, OppoModel,
    SessionRules,
};

mod dizo;
mod oneplus;
mod oppo;
mod realme;

pub use dizo::DIZO_UNCONFIRMED;
pub use oneplus::ONEPLUS_UNCONFIRMED;
pub use oppo::OPPO_UNCONFIRMED;
pub use realme::REALME_UNCONFIRMED;

/// The `OnePlus` Buds Pro tree (PN-OPPO-159): Off slot 0, Transparency slot 1, Light (our Low)
/// slot 2, Deep (our High) slot 3, Smart (our Auto) slot 4, no parent and no report children, so a
/// report is the mode's own bit (PN-OPPO-12, PN-OPPO-13, PN-OPPO-97).
const NOISE_LIGHT_DEEP_SMART: [NoiseBytes; 5] = [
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
    NoiseBytes {
        mode: NoiseMode::NoiseCancelling {
            level: Some(AncLevel::Auto),
        },
        set: &[0x10],
        event: &[0x10],
    },
];

/// The Nord Buds 4 tree without Medium (`OnePlus` Flow Buds and the OPPO Enco Air5s): noise
/// reduction slot 1 with Smart slot 7, Deep slot 4, Light slot 6; Off slot 0 with report child slot
/// 3; Transparency slot 2 with report child slot 8 (PN-OPPO-169, PN-OPPO-12, PN-OPPO-13).
const NOISE_NORD4_NO_MID: [NoiseBytes; 5] = [
    NoiseBytes {
        mode: NoiseMode::Off,
        set: &[0x01],
        event: &[0x08],
    },
    NoiseBytes {
        mode: NoiseMode::Transparency,
        set: &[0x04],
        event: &[0x00, 0x01],
    },
    NoiseBytes {
        mode: NoiseMode::NoiseCancelling {
            level: Some(AncLevel::Auto),
        },
        set: &[0x80],
        event: &[0x80],
    },
    NoiseBytes {
        mode: NoiseMode::NoiseCancelling {
            level: Some(AncLevel::Low),
        },
        set: &[0x40],
        event: &[0x40],
    },
    NoiseBytes {
        mode: NoiseMode::NoiseCancelling {
            level: Some(AncLevel::High),
        },
        set: &[0x10],
        event: &[0x10],
    },
];

/// The Nord Buds 4 tree with Adaptive (mode 10) at slot 11 with no report children, so a report is
/// its own bit (OPPO Enco Free4, X3s and Free4（丹拿版）; PN-OPPO-200, PN-OPPO-97, PN-OPPO-13).
const NOISE_NORD4_ADAPTIVE: [NoiseBytes; 7] = [
    NOISE_NORD4[0],
    NOISE_NORD4[1],
    NOISE_NORD4[2],
    NOISE_NORD4[3],
    NOISE_NORD4[4],
    NOISE_NORD4[5],
    NoiseBytes {
        mode: NoiseMode::Adaptive,
        set: &[0x00, 0x08],
        event: &[0x00, 0x08],
    },
];

/// The Enco X3: the Nord Buds 4 tree, but Transparency is set by the bit of its report child. The bit of the mode itself (`04`) turned
/// on another kind of transparency on a real pair (`JonathanChan-geek/EncoX3-Mac` 1aec5e6, `docs/evidence/anc-first-cycle.md:14` and
/// `2026-09-23-anc-verified.md:10`; PN-OPPO-195 has both children).
const NOISE_X3: [NoiseBytes; 6] = [
    NOISE_NORD4[0],
    NoiseBytes {
        mode: NoiseMode::Transparency,
        set: &[0x00, 0x01],
        event: &[0x00, 0x01],
    },
    NOISE_NORD4[2],
    NOISE_NORD4[3],
    NOISE_NORD4[4],
    NOISE_NORD4[5],
];

/// An unconfirmed row: compared by value, as every row of the private notes, and no bass level.
const fn row(
    product_id: u32,
    brand: Brand,
    name: &'static str,
    left_right_case: bool,
    noise: &'static [NoiseBytes],
    eq_presets: &'static [(OppoEqPreset, u8)],
    features: &'static [super::Feature],
) -> OppoModel {
    OppoModel {
        product_id,
        name,
        brand,
        left_right_case,
        noise,
        noise_report: NoiseReport::Value,
        eq_presets,
        features,
        bass_level: false,
        session: SessionRules::Lockstep,
    }
}

/// A model's second id and the id of its row (PN-OPPO-146): the `OnePlus` Buds and Buds Z have two
/// entries each with the same data (PN-OPPO-157 and PN-OPPO-170, PN-OPPO-158 and PN-OPPO-171).
pub(super) const SECOND_IDS: [(u32, u32); 2] = [(0x06_8414, 0x06_0414), (0x06_8814, 0x06_0814)];

/// Every unconfirmed row.
pub fn unconfirmed_models() -> impl Iterator<Item = &'static OppoModel> {
    ONEPLUS_UNCONFIRMED
        .iter()
        .chain(OPPO_UNCONFIRMED.iter())
        .chain(REALME_UNCONFIRMED.iter())
        .chain(DIZO_UNCONFIRMED.iter())
}

/// The unconfirmed rows that have an equalizer whose presets have no name of ours yet: their rows
/// list no preset. OPPO Enco X2, X3s, Free4（丹拿版）, Air5s（星光版）and Buds3s (PN-OPPO-187, PN-OPPO-210,
/// PN-OPPO-211, PN-OPPO-214, PN-OPPO-216; PN-OPPO-95, PN-OPPO-152); realme Buds Air 3 ("Balanced",
/// "Bass Boost+" and "Bright" in `Omega-Destroyer/PairFree` 629c134, `data/oneplus/realme.json`
/// L10861-L10878).
const EQ_NOT_PORTED: [u32; 6] = [
    0x06_3C10, 0x06_BC10, 0x06_C010, 0x06_E810, 0x06_F450, 0x06_0812,
];

/// The switches an unconfirmed entry lists that its row leaves out on purpose: they read "not
/// ported yet", never "not on" the model.
/// - Game mode `06` with game sound, where it may be `28` (PN-OPPO-18): `OnePlus` Buds 3V, Buds
///   Ace 3, Flow Buds; OPPO Enco X3, Air4i, R4, Air5s, Air5s（星光版）(PN-OPPO-167 to PN-OPPO-169,
///   PN-OPPO-195, PN-OPPO-202, PN-OPPO-206, PN-OPPO-212, PN-OPPO-214); and where the game-mode push
///   has its state in byte 3 (PN-OPPO-102): Enco Air Lite, R, Air2 (PN-OPPO-183, PN-OPPO-185,
///   PN-OPPO-186).
/// - High-res `18` with `hiRes`, whose row picks a codec (PN-OPPO-101): Enco X2 (PN-OPPO-187).
/// - Auto answer with `autoAnswer`, a write-only row the buds never report (PN-OPPO-145): realme
///   Buds Wireless 3 Neo, Wireless 6 Neo, Wireless 6, Wireless 6 ANC, N1 Pro, T500 Pro Harry Potter
///   Edition, `TechLife` Buds T500 Pro (PN-OPPO-218 to PN-OPPO-221, PN-OPPO-224, PN-OPPO-227,
///   PN-OPPO-228); and the realme Buds Air 3 (`Omega-Destroyer/PairFree` 629c134,
///   `data/oneplus/realme.json` L10881).
const SWITCHES_NOT_PORTED: [(u32, Feature); 20] = [
    (0x06_6054, Feature::GameMode),
    (0x06_6414, Feature::GameMode),
    (0x06_7414, Feature::GameMode),
    (0x06_7410, Feature::GameMode),
    (0x06_9850, Feature::GameMode),
    (0x06_AC50, Feature::GameMode),
    (0x06_C810, Feature::GameMode),
    (0x06_E810, Feature::GameMode),
    (0x06_2810, Feature::GameMode),
    (0x06_3010, Feature::GameMode),
    (0x06_3410, Feature::GameMode),
    (0x06_3C10, Feature::HighRes),
    (0x05_0C12, Feature::AutoAnswer),
    (0x05_1812, Feature::AutoAnswer),
    (0x05_1C52, Feature::AutoAnswer),
    (0x05_2052, Feature::AutoAnswer),
    (0x06_3812, Feature::AutoAnswer),
    (0x06_7452, Feature::AutoAnswer),
    (0x06_7852, Feature::AutoAnswer),
    (0x06_0812, Feature::AutoAnswer),
];

/// The unconfirmed rows whose entry has `bassEngine`, the bass level's only source (`0x041B`,
/// PN-OPPO-244), which no row reads: it reads "not supported yet". `OnePlus` Buds Pro 2（轻享版）, Buds
/// Ace 2, Buds Ace 3, Flow Buds; OPPO Enco M33, X3i, Air5s, Air5s（星光版）; realme Buds Wireless 3
/// Neo, N1 Pro (PN-OPPO-163, PN-OPPO-165, PN-OPPO-168, PN-OPPO-169, PN-OPPO-175, PN-OPPO-193,
/// PN-OPPO-212, PN-OPPO-214, PN-OPPO-218, PN-OPPO-224).
const BASS_LEVEL_NOT_PORTED: [u32; 10] = [
    0x06_3014, 0x06_4C14, 0x06_6414, 0x06_7414, 0x05_0C10, 0x06_6810, 0x06_C810, 0x06_E810,
    0x05_0C12, 0x06_3812,
];

/// Whether the unconfirmed row with this id lists `feature` and leaves it out on purpose.
pub(super) fn switch_not_ported(id: u32, feature: Feature) -> bool {
    SWITCHES_NOT_PORTED.contains(&(id, feature))
}

/// Whether the unconfirmed row with this id lists the bass level and leaves it out on purpose.
pub(super) fn bass_level_not_ported(id: u32) -> bool {
    BASS_LEVEL_NOT_PORTED.contains(&id)
}

/// Whether the unconfirmed row with this id has an equalizer that is not ported yet.
pub(super) fn eq_not_ported(id: u32) -> bool {
    EQ_NOT_PORTED.contains(&id)
}

impl OppoModel {
    /// Whether the row gives nothing to read but the battery: an unconfirmed model with no switch,
    /// noise mode or preset of ours, and no equalizer whose presets are not ported. Nothing says
    /// such a model lacks a setting, so none reads as missing (since 2026-12-17).
    #[must_use]
    pub fn has_no_data(&self) -> bool {
        self.is_unconfirmed()
            && self.noise.is_empty()
            && self.eq_presets.is_empty()
            && self.features.is_empty()
            && !self.bass_level
            && !eq_not_ported(self.product_id)
    }

    /// No owner has confirmed this model (PN-OPPO-151): it is read, and no change is sent to it.
    #[must_use]
    pub fn is_unconfirmed(&self) -> bool {
        unconfirmed_models().any(|m| m.product_id == self.product_id)
    }
}

#[cfg(test)]
mod tests;
