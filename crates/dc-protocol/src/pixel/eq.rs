// Ported from BudsLink (https://github.com/maniacx/BudsLink), googleBuds/googleBudsConfig.js
// (the EQ presets :62-71) and googleBuds/googleBudsProtocol.js (the float fields :298-320,
// :443-460), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Pixel Buds equalizer: five gains, kept as the IEEE-754 binary32 bits the buds send.
//!
//! Upstream rounds every gain to a whole decibel. The official app sets tenths (a Pixel Buds Pro 2
//! reports 0.1, 0.0, 0.3, 0.2, 0.2 dB, `captures/pro2_official_app.txt`), so a rounded value would
//! show a curve the buds do not have. No float type is used: the gain is shown through integer
//! arithmetic on the bits, and bands are compared and written back bit for bit.
//!
//! Upstream's preset table is rounded too. Two of Google's presets have half decibels, so their
//! gains here are not upstream's ([`EqPreset::bands`]).

use super::messages::MessageError;

/// Five EQ band gains, each finite and -6 to 6 dB.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(into = "[u32; 5]", try_from = "[u32; 5]")]
pub struct EqBands([u32; 5]);

impl From<EqBands> for [u32; 5] {
    fn from(bands: EqBands) -> Self {
        bands.0
    }
}

impl TryFrom<[u32; 5]> for EqBands {
    type Error = MessageError;

    fn try_from(bits: [u32; 5]) -> Result<Self, Self::Error> {
        Self::from_bits(bits)
    }
}

impl EqBands {
    /// Bands of whole decibels, or `None` when any gain is outside -6 to 6.
    #[must_use]
    pub fn new(gains: [i8; 5]) -> Option<Self> {
        let mut bits = [0; 5];
        for (slot, gain) in bits.iter_mut().zip(gains) {
            *slot = bits_of_gain(gain)?;
        }
        Some(Self(bits))
    }

    /// Bands of half decibels (3 is 1.5 dB), the step of Google's own app, or `None` when any gain is outside -6 to 6 dB.
    #[must_use]
    pub fn halves(gains: [i8; 5]) -> Option<Self> {
        let mut bits = [0; 5];
        for (slot, gain) in bits.iter_mut().zip(gains) {
            *slot = bits_of_half(gain)?;
        }
        Some(Self(bits))
    }

    /// Bands as the buds send them.
    ///
    /// # Errors
    /// [`MessageError::NotFinite`] or [`MessageError::GainOutOfRange`] for a gain no equalizer has.
    pub fn from_bits(mut bits: [u32; 5]) -> Result<Self, MessageError> {
        for slot in &mut bits {
            tenths_from_bits(*slot)?;
            // Minus zero is zero.
            if *slot == SIGN {
                *slot = 0;
            }
        }
        Ok(Self(bits))
    }

    /// The gains as binary32 bits.
    #[must_use]
    pub fn bits(self) -> [u32; 5] {
        self.0
    }

    /// The gains in tenths of a decibel, rounded to the nearest tenth, for showing them.
    #[must_use]
    pub fn tenths(self) -> [i8; 5] {
        self.0.map(|bits| tenths_from_bits(bits).unwrap_or(0))
    }

    /// Bands of a table whose gains are all -6 to 6.
    fn whole(gains: [i8; 5]) -> Self {
        Self(gains.map(|gain| bits_of_gain(gain).unwrap_or(0)))
    }
}

/// A named EQ preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqPreset {
    /// Flat.
    Default,
    /// Upstream "heavy-bass".
    BassBoost,
    /// Upstream "light-bass".
    BassReducer,
    /// Upstream "balanced".
    Balanced,
    /// Upstream "vocal-boost".
    VocalBoost,
    /// Upstream "clarity".
    Clarity,
}

impl EqPreset {
    /// Every preset, in upstream's order.
    pub const ALL: [Self; 6] = [
        Self::Default,
        Self::BassBoost,
        Self::BassReducer,
        Self::Balanced,
        Self::VocalBoost,
        Self::Clarity,
    ];

    /// The preset's bands, as Google's app writes them.
    ///
    /// Provenance: derived-doc, read from a real Pixel Buds Pro 2 (tedsluis/opencontrolpixelbudspro2
    /// 29ca74d, `PROTOCOL.md:977-988`) and a real Pixel Buds Pro (nikhil-prabhu/BarBuds dd376d8,
    /// `drivers/pixel_buds_pro/mod.rs:69-81`). Upstream has -1 for -1.5, and -3, 1 and 3 for -3.5,
    /// 0.5 and 2.5.
    #[must_use]
    pub fn bands(self) -> EqBands {
        match self {
            Self::Default => EqBands::whole([0, 0, 0, 0, 0]),
            Self::BassBoost => EqBands::whole([5, 3, 0, 0, 0]),
            // -5, -1.5, 0, 0, 0
            Self::BassReducer => EqBands([0xc0a0_0000, 0xbfc0_0000, 0, 0, 0]),
            // -3.5, 0.5, 1, -1, 2.5
            Self::Balanced => EqBands([
                0xc060_0000,
                0x3f00_0000,
                0x3f80_0000,
                0xbf80_0000,
                0x4020_0000,
            ]),
            Self::VocalBoost => EqBands::whole([-1, 0, 4, 2, 0]),
            Self::Clarity => EqBands::whole([-2, 0, 2, 3, 5]),
        }
    }

