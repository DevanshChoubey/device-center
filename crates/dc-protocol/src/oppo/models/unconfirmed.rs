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

use super::{AncLevel, NOISE_NORD4, NoiseBytes, NoiseMode, NoiseReport, OppoEqPreset, OppoModel};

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
/// list no preset. OPPO Enco X2, X3, Free4, X3s, Free4（丹拿版）, Air5s, Clip2, Air5s（星光版）
/// and Buds3s (PN-OPPO-187, PN-OPPO-195, PN-OPPO-200, PN-OPPO-210 to PN-OPPO-214, PN-OPPO-216;
/// PN-OPPO-95, PN-OPPO-152).
const EQ_NOT_PORTED: [u32; 9] = [
    0x06_3C10, 0x06_7410, 0x06_8C10, 0x06_BC10, 0x06_C010, 0x06_C810, 0x06_E010, 0x06_E810,
    0x06_F450,
];

/// Whether the unconfirmed row with this id has an equalizer that is not ported yet.
pub(super) fn eq_not_ported(id: u32) -> bool {
    EQ_NOT_PORTED.contains(&id)
}

impl OppoModel {
    /// Whether the row gives nothing to read but the battery: an unconfirmed model with no switch,
    /// noise mode or preset of ours, and no equalizer whose presets are not ported. Nothing says
    /// such a model lacks a setting, so none reads as missing (controller ruling, 2026-12-17).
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
