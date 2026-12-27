//! What is written for a change, and to get back to a copy.

use dc_core::input_keys::{DepthChange, JobChange, KeyAction, KeyJob, KeyPosition, RapidDistances};

use super::values::{LIMITS, Own, Rapid, Values, code, distance, places};
use crate::input::keys::{KeyBackup, KeyReading, NotChanged, RestorePlan};

const TAKEN: &str = "this key has a second job already; take that off first";
const OTHER_TAKEN: &str = "the other key has a second job already; take that off first";
const SAME: &str = "a key cannot be a pair with itself";
const NO_ROOM: &str = "this keyboard has no room for another key of that kind; take one off first";
const NO_KEY: &str = "this key does not type a key now, and it is not known how it works in a pair";
const NOT_THIS: &str = "this key is not changed from here";
const OTHER_JOB: &str = "this key has a job that is only shown here; change that in Wootility";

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

fn place(KeyPosition(position): KeyPosition) -> Result<u8, NotChanged> {
    let place = u8::try_from(position).map_err(|_| NotChanged::NoSuchKey)?;
    let known = places().contains(&place);
    known.then_some(place).ok_or(NotChanged::NoSuchKey)
}

impl Change {
    pub(in crate::input) fn depths(
        positions: &[KeyPosition],
        change: DepthChange,
    ) -> Result<Self, NotChanged> {
        let keys: Result<Vec<u8>, _> = positions.iter().map(|p| place(*p)).collect();
        let keys = keys?;
        if keys.is_empty() {
            return Err(NotChanged::NoSuchKey);
        }
        match change {
            DepthChange::To(depth) if !LIMITS.contains(depth) => return Err(NotChanged::Depth),
            DepthChange::Distances(new) if !new.fit() => return Err(NotChanged::Steps),
            DepthChange::To(_)
            | DepthChange::Distances(_)
            | DepthChange::Rapid(_)
            | DepthChange::Original => {}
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
        let key = place(position)?;
        match change {
            JobChange::Off => {}
            JobChange::Use(KeyJob::LastWins { with }) if place(with)? == key => {
                return Err(NotChanged::ReadOnly(SAME));
            }
            JobChange::Use(KeyJob::LastWins { .. }) => {}
            JobChange::Use(
                KeyJob::None | KeyJob::Other | KeyJob::TapHold { .. } | KeyJob::Stays { .. },
            ) => return Err(NotChanged::NotPossible),
        }
        Ok(Self {
            keys: vec![key],
            to: To::Job(change),
        })
    }

    /// How the profile should be, from how it is `now`.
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
        let back = self.to == To::Depth(DepthChange::Original);
        for key in &self.keys {
            let mut offers = reading.offers.iter();
            let offer = offers.find(|o| o.position == (*key).into());
            let offer = offer.ok_or(NotChanged::NoSuchKey)?;
            if !back && offer.read_only.is_some() {
                return Err(NotChanged::ReadOnly(NOT_THIS));
            }
        }
        match self.to {
            To::Depth(change) => self.depth(now, &old, change),
            To::Job(change) => self.second(now, change, reading),
        }
    }

