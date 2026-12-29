//! Keychron Launcher command version 5. Wire facts from the published reading of
//! `main.d60cabdb24f8f1c7.js`, OpenMouse-Project/keyboard-protocol 518e27c7,
//! `src/keychron/index.ts`: decodeKeychronProfilesInfo, keychronProfileChunk and
//! decodeKeychronKeySlot. Write and confirmation facts from Keychron/MKF
//! 09cef81f, `apps/keychron/analog_matrix/{analog_matrix.c,analog_matrix_type.h,profile.c}`.
//! No device was read.

use dc_core::input_keys::{KeyDepth, KeyPosition, PressDepth, RapidMove, RapidMoves};

use super::super::boards::Board;
use super::{COLS, PROFILES, ROWS};

pub(super) const VERSION: u8 = 5;
const SLOT: usize = 7;

/// Only the global and matrix records are decoded. The v5 profile tail is opaque.
#[derive(Debug, Clone, Copy)]
pub(super) struct Matrix {
    pub(super) profile: u8,
    pub(super) size: u16,
    per_mm: u16,
    key_bytes: u16,
}

impl Matrix {
    pub(super) fn of(answer: &[u8], board: &Board, writes: bool) -> Option<Self> {
        let [profile, count, low, high, _, _, unit, ..] = *answer else {
            return None;
        };
        let per_mm = match unit {
            1 => 10,
            2 => 100,
            3 => 1000,
            _ => return None,
        };
        let size = usize::from(board.rows)
            .checked_mul(board.cols.into())?
            .checked_add(1)?
            .checked_mul(SLOT)?;
        let reported = u16::from_le_bytes([low, high]);
        // MKF’s profile consists of the matrix, 20 × 21 bytes of DKS, 20 × 3
        // bytes of pairs, a 30-byte name and a 2-byte checksum.
        let full = if writes
            && count == 3
            && per_mm == 1000
            && usize::from(reported) == size.checked_add(512)?
        {
            reported
        } else {
            u16::try_from(size).ok()?
        };
        let fits = (1..=ROWS).contains(&board.rows)
            && (1..=COLS).contains(&board.cols)
            && profile < count
            && count <= PROFILES
            && size <= usize::from(reported);
        fits.then_some(Self {
            profile,
            size: full,
            per_mm,
            key_bytes: u16::try_from(size).ok()?,
        })
    }

    pub(super) fn writes(self) -> bool {
        self.size > self.key_bytes
    }

    pub(super) fn depths(self, board: &Board, bytes: &[u8]) -> Option<Vec<KeyDepth>> {
        let (slots, rest) = bytes
            .get(..usize::from(self.key_bytes))?
            .as_chunks::<SLOT>();
        if !rest.is_empty() || bytes.len() != usize::from(self.size) {
            return None;
        }
        let (global, keys) = slots.split_first()?;
        let global = Slot::of(*global);
        if !matches!(global.mode, 1 | 2) || global.actuation == 0 {
            return None;
        }
        let depths = board.used.iter().filter_map(|position| {
            let own = Slot::of(*keys.get(*position)?);
            let position = KeyPosition(u16::try_from(*position).ok()?);
            own.inherited(global).depth(self.per_mm, position)
        });
        Some(depths.collect())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Slot {
    mode: u8,
    actuation: u16,
    down: u16,
    up: u16,
    advance: u8,
    index: u8,
}

impl Slot {
    fn of(bytes: [u8; SLOT]) -> Self {
        let [first, second, third, fourth, fifth, sixth, index] = bytes;
        let word = u64::from_le_bytes([first, second, third, fourth, fifth, sixth, 0, 0]);
        let field = |offset| u16::try_from((word >> offset) & 0x3fff_u64).unwrap_or(0);
        Self {
            mode: first & 3,
            actuation: field(2),
            down: field(16),
            up: field(30),
            advance: sixth >> 4,
            index,
        }
    }

    // MKF analog_matrix.c update_key_config resolves each zero field independently.
    fn inherited(self, global: Self) -> Self {
        let or = |own, default| if own == 0 { default } else { own };
        Self {
            mode: if self.mode == 0 {
                global.mode
            } else {
                self.mode
            },
            actuation: or(self.actuation, global.actuation),
            down: or(self.down, global.down),
            up: or(self.up, or(global.up, global.down)),
            ..self
        }
    }

    fn depth(self, per_mm: u16, position: KeyPosition) -> Option<KeyDepth> {
        if !matches!(self.mode, 1 | 2)
            || self.actuation == 0
            || self.advance != 0
            || self.index != 0
        {
            return None;
        }
        let scaled = u32::from(self.actuation).checked_mul(100)?;
        if !scaled.is_multiple_of(per_mm.into()) {
            return None;
        }
        let distance = |count| RapidMove { count, per_mm };
        Some(KeyDepth {
            position,
            press: PressDepth(u16::try_from(scaled.checked_div(per_mm.into())?).ok()?),
            rapid: self.mode == 2,
            moves: (self.down != 0 && self.up != 0).then(|| RapidMoves {
                press: distance(self.down),
                release: distance(self.up),
            }),
            job: None,
            ends: None,
        })
    }
}

/// Writes are supported on the five Q1 HE 8K variants identified in the maker's
/// `MKF` 09cef81f, `apps/keychron/keyboard/keymap/q1_he_8k/*/config.h`. The ANSI v2
/// curves take at least 3.4 mm, and the other four take at least 3.0 mm on every
/// listed switch. Launcher `products.ts` supplies the 0.1 mm minimum.
pub(super) fn write_limits(ids: (u16, u16)) -> Option<dc_core::input_keys::DepthLimits> {
    let max = match ids {
        (0x3434, 0x1010..=0x1013) => 300,
        (0x3434, 0x1016) => 340,
        _ => return None,
    };
    Some(dc_core::input_keys::DepthLimits {
        min: PressDepth(10),
        max: PressDepth(max),
    })
}

/// A version-tagged copy of the global record. 255 cannot start a v4 copy
/// because its first byte is a profile index.
const COPY: u8 = 255;

pub(super) fn copied(bytes: &[u8]) -> Option<(u8, Global)> {
    let [COPY, profile, body @ ..] = bytes else {
        return None;
    };
    if *profile >= 3 {
        return None;
    }
    let slot = Slot::of(*body.first_chunk::<SLOT>()?);
    if body.len() != SLOT {
        return None;
    }
    Some((*profile, slot.global()?))
}

pub(super) fn is_copy(bytes: &[u8], profile: u8) -> bool {
    copied(bytes).is_some_and(|(saved, _)| saved == profile)
}

/// Exact fields of a global record written by MKF's `profile_set_traval`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::input) struct Global {
    mode: u8,
    actuation: u16,
    down: u16,
    up: u16,
}

impl Global {
    pub(super) fn valid(self) -> bool {
        matches!(self.mode, 1 | 2)
            && (1..=3400).contains(&self.actuation)
            && self.down <= 3400
            && self.up <= 3400
    }

