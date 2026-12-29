//! MKF 09cef81f, `analog_matrix.c` L1559-1575 and `profile.c` L404-444.
//! A9 14 has no version marker. A byte string that's invalid in v5 might
//! also be a valid v4 packet, so validate the v5 shape before the shared
//! VIA guard sees it. No generic "write a bitmap" entry point.

use super::super::{Change, Hall};
use super::{SLOT, Saved, Slot, records::analog};
use crate::input::keys::{KeyBackup, KeyReading, NotChanged, RestorePlan};
use dc_core::input_keys::{DepthChange, KeyPosition, PressDepth};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::input) struct Travel {
    profile: u8,
    place: Option<u8>,
    slot: Slot,
}

impl Travel {
    pub(in crate::input::via::he) fn of(args: &[u8]) -> Option<Self> {
        let (
            &[
                profile,
                mode,
                act_lo,
                act_hi,
                down_lo,
                down_hi,
                up_lo,
                up_hi,
                entire,
            ],
            mask,
        ) = args.split_first_chunk()?;
        if profile >= 3 || mask.len() != 21 {
            return None;
        }
        let slot = Slot {
            mode,
            actuation: u16::from_le_bytes([act_lo, act_hi]),
            down: u16::from_le_bytes([down_lo, down_hi]),
            up: u16::from_le_bytes([up_lo, up_hi]),
            ..Slot::default()
        };
        let place = match entire {
            1 if slot.global().is_some() && mask.iter().all(|n| *n == 0) => None,
            0 if slot.basic() => Some(place_of(mask)?),
            _ => return None,
        };
        Some(Self {
            profile,
            place,
            slot,
        })
    }

    pub(in crate::input::via::he) fn args(self) -> Vec<u8> {
        let mut args = vec![self.profile, self.slot.mode];
        args.extend(self.slot.actuation.to_le_bytes());
        args.extend(self.slot.down.to_le_bytes());
        args.extend(self.slot.up.to_le_bytes());
        args.push(u8::from(self.place.is_none()));
        let mut mask = [0_u8; 21];
        if let Some(place) = self.place {
            let row = usize::from(place / 16);
            let column = usize::from(place % 16);
            let at = row.saturating_mul(3).saturating_add(column / 8);
            if let Some(byte) = mask.get_mut(at) {
                *byte = 1 << (column % 8);
            }
        }
        args.extend(mask);
        args
    }

    /// The exact slot that should be returned after the setter, without
    /// changing the name, checksum, pairs, advanced jobs or any other slot.
    pub(super) fn apply(self, expected: &mut [u8]) -> Result<Hall, NotChanged> {
        if Self::of(&self.args()) != Some(self) {
            return Err(NotChanged::NotPossible);
        }
        let at = self.place.map_or(0, |p| usize::from(p).saturating_add(1));
        let slot = expected
            .as_chunks_mut::<SLOT>()
            .0
            .get_mut(at)
            .ok_or(NotChanged::NoSuchKey)?;
        let bits = u64::from(self.slot.mode)
            | u64::from(self.slot.actuation) << 2
            | u64::from(self.slot.down) << 16
            | u64::from(self.slot.up) << 30;
        // Both the advanced mode and its data were checked to be zero.
        slot.copy_from_slice(
            bits.to_le_bytes()
                .first_chunk::<SLOT>()
                .ok_or(NotChanged::NotPossible)?,
        );
        Ok(Hall::Fine(self))
    }
}

fn place_of(mask: &[u8]) -> Option<u8> {
    let mut set = mask.iter().enumerate().filter(|(_, b)| **b != 0);
    let (byte, bits) = set.next()?;
    if set.next().is_some() || !bits.is_power_of_two() || byte >= 18 || byte % 3 == 2 {
        return None;
    }
    let row = u8::try_from(byte / 3).ok()?;
    let hi = u8::from(byte % 3 == 1);
    let place = (row << 4) | (hi << 3) | u8::try_from(bits.trailing_zeros()).ok()?;
    // Union for the model-independent byte guard. The planner also checks
    // the exact mask of the attached variant before creating a Travel.
    (analog(0x1012, place) || analog(0x1013, place)).then_some(place)
}