    fn depth(&self, now: &Values, old: &Values, change: DepthChange) -> Result<Values, NotChanged> {
        let unknown = NotChanged::NoWayBack;
        let mut depths = now.own_depths().ok_or(unknown)?;
        let originals = old.own_depths().ok_or(unknown)?;
        let base = now.base().ok_or(unknown)?;
        let mut rapids = Vec::new();
        for key in &self.keys {
            let is = now.rapid_of(*key).ok_or(unknown)?;
            let mut own = match is.clone() {
                Rapid::Own(own) => own,
                Rapid::AsAll | Rapid::Off | Rapid::On => Own {
                    down: base.down,
                    up: (base.up != base.down).then_some(base.up),
                    all_the_way: base.all_the_way,
                },
            };
            match change {
                DepthChange::To(depth) => {
                    let new = code(depth).ok_or(NotChanged::Depth)?;
                    match depths.iter_mut().find(|(k, _)| k == key) {
                        Some((_, depth)) => *depth = new,
                        None => depths.push((*key, new)),
                    }
                }
                DepthChange::Original => {
                    depths.retain(|(k, _)| k != key);
                    depths.extend(originals.iter().filter(|(k, _)| k == key));
                    rapids.push((*key, old.rapid_of(*key).ok_or(unknown)?));
                }
                DepthChange::Rapid(true) => {
                    let known = [own.down, own.up.unwrap_or(own.down)];
                    if !known.iter().all(|d| is_known(*d)) {
                        return Err(NotChanged::Steps);
                    }
                    if matches!(is, Rapid::Off) || (is == Rapid::AsAll && !base.rapid) {
                        rapids.push((*key, Rapid::On));
                    }
                }
                DepthChange::Rapid(false) => {
                    let on = !matches!(is, Rapid::Off | Rapid::AsAll) || base.rapid;
                    let to = if base.rapid { Rapid::Off } else { Rapid::AsAll };
                    if on && is != Rapid::Off {
                        rapids.push((*key, to));
                    }
                }
                DepthChange::Distances(RapidDistances { press, release }) => {
                    if matches!(is, Rapid::Off) || (is == Rapid::AsAll && !base.rapid) {
                        // Distances of its own would turn it on.
                        return Err(NotChanged::ReadOnly(TURN_ON));
                    }
                    let up = own.up.unwrap_or(own.down);
                    let new = |d: Option<_>, is| d.map_or(Some(is), code).ok_or(NotChanged::Steps);
                    let (down, up) = (new(press, own.down)?, new(release, up)?);
                    own.down = down;
                    own.up = (up != down).then_some(up);
                    rapids.push((*key, Rapid::Own(own)));
                }
            }
        }
        let new = now.with_depths(&depths).ok_or(unknown)?;
        if rapids.is_empty() {
            Ok(new)
        } else {
            new.with_rapids(&rapids)
                .ok_or(NotChanged::ReadOnly(NO_ROOM))
        }
    }

    fn second(
        &self,
        now: &Values,
        change: JobChange,
        reading: &KeyReading,
    ) -> Result<Values, NotChanged> {
        let key = *self.keys.first().ok_or(NotChanged::NoSuchKey)?;
        let jobs = now.jobs().ok_or(NotChanged::NoWayBack)?;
        let mine = |key: u8| {
            jobs.iter()
                .filter(move |j| j.key == key || j.other == Some(key))
        };
        match change {
            JobChange::Off => match (mine(key).next(), mine(key).nth(1)) {
                (None, _) => Ok(now.clone()),
                (Some(one), None) if one.last_wins_with.is_some() && one.first_layer => {
                    now.without_pair(key).ok_or(NotChanged::NoWayBack)
                }
                (Some(_), _) => Err(NotChanged::ReadOnly(OTHER_JOB)),
            },
            JobChange::Use(KeyJob::LastWins { with }) => {
                let with = place(with)?;
                let types = |key: u8| {
                    let action = reading.map.action(key.into());
                    matches!(action, Some(KeyAction::Key(_)))
                };
                if mine(key).next().is_some() {
                    Err(NotChanged::ReadOnly(TAKEN))
                } else if mine(with).next().is_some() {
                    Err(NotChanged::ReadOnly(OTHER_TAKEN))
                } else if !types(key) || !types(with) {
                    Err(NotChanged::ReadOnly(NO_KEY))
                } else {
                    now.with_pair(key, with)
                        .ok_or(NotChanged::ReadOnly(NO_ROOM))
                }
            }
            JobChange::Use(
                KeyJob::None | KeyJob::Other | KeyJob::TapHold { .. } | KeyJob::Stays { .. },
            ) => Err(NotChanged::NotPossible),
        }
    }
}

const TURN_ON: &str = "turn rapid trigger on for this key first";

/// Whether it is more than nothing.
fn is_known(code: u16) -> bool {
    distance(code).is_some_and(|(d, _)| d.0 > 0)
}

/// How the profile should be so that every key reacts as in `old`. What all keys have stays as it is.
pub(super) fn back(old: &Values, now: &Values) -> Values {
    Values {
        slot: now.slot,
        base: now.base.clone(),
        depths: old.depths.clone(),
        rapids: old.rapids.clone(),
        jobs: old.jobs.clone(),
    }
}

/// Adds to a plan for the keys what goes back of how they react.
pub(in crate::input) fn add_to(plan: &mut RestorePlan, copy: &[u8], now: &[u8]) {
    let Some((old, now)) = Values::stored(copy).zip(Values::stored(now)) else {
        return;
    };
    let to = back(&old, &now);
    let differ = to.raw_depths().into_iter().zip(now.raw_depths());
    plan.depths = differ.filter(|(a, b)| a != b).map(|(a, _)| a).collect();
    let left = old.differing(&to);
    plan.left_out
        .extend(left.into_iter().map(KeyPosition::from));
}
