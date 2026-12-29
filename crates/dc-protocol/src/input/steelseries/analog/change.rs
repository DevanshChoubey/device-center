//! What is written for a change, and to get back to a copy.

use dc_core::input_keys::{
    DeeperChange, DeeperKeys, DepthChange, KeyChange, KeyPosition, PressDepth, RapidDistances,
};

use super::super::buttons;
use super::values::{
    self, BOTTOM, Key, LIMITS, LONGEST, STEPS, Values, can_change, has_sensor, may_write,
};
use super::{Analog, LAYER, MANY, MANY_KEYS, SECOND};
use crate::input::keys::{KeyBackup, NotChanged, RawKey, RestorePlan};
use crate::input::razer::buttons::{add, differing, put};

const TENTHS: &str = "this keyboard is set in steps of 0.1 mm";
const FN: &str = "the Fn key always stays the Fn key";
const NO_DEPTH: &str = "how deep this key must go is not changed from here";
const OTHER_MODE: &str = "this key reacts in a way that is not known here, so that is not changed";
const NO_SECOND: &str =
    "this keyboard did not answer about a second press and a guard, so nothing of that is changed";
const NOT_BELOW: &str = "a second press starts further down than the first one";
const SECOND_IN_THE_WAY: &str =
    "a second press of this key starts there or above; let that start further down first";
const ONE_MOVE: &str = "this keyboard has one distance for both ways";

/// One report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Write {
    Keys(Vec<RawKey>),
    Depths(Vec<Key>),
    Modes(Vec<Key>),
    Moves(Vec<Key>),
    /// Where the second press of these starts.
    Seconds(Vec<Key>),
    Guards(Vec<Key>),
    Bys(Vec<Key>),
    /// How long a guard lasts, in milliseconds.
    Lasts(u32),
}

impl Write {
    /// Whether it is about the second press or the guard.
    pub(super) fn is_deeper(&self) -> bool {
        match self {
            Self::Keys(keys) => keys.iter().any(|k| k.layer == SECOND),
            Self::Depths(_) | Self::Modes(_) | Self::Moves(_) => false,
            Self::Seconds(_) | Self::Guards(_) | Self::Bys(_) | Self::Lasts(_) => true,
        }
    }

    /// Whether each of these keys may get what it is to get.
    pub(super) fn is_allowed(&self) -> bool {
        match self {
            Self::Keys(keys) => keys.iter().all(may_get),
            Self::Depths(keys) => keys.iter().all(|k| k.depth_can_be_set()),
            Self::Modes(keys) => keys.iter().all(|k| k.mode_can_be_set()),
            Self::Moves(keys) => keys.iter().all(|k| k.moves_can_be_set()),
            Self::Seconds(keys) => keys.iter().all(|k| k.second_can_be_set()),
            Self::Guards(keys) => keys.iter().all(|k| k.guard_can_be_set()),
            Self::Bys(keys) => keys.iter().all(|k| k.by_can_be_set()),
            Self::Lasts(time) => (1..=LONGEST).contains(time),
        }
    }
}

/// Whether the key may do this, in its layer: one with a second press has a sensor.
fn may_get(key: &RawKey) -> bool {
    let in_layer = key.layer == LAYER || (key.layer == SECOND && has_sensor(key.position));
    in_layer && can_change(key.position) && may_write(key.block)
}

/// How the keyboard should be, and how to get there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Asked {
    pub(super) values: Values,
    pub(super) writes: Vec<Write>,
}

/// What is to be another way, and of which keys.
#[derive(Debug, Clone)]
pub(in crate::input) struct Change {
    /// [`SECOND`] when it is about what the second press does.
    layer: u8,
    keys: Vec<u8>,
    to: To,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum To {
    Does(KeyChange),
    Depth(DepthChange),
    Deeper(DeeperChange),
}

fn number(KeyPosition(position): KeyPosition) -> Result<u8, NotChanged> {
    u8::try_from(position).map_err(|_| NotChanged::NoSuchKey)
}

/// A distance in tenths of a millimetre.
fn tenths(PressDepth(hundredths): PressDepth) -> Result<u8, NotChanged> {
    if !hundredths.is_multiple_of(10) {
        return Err(NotChanged::ReadOnly(TENTHS));
    }
    u8::try_from(hundredths / 10).map_err(|_| NotChanged::Steps)
}

/// The places of the maker's app for a depth.
fn step(depth: PressDepth) -> Result<(u8, u8), NotChanged> {
    if !LIMITS.contains(depth) {
        return Err(NotChanged::Depth);
    }
    let at = usize::from(tenths(depth)?).checked_sub(1);
    let step = at.and_then(|at| STEPS.get(at)).copied();
    step.ok_or(NotChanged::Depth)
}

/// The one distance for both ways.
fn one_move(RapidDistances { press, release }: RapidDistances) -> Result<u8, NotChanged> {
    let new = match (press, release) {
        (Some(a), Some(b)) if a != b => return Err(NotChanged::ReadOnly(ONE_MOVE)),
        (Some(one), _) | (None, Some(one)) => one,
        (None, None) => return Err(NotChanged::Steps),
    };
    if !RapidDistances::both(new).fit() {
        return Err(NotChanged::Steps);
    }
    tenths(new)
}

impl Change {
    pub(in crate::input) fn key(
        position: KeyPosition,
        change: KeyChange,
    ) -> Result<Self, NotChanged> {
        let (layer, key) = position.of_layer();
        if ![LAYER, SECOND].contains(&layer) {
            return Err(NotChanged::NoSuchKey);
        }
        Ok(Self {
            layer,
            keys: vec![key],
            to: To::Does(change),
        })
    }

