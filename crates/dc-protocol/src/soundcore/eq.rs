// Ported from BudsLink (https://github.com/maniacx/BudsLink), soundcoreConfig.js (EqPreset :175-178, HearIdType
// :180-190, EqPresets :194-217, decodeEqualizer :235-252, equalizerInfo/equalizerMode :254-272, bandsToBytes :283,
// roundHalfAwayFromZero :287, applyDrc :306-327, encodeEqualizer :334-365, equalizerForMode :372-404), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The DRC is "Ported from OpenSCQ30 (Kyle Scheuing)" upstream (:308).
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Soundcore equalizer: the 71-byte state block, the 22 presets, the custom curve and the
//! body of the set command with its dynamic range compression (DRC).
//!
//! Bands are stored as `byte = tenths of dB + 120`; a channel whose first byte is `0xFF` is
//! absent. The DRC is worked in exact integers, never floats (rule A8): upstream's `applyDrc`
//! computes in `f64`, which differs from the exact value by one in a DRC byte at an exact `.5`
//! tie (plan call 6, `docs/upstream-sync.md`).

mod hearing;
mod shown;

pub(super) use hearing::untested_write;
pub use hearing::{HearingBytes, HearingWrite};
pub use shown::{EqFormat, EqLayout, EqSet, Equalizer, HearIdAt};

use std::fmt;

use thiserror::Error;

/// Length of the equalizer block in the state body (`EQ_BLOCK_LENGTH`).
pub const EQ_BLOCK_LENGTH: usize = 71;
/// Length of the set command's body (the `encodeEqualizer` array).
pub const SET_BODY_LENGTH: usize = 93;

/// The editable range in whole dB (`equalizerWidget.js` `range: 6`).
const RANGE_DB: u8 = 6;
const EQ_BANDS: usize = 10;
/// The editable bands.
const EDITABLE: usize = 8;
const EQ_MIN: i16 = -120;
const EQ_MAX: i16 = 134;
const EQ_ABSENT: u8 = 0xFF;
/// The preset id that means "custom curve" (`EqPreset.CUSTOM`).
const PRESET_CUSTOM: u16 = 0xFEFE;
/// `HearIdType.CUSTOM`.
const HEAR_TYPE_CUSTOM: u8 = 1;

/// One equalizer channel: ten band bytes.
pub type Channel = [u8; EQ_BANDS];

/// Why an equalizer change cannot be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum EqError {
    /// The earbuds report no equalizer channel, so there is nothing to carry the change on
    /// (upstream sends nothing).
    #[error("the earbuds report no equalizer channel")]
    NoChannel,
    /// A band is outside the model's range.
    #[error("an equalizer band is outside the allowed range")]
    OutOfRange,
    /// The byte that says whether `HearID` is on is neither 0 nor 1, so what plays is not known.
    #[error("the byte that says whether HearID is on has an unknown value ({0})")]
    HearIdSwitch(u8),
    /// The earbuds report `HearID` data that no recording shows how to send back.
    #[error("the device reports HearID data, and it is not known how to send that back")]
    HearingTest,
    /// The preset is not one of the known presets (upstream falls back to preset 0).
    #[error("the equalizer preset is not one this app knows")]
    Unknown,
}

/// The equalizer presets, in upstream's order (`EqPresets`, `soundcoreConfig.js:194-217`). The
/// same list serves the `HearID` favourite genre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum EqPreset {
    /// Soundcore Signature (id 0).
    SoundcoreSignature,
    /// Acoustic (1).
    Acoustic,
    /// Bass Booster (2).
    BassBooster,
    /// Bass Reducer (3).
    BassReducer,
    /// Classical (4).
    Classical,
    /// Podcast (5).
    Podcast,
    /// Dance (6).
    Dance,
    /// Deep (7).
    Deep,
    /// Electronic (8).
    Electronic,
    /// Flat (9).
    Flat,
    /// Hip-Hop (10).
    HipHop,
    /// Jazz (11).
    Jazz,
    /// Latin (12).
    Latin,
    /// Lounge (13).
    Lounge,
    /// Piano (14).
    Piano,
    /// Pop (15).
    Pop,
    /// R&B (16).
    RnB,
    /// Rock (17).
    Rock,
    /// Small Speakers (18).
    SmallSpeakers,
    /// Spoken Word (19).
    SpokenWord,
    /// Treble Booster (20).
    TrebleBooster,
    /// Treble Reducer (21).
    TrebleReducer,
    /// An id the table does not have.
    Unknown(u16),
}

