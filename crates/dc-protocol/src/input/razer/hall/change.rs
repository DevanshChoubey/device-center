//! What is written for a change, and to get back to a copy.

use dc_core::input_keys::{
    DepthChange, JobChange, KeyAction, KeyJob, KeyPosition, PressDepth, RapidDistances,
};

use super::values::{FARTHEST, Key, Values, limits, pair_can_be_set};
use super::{Ask, Form, Hall, MANY, TENTH, assigned};
use crate::input::keys::{KeyBackup, KeyReading, Layout, NotChanged, RestorePlan};

const TENTHS: &str = "this keyboard is set in steps of 0.1 mm";
const NONE_HAS_IT: &str = "no key has rapid trigger, and this keyboard has another switch for all keys that it does not tell";
const LAST: &str =
    "one key must keep rapid trigger: without any, it could not be turned on again from here";
const TAKEN: &str = "this keyboard has room for one pair; take that off first";
const SAME: &str = "a key cannot be a pair with itself";
const NO_KEY: &str = "this key does not type a key now, and it is not known how it works in a pair";
const NOT_THIS: &str = "this key is not changed from here";
/// The least between where a key counts as pressed and where it is let go: `minBreak` of the maker's app.
pub(super) const LEAST_GAP: u16 = 256;

/// What is to be another way, and of which keys.
#[derive(Debug, Clone)]
pub(in crate::input) struct Change {
    keys: Vec<u8>,
    to: To,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum To {
    Depth(DepthChange),
    Job(JobChange),
}

/// How the keys should react, and how to get there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Asked {
    pub(super) values: Values,
    pub(super) writes: Vec<Ask>,
    /// What stays as it is, because it cannot be written.
    pub(super) left_out: Vec<KeyPosition>,
}

fn number(KeyPosition(position): KeyPosition) -> Result<u8, NotChanged> {
    u8::try_from(position).map_err(|_| NotChanged::NoSuchKey)
}

/// A distance in the unit of the keyboard.
fn units(PressDepth(hundredths): PressDepth) -> Result<u16, NotChanged> {
    if !hundredths.is_multiple_of(10) {
        return Err(NotChanged::ReadOnly(TENTHS));
    }
    let units = (hundredths / 10).checked_mul(TENTH);
    units.ok_or(NotChanged::Depth)
}

impl Change {
    pub(in crate::input) fn depths(
        positions: &[KeyPosition],
        change: DepthChange,
    ) -> Result<Self, NotChanged> {
        let keys: Result<Vec<u8>, _> = positions.iter().map(|p| number(*p)).collect();
        let keys = keys?;
        if keys.is_empty() {
            return Err(NotChanged::NoSuchKey);
        }
        Ok(Self {
            keys,
            to: To::Depth(change),
        })
    }

    pub(in crate::input) fn job(
        position: KeyPosition,
        change: JobChange,
    ) -> Result<Self, NotChanged> {
        Ok(Self {
            keys: vec![number(position)?],
            to: To::Job(change),
        })
    }

    /// Whether it is about no more than how deep a key must go.
    fn is_a_depth(&self) -> bool {
        matches!(
            self.to,
            To::Depth(DepthChange::To(_) | DepthChange::Original)
        )
    }

