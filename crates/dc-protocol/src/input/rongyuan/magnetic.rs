//! How far the magnetic keys of a `RongYuan` keyboard are pressed.
//!
//! `E5` with a table, 1 and a page gives 64 bytes of that table. Read here: table 0, the depth at which a key counts
//! as pressed (two bytes a key, low byte first), table 7, how it reacts (one byte a key), and tables 2 and 3: how far the
//! key has to move for rapid trigger, down and up. Table FE is how far each key is pressed right now: that is what a
//! person types, and it is never asked for.
//!
//! `65` sets one value, one key at a time. Only table 0 is ever set, tables 2 and 3, and in table 7 the bit for rapid
//! trigger, for a key that does one thing: the byte is then 00 or 80. A key that is let go all the way always works
//! again: it has rapid trigger only with two distances that are far shorter than its whole way (`is_known`). A distance
//! of 0 is what the makers' programs leave on a key without rapid trigger; it is only ever put back, and to such a key.
//!
//! Table 6, the dead zone at the bottom, is set too: 0 to 1.00 mm, counted from the bottom in the unit of the depths. So say
//! `GKihlstadius/hallboard` e44694eb, `hallboard/magnet.py` L62-L85, which has it from the maker's app; inarisound/OpenFun60 3f2e28f1,
//! docs/PROTOCOL.md L79 and L107; `PlayerintheBUG` e805f865, ui/PROTOCOLLO.md L86 and L108; and dniminenn/sharkfin 717b5fc,
//! docs/PROTOCOL.md L681 and L712, from the firmware.
//!
//! Table 1, the number for letting go, is read, and set only where the person opened that with a trial: the sources differ on its meaning
//! (`super::keymap::trial`). The guard takes such a report only with a permit. It is read everywhere because the maker's app keeps
//! it and the dead zone together to the whole way of a key, 3.3 mm (hallboard, the same file, L70 and L174-L175). Setting the depth alone
//! is what was done and felt on real keyboards.
//! Sources, facts only: `docs/research/input/remapping.md`.

use dc_core::ReadError;
use dc_core::input_keys::{DepthLimits, KeyDepth, KeyEnds, PressDepth, RapidMove, RapidMoves};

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

/// The tables of what belongs to the second job of a key: how long a tap is at most, and the other key of a pair.
pub(super) const HOLD: (u8, u8) = (5, 2);
pub(super) const PARTNER: (u8, u8) = (9, 2);

/// The tables of a key that does several things by depth: its first point, and what happens, which is read in one and set in another.
pub(super) const FIRST: (u8, u8) = (4, 4);
pub(super) const DOES: (u8, u8) = (0x0A, 8);
const SET_DOES: u8 = 8;

/// The tables of how far a key moves down and up for rapid trigger.
pub(super) const STEPS: [(u8, u8); 2] = [(2, 4), (3, 4)];

/// The tables of what counts at the bottom: the number for letting go, which is only read, and the dead zone.
pub(super) const ENDS: [(u8, u8); 2] = [(1, 4), (6, 4)];

/// The table of the dead zones at the top, one byte a key. The firmware has it from 4.00 (hallboard e44694eb, `hallboard/protocol.py` L175-L176; the same in
/// echtzeit-solutions/monsgeek-akko-linux b9bce32b, docs/PROTOCOL.md L662). It is asked for only where the person tries it or opened it.
pub(super) const TOP: (u8, u8) = (0xFB, 2);
pub(super) const TOP_SINCE: u16 = 0x0400;

/// The most counts of a dead zone that are ever set: 1.00 mm in halves of a hundredth.
const LARGEST_ZONE: u16 = 200;

/// The most counts of these distances that are ever set: 2.00 mm in halves of a hundredth. 0.01 to 2.00 mm in the maker's
/// software, by `OpenFun60` fb385b9 `mcp/Tools.cs` L209, hallboard e44694eb `hallboard/magnet.py` L72-L73 and
/// `PlayerintheBUG` 1f28144e `ui/PROTOCOLLO.md` L109. The dialog keeps to the unit of the keyboard.
const LONGEST_STEP: u16 = 400;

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
    let [press, release] = STEPS;
    let [let_go, bottom] = ENDS;
    [
        DEPTH, MODE, press, release, HOLD, PARTNER, let_go, bottom, TOP, FIRST, DOES,
    ]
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

/// The report that sets one byte of one key in the table of modes, of tap times or of other keys.
pub(super) fn set_byte(table: u8, position: u8, store: bool, value: u8) -> Vec<u8> {
    let mut report = packet_with(SET, [table, 0, position, u8::from(store)]);
    report.truncate(8);
    report.push(value);
    report.resize(REPORT, 0);
    report
}

/// The fewest and most counts of a first point that are ever set: 0.50 mm in hundredths, 2.50 mm in halves.
const FIRST_POINT: std::ops::RangeInclusive<u16> = 50..=500;

/// The report that sets the first point of a key that does several things by depth; `None` for one that is never set.
pub(super) fn set_first(position: u8, store: bool, count: u16) -> Option<Vec<u8>> {
    if !FIRST_POINT.contains(&count) {
        return None;
    }
    let mut report = packet_with(SET, [FIRST.0, 0, position, u8::from(store)]);
    report.truncate(8);
    report.extend(count.to_le_bytes());
    report.resize(REPORT, 0);
    Some(report)
}

/// The report that sets what such a key does, one byte for each of four keys; `None` for one that is never set.
pub(super) fn set_does(position: u8, store: bool, does: [u8; 4]) -> Option<Vec<u8>> {
    if !does.iter().all(|byte| super::keymap::deep::can_be(*byte)) {
        return None;
    }
    let mut report = packet_with(SET, [SET_DOES, 0, position, u8::from(store)]);
    report.truncate(8);
    report.extend(does);
    report.resize(REPORT, 0);
    Some(report)
}

