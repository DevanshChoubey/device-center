//! A key that does several things by how deep it is (mode 2; the maker calls it DKS): up to four keys, each with a byte for what happens to it at
//! four moments, two bits for each, and two points. The first point is table 4, and the second one the depth of the key (table 0). The four keys are
//! what the key does, what a tap types, and the same places of the two layers after them.
//!
//! dniminenn/sharkfin 717b5fc, docs/PROTOCOL.md L735-L756, from the firmware of the 2268, and `app/src/lib/dks.ts` there;
//! echtzeit-solutions/monsgeek-akko-linux b9bce32b, docs/PROTOCOL.md L772-L812, of the 2949. How the bytes are packed, in which layers the keys are and that they go
//! first and the mode last: `GKihlstadius/hallboard` e44694eb, `hallboard/magnet.py` L118-L131 and L437-L446; the tables also in `PlayerintheBUG` e805f865,
//! ui/PROTOCOLLO.md L84-L101 and L153.
//!
//! Two things are left open by the sources, and kept out of the way of:
//!
//! - The maker's app shows a second point that is always 3.2 mm (hallboard, the same file, L78), and the firmware of the 2268 takes 3.2 mm when the depth
//!   is more. So more is never set, only the two models whose own firmware or description says that it is the depth have this at all, and the page
//!   says that the second point may be at 3.2 mm. That nothing stays pressed holds for both: it is about the order of the points, not about where they are.
//! - A key that is asked for alone always says 0.50 mm for its first point (inarisound/OpenFun60 3f2e28f1, docs/PROTOCOL.md L135): the whole table is read.
//!
//! What the key itself types (layer 0) is never written for this: it is the first of the four, or none of them.

use dc_core::by_depth::{ByDepth, DepthDoes, DepthJobs, DepthKey, DepthPoints};
use dc_core::input_keys::{DepthLimits, KeyAction, KeyChange, KeyStroke, PressDepth};

use super::{NotChanged, decode, encode};
use crate::input::keys::{RawDeep, RawDepth};

/// The layers of the third and the fourth key.
pub(super) const LAYERS: [u8; 2] = [2, 3];
/// How many keys it types besides the one that is its own.
const BESIDES: u8 = 3;
/// Where the points can be: the first as in the maker's app (hallboard, `hallboard/gui/pages/keyboard_page.py` L265), the second no further down
/// than where every source has it.
const FIRST: DepthLimits = DepthLimits {
    min: PressDepth(50),
    max: PressDepth(250),
};
const SECOND: DepthLimits = DepthLimits {
    min: PressDepth(60),
    max: PressDepth(320),
};

/// What these keyboards can do by depth.
const CAN: DepthJobs = DepthJobs {
    points: Some([FIRST, SECOND]),
    besides: BESIDES,
    second_may_be: Some(SECOND.max),
    by_state: true,
    at_once: false,
    up_first_only_after_second: false,
};

/// What stands for a moment: nothing, a tap, pressed until the next one, and pressed past it.
const TAP: u8 = 1;
const PRESSED: u8 = 2;
const STAYS: u8 = 3;

const TOO_MANY: &str = "a key types three keys at most besides its own on this keyboard";

/// The models this is known of, with the firmware versions it counts for: as for the other second jobs.
pub(super) struct Known {
    pub(super) id: u32,
    pub(super) firmware: (u16, u16),
    /// Who says so of this model, and where.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "read by a test, so that no model is added without"
        )
    )]
    pub(super) source: &'static str,
}

pub(super) static KNOWN: &[Known] = &[
    Known {
        id: 2949,
        firmware: (0x0400, 0x0500),
        source: "echtzeit-solutions/monsgeek-akko-linux b9bce32b docs/PROTOCOL.md L772-L812: its firmware 4.07",
    },
    Known {
        id: 2268,
        firmware: (0x0300, 0x0400),
        source: "dniminenn/sharkfin 717b5fc docs/PROTOCOL.md L735-L756: its firmware 3.09",
    },
];

/// What the model `id` with this firmware can do by depth.
pub(super) fn can(id: u32, firmware: u16) -> Option<DepthJobs> {
    let known = |k: &Known| k.id == id && (k.firmware.0..k.firmware.1).contains(&firmware);
    KNOWN.iter().any(known).then_some(CAN)
}

/// Whether a byte for what happens can be written: at the last moment there is only a tap, so that nothing is pressed after it.
pub(in crate::input::rongyuan) fn can_be(byte: u8) -> bool {
    byte >> 6 <= TAP
}

/// Whether one of the keys of the layers may be written: a single key, or the nothing that is there at first.
pub(super) fn is_type(value: [u8; 4]) -> bool {
    value == [0; 4] || single(value).is_some()
}

/// The one key that these bytes type.
fn single(value: [u8; 4]) -> Option<KeyStroke> {
    let KeyAction::Key(key) = decode(value) else {
        return None;
    };
    let one = if key.usage() == 0 {
        key.modifiers().is_power_of_two()
    } else {
        key.modifiers() == 0
    };
    one.then_some(key)
}

fn byte_of(typed: DepthKey) -> u8 {
    let [a, b, c, d] = typed.pressed();
    let ahead = [b, c, d, false];
    let cells = typed.does.into_iter().zip([a, b, c, d]).zip(ahead);
    // From the last moment to the first, which is in the lowest bits.
    cells.rev().fold(0, |byte, ((does, now), next)| {
        let cell = match (does, now, next) {
            (DepthDoes::Tap, ..) => TAP,
            (_, true, true) => STAYS,
            (_, true, false) => PRESSED,
            (_, false, _) => 0,
        };
        byte << 2 | cell
    })
}

