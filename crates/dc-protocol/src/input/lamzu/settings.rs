//! The settings of these mice. Each is read by itself, for the profile in use, and a change is one report, or two for the stages. The mouse
//! stores a change at once. No change is sent twice.

use std::collections::VecDeque;
use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::{InputField, InputSetting, Offer};

use super::super::settings::{Dialog, Settings};
use super::super::{Exchange, Model};
use super::battery::{first_question, who};
use super::models::{Mouse, is_shared, mouse};
use super::report::PROFILES;
use super::talk::{Heard, Pending, resting};
use super::values::{Got, Said, Write, questions, with};
use super::{PAIRED, PROFILE};

/// How often the setting is read after a change, until the mouse says the new value, and the rest before each. When the profile changes the
/// mouse links again, which took up to a second and more (`DenzoNL/lamzuctl` `d16e85ae`, `PROTOCOL.md`, "Re-link").
const ROUNDS: u8 = 5;
/// See [`ROUNDS`].
const REST: Duration = Duration::from_millis(400);
/// The rest after a change. Lamzu's app waits as long.
const SETTLE: Duration = Duration::from_millis(200);

/// How it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
enum End {
    /// It goes on.
    Open,
    /// Everything that was to be read is.
    Read,
    /// The mouse is not one whose settings are known, or nothing was sent because it cannot be asked for this.
    Nothing,
    /// It is not there.
    Away(ReadError),
}

#[derive(Debug)]
struct Talk {
    model: &'static Model,
    mouse: Option<&'static Mouse>,
    wanted: Option<InputSetting>,
    end: End,
    questions: VecDeque<u16>,
    pending: Option<Pending>,
    profile: u8,
    got: Got,
    writes: VecDeque<Write>,
    /// How often it was read after the change; 0 before it.
    round: u8,
    rest: Option<Duration>,
}

/// Asks for every setting.
#[must_use]
pub fn read(model: &'static Model) -> Option<Box<dyn Dialog>> {
    talk(model, None)
}

/// Changes one setting. The dialog reads it again first, and writes only what the mouse then still takes.
#[must_use]
pub fn change(model: &'static Model, wanted: &InputSetting) -> Option<Box<dyn Dialog>> {
    talk(model, Some(wanted.clone()))
}

fn talk(model: &'static Model, wanted: Option<InputSetting>) -> Option<Box<dyn Dialog>> {
    let known = mouse(model);
    if known.is_none() && !is_shared(model) {
        return None;
    }
    let mut talk = Talk {
        model,
        mouse: known,
        wanted,
        end: End::Open,
        questions: VecDeque::new(),
        pending: None,
        profile: 0,
        got: Got::new(),
        writes: VecDeque::new(),
        round: 0,
        rest: None,
    };
    if known.is_some() {
        talk.begin();
    } else {
        talk.pending = Some(first_question(model));
    }
    Some(Box::new(talk))
}

impl Talk {
    /// Reads the profile in use, and then what is wanted of it.
    fn begin(&mut self) {
        self.got.clear();
        let field = self.wanted.as_ref().map(InputSetting::field);
        self.questions = questions(field).collect();
        self.pending = Some(Pending::question(PROFILE, &with(PROFILE, 0)));
    }

    fn stop(&mut self, end: End) {
        self.pending = None;
        self.questions.clear();
        self.writes.clear();
        self.end = end;
    }