/// The report that sets one of the two distances of one key, that of the first or the second of [`STEPS`]; `None` for one
/// that is never set.
pub(super) fn set_step(table: usize, position: u8, store: bool, count: u16) -> Option<Vec<u8>> {
    let (table, _) = STEPS.get(table)?;
    if count > LONGEST_STEP {
        return None;
    }
    let mut report = packet_with(SET, [*table, 0, position, u8::from(store)]);
    report.truncate(8);
    report.extend(count.to_le_bytes());
    report.resize(REPORT, 0);
    Some(report)
}

/// The report that sets the dead zone at the bottom of one key; `None` for one that is never set.
pub(super) fn set_bottom(position: u8, store: bool, count: u16) -> Option<Vec<u8>> {
    if count > LARGEST_ZONE {
        return None;
    }
    let [_, (table, _)] = ENDS;
    let mut report = packet_with(SET, [table, 0, position, u8::from(store)]);
    report.truncate(8);
    report.extend(count.to_le_bytes());
    report.resize(REPORT, 0);
    Some(report)
}

/// The fewest and most counts of a number for letting go that are ever set: 0.10 mm in hundredths, 3.30 mm in halves.
const LET_GO: std::ops::RangeInclusive<u16> = 10..=660;

/// The report that sets the number for letting go of one key; `None` for one that is never set. The guard takes it only with a permit.
pub(super) fn set_let_go(position: u8, store: bool, count: u16) -> Option<Vec<u8>> {
    if !LET_GO.contains(&count) {
        return None;
    }
    let [(table, _), _] = ENDS;
    let mut report = packet_with(SET, [table, 0, position, u8::from(store)]);
    report.truncate(8);
    report.extend(count.to_le_bytes());
    report.resize(REPORT, 0);
    Some(report)
}

/// Whether `bytes` is exactly a report of [`set_let_go`], for which key ever.
pub(super) fn let_go_of(bytes: &[u8]) -> Option<u8> {
    let &[SET, _, _, position, store, _, _, _, low, high] = bytes.first_chunk()? else {
        return None;
    };
    let built = set_let_go(position, store == 1, u16::from_le_bytes([low, high]))?;
    (bytes == built).then_some(position)
}

/// The report that sets the dead zone at the top of one key; `None` for one that is never set. As for [`set_let_go`] the guard takes it only with a
/// permit.
pub(super) fn set_top(position: u8, store: bool, count: u16) -> Option<Vec<u8>> {
    let count = u8::try_from(count)
        .ok()
        .filter(|c| u16::from(*c) <= LARGEST_ZONE)?;
    Some(set_byte(TOP.0, position, store, count))
}

/// Whether `bytes` is exactly a report of [`set_top`], for which key ever.
pub(super) fn top_of(bytes: &[u8]) -> Option<u8> {
    let &[SET, _, _, position, store, _, _, _, count] = bytes.first_chunk()? else {
        return None;
    };
    let built = set_top(position, store == 1, count.into())?;
    (bytes == built).then_some(position)
}

/// The most a dead zone can be: `GKihlstadius/hallboard` e44694eb, `hallboard/magnet.py` L70-L73.
pub(super) const MOST_DEAD: PressDepth = PressDepth(100);

/// What counts at the bottom of a raw depth; `None` when that was not read.
pub(in crate::input) fn ends(depth: &RawDepth) -> Option<KeyEnds> {
    let of = |count| RapidMove {
        count,
        per_mm: depth.per_mm,
    };
    depth.ends.map(|[release, bottom]| KeyEnds {
        release: Some(of(release)),
        bottom: of(bottom),
        top: depth.top.map(|top| of(top.into())),
        farthest: MOST_DEAD,
    })
}

/// The distances of a raw depth; `None` when they were not read.
pub(in crate::input) fn moves(depth: &RawDepth) -> Option<RapidMoves> {
    let of = |count| RapidMove {
        count,
        per_mm: depth.per_mm,
    };
    depth.steps.map(|[press, release]| RapidMoves {
        press: of(press),
        release: of(release),
    })
}

/// How many counts are a millimetre.
pub(super) fn per_mm(firmware: u16) -> u16 {
    per_hundredth(firmware).saturating_mul(100)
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
    steps: &[Vec<u8>; 2],
    ends: &[Vec<u8>; 2],
) -> Result<RawDepth, ReadError> {
    let count = |table: &[u8]| {
        let (pairs, _) = table.as_chunks::<2>();
        let pair = pairs.get(usize::from(position));
        pair.map(|p| u16::from_le_bytes(*p))
    };
    let both = |[a, b]: &[Vec<u8>; 2]| count(a).zip(count(b)).map(|(a, b)| [a, b]);
    Ok(RawDepth {
        position,
        count: count(depths).ok_or(ReadError::NotReported)?,
        per_mm: per_mm(firmware),
        mode: modes.get(usize::from(position)).copied(),
        steps: both(steps),
        ends: both(ends),
        job: None,
        top: None,
        deep: None,
    })
}

/// How a key reacts. `None` when its depth is no whole number of hundredths: it is not rounded.
pub(super) fn depth(key: &RawDepth, firmware: u16) -> Result<Option<KeyDepth>, ReadError> {
    let mode = key.mode.ok_or(ReadError::NotReported)?;
    let raw = key.count;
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
        position: key.position.into(),
        press,
        rapid: is_rapid(mode),
        moves: moves(key),
        ends: ends(key),
        job: super::keymap::jobs::job(key),
    }))
}
