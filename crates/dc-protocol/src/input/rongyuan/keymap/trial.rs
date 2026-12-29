//! Trying a second job on a keyboard whose maker's app has it for all models, and of which nobody says that it works on this one.
//!
//! A pair is tried with A and D, and tap and hold with F, which then types B when it is only tapped. The keyboard is read whole first, and
//! only one that answers in the known form is written to. It has all of a change in several reports, each kind stored once, in the order
//! of [`super::jobs`]. What was there goes back also after a yes ([`crate::input::trial::always_goes_back`]).
//!
//! Not the key that stays down: a keyboard on which the second press did not let it go would go on typing.

use dc_core::input_keys::{JobChange, KeyJob, KeyStroke};

use super::{Keys, magnetic};
use crate::input::keys::{
    KeyDialog as _, KeyOutcome, KeyReading, Layout, NotChanged, RawDepth, RawJob, back_up,
};
use crate::input::trial::{Before, Heard, NotSent, Send, Talk, Trial};
use crate::input::{Exchange, Model, Plug};

/// The keys that a trial is about.
pub(super) const NAMES: [&str; 3] = ["A", "D", "F"];
/// What a tap of F types: the letter B.
const TAPPED: u8 = 0x05;
/// How long a tap is at most in a trial, in milliseconds.
const WITHIN: u16 = 300;
/// How many bytes an old value has for each key: its place, its mode, the other key, the time, and what a tap types.
const EACH: usize = 8;
/// How many bytes of a report mean something here, for the report of the trial.
const HEAD: usize = 12;

fn keys_of(trial: Trial) -> &'static [&'static str] {
    match trial {
        Trial::LastWins => &["A", "D"],
        Trial::TapHold => &["F"],
        Trial::LightColour
        | Trial::SideLight
        | Trial::LogoBrightness
        | Trial::LogoLight
        | Trial::Profile
        | Trial::KeyboardProfile
        | Trial::Value(_) => &[],
    }
}

/// How far it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Looking,
    Writing,
    Done,
}

struct JobTrial {
    model: &'static Model,
    trial: Trial,
    /// What is sent, and for which old value. `None` only looks.
    wanted: Option<(Before, Send)>,
    talk: Keys,
    stage: Stage,
    heard: Heard,
}

fn bytes_of(depth: &RawDepth) -> Option<[u8; EACH]> {
    let RawJob { partner, hold, tap } = depth.job?;
    let [a, b, c, d] = tap;
    Some([depth.position, depth.mode?, partner, hold, a, b, c, d])
}

/// What `reading` says of the keys of `trial`.
fn now(reading: &KeyReading, trial: Trial) -> Option<Vec<u8>> {
    let one = |name: &&str| {
        let key = reading.offers.iter().find(|o| o.name == **name)?;
        let depth = |d: &&RawDepth| key.position == d.position.into();
        bytes_of(reading.raw_depths.iter().find(depth)?)
    };
    let all: Option<Vec<[u8; EACH]>> = keys_of(trial).iter().map(one).collect();
    all.map(|all| all.concat())
}

/// An old value, key by key.
fn old_jobs(old: &[u8]) -> Vec<(u8, u8, RawJob)> {
    let (all, _) = old.as_chunks::<EACH>();
    let one = |[position, mode, partner, hold, tap @ ..]: &[u8; EACH]| {
        let (partner, hold, tap) = (*partner, *hold, *tap);
        (*position, *mode, RawJob { partner, hold, tap })
    };
    all.iter().map(one).collect()
}

/// Whether the tables are what the sources say: known modes, places of keys or 255 for the other key, and a time. A keyboard that does not have
/// the table of the other keys can give zeros.
fn is_known_form(reading: &KeyReading) -> bool {
    let all = &reading.raw_depths;
    let is_key = |place: u8| all.iter().any(|d| d.position == place);
    let fits = |d: &RawDepth| {
        let (Some(mode), Some(job)) = (d.mode, d.job) else {
            return false;
        };
        let known = matches!(mode & 0x7F, 0 | 2 | 3 | 4 | 5 | 7);
        let partner = job.partner == u8::MAX || is_key(job.partner);
        known && partner && super::jobs::is_hold(job.hold)
    };
    let nobody = |d: &RawDepth| d.job.is_some_and(|j| j.partner == u8::MAX);
    all.iter().all(fits) && all.iter().any(nobody)
}

fn change_of(trial: Trial, old: &[(u8, u8, RawJob)]) -> Option<(u8, JobChange)> {
    let (first, ..) = *old.first()?;
    let job = match trial {
        Trial::LastWins => {
            let (with, ..) = *old.get(1)?;
            KeyJob::LastWins { with: with.into() }
        }
        Trial::TapHold => KeyJob::TapHold {
            tap: KeyStroke::new(0, TAPPED)?,
            within: WITHIN,
        },
        Trial::LightColour
        | Trial::SideLight
        | Trial::LogoBrightness
        | Trial::LogoLight
        | Trial::Profile
        | Trial::KeyboardProfile
        | Trial::Value(_) => return None,
    };
    Some((first, JobChange::Use(job)))
}