/// Every known preset, by id.
pub const PRESETS: [EqPreset; 22] = [
    EqPreset::SoundcoreSignature,
    EqPreset::Acoustic,
    EqPreset::BassBooster,
    EqPreset::BassReducer,
    EqPreset::Classical,
    EqPreset::Podcast,
    EqPreset::Dance,
    EqPreset::Deep,
    EqPreset::Electronic,
    EqPreset::Flat,
    EqPreset::HipHop,
    EqPreset::Jazz,
    EqPreset::Latin,
    EqPreset::Lounge,
    EqPreset::Piano,
    EqPreset::Pop,
    EqPreset::RnB,
    EqPreset::Rock,
    EqPreset::SmallSpeakers,
    EqPreset::SpokenWord,
    EqPreset::TrebleBooster,
    EqPreset::TrebleReducer,
];

/// The band gains of each preset in tenths of dB, by id (`EqPresets[].bands`).
const PRESET_BANDS: [[i16; EDITABLE]; 22] = [
    [0, 0, 0, 0, 0, 0, 0, 0],
    [40, 10, 20, 20, 40, 40, 40, 20],
    [40, 30, 10, 0, 0, 0, 0, 0],
    [-40, -30, -10, 0, 0, 0, 0, 0],
    [30, 30, -20, -20, 0, 20, 30, 40],
    [-30, 20, 40, 40, 30, 20, 0, -20],
    [20, -30, -10, 10, 20, 20, 10, -30],
    [20, 10, 30, 30, 20, -20, -40, -50],
    [30, 20, -20, 20, 10, 20, 30, 30],
    [-20, -20, -10, 0, 0, 0, -20, -20],
    [20, 30, -10, -10, 20, -10, 20, 30],
    [20, 20, -20, -20, 0, 20, 30, 40],
    [0, 0, -20, -20, -20, 0, 30, 50],
    [-10, 20, 40, 30, 0, -20, 20, 10],
    [0, 30, 30, 20, 40, 50, 30, 40],
    [-10, 10, 30, 30, 10, -10, -20, -30],
    [60, 20, -20, -20, 20, 30, 30, 40],
    [30, 20, -10, -10, 10, 30, 40, 50],
    [40, 30, 10, 0, -20, -30, -40, -40],
    [-30, -20, 10, 20, 20, 10, 0, -30],
    [-20, -20, -20, -10, 10, 20, 20, 40],
    [0, 0, 0, -20, -30, -40, -40, -60],
];

impl EqPreset {
    /// The preset with this wire id; an id outside the table is [`EqPreset::Unknown`].
    #[must_use]
    pub fn from_id(id: u16) -> Self {
        PRESETS
            .get(usize::from(id))
            .copied()
            .unwrap_or(EqPreset::Unknown(id))
    }

    /// The wire id.
    #[must_use]
    pub fn id(self) -> u16 {
        match self {
            EqPreset::Unknown(raw) => raw,
            EqPreset::SoundcoreSignature => 0,
            EqPreset::Acoustic => 1,
            EqPreset::BassBooster => 2,
            EqPreset::BassReducer => 3,
            EqPreset::Classical => 4,
            EqPreset::Podcast => 5,
            EqPreset::Dance => 6,
            EqPreset::Deep => 7,
            EqPreset::Electronic => 8,
            EqPreset::Flat => 9,
            EqPreset::HipHop => 10,
            EqPreset::Jazz => 11,
            EqPreset::Latin => 12,
            EqPreset::Lounge => 13,
            EqPreset::Piano => 14,
            EqPreset::Pop => 15,
            EqPreset::RnB => 16,
            EqPreset::Rock => 17,
            EqPreset::SmallSpeakers => 18,
            EqPreset::SpokenWord => 19,
            EqPreset::TrebleBooster => 20,
            EqPreset::TrebleReducer => 21,
        }
    }

    /// The eight band gains in tenths of dB; `None` for an unknown preset.
    #[must_use]
    pub fn bands_tenths(self) -> Option<[i16; EDITABLE]> {
        if matches!(self, EqPreset::Unknown(_)) {
            return None;
        }
        PRESET_BANDS.get(usize::from(self.id())).copied()
    }
}

