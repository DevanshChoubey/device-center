//! The original travel fields must remain raw. Replacing an inherited zero by
//! today's default would silently opt that key out of later default changes.
//! MKF 09cef81f, `apps/keychron/analog_matrix/analog_matrix_type.h` L88-148.

use dc_core::input_keys::{DepthLimits, KeyPosition};

use super::{COPY, SLOT, Slot, global, write_limits};
use crate::input::keys::RawDepth;
use crate::input::rongyuan::keymap;

const SLOTS: u8 = 254;
const PLACES: u8 = 96;
const MATRIX: usize = 97 * SLOT;
const PAIRS: usize = MATRIX + 20 * 21;
const END: usize = PAIRS + 20 * 3;
pub(super) const SIZE: usize = END + 32;

/// MKF 09cef81f, `apps/keychron/keyboard/keymap/q1_he_8k/*/config.h`
/// `KB_ANALOG_MATRIX_MASK`. In particular, row 0 column 14 is the encoder.
pub(super) fn analog(product: u16, place: u8) -> bool {
    let rows: [u16; 6] = match product {
        0x1010 | 0x1016 => [0x3fff, 0x7fff, 0x7fff, 0x5fff, 0x6ffd, 0x7e47],
        0x1011 => [0x3fff, 0x7fff, 0x7fff, 0x5fff, 0x6fff, 0x7e47],
        0x1012 => [0x3fff, 0xffff, 0x7fff, 0x5fff, 0x7ffd, 0x7f4f],
        0x1013 => [0x3fff, 0x7fff, 0x7fff, 0x5fff, 0x7fff, 0x7e47],
        _ => return false,
    };
    rows.get(usize::from(place / 16))
        .is_some_and(|row| row & (1 << (place % 16)) != 0)
}

/// Keep the matrix and the SOCD records that veto changes. No profile name,
/// checksum or DKS actions are needed in a backup.
pub(super) fn copy(product: u16, profile: u8, bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() != SIZE {
        return None;
    }
    let mut copy = vec![SLOTS, profile];
    copy.extend(product.to_le_bytes());
    copy.extend(bytes.get(..MATRIX)?);
    copy.extend(bytes.get(PAIRS..END)?);
    Saved::of(&copy)?;
    Some(copy)
}

#[derive(Clone, Copy)]
pub(in crate::input::via::he) struct Saved<'a> {
    pub(in crate::input::via::he) ids: (u16, u16),
    pub(super) profile: u8,
    pub(super) limits: DepthLimits,
    pub(super) default: Slot,
    keys: &'a [[u8; SLOT]],
    pairs: &'a [[u8; 3]],
}

impl<'a> Saved<'a> {
    pub(in crate::input::via::he) fn of(bytes: &'a [u8]) -> Option<Self> {
        let [SLOTS, profile, low, high, body @ ..] = bytes else {
            return None;
        };
        let ids = (0x3434, u16::from_le_bytes([*low, *high]));
        let limits = write_limits(ids)?;
        let (matrix, pairs) = body.split_at_checked(MATRIX)?;
        let default = global(matrix)?;
        if *profile >= 3 || pairs.len() != 60 {
            return None;
        }
        let (_, keys) = matrix.as_chunks::<SLOT>().0.split_first()?;
        Some(Self {
            ids,
            profile: *profile,
            limits,
            default,
            keys,
            pairs: pairs.as_chunks::<3>().0,
        })
    }

    pub(super) fn same(self, other: Self) -> bool {
        (self.ids, self.profile) == (other.ids, other.profile)
    }

    pub(super) fn writable(self) -> bool {
        self.default.fits(self.limits.max)
    }

    fn raw(self, place: u8) -> Option<Slot> {
        Some(Slot::of(*self.keys.get(usize::from(place))?))
    }