    /// What can be said before the keyboard is asked anything.
    pub(super) fn check(&self, hall: &Hall, backup: &KeyBackup) -> Result<(), NotChanged> {
        if hall.form == Form::Assigned && !self.is_a_depth() {
            return Err(NotChanged::NotPossible);
        }
        let old = Values::stored(hall.form, backup.stored()).ok_or(NotChanged::NoWayBack)?;
        for key in &self.keys {
            let pair = old.pair;
            let old = old.key(*key).ok_or(NotChanged::NoSuchKey)?;
            let back = match self.to {
                To::Depth(DepthChange::To(_)) => old.depth_can_be_set(),
                To::Depth(DepthChange::Rapid(_) | DepthChange::Distances(_)) => {
                    old.rapid_can_be_set()
                }
                To::Depth(DepthChange::Original) => true,
                To::Depth(DepthChange::Bottom(_) | DepthChange::LetGo(_) | DepthChange::Top(_)) => {
                    return Err(NotChanged::NotPossible);
                }
                To::Job(_) => pair_can_be_set(pair),
            };
            if !back {
                return Err(NotChanged::NoWayBack);
            }
        }
        match self.to {
            To::Depth(DepthChange::To(depth)) => {
                if !limits(hall).contains(depth) {
                    return Err(NotChanged::Depth);
                }
                units(depth).map(|_| ())
            }
            To::Depth(DepthChange::Distances(new)) => {
                let too_far = |d: &PressDepth| *d > FARTHEST;
                if !new.fit() || [new.press, new.release].iter().flatten().any(too_far) {
                    return Err(NotChanged::Steps);
                }
                let mut all = [new.press, new.release].into_iter().flatten();
                all.try_for_each(|d| units(d).map(|_| ()))
            }
            To::Depth(DepthChange::Rapid(_) | DepthChange::Original) | To::Job(JobChange::Off) => {
                Ok(())
            }
            To::Job(JobChange::Use(KeyJob::LastWins { with })) => {
                let with = number(with)?;
                if self.keys.contains(&with) {
                    return Err(NotChanged::ReadOnly(SAME));
                }
                old.key(with).map(|_| ()).ok_or(NotChanged::NoSuchKey)
            }
            To::Depth(DepthChange::Bottom(_) | DepthChange::LetGo(_) | DepthChange::Top(_))
            | To::Job(JobChange::Use(
                KeyJob::None
                | KeyJob::ByDepth(_)
                | KeyJob::Other
                | KeyJob::OneOf { .. }
                | KeyJob::TapHold { .. }
                | KeyJob::Stays { .. },
            )) => Err(NotChanged::NotPossible),
        }
    }

    /// What is written to a keyboard whose keys react as in `now`.
    pub(super) fn plan(
        &self,
        hall: &Hall,
        now: &Values,
        backup: &KeyBackup,
        reading: &KeyReading,
    ) -> Result<Asked, NotChanged> {
        if Some(backup.layout()) != reading.layout {
            return Err(NotChanged::OtherDevice);
        }
        self.check(hall, backup)?;
        let old = Values::stored(hall.form, backup.stored()).ok_or(NotChanged::NoWayBack)?;
        let back = self.to == To::Depth(DepthChange::Original);
        let open = |key: &u8| {
            let mut offers = reading.offers.iter();
            let offer = offers.find(|o| o.position == (*key).into());
            offer.is_some_and(|o| o.read_only.is_none())
        };
        if !back && !self.keys.iter().all(open) {
            return Err(NotChanged::ReadOnly(NOT_THIS));
        }
        let mut asked = now.clone();
        for key in &self.keys {
            match self.to {
                To::Depth(change) => {
                    let is = now.key(*key).ok_or(NotChanged::NoSuchKey)?;
                    let original = old.key(*key).ok_or(NotChanged::NoSuchKey)?;
                    asked.set(reacting(is, change, original)?);
                }
                To::Job(change) => asked.pair = pair(now, *key, change, reading)?,
            }
        }
        let had = now.keys.iter().any(|k| k.rapid);
        let has = asked.keys.iter().any(|k| k.rapid);
        match (had, has) {
            (false, true) => return Err(NotChanged::ReadOnly(NONE_HAS_IT)),
            (true, false) => return Err(NotChanged::ReadOnly(LAST)),
            (true, true) | (false, false) => {}
        }
        let asked = plan(&asked, now);
        if asked.left_out.is_empty() {
            Ok(asked)
        } else {
            Err(NotChanged::NoWayBack)
        }
    }
}

/// How the key `is` reacts after `change`.
pub(super) fn reacting(is: Key, change: DepthChange, original: Key) -> Result<Key, NotChanged> {
    let mut new = is;
    match change {
        DepthChange::To(depth) if is.form == Form::Assigned => {
            (new.press, new.release) = assigned::deep(is, depth)?;
        }
        DepthChange::To(depth) => {
            // It is let go as far above as before, but never above the half of its new way: at 0 the least noise of the sensor would keep it down.
            // The source has no more on this than the least distance.
            new.press = units(depth)?;
            let gap = is.press.saturating_sub(is.release);
            let gap = gap.min(new.press / 2).max(LEAST_GAP);
            new.release = new.press.saturating_sub(gap);
        }
        DepthChange::Rapid(on) => new.rapid = on,
        DepthChange::Distances(RapidDistances { press, release }) => {
            if let Some(down) = press {
                new.down = units(down)?;
            }
            if let Some(up) = release {
                new.up = units(up)?;
            }
        }
        DepthChange::Original => {
            return Ok(Key {
                does: is.does,
                ..original
            });
        }
        DepthChange::Bottom(_) | DepthChange::LetGo(_) | DepthChange::Top(_) => {
            return Err(NotChanged::NotPossible);
        }
    }
    let kept = match change {
        DepthChange::To(_) => is.depth_can_be_set(),
        DepthChange::Rapid(_) | DepthChange::Distances(_) => is.rapid_can_be_set(),
        DepthChange::Original => true,
        DepthChange::Bottom(_) | DepthChange::LetGo(_) | DepthChange::Top(_) => false,
    };
    kept.then_some(new).ok_or(NotChanged::NoWayBack)
}