    pub(super) fn from_args(args: &[u8]) -> Option<Self> {
        let (
            [
                _,
                mode,
                act_low,
                act_high,
                down_low,
                down_high,
                up_low,
                up_high,
                1,
            ],
            tail,
        ) = args.split_first_chunk()?
        else {
            return None;
        };
        let parsed = Self {
            mode: *mode,
            actuation: u16::from_le_bytes([*act_low, *act_high]),
            down: u16::from_le_bytes([*down_low, *down_high]),
            up: u16::from_le_bytes([*up_low, *up_high]),
        };
        (parsed.valid() && tail.iter().all(|byte| *byte == 0)).then_some(parsed)
    }

    pub(super) fn args(self, profile: u8) -> Vec<u8> {
        let mut args = vec![profile, self.mode];
        args.extend(self.actuation.to_le_bytes());
        args.extend(self.down.to_le_bytes());
        args.extend(self.up.to_le_bytes());
        args.push(1);
        args
    }

    pub(super) fn with_actuation(self, actuation: u16) -> Self {
        Self { actuation, ..self }
    }

    pub(super) fn actuation(self) -> u16 {
        self.actuation
    }

    pub(super) fn fits(self, max: PressDepth) -> bool {
        let max = max.0.saturating_mul(10);
        self.valid()
            && [self.actuation, self.down, self.up]
                .iter()
                .all(|n| *n <= max)
    }

    pub(super) fn depth(self) -> Option<PressDepth> {
        self.actuation
            .is_multiple_of(10)
            .then_some(PressDepth(self.actuation / 10))
    }
}

impl Slot {
    fn global(self) -> Option<Global> {
        let global = Global {
            mode: self.mode,
            actuation: self.actuation,
            down: self.down,
            up: self.up,
        };
        (self.advance == 0 && self.index == 0 && global.valid()).then_some(global)
    }
}

pub(super) fn global(bytes: &[u8]) -> Option<Global> {
    Slot::of(*bytes.first_chunk::<SLOT>()?).global()
}

pub(super) fn copy(profile: u8, bytes: &[u8]) -> Option<Vec<u8>> {
    global(bytes)?;
    let mut copy = vec![COPY, profile];
    copy.extend(bytes.first_chunk::<SLOT>()?);
    Some(copy)
}

pub(super) fn expected(bytes: &[u8], actuation: u16) -> Option<Vec<u8>> {
    let mut expected = bytes.to_vec();
    let first = expected.first_chunk_mut::<2>()?;
    let old = u16::from_le_bytes(*first);
    *first = (old & 3 | actuation.checked_shl(2)?).to_le_bytes();
    Some(expected)
}