    /// A second job can override the basic travel setting. SOCD occupies
    /// separate records, with the row in the low three bits of each key.
    pub(super) fn key(self, place: u8) -> Option<Slot> {
        if !self.writable() || !analog(self.ids.1, place) {
            return None;
        }
        let code = (place / 16) | ((place % 16) << 3);
        let paired = |&[a, b, mode]: &[u8; 3]| mode != 0 && (a == code || b == code);
        let slot = self.raw(place)?;
        (slot.writable(self.default, self.limits) && !self.pairs.iter().any(paired)).then_some(slot)
    }

    /// Zero fields in the saved slot will inherit today's default. Check
    /// that the result can still be represented before offering a restore.
    pub(super) fn restorable(self, now: Self, place: u8) -> Option<(Slot, Slot)> {
        let original = self.key(place)?;
        let current = now.key(place)?;
        original
            .writable(now.default, now.limits)
            .then_some((original, current))
    }

    pub(in crate::input::via::he) fn depths(self) -> Vec<RawDepth> {
        (0..PLACES).filter_map(|place| self.depth(place)).collect()
    }

    pub(super) fn depth(self, position: u8) -> Option<RawDepth> {
        let slot = self.key(position)?.inherited(self.default);
        Some(RawDepth {
            position,
            count: slot.actuation,
            per_mm: 1000,
            mode: Some(keymap::reacting(slot.mode == 2)),
            steps: Some([slot.down, slot.up]),
            job: None,
            ends: None,
            top: None,
            deep: None,
        })
    }

    pub(super) fn differing(self, now: Self) -> impl Iterator<Item = u8> {
        (0..PLACES).filter(move |&p| analog(self.ids.1, p) && self.raw(p) != now.raw(p))
    }
}

pub(in crate::input) fn has_slots(bytes: &[u8]) -> bool {
    Saved::of(bytes).is_some()
}

/// Upgrade only a legacy global copy, using a complete first read of the
/// same profile. No key could have been changed by the earlier implementation.
pub(in crate::input) fn upgrade(ids: (u16, u16), old: &[u8], read: &[u8]) -> Option<Vec<u8>> {
    let [COPY, profile, body @ ..] = old else {
        return None;
    };
    let now = Saved::of(read)?;
    if body.len() != SLOT || now.ids != ids || now.profile != *profile {
        return None;
    }
    let mut upgraded = read.to_vec();
    upgraded
        .get_mut(4..)?
        .first_chunk_mut::<SLOT>()?
        .copy_from_slice(body);
    Saved::of(&upgraded)?;
    Some(upgraded)
}

/// What the old overrides would mean under the default in effect now.
pub(in crate::input) fn slot_depths(old: &[u8], read: &[u8]) -> Option<Vec<RawDepth>> {
    let before = Saved::of(old)?;
    let now = Saved::of(read)?;
    if !before.same(now) {
        return None;
    }
    let mut rebased = before;
    rebased.default = now.default;
    Some(
        (0..PLACES)
            .filter(|&p| before.restorable(now, p).is_some())
            .filter_map(|p| rebased.depth(p))
            .collect(),
    )
}

pub(in crate::input) fn original_slots(
    ids: (u16, u16),
    old: &[u8],
    read: &[u8],
) -> Vec<KeyPosition> {
    let Some((before, now)) = Saved::of(old).zip(Saved::of(read)) else {
        return Vec::new();
    };
    if before.ids != ids || !before.same(now) {
        return Vec::new();
    }
    before
        .differing(now)
        .filter(|&p| before.restorable(now, p).is_some())
        .map(KeyPosition::from)
        .collect()
}

/// Whether actuation, mode, downward and upward sensitivity inherit, respectively.
pub(in crate::input) fn inherited(bytes: &[u8], position: KeyPosition) -> Option<[bool; 4]> {
    let slot = Saved::of(bytes)?.key(u8::try_from(position.0).ok()?)?;
    Some([
        slot.actuation == 0,
        slot.mode == 0,
        slot.down == 0,
        slot.up == 0,
    ])
}
