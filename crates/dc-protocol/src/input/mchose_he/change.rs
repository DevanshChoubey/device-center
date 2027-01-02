//! What is written for a change, and to get back to a copy.

use dc_core::input_keys::{DepthChange, JobChange, KeyChange, KeyJob, KeyPosition};

use super::jobs::Job;
use super::values::{LIMITS, MOST_DEAD, Values, entry, entry_of};
use crate::input::keys::{KeyBackup, KeyReading, NotChanged, RestorePlan};

const NOT_THIS: &str = "this key is not changed from here";
const TURN_ON: &str = "turn rapid trigger on for this key first";
const NO_KEYS: &str =
    "the saved copy does not say which keys it is of, so no key is changed against it";
const HAS_JOB: &str =
    "this key has a second job, which is kept in another place too; change it in M HUB";

/// What is to be another way, and of which keys.
#[derive(Debug, Clone)]
pub(in crate::input) struct Change {
    keys: Vec<u8>,
    to: To,
}

#[derive(Debug, Clone, Copy)]
enum To {
    Depth(DepthChange),
    Key(KeyChange),
    Job(JobChange),
}

fn place(KeyPosition(position): KeyPosition) -> Result<u8, NotChanged> {
    let place = u8::try_from(position).ok().filter(|p| *p < 128);
    place.ok_or(NotChanged::NoSuchKey)
}

impl Change {
    pub(in crate::input) fn depths(
        positions: &[KeyPosition],
        to: DepthChange,
    ) -> Result<Self, NotChanged> {
        let keys: Vec<u8> = positions
            .iter()
            .copied()
            .map(place)
            .collect::<Result<_, _>>()?;
        if keys.is_empty() {
            return Err(NotChanged::NoSuchKey);
        }
        match to {
            DepthChange::LetGo(_) => Err(NotChanged::NotPossible),
            DepthChange::Bottom(zone) | DepthChange::Top(zone) if zone > MOST_DEAD => {
                Err(NotChanged::Depth)
            }
            DepthChange::To(depth) if !LIMITS.contains(depth) => Err(NotChanged::Depth),
            DepthChange::Distances(new) if !new.fit() => Err(NotChanged::Steps),
            DepthChange::To(_)
            | DepthChange::Distances(_)
            | DepthChange::Rapid(_)
            | DepthChange::Bottom(_)
            | DepthChange::Top(_)
            | DepthChange::Original => Ok(Self {
                keys,
                to: To::Depth(to),
            }),
        }
    }

    /// What a key does.
    pub(in crate::input) fn key(position: KeyPosition, to: KeyChange) -> Result<Self, NotChanged> {
        if to != KeyChange::Original && entry_of(to).is_none() {
            return Err(NotChanged::NotPossible);
        }
        Ok(Self {
            keys: vec![place(position)?],
            to: To::Key(to),
        })
    }

    /// A key's second job.
    pub(in crate::input) fn job(position: KeyPosition, to: JobChange) -> Result<Self, NotChanged> {
        Ok(Self {
            keys: vec![place(position)?],
            to: To::Job(to),
        })
    }

    /// How everything should be, from how it is `now`.
    pub(super) fn plan(
        &self,
        now: &Values,
        backup: &KeyBackup,
        reading: &KeyReading,
    ) -> Result<Values, NotChanged> {
        if Some(backup.layout()) != reading.layout {
            return Err(NotChanged::OtherDevice);
        }
        let old = Values::stored(backup.stored()).ok_or(NotChanged::BadBackup)?;
        if old.layer.is_none() && !matches!(self.to, To::Depth(_)) {
            return Err(NotChanged::ReadOnly(NO_KEYS));
        }
        let mut new = now.clone();
        for key in &self.keys {
            let mut offers = reading.offers.iter();
            let offer = offers.find(|o| o.position == (*key).into());
            if offer.ok_or(NotChanged::NoSuchKey)?.read_only.is_some() {
                return Err(NotChanged::ReadOnly(NOT_THIS));
            }
            let no_way = NotChanged::NoWayBack;
            let is = now.record(*key).ok_or(no_way)?;
            let was = old.record(*key).ok_or(no_way)?;
            let on = is.read().ok_or(no_way)?.on;
            let off = matches!(
                self.to,
                To::Key(KeyChange::Original) | To::Job(JobChange::Off)
            );
            if off && now.is_half(*key) {
                if old.modtap.is_empty() || old.is_half(*key) {
                    new.go_new(*key)?;
                } else {
                    new.undo(&old, *key)?;
                }
                // Never called done while a half is left.
                if new.is_half(*key) {
                    return Err(no_way);
                }
                continue;
            }
            let to = match self.to {
                To::Depth(to) => to,
                To::Job(job) => {
                    new.give(*key, job, &old)?;
                    continue;
                }
                To::Key(to) => {
                    give_key(&mut new, now, &old, *key, to)?;
                    continue;
                }
            };
            let record = match to {
                DepthChange::To(depth) => is.with_depth(depth).ok_or(NotChanged::Depth)?,
                DepthChange::Rapid(to) if to == on => is,
                DepthChange::Rapid(to) => is.with_rapid(to, was),
                DepthChange::Distances(_) if !on => return Err(NotChanged::ReadOnly(TURN_ON)),
                DepthChange::Distances(to) => is
                    .with_distances(to.press, to.release)
                    .ok_or(NotChanged::Steps)?,
                DepthChange::Original => was,
                DepthChange::Bottom(zone) => is.with_bottom(zone).ok_or(NotChanged::Depth)?,
                DepthChange::Top(zone) => is.with_top(zone).ok_or(NotChanged::Depth)?,
                DepthChange::LetGo(_) => return Err(NotChanged::NotPossible),
            };
            new.set_record(*key, record).ok_or(no_way)?;
        }
        new.keep_shared_rules(now)?;
        Ok(new)
    }
}

