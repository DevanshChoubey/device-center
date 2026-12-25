//! The custom equalizer curve (`0xC044` read, `0xF041` write): bass, mid and treble.
//!
//! The payload is `03`, the overall gain, three bands of `type, gain, frequency, Q` and nine zero
//! bytes, every number a little-endian 32-bit float. The overall gain takes back the highest
//! boost. Written from facts in a capture (B172) and a write confirmed on a device (B155); no code
//! taken (`docs/nothing-id-audit.md`, "Custom equalizer").
//!
//! The gains are whole decibels, so they are looked up, not computed: this crate does no floating
//! point arithmetic. Frequencies and Q differ by model ([`Bands`]) and are never guessed.

use serde::{Deserialize, Serialize};

/// The highest and, negated, the lowest gain of a band, in decibels.
pub const MAX_GAIN: i8 = 6;

/// A curve: the gain of each band in whole decibels, -6 to 6.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Curve {
    /// Bass.
    pub bass: i8,
    /// Mid.
    pub mid: i8,
    /// Treble.
    pub treble: i8,
}

impl Curve {
    /// Whether every gain is one the device takes.
    #[must_use]
    pub fn in_range(self) -> bool {
        [self.bass, self.mid, self.treble]
            .iter()
            .all(|g| (-MAX_GAIN..=MAX_GAIN).contains(g))
    }
}

/// The frequency and Q of each band, as the vendor sets them for a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bands {
    /// Ear (2), Ear (3) and one Ear (a) (B183): mid Q 0.7, treble 3400 Hz.
    Ear2,
    /// CMF Buds Pro 2 and CMF Headphone Pro: mid Q 0.66, treble 3500 Hz.
    BudsPro2,
    /// CMF Buds 2a and one CMF Buds Pro 2 (B187): mid Q 0.7, treble 6900 Hz.
    Buds2a,
    /// Headphone (a) and Headphone (1) Pro: mid Q 0.7, treble 3500 Hz.
    HeadphoneA,
}

const BASS_HZ_140: [u8; 4] = [0x00, 0x00, 0x0C, 0x43];
const BASS_Q_0_8: [u8; 4] = [0xCD, 0xCC, 0x4C, 0x3F];
const MID_HZ_980: [u8; 4] = [0x00, 0x00, 0x75, 0x44];
const TREBLE_Q_1: [u8; 4] = [0x00, 0x00, 0x80, 0x3F];

impl Bands {
    /// The bands of the model `id`; `None` where they are not checked.
    // derived-doc: Zyrecx/noctalia-plugins `nothing-ear/PROTOCOL.md` L420-429 (B155: written and
    // read back), commit 3018710; arslanovngc/nada `crates/protocol/src/command.rs` L385-386
    // (B172: captured), commit 415eb84; both read 2026-12-21. B175 and B185: at `guard/lists.rs` `WRITES_BY_MODEL`.
    // The others: the maker's list, at `RESTS_ON`, and only for models without an equalizer screen of their own, whose numbers differ.
    #[must_use]
    pub const fn of(id: u16) -> Option<Self> {
        match id {
            0xB155 | 0xB173 | 0xB183 => Some(Self::Ear2),
            0xB172 | 0xB175 => Some(Self::BudsPro2),
            0xB185 | 0xB187 => Some(Self::Buds2a),
            0xB186 | 0xB192 | 0xB198 => Some(Self::HeadphoneA),
            _ => None,
        }
    }

    const fn mid_q(self) -> [u8; 4] {
        match self {
            Self::Ear2 | Self::Buds2a | Self::HeadphoneA => [0x33, 0x33, 0x33, 0x3F],
            Self::BudsPro2 => [0xC3, 0xF5, 0x28, 0x3F],
        }
    }