/// A key that is typed as this byte says; `None` for one that no source writes.
fn typed(key: KeyStroke, byte: u8) -> Option<DepthKey> {
    let cells = [0, 2, 4, 6].map(|at| byte >> at & 3);
    let [a, b, c, d] = cells;
    // "Until the next one", and then pressed again: a blip that cannot be told here.
    let blip = [(a, b), (b, c)]
        .iter()
        .any(|(now, next)| *now == PRESSED && *next >= PRESSED);
    let does = cells.map(|cell| match cell {
        0 => DepthDoes::LetGo,
        TAP => DepthDoes::Tap,
        PRESSED.. => DepthDoes::Press,
    });
    (d <= TAP && !blip).then(|| DepthKey { key, does }.simplest())
}

/// What a key that has this mode does by depth, when all of it is known; `own` is what the key itself does.
pub(super) fn job(depth: &RawDepth, own: [u8; 4]) -> Option<ByDepth> {
    let (deep, job) = (depth.deep?, depth.job?);
    let hundredths = |count: u16| {
        let scaled = u32::from(count).checked_mul(100)?;
        let whole = scaled.checked_rem(depth.per_mm.into())? == 0;
        let all = scaled.checked_div(depth.per_mm.into()).filter(|_| whole)?;
        u16::try_from(all).ok().map(PressDepth)
    };
    let points = DepthPoints {
        first: hundredths(deep.first)?,
        second: hundredths(depth.count)?.min(SECOND.max),
    };
    let [third, fourth] = deep.types;
    let mut keys = [None; 4];
    let mut places = keys.iter_mut();
    let used = [own, job.tap, third, fourth].into_iter().zip(deep.does);
    for (value, byte) in used.filter(|(_, byte)| *byte != 0) {
        *places.next()? = Some(typed(single(value)?, byte)?);
    }
    let points = Some(points);
    Some(ByDepth { points, keys })
}

/// A key that says `before` and itself does `own`, with this job but for its mode.
pub(super) fn with(
    before: &RawDepth,
    own: [u8; 4],
    asked: &ByDepth,
) -> Result<RawDepth, NotChanged> {
    asked.can_be().map_err(|_| NotChanged::NotPossible)?;
    // What this keyboard would do in another way on some way of the key is not asked for.
    let asked = CAN.as_kept(*asked).map_err(|_| NotChanged::NotPossible)?;
    let (Some(deep), Some(mut job)) = (before.deep, before.job) else {
        return Err(NotChanged::NoWayBack);
    };
    let points = asked.points.ok_or(NotChanged::Depth)?;
    if !FIRST.contains(points.first) || !SECOND.contains(points.second) {
        return Err(NotChanged::Depth);
    }
    let count = |PressDepth(depth): PressDepth| depth.saturating_mul(before.per_mm) / 100;
    let own = single(own);
    let mut first = 0;
    let [third, fourth] = deep.types;
    // What an empty place types stays: nothing happens there.
    let mut rows = [job.tap, third, fourth].map(|types| (0, types));
    let mut places = rows.iter_mut();
    for typed in asked.typed() {
        if Some(typed.key) == own {
            first = byte_of(typed);
            continue;
        }
        let (does, types) = places.next().ok_or(NotChanged::ReadOnly(TOO_MANY))?;
        *does = byte_of(typed);
        *types = encode(KeyChange::Key(typed.key))
            .filter(|value| single(*value).is_some())
            .ok_or(NotChanged::NotPossible)?;
    }
    let [(second, tap), (third, three), (fourth, four)] = rows;
    job.tap = tap;
    Ok(RawDepth {
        count: count(points.second),
        job: Some(job),
        deep: Some(RawDeep {
            first: count(points.first),
            does: [first, second, third, fourth],
            types: [three, four],
        }),
        ..*before
    })
}

/// Whether what belongs to it can be written, so that it can also go back.
pub(super) fn can_go_back(deep: RawDeep) -> bool {
    deep.does.iter().all(|byte| can_be(*byte)) && deep.types.iter().all(|value| is_type(*value))
}

/// The key that `block` types, as four bytes.
pub(super) fn own(now: &[crate::input::keys::RawKey], place: u8) -> Option<[u8; 4]> {
    let key = now.iter().find(|k| k.position == place)?;
    super::value(key.block)
}

impl super::Keys {
    /// The bytes that belong to it for the key at `place`; `None` where that is not read.
    pub(super) fn raw_deep(&self, place: u8) -> Option<RawDeep> {
        let at = usize::from(place);
        let [firsts, does, third, fourth] = &self.deep;
        let (firsts, _) = firsts.as_chunks::<2>();
        // Four tables, one after the other: one for each of the four keys.
        let mut tables = does.as_chunks::<128>().0.iter();
        let mut does = || tables.next()?.get(at).copied();
        let key = |layer: &[u8]| layer.as_chunks::<4>().0.get(at).copied();
        Some(RawDeep {
            first: u16::from_le_bytes(*firsts.get(at)?),
            does: [does()?, does()?, does()?, does()?],
            types: [key(third)?, key(fourth)?],
        })
    }

    /// What the key of `depth` does by depth, when that is its job.
    pub(super) fn by_depth(&self, depth: &RawDepth) -> Option<ByDepth> {
        let is = depth
            .mode
            .is_some_and(|m| m & 0x7F == super::jobs::BY_DEPTH);
        let (blocks, _) = self.blocks.as_chunks::<4>();
        let own = blocks.get(usize::from(depth.position)).filter(|_| is)?;
        job(depth, *own)
    }
}
