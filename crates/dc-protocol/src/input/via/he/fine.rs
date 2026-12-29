//! Keychron Launcher command version 5. Wire facts from the published reading of
//! `main.d60cabdb24f8f1c7.js`, OpenMouse-Project/keyboard-protocol 518e27c7,
//! `src/keychron/index.ts`: decodeKeychronProfilesInfo, keychronProfileChunk and
//! decodeKeychronKeySlot. Write and confirmation facts from Keychron/MKF
//! 09cef81f, `apps/keychron/analog_matrix/{analog_matrix.c,analog_matrix_type.h,profile.c}`.
//! No device was read.

use dc_core::ReadError;
use dc_core::input_keys::{DepthLimits, KeyDepth, KeyPosition, PressDepth, RapidMove, RapidMoves};

use super::super::boards::Board;
use super::{COLS, Change, Hall, Magnetic, PROFILES, ROWS, Step, boards};
use crate::input::keys::{KeyOutcome, KeyReading, NotChanged};

mod records;
mod travel;
pub(super) use records::Saved;
pub(in crate::input) use records::{has_slots, inherited, original_slots, slot_depths, upgrade};
pub(super) use travel::{Travel, add_to, check, plan};

pub(super) const VERSION: u8 = 5;
const SLOT: usize = 7;

