//! What is written for a change, and to get back to a copy.

use dc_core::input_keys::{
    DepthChange, JobChange, KeyAction, KeyJob, KeyPosition, PressDepth, RapidDistances, RapidMove,
    RapidMoves,
};

use super::profile::{Profile, Slot, kind, limits, pair};
use super::several::Several;
use super::{Hall, MOST, boards};
use crate::input::keys::{KeyBackup, KeyReading, NotChanged, RestorePlan};

const BY_DEPTH: &str = "this key does something of its own by how deep it is pressed, or belongs to a pair of another kind; \
                        change that in Keychron Launcher";
const TAKEN: &str = "this key has a second job already; take that off first";
const OTHER_TAKEN: &str = "the other key has a second job already; take that off first";
const SAME: &str = "a key cannot be a pair with itself";
const NO_ROOM: &str = "this keyboard has no room for another pair; take one off first";
const NO_PLACE: &str =
    "this keyboard has no room for another key that acts by depth; take one off first";
const NO_KEY: &str = "this key does not type a key now, and it is not known how it works with a second job; put it back first";
const NOT_THIS: &str = "this key is not changed from here";
const TENTHS: &str = "this keyboard counts in steps of 0.1 mm";

/// What is to be another way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::input) struct Change {
    /// The places, a bit for each.
    keys: [u128; 2],
    selected: bool,
    to: To,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum To {
    Depth(DepthChange),
    Job(JobChange),
}

/// The profile as it should be, and how to get there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::input) struct Asked {
    pub(super) profile: Profile,
    pub(super) writes: Vec<Hall>,
    /// What stays as it is, because it cannot be written.
    pub(in crate::input) left_out: Vec<KeyPosition>,
}

fn place(KeyPosition(position): KeyPosition) -> Result<u8, NotChanged> {
    u8::try_from(position).map_err(|_| NotChanged::NoSuchKey)
}

/// A distance in tenths of a millimetre.
fn tenths(PressDepth(hundredths): PressDepth) -> Result<u8, NotChanged> {
    if !hundredths.is_multiple_of(10) {
        return Err(NotChanged::ReadOnly(TENTHS));
    }
    let tenths = u8::try_from(hundredths / 10).ok().filter(|t| *t <= MOST);
    tenths.ok_or(NotChanged::Depth)
}

impl Change {
    pub(in crate::input) fn depths(
        positions: &[KeyPosition],
        change: DepthChange,
    ) -> Result<Self, NotChanged> {
        let mut keys = [0_u128; 2];
        for position in positions {
            let place = place(*position)?;
            if let Some(half) = keys.get_mut(usize::from(place / 128)) {
                *half |= 1 << (place % 128);
            }
        }
        if positions.is_empty() {
            return Err(NotChanged::NoSuchKey);
        }
        Ok(Self {
            keys,
            selected: false,
            to: To::Depth(change),
        })
    }

    /// V5 per-key changes are always explicit, even for a group. The old
    /// all-physical-keys route continues to mean the profile default.
    pub(in crate::input) fn selected(
        positions: &[KeyPosition],
        change: DepthChange,
    ) -> Result<Self, NotChanged> {
        if positions.len() > 96 || positions.iter().any(|p| p.0 >= 96) {
            return Err(NotChanged::NoSuchKey);
        }
        let mut edit = Self::depths(positions, change)?;
        if edit.places().count() != positions.len() {
            return Err(NotChanged::NoSuchKey);
        }
        edit.selected = true;
        Ok(edit)
    }

    pub(super) fn selection(self) -> Option<DepthChange> {
        match self.to {
            To::Depth(depth) if self.selected => Some(depth),
            To::Depth(_) | To::Job(_) => None,
        }
    }

    pub(in crate::input) fn job(
        position: KeyPosition,
        change: JobChange,
    ) -> Result<Self, NotChanged> {
        let one = Self::depths(&[position], DepthChange::Original)?;
        Ok(Self {
            to: To::Job(change),
            ..one
        })
    }

    pub(super) fn places(self) -> impl Iterator<Item = u8> {
        let has = move |p: &u8| {
            let half = self.keys.get(usize::from(p / 128));
            half.is_some_and(|half| half >> (p % 128) & 1 == 1)
        };
        (0..=u8::MAX).filter(has)
    }