/// Puts what is asked in `new` for the key `key`, which types one thing.
fn give_key(
    new: &mut Values,
    now: &Values,
    old: &Values,
    key: u8,
    to: KeyChange,
) -> Result<(), NotChanged> {
    let no_way = NotChanged::NoWayBack;
    // Where nothing says what a key with half of a job had, it can be given a key: on the keys for a Mac, when the copy has the same
    // half.
    let by_hand = now.is_half(key) && old.is_half(key) && now.is_for_a_mac();
    if by_hand && to != KeyChange::Original {
        let wanted = entry_of(to).ok_or(NotChanged::NotPossible)?;
        return new.replace_half(key, wanted);
    }
    if now.job(key).is_some() {
        return Err(NotChanged::ReadOnly(HAS_JOB));
    }
    let wanted = match to {
        // A half that the copy has is no original: what the key was new with is.
        KeyChange::Original if old.is_half(key) && !now.is_for_a_mac() => {
            entry(&now.factory, key).ok_or(no_way)?
        }
        KeyChange::Original if !old.is_half(key) => entry(&old.map, key).ok_or(no_way)?,
        KeyChange::Original => return Err(NotChanged::ReadOnly(NOT_THIS)),
        KeyChange::Key(_)
        | KeyChange::Mouse(_)
        | KeyChange::Media(_)
        | KeyChange::Function(_)
        | KeyChange::Off => entry_of(to).ok_or(NotChanged::NotPossible)?,
    };
    new.set_entry(key, wanted).ok_or(no_way)
}

const FUNCTION: u8 = 0xF0;

/// The copy as far as it can be held against `now`: one whose keymap is not of the layer in use says nothing about keys.
fn comparable(old: &Values, now: &Values) -> Values {
    let mut old = old.clone();
    if old.layer != now.layer {
        old.map.clone_from(&now.map);
        (old.modtap, old.toggle) = (Vec::new(), Vec::new());
    }
    old
}

/// How everything should be so that every key reacts and does as in `old`. A second job goes back with its slot, where the copy has the slots; one that
/// is only shown, now or then, keeps what it does.
pub(super) fn back(old: &Values, now: &Values) -> Values {
    let old = &comparable(old, now);
    let mut to = now.clone();
    let mut moved = Vec::new();
    for key in now.places() {
        if let Some(record) = old.record(key) {
            // Both tables have 128 places.
            let _ = to.set_record(key, record);
        }
        let entries = entry(&old.map, key).zip(entry(&now.map, key));
        let Some((then, has)) = entries else {
            continue;
        };
        // The keyboard's own functions, Fn among them, are never written.
        if then[0] == FUNCTION || has[0] == FUNCTION {
            continue;
        }
        // A half that the copy has is no original and is never written back.
        if old.is_half(key) {
            if now.is_half(key) {
                let _ = to.go_new(key);
            }
            continue;
        }
        let (was, is) = (old.job(key), now.job(key));
        if was.is_none() && is.is_none() {
            let _ = to.set_entry(key, then);
            continue;
        }
        // A job that is only shown stays. Half of one of ours is what a change that was cut off left behind, and goes back.
        let shown = |j: &Option<(Job, _)>| matches!(j, Some((Job::Other, _)));
        if !old.modtap.is_empty()
            && !shown(&was)
            && (!shown(&is) || now.is_half(key))
            && (then != has || was != is)
        {
            moved.push(key);
        }
    }
    // Their slots go back with them. One that no key names any more is emptied.
    for key in moved {
        let _ = to.go_back(old, key);
    }
    let _ = to.keep_shared_rules(now);
    to
}

/// Adds to a plan for the keys what goes back of how they react.
pub(in crate::input) fn add_to(plan: &mut RestorePlan, copy: &[u8], now: &[u8]) {
    let Some((old, now)) = Values::stored(copy).zip(Values::stored(now)) else {
        return;
    };
    let old = comparable(&old, &now);
    let to = back(&old, &now);
    // A key whose dead zone alone differs goes back, too.
    let differ = to.differing(&now);
    let was = now.raw_depths().unwrap_or_default();
    let depths = to.raw_depths().unwrap_or_default().into_iter();
    plan.depths = depths
        .filter(|d| {
            differ.contains(&d.position)
                && (to.record(d.position) != now.record(d.position) || !was.contains(d))
        })
        .collect();
    let keys = to.raw_keys().unwrap_or_default().into_iter();
    plan.writes = keys
        .filter(|k| to.typed(k.position) != now.typed(k.position))
        .collect();
    let left = old.differing(&to);
    plan.left_out
        .extend(left.into_iter().map(KeyPosition::from));
}

/// The second jobs that differ between a copy and `now`, each as it was in the copy; nothing for a copy without the slots.
pub(in crate::input) fn changed_jobs(copy: &[u8], now: &[u8]) -> Vec<(KeyPosition, KeyJob)> {
    let Some((old, now)) = Values::stored(copy).zip(Values::stored(now)) else {
        return Vec::new();
    };
    let old = comparable(&old, &now);
    if old.modtap.is_empty() || now.modtap.is_empty() {
        return Vec::new();
    }
    now.places()
        .into_iter()
        .filter_map(|place| {
            let (then, has) = (old.shown_job(place)?, now.shown_job(place)?);
            (then != has).then(|| (KeyPosition::from(place), then))
        })
        .collect()
}
