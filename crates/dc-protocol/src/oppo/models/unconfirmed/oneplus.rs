// Facts (product ids, noise bits, preset ids, switch ids) from a private source, cited by key as
// `derived-private: PN-OPPO-<n>`; no code copied.

//! The unconfirmed `OnePlus` models (PN-OPPO-151): rows as data (rule A10), read only. The
//! Bullets Wireless Z2 (PN-OPPO-156) is a neckband without `oneButton`: its battery parts come from
//! its battery reply (`OppoModel::parts_from_reply`).

use dc_core::Brand::OnePlus;

use super::super::Feature::{
    DualConnection, DynamicBass, GameMode, HighRes, InEarDetection, SpatialAudio,
};
use super::super::NOISE_NORD4;
use super::super::OppoEqPreset::{Balanced, Bass, Bold, Vocal};
use super::super::added::NOISE_FLAT;
use super::{NOISE_LIGHT_DEEP_SMART, NOISE_NORD4_NO_MID, OppoModel, row};

/// The models, in the order of the source's list (PN-OPPO-156 to PN-OPPO-169). The Buds and Buds Z
/// have a second id each (PN-OPPO-170, PN-OPPO-171), which maps to their row.
pub const ONEPLUS_UNCONFIRMED: [OppoModel; 14] = [
    // PN-OPPO-156.
    row(
        0x05_0414,
        OnePlus,
        "Bullets Wireless Z2",
        true,
        &[],
        &[],
        &[],
    ),
    // PN-OPPO-157.
    row(0x06_0414, OnePlus, "Buds", true, &[], &[], &[]),
    // PN-OPPO-158.
    row(0x06_0814, OnePlus, "Buds Z", true, &[], &[], &[]),
    // PN-OPPO-159.
    row(
        0x06_0C14,
        OnePlus,
        "Buds Pro",
        true,
        &NOISE_LIGHT_DEEP_SMART,
        // Names and numbers: `guard::PRESETS_READ_BACK`.
        &[(Balanced, 0x00), (Bass, 0x01), (Vocal, 0x02), (Bold, 0x03)],
        &[InEarDetection, DualConnection],
    ),
    // PN-OPPO-160.
    row(
        0x06_1414,
        OnePlus,
        "Nord Buds",
        true,
        &[],
        &[(Balanced, 0x00), (Bass, 0x01), (Vocal, 0x02)],
        &[GameMode],
    ),
    // PN-OPPO-161.
    row(
        0x06_1814,
        OnePlus,
        "Buds N",
        true,
        &[],
        &[(Balanced, 0x00), (Bass, 0x01), (Vocal, 0x02)],
        &[GameMode],
    ),
    // PN-OPPO-162.
    row(
        0x06_1C14,
        OnePlus,
        "Nord Buds CE",
        true,
        &[],
        &[(Balanced, 0x00), (Bass, 0x01), (Vocal, 0x02)],
        &[GameMode],
    ),
    // PN-OPPO-163.
    row(
        0x06_3014,
        OnePlus,
        "Buds Pro 2（轻享版）",
        true,
        &NOISE_NORD4,
        &[(Balanced, 0x00), (Bass, 0x01), (Vocal, 0x02)],
        &[
            InEarDetection,
            DualConnection,
            HighRes,
            GameMode,
            DynamicBass,
        ],
    ),
    // PN-OPPO-164.
    row(
        0x06_4814,
        OnePlus,
        "Buds V",
        true,
        &[],
        &[(Balanced, 0x00), (Bass, 0x02)],
        &[GameMode],
    ),
    // PN-OPPO-165.
    row(
        0x06_4C14,
        OnePlus,
        "Buds Ace 2",
        true,
        &NOISE_FLAT,
        &[(Balanced, 0x03), (Vocal, 0x04), (Bass, 0x05)],
        &[DualConnection, GameMode, SpatialAudio, DynamicBass],
    ),
    // PN-OPPO-166.
    row(
        0x06_5C14,
        OnePlus,
        "Open Buds",
        true,
        &[],
        &[(Bass, 0x03)],
        &[],
    ),
    // PN-OPPO-167.
    row(
        0x06_6054,
        OnePlus,
        "Buds 3V",
        true,
        &[],
        &[(Balanced, 0x00), (Bass, 0x01), (Vocal, 0x02)],
        &[DualConnection, SpatialAudio],
    ),
    // PN-OPPO-168.
    row(
        0x06_6414,
        OnePlus,
        "Buds Ace 3",
        true,
        &NOISE_NORD4,
        &[(Balanced, 0x00), (Bass, 0x01), (Vocal, 0x02)],
        &[
            InEarDetection,
            DualConnection,
            HighRes,
            SpatialAudio,
            DynamicBass,
        ],
    ),
    // PN-OPPO-169.
    row(
        0x06_7414,
        OnePlus,
        "Flow Buds",
        true,
        &NOISE_NORD4_NO_MID,
        &[(Balanced, 0x00), (Bass, 0x01), (Vocal, 0x02)],
        &[
            InEarDetection,
            DualConnection,
            HighRes,
            SpatialAudio,
            DynamicBass,
        ],
    ),
];