    pub(in crate::input) fn deeper(
        position: KeyPosition,
        change: DeeperChange,
    ) -> Result<Self, NotChanged> {
        Ok(Self {
            layer: LAYER,
            keys: vec![number(position)?],
            to: To::Deeper(change),
        })
    }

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
            layer: LAYER,
            keys,
            to: To::Depth(change),
        })
    }

    /// What can be said before the keyboard is asked anything.
    pub(super) fn check(&self, analog: &Analog, backup: &KeyBackup) -> Result<(), NotChanged> {
        let old = Values::of_backup(backup).ok_or(NotChanged::BadBackup)?;
        for key in &self.keys {
            if !values::numbers(analog).contains(key) {
                return Err(NotChanged::NoSuchKey);
            }
            if !can_change(*key) {
                return Err(NotChanged::ReadOnly(FN));
            }
            match self.to {
                To::Does(change) => {
                    let original = backup.block_in(self.layer, *key);
                    let original = original.ok_or(if self.layer == SECOND {
                        NotChanged::ReadOnly(NO_SECOND)
                    } else {
                        NotChanged::BadBackup
                    })?;
                    if !may_write(original) {
                        return Err(NotChanged::NoWayBack);
                    }
                    if change != KeyChange::Original && encode(change).is_none() {
                        return Err(NotChanged::NotPossible);
                    }
                }
                To::Depth(change) => {
                    if !has_sensor(*key) {
                        return Err(NotChanged::ReadOnly(NO_DEPTH));
                    }
                    let old = old.key(*key).ok_or(NotChanged::BadBackup)?;
                    // Whether the original can go back.
                    reacting(old, change, old)?;
                }
                To::Deeper(change) => {
                    if !has_sensor(*key) {
                        return Err(NotChanged::ReadOnly(NO_DEPTH));
                    }
                    let lasts = old.lasts.ok_or(NotChanged::ReadOnly(NO_SECOND))?;
                    let old = old.key(*key).ok_or(NotChanged::BadBackup)?;
                    deeper(old, change)?;
                    let back = match change {
                        DeeperChange::Second(_) => old.second_can_be_set(),
                        DeeperChange::Guard(_) => old.guard_can_be_set(),
                        DeeperChange::By(_) => old.by_can_be_set(),
                        DeeperChange::Lasts(_) => (1..=LONGEST).contains(&lasts),
                    };
                    if !back {
                        return Err(NotChanged::NoWayBack);
                    }
                }
            }
        }
        Ok(())
    }

    /// How the keyboard should be, from how it is `now`.
    pub(super) fn asked(&self, now: &Values, backup: &KeyBackup) -> Result<Asked, NotChanged> {
        let old = Values::of_backup(backup).ok_or(NotChanged::BadBackup)?;
        // Of what only one of the two says nothing is changed.
        let old = old.as_far_as(now);
        let mut asked = now.clone();
        for key in &self.keys {
            match self.to {
                To::Does(change) => {
                    let block = if change == KeyChange::Original {
                        backup.block_in(self.layer, *key)
                    } else {
                        encode(change)
                    };
                    if self.layer == SECOND && now.lasts.is_none() {
                        return Err(NotChanged::ReadOnly(NO_SECOND));
                    }
                    let new = RawKey {
                        layer: self.layer,
                        position: *key,
                        block: block.ok_or(NotChanged::NotPossible)?,
                    };
                    put(&mut asked.blocks, new);
                }
                To::Depth(change) => {
                    let is = now.key(*key).ok_or(NotChanged::NoSuchKey)?;
                    let original = old.key(*key).ok_or(NotChanged::BadBackup)?;
                    let new = reacting(is, change, original)?;
                    if !new.is_in_order() && (new.press, new.second) != (is.press, is.second) {
                        return Err(NotChanged::ReadOnly(SECOND_IN_THE_WAY));
                    }
                    asked.set(new);
                }
                To::Deeper(change) => {
                    if now.lasts.is_none() {
                        return Err(NotChanged::ReadOnly(NO_SECOND));
                    }
                    let is = now.key(*key).ok_or(NotChanged::NoSuchKey)?;
                    let new = deeper(is, change)?;
                    if new.second != is.second && !new.is_in_order() {
                        return Err(NotChanged::ReadOnly(NOT_BELOW));
                    }
                    asked.set(new);
                    if let DeeperChange::Lasts(time) = change {
                        asked.lasts = Some(time);
                    }
                }
            }
        }
        let writes = writes(&asked, now);
        // What a key has now is overwritten only when it could be written, too.
        let blocks = differing(&asked.blocks, &now.blocks);
        let overwritten = |new: &RawKey| {
            let mut now = now.blocks.iter();
            now.find(|k| (k.layer, k.position) == (new.layer, new.position))
        };
        let known = blocks
            .iter()
            .all(|k| overwritten(k).is_some_and(|k| may_write(k.block)));
        if known && writes.iter().all(Write::is_allowed) {
            Ok(Asked {
                values: asked,
                writes,
            })
        } else {
            Err(NotChanged::NoWayBack)
        }
    }
}