    fn said(&self) -> Option<Said<'_>> {
        Some(Said {
            model: self.model,
            mouse: self.mouse?,
            profile: self.profile,
            got: &self.got,
        })
    }

    fn ask(&mut self) {
        match self.questions.pop_front() {
            Some(q) => self.pending = Some(Pending::question(q, &with(q, self.profile))),
            None => self.read_everything(),
        }
    }

    /// Reads once more after a rest, or ends with `end`.
    fn again(&mut self, end: End) {
        if self.round >= ROUNDS {
            return self.stop(end);
        }
        self.round = self.round.saturating_add(1);
        self.rest = Some(REST);
        self.begin();
    }

    fn read_everything(&mut self) {
        self.pending = None;
        let (Some(said), Some(wanted)) = (self.said(), &self.wanted) else {
            return self.stop(End::Read);
        };
        let field = wanted.field();
        if said.value(field).as_ref() == Some(wanted) {
            return self.stop(End::Read);
        }
        if self.round > 0 {
            return self.again(End::Read);
        }
        // The mouse that is there now may take less than the one that was read before.
        let takes = said.fields().contains(&field) && said.offer(field).takes(wanted);
        match takes.then(|| said.writes(wanted)).flatten() {
            Some(writes) if !writes.is_empty() => {
                self.writes = writes.into();
                self.write();
            }
            _ => self.stop(End::Nothing),
        }
    }

    fn write(&mut self) {
        if let Some((command, data)) = self.writes.pop_front() {
            self.pending = Some(Pending::change(command, &data));
            return;
        }
        self.round = 1;
        self.rest = Some(SETTLE);
        self.begin();
    }

    fn take(&mut self, command: u16, said: Vec<u8>) {
        match command {
            PAIRED => {
                self.mouse = who(&said);
                match self.mouse {
                    Some(_) => self.begin(),
                    None => self.stop(End::Nothing),
                }
            }
            PROFILE => match said.first() {
                Some(profile @ 1..=PROFILES) => {
                    self.profile = *profile;
                    self.ask();
                }
                // 0 is what is said of a mouse that sleeps.
                Some(0) => self.away(ReadError::NotConnected),
                _ => self.stop(End::Nothing),
            },
            _ => {
                self.got.insert(command, said);
                self.ask();
            }
        }
    }

    /// The mouse does not answer. After a change it may be linking again.
    fn away(&mut self, why: ReadError) {
        if self.round > 0 {
            return self.again(End::Away(why));
        }
        self.stop(End::Away(why));
    }
}

impl Dialog for Talk {
    fn next(&mut self) -> Option<Exchange> {
        if let Some(wait) = self.rest.take() {
            return Some(resting(wait));
        }
        let next = self.pending.as_mut()?.next();
        if next.is_none() {
            // The guard did not let it through.
            self.stop(End::Nothing);
        }
        next
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(pending) = &mut self.pending else {
            return;
        };
        let command = pending.command;
        let changes = command & super::ASKS == 0;
        match pending.answer(report) {
            Heard::NotYet => {}
            // Only what the mouse says afterwards counts. After one that it did not take the others are not sent.
            Heard::Value(_) if changes => self.write(),
            Heard::Busy | Heard::Refused if changes => {
                self.writes.clear();
                self.write();
            }
            Heard::Value(said) => self.take(command, said),
            Heard::Busy => self.away(ReadError::NotConnected),
            // It does not have this setting. Without the profile or its name nothing can be asked.
            Heard::Refused if matches!(command, PROFILE | PAIRED) => self.away(ReadError::NoReply),
            Heard::Refused => {
                self.got.insert(command, Vec::new());
                self.ask();
            }
        }
    }

    fn settings(&self) -> Settings {
        let none = Settings::default();
        let wanted = self.wanted.as_ref().map(InputSetting::field);
        let said = match &self.end {
            End::Read => self.said(),
            End::Open | End::Nothing => None,
            End::Away(error) => {
                let field = wanted.unwrap_or(InputField::PollingRate);
                return Settings {
                    values: vec![(field, Err(error.clone()))],
                    ..none
                };
            }
        };
        let Some(said) = said else {
            return none;
        };
        let mut fields = said.fields();
        fields.retain(|f| wanted.is_none_or(|w| w == *f));
        let offers: Vec<Offer> = fields.iter().map(|f| said.offer(*f)).collect();
        let value = |f: &InputField| (*f, said.value(*f).ok_or(ReadError::NotReported));
        let new = |f: &&InputField| !said.mouse.tried.contains(f);
        Settings {
            values: fields.iter().map(value).collect(),
            not_tried: fields.iter().filter(new).copied().collect(),
            offers,
            ..none
        }
    }
}
