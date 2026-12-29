//! What the stored profile has: written when a person asks to keep how the keys react now, and when the originals go back.

use dc_core::input_keys::KeyPosition;

use super::change::{Asked, plan};
use super::values::{Key, Values};
use super::{Ask, Form, Job, LIVE, Magnetic, Step, profile_at};
use crate::input::keys::{KeyBackup, KeyOutcome, Layout, NotChanged};
use crate::input::razer::{ARGUMENTS, CLASS, ID, settings::Command};
use crate::input::razer::{TRANSACTION, report};
use dc_core::ReadError;

/// Allows one message to a stored profile, byte for byte. Only this module makes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::input) struct Permit(Vec<u8>);

impl Permit {
    pub(super) fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// The command of `bytes`, when they are these, and a change of how keys react in a stored profile.
    pub(in crate::input) fn allows(&self, bytes: &[u8]) -> Option<u16> {
        let ask = of(bytes).filter(|_| self.0 == bytes)?;
        ask.changes().then(|| ask.command().id)
    }
}

/// What has these bytes, when it is about a stored profile and could be sent about what the keyboard does now, too.
pub(super) fn of(bytes: &[u8]) -> Option<Ask> {
    let id = u16::from_be_bytes([*bytes.get(CLASS)?, *bytes.get(ID)?]);
    let mut live = bytes.to_vec();
    let at = ARGUMENTS.start.checked_add(profile_at(id))?;
    let profile = std::mem::replace(live.get_mut(at)?, LIVE);
    if !(1..=6).contains(&profile) {
        return None;
    }
    let length = *live.get(super::LENGTH)?;
    let command = Command::new(id, length, live.get(ARGUMENTS)?.to_vec());
    let ask = Ask::of(&report(*bytes.get(TRANSACTION)?, &command))?;
    match ask {
        Ask::Depths(_)
        | Ask::Rapids(_)
        | Ask::Pair
        | Ask::SetDepths(_)
        | Ask::SetRapids(_)
        | Ask::SetPair(_) => {}
        // Those would be about what a key does, too, or have no profile.
        Ask::Profile | Ask::Assigned(_) | Ask::SetAssigned(..) | Ask::Of(..) => return None,
    }
    let ask = Ask::Of(profile, Box::new(ask));
    (report(super::OURS, &ask.command()) == bytes).then_some(ask)
}

/// The command of `bytes`, when it asks the keyboard with this product id what its stored profile has: only one of those that can keep how its keys
/// react, and only about keys that it has. The source has the profile in each of the three questions, 1 to 6 for this family (protocol.md, "Actuation", "Snap
/// Tap" and "Profiles").
pub(in crate::input) fn stored_question(product: u16, bytes: &[u8]) -> Option<u16> {
    super::of(product).filter(|h| h.form == Form::Words)?;
    let ask = of(bytes)?;
    let Ask::Of(_, inner) = &ask else {
        return None;
    };
    let its = |keys: &[u8]| {
        let all = crate::input::razer::buttons::numbers_of(product);
        keys.iter().all(|k| all.contains(k))
    };
    let fits = match &**inner {
        Ask::Depths(keys) | Ask::Rapids(keys) => its(keys),
        Ask::Pair => true,
        Ask::Profile
        | Ask::SetDepths(_)
        | Ask::SetRapids(_)
        | Ask::SetPair(_)
        | Ask::Assigned(_)
        | Ask::SetAssigned(..)
        | Ask::Of(..) => false,
    };
    fits.then(|| ask.command().id)
}

fn both(layout: Layout, stored: &[u8]) -> Option<(Values, Values)> {
    let Layout::Razer(product) = layout else {
        return None;
    };
    let form = super::of(product)?.form;
    Values::stored(form, stored).zip(Values::at_rest(form, stored))
}

/// The keys that react otherwise now than the stored profile says; `None` when the keyboard did not say what that has.
pub(in crate::input) fn not_kept(layout: Layout, stored: &[u8]) -> Option<Vec<KeyPosition>> {
    let (live, rest) = both(layout, stored)?;
    Some(live.differing(&rest))
}

/// Whether the stored profile has something else now than when the copy was made.
pub(in crate::input) fn other_at_rest(layout: Layout, copy: &[u8], now: &[u8]) -> bool {
    let rests = both(layout, copy).zip(both(layout, now));
    rests.is_some_and(|((_, then), (_, now))| !then.differing(&now).is_empty())
}

/// `copy`, which is from before the stored profile was read, with what that has `now`. Nothing of ours had written it before.
pub(in crate::input) fn completed(layout: Layout, copy: &[u8], now: &[u8]) -> Option<Vec<u8>> {
    if both(layout, copy).is_some() {
        return None;
    }
    let (_, rest) = both(layout, now)?;
    let all = [copy, &rest.to_store()].concat();
    both(layout, &all).map(|_| all)
}