    /// The preset whose bands equal these, if any.
    #[must_use]
    pub fn of(bands: EqBands) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.bands() == bands)
    }
}

/// The sign bit of a binary32.
const SIGN: u32 = 0x8000_0000;
/// The IEEE-754 binary32 bit patterns of 0 to 6.
const GAIN_BITS: [u32; 7] = [
    0x0000_0000,
    0x3f80_0000,
    0x4000_0000,
    0x4040_0000,
    0x4080_0000,
    0x40a0_0000,
    0x40c0_0000,
];
/// The magnitude bits of 6.0.
const SIX_BITS: u32 = 0x40c0_0000;

/// The binary32 bits of a whole-dB gain, or `None` outside -6 to 6.
#[must_use]
pub fn bits_of_gain(gain: i8) -> Option<u32> {
    let magnitude = *GAIN_BITS.get(usize::from(gain.unsigned_abs()))?;
    Some(if gain < 0 {
        magnitude | SIGN
    } else {
        magnitude
    })
}

/// The binary32 bits of `halves` half decibels, or `None` outside -12 to 12.
// derived-doc: Omega-Destroyer/PairFree 67877f47ebce79ce2893799384f36ee48eb0e36e, `docs/pixel/PROTOCOL.md` L207-L208: the sliders of
// Google's app move in 0.5 dB steps (`user_eq_increment`). Read 2026-12-29.
#[must_use]
pub fn bits_of_half(halves: i8) -> Option<u32> {
    let size = halves.unsigned_abs();
    if size > 12 {
        return None;
    }
    // An even number is a whole gain; the half between two is the sum of both over two: 1.5 is 3 with one less in the exponent.
    let magnitude = match size {
        1 => 0x3f00_0000,
        3 => 0x3fc0_0000,
        5 => 0x4020_0000,
        7 => 0x4060_0000,
        9 => 0x4090_0000,
        11 => 0x40b0_0000,
        even => *GAIN_BITS.get(usize::from(even / 2))?,
    };
    Some(if halves < 0 && magnitude != 0 {
        magnitude | SIGN
    } else {
        magnitude
    })
}

/// Reads a binary32 gain as tenths of a decibel, to the nearest tenth (a half away from zero).
///
/// # Errors
/// [`MessageError::NotFinite`] for NaN or infinity; [`MessageError::GainOutOfRange`] for a finite
/// value beyond 6 dB in either direction.
pub fn tenths_from_bits(bits: u32) -> Result<i8, MessageError> {
    let magnitude = bits & !SIGN;
    let exponent = magnitude >> 23;
    if exponent == 0xff {
        return Err(MessageError::NotFinite);
    }
    // Finite magnitudes order like their bit patterns.
    if magnitude > SIX_BITS {
        return Err(MessageError::GainOutOfRange);
    }
    // Below 2^-5 every value rounds to 0 tenths (and so do zero and the subnormals, exponent 0).
    let exp = i64::from(exponent).saturating_sub(127);
    if exp < -5 {
        return Ok(0);
    }
    let significand = u64::from((magnitude & 0x007f_ffff) | 0x0080_0000);
    // value = significand * 2^(exp - 23); exp is -5 to 2, so the shift is 21 to 28.
    let shift = u32::try_from(23_i64.saturating_sub(exp)).unwrap_or(28);
    let half = 1_u64.checked_shl(shift.saturating_sub(1)).unwrap_or(0);
    let tenths = significand
        .saturating_mul(10)
        .saturating_add(half)
        .checked_shr(shift)
        .unwrap_or(0);
    let value = i8::try_from(tenths).map_err(|_| MessageError::GainOutOfRange)?;
    Ok(if bits & SIGN == 0 {
        value
    } else {
        value.saturating_neg()
    })
}

#[cfg(test)]
mod half_tests {
    use super::*;

    // IEEE-754 binary32 by hand: 0.5 is 3f000000, 1.5 is 3fc00000, 5.5 is 40b00000. Google's own curves have 0.5, -1.5, 2.5 and
    // -3.5 (`EqPreset::bands`).
    #[test]
    fn half_decibels_have_their_exact_bits() {
        for halves in -12..=12_i8 {
            let bits = bits_of_half(halves).unwrap();
            let tenths = tenths_from_bits(bits).unwrap();
            assert_eq!(tenths, halves.saturating_mul(5), "{halves}");
        }
        assert_eq!(bits_of_half(1), Some(0x3f00_0000));
        assert_eq!(bits_of_half(-3), Some(0xbfc0_0000));
        assert_eq!(bits_of_half(0), Some(0));
        assert_eq!(bits_of_half(13), None);
        assert_eq!(bits_of_half(i8::MIN), None);
        assert_eq!(
            EqBands::halves([-7, 1, 2, -2, 5]),
            Some(EqPreset::Balanced.bands())
        );
    }
}
