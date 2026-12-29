//! Version 5 of the protocol for magnetic keys, which is only read.
//!
//! No published firmware has it. The only source is a reading of the maker's web app: `OpenMouse-Project/keyboard-protocol` 518e27c7,
//! `src/keychron/index.ts` (key slots L253 and L516-L525, the profile L589-L620, the unit L475-L488) and `docs/keychron-support.md` (L15-L29), which names
//! `main.d60cabdb24f8f1c7.js` of `launcher.keychron.com` and the class in it that answers 5 to `getCommandVersion()`. No keyboard was read. So it is believed only
//! where everything the keyboard says fits together: the length of its profile, and that no key is deeper than a key goes.
//!
//! Nothing is changed. That reading does not say how a change of single keys fits into a message: the three depths have two bytes each there, and behind them
//! the 24 bytes for the keys are three too many. What the numbers for the actions by depth and for a press that stays are in a change, it does not say
//! either, and a pair has its rows and columns the other way round than in the firmware of version 4.

use dc_core::input_keys::{KeyDepth, KeyJob, PressDepth, RapidMove, RapidMoves};

use super::PROFILES;
use super::boards::Board;
use super::profile::{END, PAIR};

/// What the keyboard answers for its version.
pub(super) const VERSION: u8 = 5;
/// How many bytes one key has, and one that does several things by depth.
const SLOT: usize = 7;
const SEVERAL: usize = 21;
/// The numbers of second jobs that have a name there: none, and a press that stays.
const NO_JOB: u64 = 0;
const STAYS: u64 = 5;
/// With rapid trigger; the last of the ways a key reacts (L65-L66).
const FAST: u16 = 2;
/// No key goes further down than so many millimetres.
const DEEPEST: u16 = 5;

/// What such a keyboard says of its profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Head {
    pub(super) profile: u8,
    pub(super) size: u16,
    /// How many of its numbers are a millimetre.
    per_mm: u16,
    /// Where the pairs begin, and how many there are.
    pairs: (usize, u8),
}

impl Head {
    /// From the answer. `None` when the length is not the one worked out for this keyboard, or its unit has no meaning.
    pub(super) fn of(answer: &[u8], board: &Board) -> Option<Self> {
        let [profile, count, low, high, several, pairs, unit, ..] = *answer else {
            return None;
        };
        let per_mm = match unit {
            0 | 1 => 10,
            2 => 100,
            3 => 1000,
            _ => return None,
        };
        let keys = usize::from(board.rows).checked_mul(usize::from(board.cols))?;
        let slots = keys.checked_add(1)?.checked_mul(SLOT)?;
        let at = slots.checked_add(usize::from(several).checked_mul(SEVERAL)?)?;
        let all = usize::from(pairs).checked_mul(PAIR)?.checked_add(at)?;
        let size = u16::from_le_bytes([low, high]);
        let fits = all.checked_add(END)? == usize::from(size);
        (fits && profile < count && profile < PROFILES).then_some(Self {
            profile,
            size,
            per_mm,
            pairs: (at, pairs),
        })
    }
}

/// How one key reacts: mode, depth, and how far it moves down and up; and the number of its second job.
#[derive(Debug, Clone, Copy)]
struct Slot([u16; 4], u64);

impl Slot {
    fn of(slot: [u8; SLOT]) -> Self {
        let bits = slot.iter().rev().fold(0_u64, |all, byte| {
            all.checked_shl(8).unwrap_or(0) | u64::from(*byte)
        });
        let number = |at: u32, mask: u64| u16::try_from(bits >> at & mask).unwrap_or(0);
        let depth = |at| number(at, 0x3FFF);
        Self(
            [number(0, 3), depth(2), depth(16), depth(30)],
            bits >> 44 & 0x0F,
        )
    }

    /// A number that is 0 is the one of all keys.
    fn with(self, all: Self) -> [u16; 4] {
        let ([mode, depth, down, up], [of_all, all_depth, all_down, all_up]) = (self.0, all.0);
        let or = |own, all| if own == 0 { all } else { own };
        [
            or(mode, of_all),
            or(depth, all_depth),
            or(down, all_down),
            or(up, or(all_up, all_down)),
        ]
    }
}

/// How every key of the keyboard reacts, from its whole profile; `None` when it makes no sense.
pub(super) fn depths(head: Head, bytes: &[u8], board: &Board) -> Option<Vec<KeyDepth>> {
    if bytes.len() != usize::from(head.size) {
        return None;
    }
    let (from, count) = head.pairs;
    let (slots, _) = bytes.get(..from)?.as_chunks::<SLOT>();
    let (pairs, _) = bytes.get(from..)?.as_chunks::<PAIR>();
    let pairs = pairs.iter().take(count.into()).filter(|p| p[2] != 0);
    let paired: Vec<u8> = pairs.flat_map(|[one, other, _]| [*one, *other]).collect();
    let all = Slot::of(*slots.first()?);
    let [mode, depth, press, _] = all.0;
    let sound = (1..=FAST).contains(&mode) && depth > 0 && press > 0;
    let deepest = head.per_mm.saturating_mul(DEEPEST);
    let places = usize::from(board.rows).saturating_mul(usize::from(board.cols));
    let mut keys = Vec::new();
    for (place, slot) in slots.iter().skip(1).take(places).enumerate() {
        let slot = Slot::of(*slot);
        let [mode, depth, down, up] = slot.with(all);
        if [depth, down, up].iter().any(|n| *n > deepest) || mode > FAST {
            return None;
        }
        if !board.has(place) {
            continue;
        }
        let place = u8::try_from(place).ok()?;
        let (row, col) = (
            place.checked_div(board.cols)?,
            place.checked_rem(board.cols)?,
        );
        let is_paired = paired.contains(&(col << 3 | row));
        let moves = |count| RapidMove {
            count,
            per_mm: head.per_mm,
        };
        let hundredths = u32::from(depth).saturating_mul(100);
        let hundredths = hundredths.checked_div(head.per_mm.into())?;
        keys.push(KeyDepth {
            position: place.into(),
            press: PressDepth(u16::try_from(hundredths).ok()?),
            rapid: mode == FAST,
            moves: Some(RapidMoves {
                press: moves(down),
                release: moves(up),
            }),
            ends: None,
            job: Some(match slot.1 {
                _ if is_paired => KeyJob::Other,
                NO_JOB => KeyJob::None,
                STAYS => KeyJob::Stays { repeats: false },
                _ => KeyJob::Other,
            }),
        });
    }
    sound.then_some(keys)
}

/// Whether a key reacts the same in both, whatever unit each has.
pub(super) fn is_same(one: &KeyDepth, other: &KeyDepth) -> bool {
    let all = |d: &KeyDepth| {
        let moves = d
            .moves
            .map(|m| (m.press.thousandths(), m.release.thousandths()));
        (d.press, d.rapid, moves, d.job)
    };
    all(one) == all(other)
}
