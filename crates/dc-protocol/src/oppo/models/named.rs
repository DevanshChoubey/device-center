//! The equalizer presets whose names and numbers two separate public sources give, as data (rule
//! A10). Each table's two sources are its models' rows of
//! [`TWO_SOURCES`](crate::oppo::guard::TWO_SOURCES).
//!
//! derived-upstream: the names and numbers are the maker's, as `Omega-Destroyer/PairFree` 629c134
//! has them (`data/oneplus/devices.json`, `eq`). "Nature Balance" is [`OppoEqPreset::Balanced`] and
//! "Clear vocals" and "Pure vocals" are [`OppoEqPreset::Vocal`], as on the rows that had them.

use super::OppoEqPreset;
use super::OppoEqPreset::{
    Balanced, Bass, BassBoost, Bold, Classic, Clear, CrispHighs, Default, DynamicBass, Dynaudio,
    DynaudioHighRes, DynaudioOriginal, DynaudioSimpleClear, DynaudioWarmSoft, NaturalInspiration,
    ThunderingBass, UltimateSound, Vibrant, Vocal,
};

type Presets<const N: usize> = [(OppoEqPreset, u8); N];

/// Enco Air2 Pro, Air3i and Buds2.
pub(super) const NATURE_BASS_VOCALS: Presets<3> = [(Balanced, 0), (BassBoost, 1), (Vocal, 2)];
/// Enco Buds3 Pro: the other order.
pub(super) const NATURE_VOCALS_BASS: Presets<3> = [(Balanced, 0), (BassBoost, 2), (Vocal, 1)];
/// Enco Air3 Pro and Free3.
pub(super) const NATURE_BASS_INSPIRATION: Presets<3> =
    [(Balanced, 0), (BassBoost, 1), (NaturalInspiration, 2)];
/// Enco Free2.
pub(super) const CLASSIC: Presets<4> = [(Classic, 0), (DynamicBass, 1), (Vocal, 2), (Clear, 3)];
/// Enco Air5 and Free4.
pub(super) const ULTIMATE_VOCALS_BASS: Presets<3> =
    [(UltimateSound, 0), (Vocal, 1), (ThunderingBass, 2)];
/// Enco Air5 Pro and Air5s: the other order.
pub(super) const ULTIMATE_BASS_VOCALS: Presets<3> =
    [(UltimateSound, 0), (Vocal, 2), (ThunderingBass, 1)];
/// Enco X4.
pub(super) const X4: Presets<5> = [
    (DynaudioOriginal, 0),
    (DynaudioHighRes, 7),
    (Vocal, 2),
    (CrispHighs, 1),
    (ThunderingBass, 3),
];
/// Enco X.
pub(super) const X: Presets<3> = [
    (Default, 0),
    (DynaudioSimpleClear, 1),
    (DynaudioWarmSoft, 2),
];
/// Enco Clip2.
pub(super) const CLIP2: Presets<4> = [(UltimateSound, 0), (Vibrant, 3), (Vocal, 2), (Dynaudio, 4)];

/// Buds Pro 2 and Buds Pro 2R.
pub(super) const BOLD_3: Presets<4> = [(Balanced, 0), (Bold, 3), (Vocal, 2), (Bass, 1)];
/// Bullets Wireless Z2 ANC and Z3, Nord Buds 2.
pub(super) const BOLD_2: Presets<4> = [(Balanced, 0), (Bold, 2), (Vocal, 3), (Bass, 1)];
/// Nord Buds 2r and Enco Buds2 Pro.
pub(super) const BOLD_1: Presets<3> = [(Balanced, 0), (Bold, 1), (Bass, 2)];
/// Buds Pro 3 and Buds Pro 4.
pub(super) const BOLD_1_DYNAUDIO_7: Presets<5> = [
    (Balanced, 0),
    (Bold, 1),
    (Vocal, 2),
    (Bass, 3),
    (Dynaudio, 7),
];