    pub(super) fn check_global(
        self,
        ids: (u16, u16),
        backup: &KeyBackup,
    ) -> Result<super::fine::Slot, NotChanged> {
        let board = boards::find(ids).ok_or(NotChanged::Model)?;
        let limits = super::fine::write_limits(ids).ok_or(NotChanged::Model)?;
        if !self
            .places()
            .map(usize::from)
            .eq(board.used.iter().copied())
        {
            return Err(NotChanged::ReadOnly(
                "choose every physical key for a profile default",
            ));
        }
        let (_, original) = super::fine::copied(backup.stored()).ok_or(NotChanged::NoWayBack)?;
        if !original.fits(limits.max) {
            return Err(NotChanged::NoWayBack);
        }
        if let To::Depth(DepthChange::To(depth)) = self.to
            && !limits.contains(depth)
        {
            return Err(NotChanged::Depth);
        }
        self.global_actuation(original)?;
        Ok(original)
    }

    pub(super) fn global_actuation(self, original: super::fine::Slot) -> Result<u16, NotChanged> {
        match self.to {
            To::Depth(DepthChange::To(PressDepth(depth))) => {
                depth.checked_mul(10).ok_or(NotChanged::Depth)
            }
            To::Depth(DepthChange::Original) => Ok(original.actuation()),
            To::Depth(
                DepthChange::Rapid(_)
                | DepthChange::Distances(_)
                | DepthChange::Bottom(_)
                | DepthChange::LetGo(_)
                | DepthChange::Top(_),
            )
            | To::Job(_) => Err(NotChanged::NotPossible),
        }
    }

    /// What can be said before the keyboard is asked anything.
    pub(super) fn check(self, ids: (u16, u16), backup: &KeyBackup) -> Result<(), NotChanged> {
        if self.selected {
            return Err(NotChanged::NoWayBack);
        }
        let Some(old) = Profile::stored(backup.stored()) else {
            return Err(NotChanged::NoWayBack);
        };
        let limits = limits(ids).ok_or(NotChanged::Model)?;
        let board = boards::find(ids).ok_or(NotChanged::Model)?;
        if !self.places().all(|p| board.has(p.into())) {
            return Err(NotChanged::NoSuchKey);
        }
        match self.to {
            To::Depth(DepthChange::To(depth)) => {
                if !limits.contains(depth) {
                    return Err(NotChanged::Depth);
                }
                tenths(depth)?;
            }
            To::Depth(DepthChange::Distances(new)) => {
                if !new.fit() {
                    return Err(NotChanged::Steps);
                }
                for distance in [new.press, new.release].into_iter().flatten() {
                    tenths(distance)?;
                }
            }
            To::Depth(DepthChange::Rapid(_) | DepthChange::Original)
            | To::Job(JobChange::Off | JobChange::Use(KeyJob::Stays { repeats: false })) => {}
            To::Job(JobChange::Use(KeyJob::LastWins { with } | KeyJob::OneOf { with, .. })) => {
                let with = place(with)?;
                // The rest of this program has no number for a partner beyond.
                if !board.has(with.into()) || with >= 128 || self.places().any(|p| p >= 128) {
                    return Err(NotChanged::NoSuchKey);
                }
                if self.places().any(|p| p == with) {
                    return Err(NotChanged::ReadOnly(SAME));
                }
            }
            To::Job(JobChange::Use(KeyJob::ByDepth(job))) => {
                job.can_be().map_err(|_| NotChanged::NotPossible)?;
                Several::of(job).ok_or(NotChanged::Depth)?;
                let inside = |depth| limits.contains(depth);
                if !job
                    .points
                    .is_some_and(|p| inside(p.first) && inside(p.second))
                {
                    return Err(NotChanged::Depth);
                }
            }
            To::Depth(DepthChange::Bottom(_) | DepthChange::LetGo(_) | DepthChange::Top(_))
            | To::Job(JobChange::Use(
                KeyJob::None
                | KeyJob::Other
                | KeyJob::TapHold { .. }
                | KeyJob::Stays { repeats: true },
            )) => return Err(NotChanged::NotPossible),
        }
        if self.places().all(|p| old.key(p).can_be_set(false)) {
            Ok(())
        } else {
            Err(NotChanged::NoWayBack)
        }
    }