impl JobTrial {
    /// The keyboard was read: what is written now, if anything.
    fn decide(&mut self, reading: &KeyReading) -> Option<Keys> {
        let (Some(Layout::Keyboard(id)), Some(firmware)) = (reading.layout, reading.firmware)
        else {
            return None;
        };
        let old = now(reading, self.trial)?;
        let jobs = old_jobs(&old);
        let now = Before {
            trial: self.trial,
            model: id,
            firmware,
            profile: reading.map.profile,
            old,
        };
        let back = matches!(self.wanted, Some((_, Send::Back)));
        let plain = |(_, mode, _): &(u8, u8, RawJob)| magnetic::is_plain(*mode);
        self.heard.refused = if !back && !is_known_form(reading) {
            Some(NotSent::AnotherForm)
        } else if !back && !jobs.iter().all(plain) {
            Some(NotSent::KeyInUse)
        } else {
            None
        };
        if self.heard.refused.is_some() {
            return None;
        }
        self.heard.before = Some(now.clone());
        let (before, what) = self.wanted.clone()?;
        self.heard.refused = if (before.model, before.firmware) != (now.model, now.firmware) {
            Some(NotSent::AnotherDevice)
        } else if before.profile != now.profile {
            Some(NotSent::AnotherProfile)
        } else if what != Send::Back && before.old != now.old {
            Some(NotSent::Changed)
        } else {
            None
        };
        if self.heard.refused.is_some() {
            return None;
        }
        let mut backup = back_up(reading)?;
        let mut talk = if what == Send::Back {
            // Everything else in it is what the keyboard has now, so nothing else is written.
            backup.with_jobs(&old_jobs(&before.old));
            Keys::restore(self.model, &backup)
        } else {
            let (place, change) = change_of(self.trial, &jobs)?;
            let Ok(talk) = Keys::change_job(self.model, &backup, place.into(), change) else {
                self.heard.refused = Some(NotSent::KeyInUse);
                return None;
            };
            talk
        };
        talk.trying = Some(self.trial);
        Some(talk)
    }

    /// One conversation is over.
    fn after(&mut self) -> Stage {
        let outcome = self.talk.outcome();
        let writing = self.stage == Stage::Writing;
        match outcome {
            KeyOutcome::Read(reading) if !writing => {
                if let Some(talk) = self.decide(&reading) {
                    self.talk = talk;
                    return Stage::Writing;
                }
            }
            KeyOutcome::Read(reading)
            | KeyOutcome::Confirmed(reading)
            | KeyOutcome::Differs(reading, _)
            | KeyOutcome::OtherChanged(reading, _)
                if writing =>
            {
                let after = now(&reading, self.trial);
                self.heard.has_it = match &self.wanted {
                    Some((before, Send::Back)) => after.as_ref() == Some(&before.old),
                    Some((_, Send::Try(_))) => matches!(
                        self.talk.outcome(),
                        KeyOutcome::Read(_) | KeyOutcome::Confirmed(_)
                    ),
                    None => false,
                };
                self.heard.after = after;
            }
            // A key that types something else, or nothing.
            KeyOutcome::Refused(NotChanged::ReadOnly(_)) => {
                self.heard.refused = Some(NotSent::KeyInUse);
            }
            KeyOutcome::Read(_)
            | KeyOutcome::Confirmed(_)
            | KeyOutcome::Differs(..)
            | KeyOutcome::OtherChanged(..)
            | KeyOutcome::Refused(_)
            | KeyOutcome::NotRead(_)
            | KeyOutcome::NotConfirmed(_) => {}
        }
        Stage::Done
    }
}

impl Talk for JobTrial {
    fn next(&mut self) -> Option<Exchange> {
        while self.stage != Stage::Done {
            if let Some(next) = self.talk.next() {
                if let Some(frame) = next.frame.as_ref().filter(|_| !next.read) {
                    let sent = self.heard.sent.get_or_insert_default();
                    sent.extend(frame.bytes().iter().take(HEAD));
                }
                return Some(next);
            }
            self.stage = self.after();
        }
        None
    }

    fn answer(&mut self, report: &[u8]) {
        self.talk.answer(report);
    }

    fn heard(&self) -> Heard {
        self.heard.clone()
    }
}

fn start(
    model: &'static Model,
    slot: u8,
    trial: Trial,
    wanted: Option<(Before, Send)>,
) -> Option<Box<dyn Talk>> {
    if model.plug != Plug::Cable || slot != 0 {
        return None;
    }
    let mut talk = Keys::read(model);
    talk.trying = Some(trial);
    Some(Box::new(JobTrial {
        model,
        trial,
        wanted,
        talk,
        stage: Stage::Looking,
        heard: Heard::default(),
    }))
}

/// See [`crate::input::trial::look`].
pub(in crate::input) fn look(
    model: &'static Model,
    slot: u8,
    trial: Trial,
) -> Option<Box<dyn Talk>> {
    start(model, slot, trial, None)
}

/// See [`crate::input::trial::send`].
pub(in crate::input) fn send(
    model: &'static Model,
    slot: u8,
    before: &Before,
    what: Send,
) -> Option<Box<dyn Talk>> {
    start(model, slot, before.trial, Some((before.clone(), what)))
}