/// The pair after `change` of the key `key`.
fn pair(
    now: &Values,
    key: u8,
    change: JobChange,
    reading: &KeyReading,
) -> Result<[u8; 3], NotChanged> {
    match change {
        JobChange::Off if now.other_of(key).is_some() => Ok([0; 3]),
        JobChange::Off => Ok(now.pair),
        JobChange::Use(KeyJob::LastWins { with }) => {
            let with = number(with)?;
            if now.pair[0] != 0 {
                return Err(NotChanged::ReadOnly(TAKEN));
            }
            let types = |key: u8| {
                let action = reading.map.action(key.into());
                matches!(action, Some(KeyAction::Key(_)))
            };
            if !types(key) || !types(with) {
                return Err(NotChanged::ReadOnly(NO_KEY));
            }
            Ok([1, key, with])
        }
        JobChange::Use(
            KeyJob::None
            | KeyJob::ByDepth(_)
            | KeyJob::Other
            | KeyJob::OneOf { .. }
            | KeyJob::TapHold { .. }
            | KeyJob::Stays { .. },
        ) => Err(NotChanged::NotPossible),
    }
}

/// How to get from `now` to `to`, as far as it can be written.
pub(super) fn plan(to: &Values, now: &Values) -> Asked {
    let mut asked = now.clone();
    let (mut depths, mut on, mut off) = (Vec::new(), Vec::new(), Vec::new());
    // Rapid trigger is not turned on where no key has it, and the last one keeps it.
    let had = now.keys.iter().any(|k| k.rapid);
    let mut keeps = now.keys.iter().filter(|k| k.rapid).map(|k| k.number);
    let keeps = keeps.next().filter(|_| !to.keys.iter().any(|k| k.rapid));
    for is in &now.keys {
        let Some(then) = to.key(is.number) else {
            continue;
        };
        let mut new = *is;
        let settable = then.depth_can_be_set() && assigned::does_stay(is);
        if (then.release, then.press) != (is.release, is.press) && settable {
            (new.release, new.press) = (then.release, then.press);
            depths.push(new);
        }
        let mut rapid = then;
        if !had || keeps == Some(is.number) {
            rapid.rapid = is.rapid;
        }
        let of = |k: &Key| (k.rapid, k.up, k.down);
        if of(&rapid) != of(is) && rapid.rapid_can_be_set() {
            new.take_rapid(rapid);
            if new.rapid { &mut on } else { &mut off }.push(new);
        }
        asked.set(new);
    }
    let mut writes: Vec<Ask> = Vec::new();
    let (one_by_one, many): (Vec<Key>, Vec<Key>) =
        depths.iter().partition(|k| k.form == Form::Assigned);
    let assigned = one_by_one
        .iter()
        .filter_map(|k| Some(Ask::SetAssigned(*k, k.does?)));
    writes.extend(assigned);
    writes.extend(many.chunks(MANY).map(|k| Ask::SetDepths(k.to_vec())));
    on.append(&mut off);
    writes.extend(on.chunks(MANY).map(|k| Ask::SetRapids(k.to_vec())));
    if to.pair != now.pair && pair_can_be_set(to.pair) {
        asked.pair = to.pair;
        writes.push(Ask::SetPair(to.pair));
    }
    Asked {
        left_out: to.differing(&asked),
        values: asked,
        writes,
    }
}

/// Adds to a plan for the keys what goes back of how they react.
pub(in crate::input) fn add_to(plan: &mut RestorePlan, layout: Layout, copy: &[u8], now: &[u8]) {
    let hall = if let Layout::Razer(product) = layout {
        super::of(product)
    } else {
        None
    };
    let read = |copy| Values::stored(hall?.form, copy);
    let Some((old, now)) = read(copy).zip(read(now)) else {
        return;
    };
    let back = self::plan(&old, &now);
    let differ = back.values.depths().into_iter().zip(now.depths());
    plan.depths = differ.filter(|(a, b)| a != b).map(|(a, _)| a).collect();
    plan.left_out.extend(back.left_out);
}