    /// What is written to a keyboard with the profile `now`.
    pub(super) fn plan(
        self,
        ids: (u16, u16),
        now: &Profile,
        backup: &KeyBackup,
        reading: &KeyReading,
    ) -> Result<Asked, NotChanged> {
        if Some(backup.layout()) != reading.layout {
            return Err(NotChanged::OtherDevice);
        }
        self.check(ids, backup)?;
        let old = Profile::stored(backup.stored()).ok_or(NotChanged::NoWayBack)?;
        let back = self.to == To::Depth(DepthChange::Original);
        let open = |p: u8| {
            let mut offers = reading.offers.iter();
            let offer = offers.find(|o| o.position == p.into());
            offer.is_some_and(|o| o.read_only.is_none())
        };
        if !back && !self.places().all(open) {
            return Err(NotChanged::ReadOnly(NOT_THIS));
        }
        let mut asked = now.clone();
        for place in self.places() {
            match self.to {
                To::Depth(change) => {
                    let key = now.key(place);
                    if key.has_job() && !key.stays() {
                        return Err(NotChanged::ReadOnly(BY_DEPTH));
                    }
                    let to = reacting(now, place, change, old.key(place))?;
                    asked.set_key(place, key.reacting_as(to));
                }
                To::Job(change) => job(&mut asked, place, change, reading)?,
            }
        }
        let asked = plan(&asked, now);
        if asked.left_out.is_empty() {
            Ok(asked)
        } else {
            Err(NotChanged::NotPossible)
        }
    }
}

/// How the key at `place` reacts after `change`. It gets numbers of its own, also those that it had from all keys, so that a later
/// change of all does not reach it.
fn reacting(
    now: &Profile,
    place: u8,
    change: DepthChange,
    original: Slot,
) -> Result<Slot, NotChanged> {
    let [mode, depth, press, release] = now.reacts(place);
    let count = |n: u8| RapidMove {
        count: n.into(),
        per_mm: 10,
    };
    let moves = RapidMoves {
        press: count(press),
        release: count(release),
    };
    let new = match change {
        DepthChange::To(new) => [mode, tenths(new)?, press, release],
        DepthChange::Rapid(true) if !moves.are_known() => return Err(NotChanged::Steps),
        DepthChange::Rapid(on) => [if on { 2 } else { 1 }, depth, press, release],
        DepthChange::Distances(_) if !moves.can_change() => return Err(NotChanged::NoWayBack),
        DepthChange::Distances(RapidDistances {
            press: down,
            release: up,
        }) => {
            let or = |new: Option<PressDepth>, old| new.map_or(Ok(old), tenths);
            [mode, depth, or(down, press)?, or(up, release)?]
        }
        DepthChange::Original => return Ok(original),
        DepthChange::Bottom(_) | DepthChange::LetGo(_) | DepthChange::Top(_) => {
            return Err(NotChanged::NotPossible);
        }
    };
    let new = Slot::new(new);
    // What all keys have can be a little more than one key can be set to.
    let fits = new.can_be_set(false);
    fits.then_some(new).ok_or(NotChanged::NotPossible)
}

/// Gives the key at `place` a second job in `asked`, or takes it off.
fn job(
    asked: &mut Profile,
    place: u8,
    change: JobChange,
    reading: &KeyReading,
) -> Result<(), NotChanged> {
    let types = |place: u8| match reading.map.action(place.into()) {
        Some(KeyAction::Key(_)) => Ok(()),
        _ => Err(NotChanged::ReadOnly(NO_KEY)),
    };
    let free = |asked: &Profile, place: u8, why| {
        let key = asked.key(place);
        if key.has_job() || !asked.pairs_with(place).is_empty() {
            return Err(NotChanged::ReadOnly(why));
        }
        types(place)
    };
    match change {
        JobChange::Use(KeyJob::Stays { .. }) => {
            free(asked, place, TAKEN)?;
            asked.set_key(place, asked.key(place).staying(true));
        }
        JobChange::Use(job @ (KeyJob::LastWins { with } | KeyJob::OneOf { with, .. })) => {
            let with = u8::try_from(with.0).map_err(|_| NotChanged::NoSuchKey)?;
            let is = asked.only_pair(place).filter(|p| p.with == with);
            let pairs = asked.pairs();
            // The same two keys in another way: the pair stays where it is.
            let is = is.filter(|p| p.job() != KeyJob::Other);
            let (number, new) = if let Some(is) = is {
                types(place)?;
                types(with)?;
                let old = pairs.get(usize::from(is.number)).copied();
                let [one, other, _] = old.ok_or(NotChanged::NoSuchKey)?;
                let kind = is.kind_for(job).ok_or(NotChanged::NotPossible)?;
                (is.number, [one, other, kind])
            } else {
                free(asked, place, TAKEN)?;
                free(asked, with, OTHER_TAKEN)?;
                let mut empty = (0..u8::MAX).zip(&pairs).filter(|(_, p)| **p == [0; 3]);
                let number = empty.next().ok_or(NotChanged::ReadOnly(NO_ROOM))?.0;
                let keys = asked.at(place).zip(asked.at(with)).zip(kind(job, true));
                let new = keys.and_then(|((one, other), kind)| pair(one, other, kind));
                (number, new.ok_or(NotChanged::NoSuchKey)?)
            };
            asked.set_pair(number, new);
        }
        JobChange::Use(KeyJob::ByDepth(job)) => {
            let several = Several::of(job).ok_or(NotChanged::NotPossible)?;
            let number = match asked.several_of(place) {
                // One that we could not put back stays as it is.
                Some((_, old)) if !old.can_be_written() || !asked.pairs_with(place).is_empty() => {
                    return Err(NotChanged::ReadOnly(BY_DEPTH));
                }
                Some((number, _)) if asked.is_the_only_one(place, number) => Some(number),
                Some(_) => asked.free_several(),
                None => {
                    free(asked, place, TAKEN)?;
                    asked.free_several()
                }
            };
            let number = number.ok_or(NotChanged::ReadOnly(NO_PLACE))?;
            asked.set_several(number, several);
            asked.set_key(place, asked.key(place).doing(number));
        }
        JobChange::Use(KeyJob::None | KeyJob::Other | KeyJob::TapHold { .. }) => {
            return Err(NotChanged::NotPossible);
        }
        JobChange::Off => {
            let (key, pairs) = (asked.key(place), asked.pairs_with(place));
            match pairs.as_slice() {
                [] if !key.has_job() => {}
                [] if key.stays() => asked.set_key(place, key.staying(false)),
                // Its bytes stay where they are; without a key that has them they do nothing.
                [] if let Some((_, old)) = asked.several_of(place)
                    && old.can_be_written() =>
                {
                    asked.set_key(place, key.staying(false));
                }
                [pair] if !key.has_job() && pair.job() != KeyJob::Other => {
                    asked.set_pair(pair.number, [0; 3]);
                }
                _ => return Err(NotChanged::ReadOnly(BY_DEPTH)),
            }
        }
    }
    Ok(())
}

