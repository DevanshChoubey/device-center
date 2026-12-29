//! What is written for a change, and to get back to a copy.

use dc_core::input_keys::{DepthChange, KeyChange, KeyPosition, PressDepth, RapidDistances};

use super::super::buttons;
use super::values::{self, Key, LIMITS, STEPS, Values, can_change, has_sensor, may_write};
use super::{Analog, LAYER, MANY, MANY_KEYS};
use crate::input::keys::{KeyBackup, NotChanged, RawKey, RestorePlan};
use crate::input::razer::buttons::{add, differing, put};

const TENTHS: &str = "this keyboard is set in steps of 0.1 mm";
const FN: &str = "the Fn key always stays the Fn key";
const NO_DEPTH: &str = "how deep this key must go is not changed from here";
const OTHER_MODE: &str = "this key reacts in a way that is not known here, so that is not changed";
const ONE_MOVE: &str = "this keyboard has one distance for both ways";

/// One report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Write {
    Keys(Vec<RawKey>),
    Depths(Vec<Key>),
    Modes(Vec<Key>),
    Moves(Vec<Key>),
}

impl Write {
    /// Whether each of these keys may get what it is to get.
    pub(super) fn is_allowed(&self) -> bool {
        match self {
            Self::Keys(keys) => keys
                .iter()
                .all(|k| can_change(k.position) && may_write(k.block)),
            Self::Depths(keys) => keys.iter().all(|k| k.depth_can_be_set()),
            Self::Modes(keys) => keys.iter().all(|k| k.mode_can_be_set()),
            Self::Moves(keys) => keys.iter().all(|k| k.moves_can_be_set()),
        }
    }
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
    keys: Vec<u8>,
    to: To,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum To {
    Does(KeyChange),
    Depth(DepthChange),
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
        Ok(Self {
            keys: vec![number(position)?],
            to: To::Does(change),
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
                    let original = backup.block(*key).ok_or(NotChanged::BadBackup)?;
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
            }
        }
        Ok(())
    }

    /// How the keyboard should be, from how it is `now`.
    pub(super) fn asked(&self, now: &Values, backup: &KeyBackup) -> Result<Asked, NotChanged> {
        let old = Values::of_backup(backup).ok_or(NotChanged::BadBackup)?;
        let mut asked = now.clone();
        for key in &self.keys {
            match self.to {
                To::Does(change) => {
                    let block = if change == KeyChange::Original {
                        backup.block(*key)
                    } else {
                        encode(change)
                    };
                    let new = RawKey {
                        layer: LAYER,
                        position: *key,
                        block: block.ok_or(NotChanged::NotPossible)?,
                    };
                    put(&mut asked.blocks, new);
                }
                To::Depth(change) => {
                    let is = now.key(*key).ok_or(NotChanged::NoSuchKey)?;
                    let original = old.key(*key).ok_or(NotChanged::BadBackup)?;
                    asked.set(reacting(is, change, original)?);
                }
            }
        }
        let writes = writes(&asked, now);
        // What a key has now is overwritten only when it could be written, too.
        let blocks = differing(&asked.blocks, &now.blocks);
        let overwritten = |new: &RawKey| {
            let mut now = now.blocks.iter();
            now.find(|k| k.position == new.position)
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

/// The reports that make `now` into `to`. The mode goes last: a key gets rapid trigger once its distance is there.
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
    all.extend(keys.chunks(MANY_KEYS).map(|k| Write::Keys(k.to_vec())));
    all.extend(depths.chunks(MANY).map(|k| Write::Depths(k.to_vec())));
    all.extend(moves.chunks(MANY).map(|k| Write::Moves(k.to_vec())));
    all.extend(rapid.chunks(MANY).map(|k| Write::Modes(k.to_vec())));
    all
}

/// How to get back to `old`, as far as it can be written; what cannot is told by the comparison afterwards.
pub(super) fn back(old: &Values, now: &Values) -> Asked {
    let mut can = old.clone();
    can.blocks
        .retain(|k| can_change(k.position) && may_write(k.block));
    let mut reports = writes(&can, now);
    for report in &mut reports {
        match report {
            Write::Keys(_) => {}
            Write::Depths(keys) => keys.retain(|k| k.depth_can_be_set()),
            Write::Modes(keys) => keys.retain(|k| k.mode_can_be_set()),
            Write::Moves(keys) => keys.retain(|k| k.moves_can_be_set()),
        }
    }
    reports.retain(|r| match r {
        Write::Keys(keys) => !keys.is_empty(),
        Write::Depths(keys) | Write::Modes(keys) | Write::Moves(keys) => !keys.is_empty(),
    });
    Asked {
        values: old.clone(),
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
        if can_change(key.position) && may_write(key.block) {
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
    let differ = old.raw_depths().into_iter().zip(now.raw_depths());
    plan.depths = differ.filter(|(a, b)| a != b).map(|(a, _)| a).collect();
    for key in &old.keys {
        let is = now.key(key.number);
        let same = is == Some(*key);
        let can = key.depth_can_be_set() && key.mode_can_be_set() && key.moves_can_be_set();
        if !same && !can {
            add(&mut plan.left_out, key.number);
        }
    }
}
