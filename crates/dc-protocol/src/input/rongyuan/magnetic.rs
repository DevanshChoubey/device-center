//! How far the magnetic keys of a `RongYuan` keyboard are pressed. Only reading.
//!
//! `E5` with a table, 1 and a page gives 64 bytes of that table. Read here: table 0, the depth at which a key counts
//! as pressed (two bytes a key, low byte first), and table 7, how it reacts (one byte a key). Table FE is how far
//! each key is pressed right now: that is what a person types, and it is never asked for.
//!
//! The release depth (table 1) is not read: a source that tried it on a keyboard says that its meaning is not known.
//! Sources, facts only: `docs/research/input/remapping.md`.

use dc_core::ReadError;
use dc_core::input_keys::{DepthLimits, KeyDepth, KeyPosition, PressDepth};

pub(super) const TABLE: u8 = 0xE5;

/// The table of depths and how many pages it has.
pub(super) const DEPTH: (u8, u8) = (0, 4);
/// The table of how keys react.
pub(super) const MODE: (u8, u8) = (7, 2);

/// The firmware versions whose unit is known. From 3.00 a depth counts hundredths of a millimetre, from 5.00 halves
/// of a hundredth; before, tenths. A wrong unit would be wrong by twice or ten times.
pub(super) const FIRMWARE: std::ops::Range<u16> = 0x0300..0x0600;
const HALVES: u16 = 0x0500;

/// The depths of a FUN60 Ultra.
pub(super) const LIMITS: DepthLimits = DepthLimits {
    min: PressDepth(1),
    max: PressDepth(340),
};
/// No switch in these keyboards goes further than 4 mm: more is not a depth.
const FURTHEST: PressDepth = PressDepth(400);

/// The bit of a mode that means rapid trigger.
const RAPID: u8 = 0x80;

/// Whether a table and a page of it may be asked for.
pub(super) fn is_ours(table: u8, page: u8) -> bool {
    [DEPTH, MODE]
        .iter()
        .any(|(t, pages)| *t == table && page < *pages)
}

/// Whether the key does one thing, however it is pressed.
pub(super) fn is_plain(mode: u8) -> bool {
    mode & !RAPID == 0
}

/// How the key at `position` reacts, from the two whole tables. `None` when its depth is no whole number of
/// hundredths: it is not rounded.
pub(super) fn depth(
    position: u8,
    firmware: u16,
    depths: &[u8],
    modes: &[u8],
) -> Result<Option<KeyDepth>, ReadError> {
    let at = usize::from(position);
    let (pairs, _) = depths.as_chunks::<2>();
    let (Some(pair), Some(mode)) = (pairs.get(at), modes.get(at)) else {
        return Err(ReadError::NotReported);
    };
    let raw = u16::from_le_bytes(*pair);
    let per_hundredth = if firmware < HALVES { 1 } else { 2 };
    let press = PressDepth(raw.checked_div(per_hundredth).unwrap_or(0));
    if raw == 0 || press > FURTHEST {
        return Err(ReadError::InvalidValue {
            what: "press depth",
            raw: raw.into(),
        });
    }
    let whole = raw.checked_rem(per_hundredth) == Some(0);
    Ok(whole.then_some(KeyDepth {
        position: KeyPosition(position),
        press,
        rapid: mode & RAPID != 0,
    }))
}
