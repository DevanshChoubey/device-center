//! What is written for a change, and to get back to a copy.

use dc_core::input_keys::{DepthChange, KeyChange, KeyPosition};

use super::values::{LIMITS, MOST_DEAD, Values, entry, entry_of, is_second_job};
use crate::input::keys::{KeyBackup, KeyReading, NotChanged, RestorePlan};

const NOT_THIS: &str = "this key is not changed from here";
const TURN_ON: &str = "turn rapid trigger on for this key first";
const HAS_JOB: &str = "this key has a second job, which is kept in another place too; change it in M HUB";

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
}

fn place(&KeyPosition(position): &KeyPosition) -> Result<u8, NotChanged> {
    let place = u8::try_from(position).ok().filter(|p| *p < 128);
    place.ok_or(NotChanged::NoSuchKey)
}

impl Change {
    pub(in crate::input) fn depths(
        positions: &[KeyPosition],
        to: DepthChange,
    ) -> Result<Self, NotChanged> {
        let keys: Vec<u8> = positions.iter().map(place).collect::<Result<_, _>>()?;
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
            keys: vec![place(&position)?],
            to: To::Key(to),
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
            let to = match self.to {
                To::Depth(to) => to,
                To::Key(to) => {
                    let has = entry(&now.map, *key).ok_or(no_way)?;
                    if is_second_job(has) {
                        return Err(NotChanged::ReadOnly(HAS_JOB));
                    }
                    let wanted = match to {
                        KeyChange::Original => entry(&old.map, *key).ok_or(no_way)?,
                        KeyChange::Key(_)
                        | KeyChange::Mouse(_)
                        | KeyChange::Media(_)
                        | KeyChange::Function(_)
                        | KeyChange::Off => entry_of(to).ok_or(NotChanged::NotPossible)?,
                    };
                    new.set_entry(*key, wanted).ok_or(no_way)?;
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
        Ok(new)
    }
}

/// How everything should be so that every key reacts and does as in `old`. A key with a second job, now or then, keeps what it does: its job is
/// also kept elsewhere.
pub(super) fn back(old: &Values, now: &Values) -> Values {
    let mut to = now.clone();
    for key in now.places() {
        if let Some(record) = old.record(key) {
            // Both tables have 128 places.
            let _ = to.set_record(key, record);
        }
        let entries = entry(&old.map, key).zip(entry(&now.map, key));
        if let Some((then, has)) = entries
            && !is_second_job(then)
            && !is_second_job(has)
        {
            let _ = to.set_entry(key, then);
        }
    }
    to
}

/// Adds to a plan for the keys what goes back of how they react.
pub(in crate::input) fn add_to(plan: &mut RestorePlan, copy: &[u8], now: &[u8]) {
    let Some((old, now)) = Values::stored(copy).zip(Values::stored(now)) else {
        return;
    };
    let to = back(&old, &now);
    // A key whose dead zone alone differs goes back, too.
    let differ = to.differing(&now);
    let depths = to.raw_depths().unwrap_or_default().into_iter();
    plan.depths = depths
        .filter(|d| {
            differ.contains(&d.position) && to.record(d.position) != now.record(d.position)
        })
        .collect();
    let keys = to.raw_keys().unwrap_or_default().into_iter();
    plan.writes = keys
        .filter(|k| entry(&to.map, k.position) != entry(&now.map, k.position))
        .collect();
    let left = old.differing(&to);
    plan.left_out
        .extend(left.into_iter().map(KeyPosition::from));
}
