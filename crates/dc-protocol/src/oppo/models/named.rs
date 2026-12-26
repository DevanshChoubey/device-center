//! The equalizer presets whose names and numbers public sources give, as data (rule A10). Each table's
//! sources are its models' rows of [`TWO_SOURCES`](crate::oppo::guard::TWO_SOURCES) or
//! [`official`](crate::oppo::guard::official).
//!
//! derived-upstream: the names and numbers are the maker's, as `Omega-Destroyer/PairFree` 629c134
//! has them (`data/oneplus/devices.json`, `eq`). "Nature Balance" is [`OppoEqPreset::Balanced`] and
//! "Clear vocals" and "Pure vocals" are [`OppoEqPreset::Vocal`], as on the rows that had them.

use super::OppoEqPreset;
use super::OppoEqPreset::{
    Balanced, Bass, BassBoost, Bold, Classic, Clear, CrispHighs, Default, DynamicBass, Dynaudio,
    DynaudioHighRes, DynaudioOriginal, DynaudioSimpleClear, DynaudioWarmSoft, GalacticMonologue,
    Gentle, NaturalInspiration, RenoDawn, RenoPurpleGalaxy, RenoSunriseGlow, ThunderingBass,
    UltimateSound, Vibrant, Vocal,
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

// Only the maker's list gives the tables from here on (`guard::official`).

/// `OnePlus` Buds Pro 2（轻享版）, Nord Buds and Buds N.
pub(super) const BASS_VOCALS_BOLD: Presets<4> = [(Balanced, 0), (Bold, 3), (Vocal, 2), (Bass, 1)];
/// `OnePlus` Buds 3V, Buds Ace 3 and Flow Buds.
pub(super) const BASS_VOCALS: Presets<3> = [(Balanced, 0), (Vocal, 2), (Bass, 1)];
/// `OnePlus` Nord Buds CE.
pub(super) const BASS_VOCALS_GENTLE: Presets<4> =
    [(Bass, 1), (Balanced, 0), (Vocal, 2), (Gentle, 3)];
/// `OnePlus` Buds Ace.
pub(super) const BOLD_2_NO_VOCALS: Presets<3> = [(Balanced, 0), (Bass, 1), (Bold, 2)];
/// `OnePlus` Buds Clip.
pub(super) const BUDS_CLIP: Presets<4> = [(Balanced, 0), (Vibrant, 3), (Vocal, 2), (Dynaudio, 4)];
/// `OnePlus` Open Buds and OPPO Enco Clip. The fourth, Bass, is in a list for newer versions of the app only: it is read and not offered.
pub(super) const OPEN: Presets<4> = [(Default, 0), (Vibrant, 1), (Vocal, 2), (Bass, 3)];
/// Enco M33.
pub(super) const NATURE_BASS_BOLD_VOCALS: Presets<4> =
    [(Balanced, 0), (Bold, 2), (Vocal, 3), (BassBoost, 1)];
/// Enco R.
pub(super) const NATURE_BASS_VOCALS_GENTLE: Presets<4> =
    [(Balanced, 0), (BassBoost, 1), (Vocal, 2), (Gentle, 3)];
/// Enco R Pro.
pub(super) const RENO_DAWN: Presets<3> = [(RenoDawn, 0), (BassBoost, 1), (Vocal, 2)];
/// Enco R2.
pub(super) const RENO_SUNRISE_GLOW: Presets<3> = [(RenoSunriseGlow, 0), (BassBoost, 1), (Vocal, 2)];
/// Enco R3.
pub(super) const RENO_PURPLE_GALAXY: Presets<3> =
    [(RenoPurpleGalaxy, 0), (BassBoost, 1), (Vocal, 2)];
/// Enco R3 Pro.
pub(super) const GALACTIC: Presets<3> = [(GalacticMonologue, 0), (BassBoost, 1), (Vocal, 2)];
/// Enco X3s and Free4 Dynaudio.
pub(super) const ULTIMATE_VOCALS_BASS_DYNAUDIO: Presets<4> = [
    (UltimateSound, 0),
    (Vocal, 1),
    (ThunderingBass, 2),
    (Dynaudio, 3),
];