/// How to get from the profile `now` to `to`, but for its name, which stays as it is. A pair or a job goes before another comes, so
/// that a key never has two.
pub(super) fn plan(to: &Profile, now: &Profile) -> Asked {
    let mut asked = now.clone();
    let (mut off, mut on) = (Vec::new(), Vec::new());
    let profile = now.head.profile;
    if to.all() != now.all() && to.all().can_be_set(true) {
        asked.set_all(now.all().reacting_as(to.all()));
        on.push(Hall::Set(profile, None, Slot::new(to.all().fields())));
    }
    for place in now.places() {
        let (then, is) = (to.key(place), now.key(place));
        let Some(at) = now.at(place) else { continue };
        let mut new = is;
        if is.reacting_as(then) != is && then.can_be_set(false) {
            new = is.reacting_as(then);
            let slot = Slot::new(then.fields());
            on.push(Hall::Set(profile, Some(at), slot));
        }
        if then.job() != is.job() && (then.stays() || !then.has_job()) {
            new = new.staying(then.stays());
            let write = Hall::Stays(profile, at, then.stays());
            let list = if then.stays() { &mut on } else { &mut off };
            list.push(write);
        }
        if let Some((number, bytes)) = to.several_of(place)
            && now.several_of(place) != Some((number, bytes))
            && bytes.can_be_written()
        {
            new = new.doing(number);
            asked.set_several(number, bytes);
            on.push(Hall::Several(profile, at, number, bytes));
        }
        asked.set_key(place, new);
    }
    let pairs = to.pairs().into_iter().zip(now.pairs());
    for (number, (then, is)) in (0..u8::MAX).zip(pairs) {
        if then == is {
            continue;
        }
        let (one, other) = super::profile::keys_of(then);
        if pair(one, other, then[2]) != Some(then) {
            continue;
        }
        asked.set_pair(number, then);
        let write = Hall::Pair(profile, number, then);
        let list = if then[2] == 0 { &mut off } else { &mut on };
        list.push(write);
    }
    let left_out = to.differing(&asked).unwrap_or_default();
    off.append(&mut on);
    Asked {
        profile: asked,
        writes: off,
        left_out,
    }
}

/// Adds to a plan for the keys what goes back of how they react.
pub(in crate::input) fn add_to(plan: &mut RestorePlan, copy: &[u8], now: &[u8]) {
    if super::fine::has_slots(copy) {
        return super::fine::add_to(plan, copy, now);
    }
    let Some((old, now)) = Profile::stored(copy).zip(Profile::stored(now)) else {
        return;
    };
    let back = self::plan(&old, &now);
    let after = back.profile.all_depths();
    let differ = after.into_iter().zip(now.all_depths());
    plan.depths = differ.filter(|(a, b)| a != b).map(|(a, _)| a).collect();
    plan.left_out.extend(back.left_out);
}
