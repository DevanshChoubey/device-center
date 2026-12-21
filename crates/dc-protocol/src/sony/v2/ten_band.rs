// derived-upstream: BudsLink sonySocketV2.js `_parseEqualizer` and `setEqualizer` (ten-band branch),
// commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The ten-band equalizer (WF-1000XM6, WH-1000XM6, `LinkBuds` Clip).
//!
//! It shares the opcodes and the inquiry type byte of the six-band one; the count byte is `0A`,
//! the gains go from -6 to 6 and travel as `gain + 6`. Its presets are another set, so it has its
//! own type instead of [`super::super::v1::EqPreset`].

use super::super::v1::{Message, MessageError, too_short};
use super::{Context, OP_SET_EQ, SonyCaps};

/// Number of bands.
const TEN: usize = 10;
/// The count byte of a ten-band message.
const COUNT: u8 = 0x0A;
/// The largest gain, and the offset added to a gain on the wire.
const MAX_GAIN: i8 = 6;
/// `EqInquiredType.PRESET_EQ`.
const TYPE_PRESET: u8 = 0x00;
/// `EqInquiredType.PRESET_EQ_AND_ERRORCODE`, which the WH-1000XM6 uses on firmware 3.1.5.
pub(super) const TYPE_ERRORCODE: u8 = 0x04;

/// The error for a ten-band write on a model for which only one source has it.
pub const TEN_BANDS_READ_ONLY: &str = "Changing the ten-band equalizer is not supported yet on this model, because no second source confirms the command there.";
/// The error for a six-band request on the inquiry type only ten-band models are known to use.
pub(super) const SIX_BANDS_ON_ERRORCODE: &str = "this kind of equalizer is turned off until it is verified on hardware: no second source confirms its command";

/// The preset of a ten-band equalizer. Open set: an unknown code is kept.
// derived-doc: mos9527 `EqPresetId` (ProtocolV2T1.hpp, 6d6296ad) and the vendor app's names as
// Sony-Sound-Studio lists them (docs/research/v2-equalizer.md, c089ec8f); observed: the preset list
// a LinkBuds Clip reported (`51 00 0a 0d 08 ..`, mos9527 tests/WF-LC900-2.0.3-equalizer).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TenBandPreset {
    /// Flat (`0x00`).
    Off,
    /// Heavy (`0x30`).
    Heavy,
    /// Clear (`0x31`).
    Clear,
    /// Hard (`0x32`).
    Hard,
    /// Soft (`0x33`).
    Soft,
    /// The user's own bands (`0xA0`).
    Custom,
    /// User setting 1 (`0xA1`).
    User1,
    /// User setting 2 (`0xA2`).
    User2,
    /// A preset code this codec does not know; the raw code is kept.
    Unknown(u8),
}

impl TenBandPreset {
    /// The preset of a wire code.
    #[must_use]
    pub fn from_code(code: u8) -> Self {
        match code {
            0x00 => Self::Off,
            0x30 => Self::Heavy,
            0x31 => Self::Clear,
            0x32 => Self::Hard,
            0x33 => Self::Soft,
            0xA0 => Self::Custom,
            0xA1 => Self::User1,
            0xA2 => Self::User2,
            other => Self::Unknown(other),
        }
    }

    /// The wire code of this preset.
    #[must_use]
    pub fn code(self) -> u8 {
        match self {
            Self::Off => 0x00,
            Self::Heavy => 0x30,
            Self::Clear => 0x31,
            Self::Hard => 0x32,
            Self::Soft => 0x33,
            Self::Custom => 0xA0,
            Self::User1 => 0xA1,
            Self::User2 => 0xA2,
            Self::Unknown(raw) => raw,
        }
    }
}

/// `57|59 type preset 0A band*10`, exactly 14 bytes; a band is `gain + 6`, at most 12.
pub(super) fn decode(payload: &[u8], pushed: bool) -> Result<Message, MessageError> {
    let [_, _, preset, count, raw @ ..] = payload else {
        return Err(too_short(payload));
    };
    if *count != COUNT {
        return Err(MessageError::OutOfRange {
            what: "eq band count",
            raw: *count,
        });
    }
    if raw.len() != TEN {
        return Err(too_short(payload));
    }
    let mut bands = [0_i8; TEN];
    for (slot, raw) in bands.iter_mut().zip(raw) {
        *slot = i8::try_from(*raw)
            .ok()
            .map(|v| v.saturating_sub(MAX_GAIN))
            .filter(|gain| *gain <= MAX_GAIN)
            .ok_or(MessageError::OutOfRange {
                what: "eq band",
                raw: *raw,
            })?;
    }
    Ok(Message::TenBandEqualizer {
        preset: TenBandPreset::from_code(*preset),
        bands,
        pushed,
    })
}

/// Refuses a gain outside -6 to 6.
pub(in super::super) fn check_bands(bands: &[i8; 10]) -> Result<(), MessageError> {
    match bands.iter().find(|b| !(-MAX_GAIN..=MAX_GAIN).contains(*b)) {
        Some(band) => Err(MessageError::OutOfRange {
            what: "eq band",
            raw: u8::from_ne_bytes(band.to_ne_bytes()),
        }),
        None => Ok(()),
    }
}

/// `58 type A0 0A band*10`: the bands are always written as the user's own preset, as the vendor
/// app does; bands sent under another preset make the device switch to it anyway.
pub(super) fn set_bands(
    bands: &[i8; 10],
    caps: &SonyCaps,
    context: &Context,
) -> Result<Vec<u8>, MessageError> {
    if !caps.equalizer_ten_bands {
        return Err(MessageError::NotOnModel {
            what: "a ten-band equalizer",
        });
    }
    if !caps.ten_band_writes {
        return Err(MessageError::NotPorted {
            what: TEN_BANDS_READ_ONLY,
        });
    }
    let kind = context.eq_inquiry;
    if !matches!(kind, TYPE_PRESET | TYPE_ERRORCODE) {
        return Err(MessageError::NotPorted {
            what: "a ten-band equalizer of this type is turned off until it is verified on hardware",
        });
    }
    check_bands(bands)?;
    let mut out = vec![OP_SET_EQ, kind, TenBandPreset::Custom.code(), COUNT];
    for band in bands {
        out.push(
            band.checked_add(MAX_GAIN)
                .and_then(|v| u8::try_from(v).ok())
                .ok_or(MessageError::OutOfRange {
                    what: "eq band",
                    raw: u8::from_ne_bytes(band.to_ne_bytes()),
                })?,
        );
    }
    Ok(out)
}