/// The bytes for `change`; `None` when a key here cannot do it.
fn encode(change: KeyChange) -> Option<crate::input::razer::buttons::Block> {
    match change {
        // The same bytes as for a button of the maker's mice.
        KeyChange::Off | KeyChange::Key(_) | KeyChange::Media(_) => buttons::encode(change),
        KeyChange::Mouse(_) | KeyChange::Function(_) | KeyChange::Original => None,
    }
}

/// How the key `is` reacts after `change`.
fn reacting(is: Key, change: DepthChange, original: Key) -> Result<Key, NotChanged> {
    let mut new = is;
    let back = match change {
        DepthChange::To(depth) => {
            (new.press, new.release) = step(depth)?;
            original.depth_can_be_set()
        }
        DepthChange::Rapid(on) => {
            if !is.mode_can_be_set() {
                return Err(NotChanged::ReadOnly(OTHER_MODE));
            }
            new.set_rapid(on);
            original.mode_can_be_set() && is.moves_can_be_set()
        }
        DepthChange::Distances(distances) => {
            new.moves = one_move(distances)?;
            original.moves_can_be_set()
        }
        DepthChange::Original => return Ok(original),
        DepthChange::Bottom(_) | DepthChange::LetGo(_) | DepthChange::Top(_) => {
            return Err(NotChanged::NotPossible);
        }
    };
    back.then_some(new).ok_or(NotChanged::NoWayBack)
}

/// What the key has of its second press and its guard after `change`. The time for a guard is not of a key.
fn deeper(is: Key, change: DeeperChange) -> Result<Key, NotChanged> {
    let mut new = is;
    match change {
        DeeperChange::Second(None) => new.second = BOTTOM,
        DeeperChange::Second(Some(depth)) => new.second = step(depth)?,
        DeeperChange::Guard(on) => new.guarded = u8::from(on),
        DeeperChange::By(depth) if DeeperKeys::BY.contains(depth) => new.by = tenths(depth)?,
        DeeperChange::By(_) => return Err(NotChanged::Depth),
        DeeperChange::Lasts(time) if DeeperKeys::LASTS.contains(&time) => {}
        DeeperChange::Lasts(_) => return Err(NotChanged::NotPossible),
    }
    Ok(new)
}