pub(in crate::input::via::he) fn check(
    ids: (u16, u16),
    backup: &KeyBackup,
    change: Change,
) -> Result<(), NotChanged> {
    let Some(edit) = change.selection() else {
        return change.check_global(ids, backup).map(|_| ());
    };
    let saved = Saved::of(backup.stored()).ok_or(NotChanged::NoWayBack)?;
    if saved.ids != ids || saved.profile != backup.profile() {
        return Err(NotChanged::OtherDevice);
    }
    for p in change.places() {
        if !analog(ids.1, p) {
            return Err(NotChanged::NoSuchKey);
        }
        saved.key(p).ok_or(NotChanged::NoWayBack)?;
    }
    match edit {
        DepthChange::To(depth) if !saved.limits.contains(depth) => Err(NotChanged::Depth),
        DepthChange::Distances(d) if !d.fit() => Err(NotChanged::Steps),
        DepthChange::To(_)
        | DepthChange::Rapid(_)
        | DepthChange::Distances(_)
        | DepthChange::Original => Ok(()),
        DepthChange::Top(_) | DepthChange::Bottom(_) | DepthChange::LetGo(_) => {
            Err(NotChanged::NotPossible)
        }
    }
}

fn amended(mut slot: Slot, to: DepthChange, old: Slot) -> Result<Slot, NotChanged> {
    let units = |depth: PressDepth| depth.0.checked_mul(10).ok_or(NotChanged::Depth);
    match to {
        DepthChange::To(depth) => slot.actuation = units(depth)?,
        DepthChange::Rapid(on) => slot.mode = if on { 2 } else { 1 },
        DepthChange::Distances(change) => {
            if let Some(d) = change.press {
                slot.down = units(d)?;
            }
            if let Some(d) = change.release {
                slot.up = units(d)?;
            }
        }
        DepthChange::Original => slot = old,
        DepthChange::Top(_) | DepthChange::Bottom(_) | DepthChange::LetGo(_) => {
            return Err(NotChanged::NotPossible);
        }
    }
    Ok(slot)
}

pub(in crate::input::via::he) fn add_to(plan: &mut RestorePlan, copy: &[u8], current: &[u8]) {
    let Some((old, now)) = Saved::of(copy).zip(Saved::of(current)) else {
        return;
    };
    if !old.same(now) {
        return;
    }
    // A restore of the keys puts back overrides. The profile default has
    // its own restore, so calculate effective values using today's default.
    let mut rebased = old;
    rebased.default = now.default;
    for p in old.differing(now) {
        if old.restorable(now, p).is_some()
            && let Some(depth) = rebased.depth(p)
        {
            plan.depths.push(depth);
        } else {
            plan.left_out.push(KeyPosition::from(p));
        }
    }
}

pub(in crate::input::via::he) struct Plan {
    pub(in crate::input::via::he) expected: Vec<u8>,
    pub(in crate::input::via::he) writes: Vec<Hall>,
    pub(in crate::input::via::he) left: Vec<KeyPosition>,
}

pub(in crate::input::via::he) fn plan(
    ids: (u16, u16),
    backup: &KeyBackup,
    reading: &KeyReading,
    change: Option<Change>,
    bytes: &[u8],
) -> Result<Plan, NotChanged> {
    if Some(backup.layout()) != reading.layout {
        return Err(NotChanged::OtherDevice);
    }
    let now = Saved::of(&reading.stored).ok_or(NotChanged::NoWayBack)?;
    let profile = now.profile;
    if now.ids != ids || backup.profile() != profile {
        return Err(NotChanged::OtherProfile);
    }
    let mut plan = Plan {
        expected: bytes.to_vec(),
        writes: vec![],
        left: vec![],
    };
    if let Some(change) = change {
        if !now.writable() {
            return Err(NotChanged::NoWayBack);
        }
        check(ids, backup, change)?;
        if change.selection().is_none() {
            let original = change.check_global(ids, backup)?;
            let actuation = change.global_actuation(original)?;
            if now.default.actuation != actuation {
                let slot = Slot {
                    actuation,
                    ..now.default
                };
                let set = Travel {
                    profile,
                    place: None,
                    slot,
                };
                plan.writes.push(set.apply(&mut plan.expected)?);
            }
            return Ok(plan);
        }
    }
    let old = Saved::of(backup.stored()).ok_or(NotChanged::NoWayBack)?;
    if !old.same(now) {
        return Err(NotChanged::OtherDevice);
    }
    let (places, edit) = match change.and_then(|c| c.selection().map(|edit| (c, edit))) {
        Some((c, edit)) => (c.places().collect::<Vec<_>>(), edit),
        None => (old.differing(now).collect(), DepthChange::Original),
    };
    for p in places {
        let Some((original, current)) = old.restorable(now, p) else {
            if change.is_some() {
                return Err(NotChanged::NoWayBack);
            }
            plan.left.push(p.into());
            continue;
        };
        let slot = amended(current, edit, original)?;
        if !slot.writable(now.default, now.limits) {
            return Err(NotChanged::NoWayBack);
        }
        if slot != current {
            let set = Travel {
                profile,
                place: Some(p),
                slot,
            };
            plan.writes.push(set.apply(&mut plan.expected)?);
        }
    }
    Ok(plan)
}