/// Which `HearID` curve is active (`HearIdType`, `soundcoreConfig.js:180-184`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HearIdKind {
    /// The initial test result (0).
    Initial,
    /// A custom curve (1).
    Custom,
    /// A genre curve (2).
    Genre,
    /// A value outside 0 to 2.
    Unknown(u8),
}

impl HearIdKind {
    fn from_byte(raw: u8) -> Self {
        match raw {
            0 => HearIdKind::Initial,
            1 => HearIdKind::Custom,
            2 => HearIdKind::Genre,
            other => HearIdKind::Unknown(other),
        }
    }
}

/// What the equalizer is set to (`equalizerMode` and `equalizerInfo`, `:254-272`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EqState {
    /// One of the presets (or an id the table lacks).
    Preset(EqPreset),
    /// A custom curve: the eight bands in tenths of dB, from the first present channel.
    Custom([i16; EDITABLE]),
    /// `HearID` is on. It is shown, never set (plan "Left out").
    HearId {
        /// Which curve.
        kind: HearIdKind,
        /// The favourite genre byte, on a model that has one.
        genre: Option<u8>,
    },
}

/// The 71-byte equalizer block, every byte kept so a change carries the rest back as reported.
///
/// `Debug` prints only the preset, `HearID` and which channels are present: the `HearID` curves and
/// time are a hearing test result and are not printed.
#[derive(Clone, PartialEq, Eq)]
pub struct EqBlock {
    /// The preset id (little endian); `0xFEFE` is the custom curve.
    pub preset_id: u16,
    /// The two equalizer channels; `None` where the first byte is `0xFF`.
    pub eq: [Option<Channel>; 2],
    /// The unknown byte after the channels.
    pub unknown1: u8,
    /// `HearID` is on.
    pub hear_enabled: bool,
    /// The `HearID` curves.
    pub hear_curve: [Option<Channel>; 2],
    /// The four bytes after the curves (the test time).
    pub time: [u8; 4],
    /// The `HearID` type byte.
    pub hear_type: u8,
    /// The custom `HearID` curves.
    pub custom_curve: [Option<Channel>; 2],
    /// The favourite genre byte.
    pub music: u8,
}

impl fmt::Debug for EqBlock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EqBlock")
            .field("preset_id", &self.preset_id)
            .field("channels", &self.eq.iter().filter(|c| c.is_some()).count())
            .field("hear_enabled", &self.hear_enabled)
            .finish_non_exhaustive()
    }
}

fn channel_at(block: &[u8], start: usize) -> Option<Channel> {
    let bytes: Channel = block
        .get(start..start.checked_add(EQ_BANDS)?)?
        .try_into()
        .ok()?;
    (bytes.first() != Some(&EQ_ABSENT)).then_some(bytes)
}

impl EqBlock {
    /// Reads the block from its 71 bytes (`decodeEqualizer`, `:235-252`); `None` if `block` is
    /// shorter.
    #[must_use]
    pub fn decode(block: &[u8]) -> Option<Self> {
        if block.len() < EQ_BLOCK_LENGTH {
            return None;
        }
        Some(Self {
            preset_id: u16::from_le_bytes([*block.first()?, *block.get(1)?]),
            eq: [channel_at(block, 2), channel_at(block, 12)],
            unknown1: *block.get(22)?,
            hear_enabled: *block.get(23)? == 1,
            hear_curve: [channel_at(block, 24), channel_at(block, 34)],
            time: block.get(44..48)?.try_into().ok()?,
            hear_type: *block.get(48)?,
            custom_curve: [channel_at(block, 49), channel_at(block, 59)],
            music: *block.get(69)?,
        })
    }

    fn first_channel(&self) -> Option<&Channel> {
        self.eq.iter().flatten().next()
    }

    /// What the equalizer is set to.
    ///
    /// # Errors
    /// [`EqError::NoChannel`] for a custom curve when no channel is present: there is no curve to
    /// show. A preset or `HearID` needs no channel to be shown.
    pub fn state(&self) -> Result<EqState, EqError> {
        if self.hear_enabled {
            return Ok(EqState::HearId {
                kind: HearIdKind::from_byte(self.hear_type),
                genre: Some(self.music),
            });
        }
        if self.preset_id != PRESET_CUSTOM {
            return Ok(EqState::Preset(EqPreset::from_id(self.preset_id)));
        }
        let channel = self.first_channel().ok_or(EqError::NoChannel)?;
        let mut bands = [0i16; EDITABLE];
        for (band, byte) in bands.iter_mut().zip(channel.iter()) {
            *band = i16::from(*byte).saturating_add(EQ_MIN);
        }
        Ok(EqState::Custom(bands))
    }
}

