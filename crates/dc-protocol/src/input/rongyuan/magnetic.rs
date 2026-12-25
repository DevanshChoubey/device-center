//! How far the magnetic keys of a `RongYuan` keyboard are pressed.
//!
//! `E5` with a table, 1 and a page gives 64 bytes of that table. Read here: table 0, the depth at which a key counts
//! as pressed (two bytes a key, low byte first), and table 7, how it reacts (one byte a key). Before rapid trigger is
//! turned on, tables 2 and 3 are read, too: how far the key has to move for it, down and up. Table FE is how far
//! each key is pressed right now: that is what a person types, and it is never asked for.
//!
//! `65` sets one value, one key at a time. Only table 0 is ever set, and in table 7 the bit for rapid trigger, for a
//! key that does one thing: the byte is then 00 or 80. The distances for it stay what the keyboard has. A key that is let go
//! all the way always works again, because they are far shorter than its whole way ([`is_step`]).
//!
//! The release depth (table 1) is neither read nor set: the sources differ on its meaning. Setting the other alone is
//! what was done and felt on real keyboards.
//! Sources, facts only: `docs/research/input/remapping.md`.

use dc_core::ReadError;
use dc_core::input_keys::{DepthLimits, KeyDepth, PressDepth};

use super::REPORT;
use super::wire::packet_with;
use crate::input::keys::RawDepth;

pub(super) const TABLE: u8 = 0xE5;
pub(super) const SET: u8 = 0x65;

/// The fewest and most counts that are ever set: 0.10 mm in hundredths, 3.40 mm in halves. The dialog keeps to the
/// limits and the unit of the keyboard.
const COUNTS: std::ops::RangeInclusive<u16> = 10..=680;

/// The table of depths and how many pages it has.
pub(super) const DEPTH: (u8, u8) = (0, 4);
/// The table of how keys react.
pub(super) const MODE: (u8, u8) = (7, 2);

/// The tables of how far a key moves down and up for rapid trigger.
pub(super) const STEPS: [(u8, u8); 2] = [(2, 4), (3, 4)];

/// The longest of these distances, in hundredths of a millimetre: 0.01 to 2.00 mm in the maker's software, by `OpenFun60`
/// fb385b9 `mcp/Tools.cs` L209, hallboard e44694eb `hallboard/magnet.py` L72-L73 and `PlayerintheBUG` 1f28144e
/// `ui/PROTOCOLLO.md` L109.
const LONGEST_STEP: u16 = 200;

/// The firmware versions whose unit is known. From 3.00 a depth counts hundredths of a millimetre, from 5.00 halves
/// of a hundredth; before, tenths. A wrong unit would be wrong by twice or ten times.
pub(super) const FIRMWARE: std::ops::Range<u16> = 0x0300..0x0600;
const HALVES: u16 = 0x0500;

/// No switch in these keyboards goes further than 4 mm: more is not a depth.
const FURTHEST: PressDepth = PressDepth(400);

/// The bit of a mode that means rapid trigger.
const RAPID: u8 = 0x80;

/// Whether a table and a page of it may be asked for.
pub(super) fn is_ours(table: u8, page: u8) -> bool {
    [DEPTH, MODE, STEPS[0], STEPS[1]]
        .iter()
        .any(|(t, pages)| *t == table && page < *pages)
}

/// Whether the key does one thing, however it is pressed.
pub(super) fn is_plain(mode: u8) -> bool {
    mode & !RAPID == 0
}

/// Whether the key has rapid trigger.
pub(super) fn is_rapid(mode: u8) -> bool {
    mode & RAPID != 0
}

/// How a key that does one thing reacts, with rapid trigger or without.
pub(super) const fn mode(rapid: bool) -> u8 {
    if rapid { RAPID } else { 0 }
}

/// The report that turns rapid trigger on or off for one key that does one thing.
pub(super) fn set_rapid(position: u8, store: bool, on: bool) -> Vec<u8> {
    let mut report = packet_with(SET, [MODE.0, 0, position, u8::from(store)]);
    report.truncate(8);
    report.push(mode(on));
    report.resize(REPORT, 0);
    report
}

/// Whether the key at `position` moves a distance for rapid trigger that the sources know, in `steps`, one of [`STEPS`].
pub(super) fn is_step(position: u8, firmware: u16, steps: &[u8]) -> bool {
    let (pairs, _) = steps.as_chunks::<2>();
    let most = LONGEST_STEP.saturating_mul(per_hundredth(firmware));
    let step = pairs.get(usize::from(position));
    step.is_some_and(|s| (1..=most).contains(&u16::from_le_bytes(*s)))
}

/// How many counts are a hundredth of a millimetre.
fn per_hundredth(firmware: u16) -> u16 {
    if firmware < HALVES { 1 } else { 2 }
}

/// The report that sets the depth of one key; `None` for one that is never set. Its value is not part of the
/// checksum.
pub(super) fn set_depth(position: u8, store: bool, count: u16) -> Option<Vec<u8>> {
    if !COUNTS.contains(&count) {
        return None;
    }
    let mut report = packet_with(SET, [DEPTH.0, 0, position, u8::from(store)]);
    report.truncate(8);
    report.extend(count.to_le_bytes());
    report.resize(REPORT, 0);
    Some(report)
}

/// Whether it is a depth a keyboard can have.
pub(super) fn is_depth(depth: RawDepth) -> bool {
    let PressDepth(most) = FURTHEST;
    let most = u32::from(most).saturating_mul(depth.per_mm.into()) / 100;
    matches!(depth.per_mm, 100 | 200) && depth.count > 0 && u32::from(depth.count) <= most
}

/// Whether `depth` is inside `limits`, to the last count.
pub(super) fn fits(depth: RawDepth, limits: Option<DepthLimits>) -> bool {
    let counts = |PressDepth(d): PressDepth| u32::from(d).saturating_mul(depth.per_mm.into()) / 100;
    is_depth(depth)
        && limits.is_some_and(|l| (counts(l.min)..=counts(l.max)).contains(&u32::from(depth.count)))
}

/// The depth of the key at `position` as the keyboard counts it, and how it reacts.
pub(super) fn raw_depth(
    position: u8,
    firmware: u16,
    depths: &[u8],
    modes: &[u8],
) -> Result<RawDepth, ReadError> {
    let (pairs, _) = depths.as_chunks::<2>();
    let pair = pairs.get(usize::from(position));
    Ok(RawDepth {
        position,
        count: u16::from_le_bytes(*pair.ok_or(ReadError::NotReported)?),
        per_mm: per_hundredth(firmware).saturating_mul(100),
        mode: modes.get(usize::from(position)).copied(),
    })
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
    let per_hundredth = per_hundredth(firmware);
    let press = PressDepth(raw.checked_div(per_hundredth).unwrap_or(0));
    if raw == 0 || press > FURTHEST {
        return Err(ReadError::InvalidValue {
            what: "press depth",
            raw: raw.into(),
        });
    }
    let whole = raw.checked_rem(per_hundredth) == Some(0);
    Ok(whole.then_some(KeyDepth {
        position: position.into(),
        press,
        rapid: is_rapid(*mode),
    }))
}