/// How the keys react after `ask`, when they were as in `values`.
fn after(mut values: Values, ask: &Ask) -> Values {
    let mut put = |keys: &[Key], change: fn(&mut Key, Key)| {
        for new in keys {
            if let Some(mut key) = values.key(new.number) {
                change(&mut key, *new);
                values.set(key);
            }
        }
    };
    match ask {
        Ask::Of(_, ask) => return after(values, ask),
        Ask::SetDepths(keys) => put(keys, |key, new| {
            (key.release, key.press) = (new.release, new.press);
        }),
        Ask::SetRapids(keys) => put(keys, |key, new| key.take_rapid(new)),
        Ask::SetPair(pair) => values.pair = *pair,
        Ask::Profile
        | Ask::Depths(_)
        | Ask::Rapids(_)
        | Ask::Pair
        | Ask::Assigned(_)
        | Ask::SetAssigned(..) => {}
    }
    values
}

impl Magnetic {
    /// What a copy holds: what the keyboard does, and what its stored profile has.
    pub(super) fn to_store(&self, live: &Values) -> Vec<u8> {
        let mut all = live.to_store();
        all.extend(self.rest.as_ref().map(Values::to_store).unwrap_or_default());
        all
    }

    /// What the stored profile is to have, when it is written at all; once in a conversation.
    pub(super) fn to_keep(&mut self) -> Option<Result<Values, NotChanged>> {
        if self.kept_over {
            return None;
        }
        self.kept_over = true;
        let old = |backup: &KeyBackup| Values::at_rest(self.hall.form, backup.stored());
        let old = self.backup.as_ref().and_then(old);
        match self.job {
            Job::Read | Job::Change(_) => None,
            Job::Keep => Some(match (&self.rest, old, &self.before) {
                (Some(_), Some(_), Some(live)) => Ok(live.clone()),
                (_, _, _) => Err(NotChanged::NoWayBack),
            }),
            Job::Restore => {
                let rest = self.rest.as_ref()?;
                old.filter(|old| !old.differing(rest).is_empty()).map(Ok)
            }
        }
    }

    /// Everything is read, and the stored profile gets what differs of `wanted`.
    pub(super) fn start_keeping(&mut self, wanted: &Values) {
        let (Some(rest), Some(profile)) = (&self.rest, self.profile) else {
            return self.end(self.broken_off(ReadError::NotReported));
        };
        let Asked {
            values,
            writes,
            left_out,
        } = plan(wanted, rest);
        self.left_out = left_out;
        let of = |ask| Ask::Of(profile, Box::new(ask));
        self.writes = writes.into_iter().map(of).collect();
        self.keeping = Some(values);
        self.written = 0;
        self.next_to_keep();
    }

    fn next_to_keep(&mut self) {
        if self.written < self.writes.len() {
            return self.go_to(Step::Write(self.written));
        }
        self.keeping = None;
        self.writes.clear();
        match self.job {
            Job::Keep => {
                let live = self.before.clone();
                match self.reading.clone().zip(live) {
                    Some((mut reading, live)) => {
                        reading.stored = self.to_store(&live);
                        self.over(reading);
                    }
                    None => self.end(self.broken_off(ReadError::NotReported)),
                }
            }
            // The keyboard uses at once what its profile gets: what it does now is read again.
            Job::Restore => {
                self.before = None;
                self.values.clear();
                self.at_rest = false;
                self.go_to(Step::Depths(0));
            }
            Job::Read | Job::Change(_) => {}
        }
    }

    /// The stored profile was read: for the first time, or after a message to it.
    pub(super) fn rest_is_read(&mut self, values: Option<Values>) {
        let Some(wanted) = self.keeping.clone() else {
            self.rest = values;
            return self.after_rest();
        };
        let expected = self.rest.clone().zip(self.writes.get(self.written));
        let expected = expected.map(|(rest, ask)| after(rest, ask));
        let Some((expected, now)) = expected.zip(values) else {
            return self.end(self.broken_off(ReadError::NotReported));
        };
        let arrived = expected.differing(&now).is_empty();
        self.rest = Some(now.clone());
        if arrived {
            self.written = self.written.saturating_add(1);
            return self.next_to_keep();
        }
        let Some((mut reading, live)) = self.reading.clone().zip(self.before.clone()) else {
            return self.end(self.broken_off(ReadError::NotReported));
        };
        reading.stored = self.to_store(&live);
        let mut wrong = wanted.differing(&now);
        wrong.append(&mut self.left_out);
        self.end(KeyOutcome::Differs(reading, wrong));
    }
}
