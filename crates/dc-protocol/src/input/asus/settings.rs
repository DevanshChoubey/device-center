//! The settings of these mice. A change is one report for each thing that differs; with it goes back, as it was read a moment ago,
//! whatever else that report holds. Then it is read again, a few times if the mouse still says the old value. Only what the mouse
//! confirms is stored, with a report of its own, and read once more. No change is sent twice.

use std::collections::VecDeque;
use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::{InputField, InputSetting, Offer};

use super::super::settings::{Dialog, Settings};
use super::super::{Exchange, Model};
use super::battery::{first_question, paired};
use super::models::{Item, OMNI_RECEIVER, STAGE, Traits, behind_omni, traits};
use super::talk::{Ask, Got, Heard, Pending, resting, settled};
use super::values::{Said, offer_of, question, value, writes};
use super::{PAIRS, SAVE, carries_a_keyboard, left_out};

/// How often the setting is read after a change, until the mouse says the new value.
const ROUNDS: u8 = 4;
/// The rest before each further time.
const REST: Duration = Duration::from_millis(300);

/// Where the dialog is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum At {
    /// Asking the Omni receiver which mouse it has.
    Receiver,
    /// Reading, before a change or without one.
    Before,
    /// Sending what changes it.
    Write,
    /// Reading after the change, so often.
    After(u8),
    /// Storing it.
    Store,
    /// Reading once more after that.
    Stored,
    Done,
}

/// How it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
enum End {
    /// Everything that was to be read is.
    Read,
    /// The mouse has no settings that are known, or nothing was sent because it cannot be asked for this.
    Nothing,
    /// It is not there.
    Away(ReadError),
}

#[derive(Debug)]
struct Talk {
    model: &'static Model,
    traits: Option<&'static Traits>,
    wanted: Option<InputSetting>,
    /// What is read: everything, or the setting that changes.
    items: Vec<Item>,
    at: At,
    end: End,
    pending: Option<Pending>,
    got: Got,
    writes: VecDeque<Ask>,
    rest: Option<Duration>,
}

/// Asks for every setting; `None` for a mouse of which none is known.
#[must_use]
pub fn read(model: &'static Model) -> Option<Box<dyn Dialog>> {
    talk(model, None)
}

/// Changes one setting. The dialog reads it again first, and writes only what the mouse then still takes. `known` is what [`read`]
/// learned.
#[must_use]
pub fn change(
    model: &'static Model,
    known: &Settings,
    wanted: &InputSetting,
) -> Option<Box<dyn Dialog>> {
    if known.moves_stage(wanted) {
        return None;
    }
    talk(model, Some(wanted.clone()))
}

fn talk(model: &'static Model, wanted: Option<InputSetting>) -> Option<Box<dyn Dialog>> {
    let omni = model.product == OMNI_RECEIVER;
    let known = traits(model.product).filter(|t| t.has_settings());
    // The page of a receiver that has none says why ([`left_out`]).
    if !omni && known.is_none() && left_out(model).is_none() {
        return None;
    }
    let mut talk = Talk {
        model,
        traits: None,
        wanted,
        items: Vec::new(),
        at: At::Done,
        end: End::Nothing,
        pending: None,
        got: Got::new(),
        writes: VecDeque::new(),
        rest: None,
    };
    if omni {
        talk.at = At::Receiver;
        talk.ask(first_question(model));
    } else if let Some(known) = known {
        talk.with(known);
    }
    Some(Box::new(talk))
}

impl Talk {
    fn ask(&mut self, ask: Ask) {
        let any_zone = self.traits.is_some_and(|t| t.lights.any_zone);
        self.pending = Some(Pending::new(self.model, ask, any_zone));
    }

    /// The mouse is known: reads what is needed.
    fn with(&mut self, traits: &'static Traits) {
        self.items = traits.items();
        if let Some(wanted) = &self.wanted {
            self.items.retain(|i| i.field() == wanted.field());
        }
        self.traits = Some(traits);
        if self.items.is_empty() {
            return self.stop(End::Nothing);
        }
        self.begin(At::Before);
    }

    fn begin(&mut self, at: At) {
        self.at = at;
        self.got.clear();
        self.go_on();
    }

    fn stop(&mut self, end: End) {
        self.pending = None;
        self.at = At::Done;
        self.end = end;
    }