/// The reports that make `now` into `to`. The mode goes last: a key gets rapid trigger once its distance is there. A second press goes to the
/// bottom before the first one moves, and to its place after that, because the keyboard ignores one that is not below the first; a guard gets how
/// deep and how long before it is on.
fn writes(to: &Values, now: &Values) -> Vec<Write> {
    let keys = differing(&to.blocks, &now.blocks);
    let differ = |same: fn(&Key, &Key) -> bool| -> Vec<Key> {
        let both = |k: &&Key| now.key(k.number).is_some_and(|n| !same(k, &n));
        to.keys.iter().filter(both).copied().collect()
    };
    let depths = differ(|a, b| (a.press, a.release) == (b.press, b.release));
    let moves = differ(|a, b| a.moves == b.moves);
    let rapid = differ(|a, b| a.mode == b.mode);
    let mut all = Vec::new();
    let (first, second): (Vec<RawKey>, Vec<RawKey>) = keys.iter().partition(|k| k.layer == LAYER);
    for keys in [first, second] {
        all.extend(keys.chunks(MANY_KEYS).map(|k| Write::Keys(k.to_vec())));
    }
    let seconds = differ(|a, b| a.second == b.second);
    let moves_too = |k: &&Key| depths.iter().any(|d| d.number == k.number);
    let away: Vec<Key> = (seconds.iter().filter(moves_too))
        .map(|k| Key {
            second: BOTTOM,
            ..*k
        })
        .collect();
    let bys = differ(|a, b| a.by == b.by);
    let guards = differ(|a, b| a.guarded == b.guarded);
    all.extend(away.chunks(MANY).map(|k| Write::Seconds(k.to_vec())));
    all.extend(depths.chunks(MANY).map(|k| Write::Depths(k.to_vec())));
    all.extend(moves.chunks(MANY).map(|k| Write::Moves(k.to_vec())));
    all.extend(rapid.chunks(MANY).map(|k| Write::Modes(k.to_vec())));
    all.extend(seconds.chunks(MANY).map(|k| Write::Seconds(k.to_vec())));
    all.extend(bys.chunks(MANY).map(|k| Write::Bys(k.to_vec())));
    all.extend(to.lasts.filter(|_| to.lasts != now.lasts).map(Write::Lasts));
    all.extend(guards.chunks(MANY).map(|k| Write::Guards(k.to_vec())));
    all
}

/// How to get back to `old`, as far as it can be written; what cannot is told by the comparison afterwards.
pub(super) fn back(old: &Values, now: &Values) -> Asked {
    let old = old.as_far_as(now);
    let mut can = old.clone();
    can.blocks.retain(may_get);
    let mut reports = writes(&can, now);
    for report in &mut reports {
        match report {
            Write::Keys(_) | Write::Lasts(_) => {}
            Write::Seconds(keys) => keys.retain(|k| k.second_can_be_set()),
            Write::Guards(keys) => keys.retain(|k| k.guard_can_be_set()),
            Write::Bys(keys) => keys.retain(|k| k.by_can_be_set()),
            Write::Depths(keys) => keys.retain(|k| k.depth_can_be_set()),
            Write::Modes(keys) => keys.retain(|k| k.mode_can_be_set()),
            Write::Moves(keys) => keys.retain(|k| k.moves_can_be_set()),
        }
    }
    reports.retain(|r| match r {
        Write::Keys(keys) => !keys.is_empty(),
        Write::Lasts(time) => (1..=LONGEST).contains(time),
        Write::Depths(keys)
        | Write::Modes(keys)
        | Write::Moves(keys)
        | Write::Seconds(keys)
        | Write::Guards(keys)
        | Write::Bys(keys) => !keys.is_empty(),
    });
    Asked {
        values: old,
        writes: reports,
    }
}

/// How to get from `current` to `backup`, of what the keys do.
pub(in crate::input) fn plan(backup: &[RawKey], current: &[RawKey]) -> RestorePlan {
    let mut plan = RestorePlan {
        writes: Vec::new(),
        depths: Vec::new(),
        rapid: Vec::new(),
        steps: Vec::new(),
        ends: Vec::new(),
        tops: Vec::new(),
        left_out: Vec::new(),
    };
    for key in differing(backup, current) {
        if may_get(&key) {
            plan.writes.push(key);
        } else {
            add(&mut plan.left_out, key.position);
        }
    }
    plan
}

/// Adds how they react.
pub(in crate::input) fn add_to(plan: &mut RestorePlan, backup: &KeyBackup, stored: &[u8]) {
    let old = Values::of_backup(backup);
    let Some((old, now)) = old.zip(values::of_copy(stored)) else {
        return;
    };
    let old = old.as_far_as(&now);
    let differ = old.raw_depths().into_iter().zip(now.raw_depths());
    plan.depths = differ.filter(|(a, b)| a != b).map(|(a, _)| a).collect();
    for key in &old.keys {
        let is = now.key(key.number);
        let same = is == Some(*key);
        let can = key.depth_can_be_set() && key.mode_can_be_set() && key.moves_can_be_set();
        let deeper = key.second_can_be_set() && key.guard_can_be_set() && key.by_can_be_set();
        let can = can && (old.lasts.is_none() || deeper);
        if !same && !can {
            add(&mut plan.left_out, key.number);
        }
    }
}