/// A matrix read covers the global and key records. A writable profile also
/// includes the pairs and all opaque bytes, checked unchanged after a write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
            && (board.rows, board.cols) == (6, 16)
            && usize::from(reported) == records::SIZE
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

    pub(super) fn tell(
        self,
        ids: (u16, u16),
        board: &Board,
        bytes: &[u8],
        reading: &mut KeyReading,
    ) -> Option<()> {
        if !self.writes() {
            reading.depths = self.depths(board, bytes)?;
            if write_limits(ids).is_some() {
                reading.depths.retain(|d| d.position.0 != 14);
            }
            return Some(());
        }
        reading.map.profile = self.profile;
        let copy = records::copy(ids.1, self.profile, bytes)?;
        let saved = Saved::of(&copy)?;
        if !saved.writable() {
            // Several ANSI switch curves allow more than the common
            // 3.0 mm bound. Show these values and keep the remap copy.
            reading.depths = self.depths(board, bytes)?;
            reading.depths.retain(|d| d.position.0 != 14);
            reading.stored = copy;
            return Some(());
        }
        reading.raw_depths = saved.depths();
        reading.depths = reading
            .raw_depths
            .iter()
            .filter_map(|d| {
                saved
                    .key(d.position)?
                    .inherited(saved.default)
                    .depth(self.per_mm, d.position.into())
            })
            .collect();
        reading.limits = (!reading.depths.is_empty()).then_some(saved.limits);
        reading.stored = copy;
        reading.depths_not_tried = true;
        reading.rapid_not_tried = true;
        Some(())
    }

    fn depths(self, board: &Board, bytes: &[u8]) -> Option<Vec<KeyDepth>> {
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
pub(super) struct Slot {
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

pub(super) fn copied(bytes: &[u8]) -> Option<(u8, Slot)> {
    if let Some(saved) = Saved::of(bytes) {
        return Some((saved.profile, saved.default));
    }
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

impl Slot {
    fn global(self) -> Option<Self> {
        let valid = self.advance == 0
            && self.index == 0
            && matches!(self.mode, 1 | 2)
            && (1..=3400).contains(&self.actuation)
            && self.down <= 3400
            && self.up <= 3400;
        valid.then_some(self)
    }

    pub(super) fn actuation(self) -> u16 {
        self.actuation
    }

    pub(super) fn fits(self, max: PressDepth) -> bool {
        let max = max.0.saturating_mul(10);
        self.global().is_some()
            && [self.actuation, self.down, self.up]
                .iter()
                .all(|n| *n <= max)
    }

    pub(super) fn default_depth(self) -> Option<PressDepth> {
        self.actuation
            .is_multiple_of(10)
            .then_some(PressDepth(self.actuation / 10))
    }

    // A zero is an instruction to inherit, not a distance of zero.
    fn basic(self) -> bool {
        self.mode <= 2
            && self.advance == 0
            && self.index == 0
            && self.down <= 2000
            && self.up <= 2000
            && (self.actuation == 0
                || ((100..=3400).contains(&self.actuation) && self.actuation.is_multiple_of(10)))
    }

    fn writable(self, default: Self, limits: DepthLimits) -> bool {
        let resolved = self.inherited(default);
        self.basic()
            && resolved.basic()
            && resolved.default_depth().is_some_and(|d| limits.contains(d))
            && resolved.down != 0
            && resolved.up != 0
    }
}

fn global(bytes: &[u8]) -> Option<Slot> {
    Slot::of(*bytes.first_chunk::<SLOT>()?).global()
}

impl Magnetic {
    pub(super) fn matrix(&self, values: Option<&[u8]>) -> Option<Matrix> {
        Matrix::of(
            values?,
            &boards::find(self.ids)?,
            write_limits(self.ids).is_some(),
        )
    }

    fn refuse_fine(&mut self, why: NotChanged) {
        if self.wrote {
            // An earlier VIA remap could already have been confirmed.
            self.fail(ReadError::NotReported);
        } else {
            self.end(KeyOutcome::Refused(why));
        }
    }

    pub(super) fn write_fine(&mut self, change: Option<Change>) {
        let Some((backup, reading)) = self.backup.as_ref().zip(self.reading.as_ref()) else {
            return self.refuse_fine(NotChanged::BadBackup);
        };
        let plan = match plan(self.ids, backup, reading, change, &self.bytes) {
            Ok(plan) => plan,
            Err(why) => return self.refuse_fine(why),
        };
        let retry = backup.is_cut_off()
            && plan.left.is_empty()
            && Saved::of(&reading.stored).is_some_and(Saved::writable);
        self.left_out = plan.left;
        self.writes = plan.writes;
        if !self.writes.is_empty() || retry {
            self.fine_asked = Some(plan.expected);
        }
        // The keymap dialog can take many reports. Refuse even a one-byte
        // change since the original read before issuing any travel writes.
        self.fine_before = Some((std::mem::take(&mut self.bytes), 0));
        self.read_bytes();
    }

    pub(super) fn check_fine(&mut self, values: Option<&[u8]>, next: Option<usize>) {
        let Some(matrix) = self.matrix(values).filter(|m| m.writes()) else {
            return self.fail(ReadError::NotReported);
        };
        if Some(matrix) != self.fine {
            if matches!(self.job, super::Job::Keys) {
                return self.fail(ReadError::NotReported);
            }
            return self.refuse_fine(NotChanged::OtherProfile);
        }
        if self.fine_asked.is_none() {
            // Even an unchanged profile must still be active after the VIA read.
            let Some(reading) = self.reading.take() else {
                return self.fail(ReadError::NotReported);
            };
            return self.over(if self.wrote {
                KeyOutcome::Confirmed(reading)
            } else {
                KeyOutcome::Read(reading)
            });
        }
        if let Some(index) = next {
            self.write(index);
        } else {
            self.ask(Step::Store, Hall::Store(matrix.profile));
        }
    }

    pub(super) fn fine_ack(&mut self, index: usize, values: Option<&[u8]>) {
        // MKF overwrites just the profile byte with status. Require the
        // rest of this exact command so an older key's ack cannot advance us.
        let Some(Hall::Fine(set)) = self.writes.get(index) else {
            return self.fail(ReadError::NotReported);
        };
        let Some([0, rest @ ..]) = values else {
            return self.fail(ReadError::NotReported);
        };
        if set.args().get(1..) != Some(rest) {
            return self.fail(ReadError::NotReported);
        }
        let next = index.saturating_add(1);
        if next < self.writes.len() {
            // Only this setter may have changed the last verified image.
            // The next setter could otherwise hide an unintended change.
            if set.apply(&mut self.bytes).is_err() {
                return self.fail(ReadError::NotReported);
            }
            self.fine_before = Some((std::mem::take(&mut self.bytes), next));
        }
        self.read_bytes();
    }

    pub(super) fn compare_fine(&mut self, matrix: Matrix) {
        if self.fine_asked.as_ref() != Some(&self.bytes) {
            return self.fail(ReadError::NotReported);
        }
        let Some((reading, board)) = self.reading.as_mut().zip(boards::find(self.ids)) else {
            return self.fail(ReadError::NotReported);
        };
        if matrix
            .tell(self.ids, &board, &self.bytes, reading)
            .is_none()
        {
            return self.fail(ReadError::NotReported);
        }
        self.ask(Step::CheckFine(None), Hall::Profiles);
    }
}