    fn said(&self) -> Option<Said<'_>> {
        let traits = self.traits?;
        Some(Said {
            traits,
            omni: self.model.product == OMNI_RECEIVER,
            got: &self.got,
        })
    }

    fn now(&self) -> Option<InputSetting> {
        value(self.said()?, *self.items.first()?)
    }

    /// The next question of this round, or what follows when everything is read.
    fn go_on(&mut self) {
        let next = self.said().and_then(|m| question(m, &self.items));
        if let Some(ask) = next {
            return self.ask(ask);
        }
        self.pending = None;
        let has_it = self.now().is_some() && self.now() == self.wanted;
        match (self.at, &self.wanted) {
            (At::Before, Some(_)) => self.write(),
            (At::After(_), Some(InputSetting::Profile(_))) if has_it => self.stop(End::Read),
            (At::After(_), Some(_)) if has_it => {
                self.at = At::Store;
                self.ask(Ask::change(SAVE, Vec::new()));
            }
            (At::After(round), Some(_)) if round < ROUNDS => {
                self.rest = Some(REST);
                self.begin(At::After(round.saturating_add(1)));
            }
            (_, _) => self.stop(End::Read),
        }
    }

    fn write(&mut self) {
        let sends = self.wanted.as_ref().and_then(|wanted| {
            let said = self.said()?;
            // The mouse that is there now may take less than the one that was read before.
            let offer = offer_of(said, *self.items.first()?);
            offer.takes(wanted).then(|| writes(said, wanted))?
        });
        match sends {
            None => self.stop(End::Nothing),
            // It has it already.
            Some(sends) if sends.is_empty() => self.stop(End::Read),
            Some(sends) => {
                self.writes = sends.into();
                self.at = At::Write;
                self.write_next();
            }
        }
    }

    fn write_next(&mut self) {
        match self.writes.pop_front() {
            Some(ask) => self.ask(ask),
            None => self.begin(At::After(1)),
        }
    }

    /// The mouse repeated a change, or did not. Only what it says afterwards counts. After one that it refused the others are not sent.
    /// Silence is no refusal where the helper program may be between: that gives no answer to a change.
    fn wrote(&mut self, heard: &Heard) {
        let silent = *heard == Heard::Silence;
        let repeated = matches!(heard, Heard::Value(_)) || silent && carries_a_keyboard(self.model);
        self.rest = Some(settled(!silent));
        match self.at {
            At::Write if repeated => self.write_next(),
            At::Write => {
                self.writes.clear();
                self.begin(At::After(1));
            }
            At::Receiver | At::Before | At::After(_) | At::Store | At::Stored | At::Done => {
                self.begin(At::Stored);
            }
        }
    }

    fn take(&mut self, what: (u16, u8), answer: Vec<u8>) {
        if what.0 != PAIRS {
            self.got.insert(what, answer);
            return self.go_on();
        }
        // One we do not know is not asked for anything.
        let mouse = paired(&answer).and_then(behind_omni).and_then(traits);
        match mouse.filter(|t| t.has_settings()) {
            Some(mouse) => self.with(mouse),
            None => self.stop(End::Nothing),
        }
    }

    /// No answer to a question came. When the first one was refused the mouse sleeps; another one it does not know, and what that would have
    /// said is not reported.
    fn unanswered(&mut self, what: (u16, u8), refused: bool) {
        if self.got.is_empty() || !refused {
            let why = if refused {
                ReadError::NotConnected
            } else {
                ReadError::NoReply
            };
            return self.stop(End::Away(why));
        }
        self.got.insert(what, Vec::new());
        self.go_on();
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
        let Some(mut pending) = self.pending.take() else {
            return;
        };
        let changes = matches!(self.at, At::Write | At::Store);
        match pending.answer(report) {
            Heard::NotYet => self.pending = Some(pending),
            heard @ (Heard::Value(_) | Heard::Refused | Heard::Silence) if changes => {
                self.wrote(&heard);
            }
            Heard::Value(answer) => self.take(pending.ask.what, answer),
            Heard::Refused => self.unanswered(pending.ask.what, true),
            Heard::Silence => self.unanswered(pending.ask.what, false),
        }
    }

    fn settings(&self) -> Settings {
        let none = Settings::default();
        match &self.end {
            End::Read => {}
            End::Nothing => return none,
            End::Away(error) => {
                let field = self.wanted.as_ref().map(InputSetting::field);
                let field = field.unwrap_or(InputField::PollingRate);
                return Settings {
                    values: vec![(field, Err(error.clone()))],
                    ..none
                };
            }
        }
        let Some(said) = self.said() else {
            return none;
        };
        let offers: Vec<Offer> = self.items.iter().map(|i| offer_of(said, *i)).collect();
        let values = self.items.iter();
        let values = values.map(|i| (i.field(), value(said, *i).ok_or(ReadError::NotReported)));
        let new = |o: &&Offer| {
            let tried = Item::of(o.field).is_some_and(|i| said.traits.is_tried(i));
            o.read_only.is_none() && !tried
        };
        Settings {
            values: values.collect(),
            not_tried: offers.iter().filter(new).map(|o| o.field).collect(),
            stage_by_button: !said.traits.can(STAGE),
            offers,
            ..none
        }
    }
}
