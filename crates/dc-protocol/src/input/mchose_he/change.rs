//! What is written for a change, and to get back to a copy.

use dc_core::input_keys::{DepthChange, KeyPosition};

use super::values::{LIMITS, Values};
use crate::input::keys::{KeyBackup, KeyReading, NotChanged, RestorePlan};

const NOT_THIS: &str = "this key is not changed from here";
const TURN_ON: &str = "turn rapid trigger on for this key first";

/// What is to be another way, and of which keys.
#[derive(Debug, Clone)]
pub(in crate::input) struct Change {
    keys: Vec<u8>,
    to: DepthChange,
}

impl Change {
    pub(in crate::input) fn depths(
        positions: &[KeyPosition],
        to: DepthChange,
    ) -> Result<Self, NotChanged> {
        let place = |KeyPosition(position): &KeyPosition| {
            let place = u8::try_from(*position).ok().filter(|p| *p < 128);
            place.ok_or(NotChanged::NoSuchKey)
        };
        let keys: Vec<u8> = positions.iter().map(place).collect::<Result<_, _>>()?;
        if keys.is_empty() {
            return Err(NotChanged::NoSuchKey);
        }
        match to {
            DepthChange::Bottom(_) | DepthChange::LetGo(_) | DepthChange::Top(_) => {
                Err(NotChanged::NotPossible)
            }
            DepthChange::To(depth) if !LIMITS.contains(depth) => Err(NotChanged::Depth),
            DepthChange::Distances(new) if !new.fit() => Err(NotChanged::Steps),
            DepthChange::To(_)
            | DepthChange::Distances(_)
            | DepthChange::Rapid(_)
            | DepthChange::Original => Ok(Self { keys, to }),
        }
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
            let record = match self.to {
                DepthChange::To(depth) => is.with_depth(depth).ok_or(NotChanged::Depth)?,
                DepthChange::Rapid(to) if to == on => is,
                DepthChange::Rapid(to) => is.with_rapid(to, was),
                DepthChange::Distances(_) if !on => return Err(NotChanged::ReadOnly(TURN_ON)),
                DepthChange::Distances(to) => is
                    .with_distances(to.press, to.release)
                    .ok_or(NotChanged::Steps)?,
                DepthChange::Original => was,
                DepthChange::Bottom(_) | DepthChange::LetGo(_) | DepthChange::Top(_) => {
                    return Err(NotChanged::NotPossible);
                }
            };
            new.set_record(*key, record).ok_or(no_way)?;
        }
        Ok(new)
    }
}

/// How everything should be so that every key reacts as in `old`. What the keys do stays as it is.
pub(super) fn back(old: &Values, now: &Values) -> Values {
    let mut to = now.clone();
    for key in now.places() {
        if let Some(record) = old.record(key) {
            // Both tables have 128 places.
            let _ = to.set_record(key, record);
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
    let depths = |v: &Values| v.raw_depths().unwrap_or_default();
    let differ = depths(&to).into_iter().zip(depths(&now));
    plan.depths = differ.filter(|(a, b)| a != b).map(|(a, _)| a).collect();
}