    const fn treble_hz(self) -> [u8; 4] {
        match self {
            Self::Ear2 => [0x00, 0x80, 0x54, 0x45],
            Self::BudsPro2 | Self::HeadphoneA => [0x00, 0xC0, 0x5A, 0x45],
            Self::Buds2a => [0x00, 0xA0, 0xD7, 0x45],
        }
    }
}

/// 0 to 6 as little-endian 32-bit floats.
const WHOLE: [[u8; 4]; 7] = [
    [0x00, 0x00, 0x00, 0x00],
    [0x00, 0x00, 0x80, 0x3F],
    [0x00, 0x00, 0x00, 0x40],
    [0x00, 0x00, 0x40, 0x40],
    [0x00, 0x00, 0x80, 0x40],
    [0x00, 0x00, 0xA0, 0x40],
    [0x00, 0x00, 0xC0, 0x40],
];

/// The sign bit, in the last byte.
const NEGATIVE: u8 = 0x80;

fn magnitude(db: u8) -> [u8; 4] {
    // The guard refuses a curve out of range before it is built.
    WHOLE.get(usize::from(db)).copied().unwrap_or([0; 4])
}

fn minus([a, b, c, d]: [u8; 4]) -> [u8; 4] {
    [a, b, c, d | NEGATIVE]
}

fn gain_bytes(db: i8) -> [u8; 4] {
    let bytes = magnitude(db.unsigned_abs());
    if db < 0 { minus(bytes) } else { bytes }
}

fn gain(bytes: [u8; 4]) -> Option<i8> {
    let [a, b, c, d] = bytes;
    let index = WHOLE
        .iter()
        .position(|whole| *whole == [a, b, c, d & !NEGATIVE])?;
    let db = i8::try_from(index).ok()?;
    Some(if d & NEGATIVE == 0 {
        db
    } else {
        db.saturating_neg()
    })
}

/// The payload that sets `curve`.
#[must_use]
pub fn payload(curve: Curve, bands: Bands) -> Vec<u8> {
    let boost = curve.bass.max(curve.mid).max(curve.treble).max(0);
    let mut out = vec![3];
    // Minus the boost, and so minus zero when nothing is boosted, as the vendor app sends it.
    out.extend(minus(magnitude(boost.unsigned_abs())));
    for (kind, gain, hz, q) in [
        (MID, curve.mid, MID_HZ_980, bands.mid_q()),
        (TREBLE, curve.treble, bands.treble_hz(), TREBLE_Q_1),
        (BASS, curve.bass, BASS_HZ_140, BASS_Q_0_8),
    ] {
        out.push(kind);
        out.extend(gain_bytes(gain));
        out.extend(hz);
        out.extend(q);
    }
    out.extend([0; 9]);
    out
}

/// The band types: a low shelf, a peak and a high shelf.
const BASS: u8 = 0;
const MID: u8 = 1;
const TREBLE: u8 = 2;

/// Reads the curve; `None` when it is not three bands of whole decibels, one of each type.
///
/// The order of the bands differs by model, so each is known by its type. A device that never got
/// a curve answers with zeros: nothing is raised or lowered. What follows the bands is left over
/// from earlier writes and is not read.
pub(super) fn parse(payload: &[u8]) -> Option<Curve> {
    if !payload.is_empty() && payload.iter().all(|b| *b == 0) {
        return Some(Curve {
            bass: 0,
            mid: 0,
            treble: 0,
        });
    }
    let ([3, _, _, _, _], rest) = payload.split_first_chunk::<5>()? else {
        return None;
    };
    let (bands, _) = rest.as_chunks::<13>();
    let bands = bands.get(..3)?;
    let of = |wanted: u8| {
        bands
            .iter()
            .find(|[kind, ..]| *kind == wanted)
            .and_then(|[_, a, b, c, d, ..]| gain([*a, *b, *c, *d]))
    };
    Some(Curve {
        bass: of(BASS)?,
        mid: of(MID)?,
        treble: of(TREBLE)?,
    })
}

#[cfg(test)]
mod tests;