/// A change to the equalizer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqChange {
    /// Select a preset.
    Preset(EqPreset),
    /// Set the eight bands, in whole dB, each within the model's range.
    Custom([i8; EDITABLE]),
}

impl EqChange {
    /// The eight bands in tenths of dB.
    fn tenths(self) -> Result<[i16; EDITABLE], EqError> {
        match self {
            Self::Preset(preset) => preset.bands_tenths().ok_or(EqError::Unknown),
            Self::Custom(bands) => {
                let mut tenths = [0i16; EDITABLE];
                for (slot, db) in tenths.iter_mut().zip(bands.iter()) {
                    if db.unsigned_abs() > RANGE_DB {
                        return Err(EqError::OutOfRange);
                    }
                    *slot = i16::from(*db).saturating_mul(10);
                }
                Ok(tenths)
            }
        }
    }

    /// What the device reports once it has this change.
    ///
    /// # Errors
    /// [`EqError::Unknown`] for an unknown preset, [`EqError::OutOfRange`] for a band outside -6..=6 dB.
    pub fn state(self) -> Result<EqState, EqError> {
        let tenths = self.tenths()?;
        Ok(match self {
            Self::Preset(preset) => EqState::Preset(preset),
            Self::Custom(_) => EqState::Custom(tenths),
        })
    }
}

/// Replaces the editable bands of a channel with `tenths`; the two bands past them stay as the
/// earbuds reported them (`withBands`, `:376-380`).
fn with_bands(channel: Option<Channel>, tenths: &[i16; EDITABLE]) -> Option<Channel> {
    let mut out = channel?;
    for (slot, t) in out.iter_mut().zip(tenths.iter()) {
        *slot = band_byte(*t);
    }
    Some(out)
}

/// `bandsToBytes`, `:283`: clamp to -120..=134 tenths and add 120.
fn band_byte(tenths: i16) -> u8 {
    let clamped = tenths.clamp(EQ_MIN, EQ_MAX);
    u8::try_from(clamped.saturating_sub(EQ_MIN)).unwrap_or(u8::MAX)
}

/// The block after `change` (`equalizerForMode`, `:372-404`): `HearID` off, the new bands in every
/// present channel, everything else as reported.
///
/// # Errors
/// [`EqError::NoChannel`] when no equalizer channel is present, [`EqError::Unknown`] for an
/// unknown preset, [`EqError::OutOfRange`] for a band outside -6..=6 dB.
pub fn apply(block: &EqBlock, change: EqChange) -> Result<EqBlock, EqError> {
    if block.first_channel().is_none() {
        return Err(EqError::NoChannel);
    }
    let tenths = change.tenths()?;
    let preset_id = match change {
        EqChange::Preset(preset) => preset.id(),
        EqChange::Custom(_) => PRESET_CUSTOM,
    };
    let mut next = block.clone();
    next.hear_enabled = false;
    next.preset_id = preset_id;
    next.eq = [
        with_bands(block.eq[0], &tenths),
        with_bands(block.eq[1], &tenths),
    ];
    Ok(next)
}

/// The DRC coefficients scaled by 10^5 (`DRC_COEFFICIENTS`, `:293`). The products are worked
/// out exactly: `0.71 x 0.85 = 0.6035`, `1.73 x 0.95 = 1.6435`, `0.81 x 0.85 = 0.6885`,
/// `0.82 x 0.85 = 0.697`, `1.83 x 0.95 = 1.7385`. The four `-68850` entries at (1,2), (3,2),
/// (4,5) and (6,5) are upstream's `lows` and `highs` substitutions (`:313-322`), which replace a
/// zero coefficient there.
const DRC: [[i64; EDITABLE]; EDITABLE] = [
    [126_000, -60_350, 17_700, -4_940, 3_450, -1_970, 750, -217],
    [
        -60_350, 164_350, -68_850, 20_400, -6_800, 4_500, -2_350, 750,
    ],
    [
        17_700, -68_850, 164_350, -68_850, 20_800, -7_000, 4_500, -1_970,
    ],
    [
        -4_940, 20_400, -68_850, 164_350, -69_700, 20_800, -6_800, 3_450,
    ],
    [
        3_450, -6_800, 20_800, -69_700, 164_350, -68_850, 20_400, -4_940,
    ],
    [
        -1_970, 4_500, -7_000, 20_800, -68_850, 164_350, -68_850, 17_700,
    ],
    [
        750, -2_350, 4_500, -6_800, 20_400, -68_850, 173_850, -60_350,
    ],
    [-217, 750, -1_970, 3_450, -4_940, 17_700, -60_350, 150_000],
];

/// `S / 10^6` rounded half away from zero, in exact integers (`roundHalfAwayFromZero`, `:287`).
fn round_half_away(sum: i64) -> i64 {
    let magnitude = sum.unsigned_abs().saturating_add(500_000) / 1_000_000;
    let magnitude = i64::try_from(magnitude).unwrap_or(i64::MAX);
    if sum < 0 {
        magnitude.saturating_neg()
    } else {
        magnitude
    }
}

/// The dynamic range compression the earbuds expect for the effective curve (`applyDrc`,
/// `:310-327`), in exact integers.
fn drc(tenths: [i16; EDITABLE]) -> [i16; EDITABLE] {
    let mut out = [0i16; EDITABLE];
    for (slot, row) in out.iter_mut().zip(DRC.iter()) {
        let sum = row.iter().zip(tenths.iter()).fold(0i64, |acc, (c, t)| {
            acc.saturating_add(c.saturating_mul(i64::from(*t)))
        });
        *slot = i16::try_from(round_half_away(sum)).unwrap_or(i16::MAX);
    }
    out
}

/// The DRC copy of a channel: eight compressed bands, then the two fixed bytes `0x78 0x00`.
fn drc_channel(channel: &Channel) -> Channel {
    let mut tenths = [0i16; EDITABLE];
    for (slot, byte) in tenths.iter_mut().zip(channel.iter()) {
        *slot = i16::from(*byte).saturating_add(EQ_MIN);
    }
    let mut out = [0u8; EQ_BANDS];
    for (slot, value) in out.iter_mut().zip(drc(tenths)) {
        *slot = band_byte(value);
    }
    // `EQ_UNUSED_BANDS.slice(8)` is [0, -120]; the last byte is then forced to 0 (:358).
    if let Some(ninth) = out.get_mut(EDITABLE) {
        *ninth = band_byte(0);
    }
    out
}

fn push_channels(out: &mut Vec<u8>, channels: &[Option<Channel>; 2]) {
    for channel in channels {
        out.extend_from_slice(&channel.unwrap_or([EQ_ABSENT; EQ_BANDS]));
    }
}

/// The 93-byte body of the set equalizer command for `block` (`encodeEqualizer`, `:334-365`),
/// including the shared-channel fill and the DRC copy of the active curve.
#[must_use]
pub fn encode_set(block: &EqBlock) -> Vec<u8> {
    let active = if block.hear_enabled {
        if block.hear_type == HEAR_TYPE_CUSTOM {
            &block.custom_curve
        } else {
            &block.hear_curve
        }
    } else {
        &block.eq
    };
    // The earbuds report one channel when it is not a `HearID` curve; both buds play the effective
    // curve, and an absent channel there would be played as maximum gain.
    let shared = active.iter().flatten().next();
    let [low, high] = preset_id_bytes(block.preset_id);
    let mut out = Vec::with_capacity(SET_BODY_LENGTH);
    out.extend_from_slice(&[low, high, block.music, 0]);
    push_channels(&mut out, &block.eq);
    out.extend_from_slice(&[0, block.unknown1, u8::from(block.hear_enabled)]);
    push_channels(&mut out, &block.hear_curve);
    out.extend_from_slice(&block.time);
    out.push(block.hear_type);
    push_channels(&mut out, &block.custom_curve);
    for channel in active {
        if let Some(c) = channel.as_ref().or(shared) {
            out.extend_from_slice(&drc_channel(c));
        } else {
            out.extend_from_slice(&[EQ_ABSENT; EQ_BANDS - 1]);
            out.push(0);
        }
    }
    out.push(0);
    out
}

fn preset_id_bytes(id: u16) -> [u8; 2] {
    id.to_le_bytes()
}

#[cfg(test)]
mod tests;
