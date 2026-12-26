//! Questions to one mouse about its macros and their answers.
//!
//! The conversation is a walk over the answers so far; the first question without one is sent next. A question is asked
//! again while the mouse says that it is busy. A write never is: only its answer is read again, until it is "done" or
//! refused (`docs/research/stored-macros.md`).

use std::collections::BTreeMap;
use std::time::Duration;

use dc_core::ReadError;

use super::super::super::settings::{Command, PROFILES};
use super::super::super::{
    AGAIN, CHECKSUM, CLASS, ID, LENGTH, QUESTIONS, READS, REPORT, STATUS, TRANSACTION, checksum,
    report,
};
use super::super::{ARGS, ARGS_LEN, GET, STORE};
use super::proof::{self, MacroUse};
use crate::input::guard::{Frame, Purpose};
use crate::input::macros::MacroOutcome;
use crate::input::{Exchange, Family, Model};

/// How often a mouse that is busy is asked again, and the pause before.
const BUSY: u8 = 40;
pub(super) const PAUSE: Duration = Duration::from_millis(25);
/// How often it must refuse a question. One refusal can be of the moment.
const REFUSALS: u8 = 2;

/// A question or a write. The same one can be asked again in a later round.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::input::razer::buttons) struct Key {
    pub(in crate::input::razer::buttons) id: u16,
    pub(in crate::input::razer::buttons) arguments: Vec<u8>,
    pub(in crate::input::razer::buttons) round: u32,
}

/// What the walk needs next.
#[derive(Debug, Clone)]
pub(super) struct Need {
    pub(super) key: Key,
    /// The wait before it is sent.
    pub(super) pause: Duration,
    /// Why this write is allowed; `None` for a question.
    pub(super) by: Option<MacroUse>,
}

/// Why the walk does not go on.
#[derive(Debug)]
pub(super) enum Halt {
    Need(Box<Need>),
    Stop(Box<MacroOutcome>),
}

pub(super) type Walk<T> = Result<T, Halt>;

pub(super) fn stop<T>(outcome: MacroOutcome) -> Walk<T> {
    Err(Halt::Stop(Box::new(outcome)))
}

/// Why there is no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum No {
    Refused,
    Silent,
}

pub(super) type Reply = Result<Vec<u8>, No>;

/// Whether a write was answered with "done". One that was answered with "busy" may have been dropped.
pub(super) fn is_done(reply: &Reply) -> bool {
    reply.as_ref().is_ok_and(|said| !said.is_empty())
}

/// What is out.
#[derive(Debug)]
struct Out {
    need: Need,
    paused: bool,
    sent: bool,
    write: bool,
    reads: u8,
    questions: u8,
    /// How often it said that it is busy.
    busy: u8,
    refusals: u8,
}

/// What an answer says.
pub(in crate::input::razer::buttons) enum Heard {
    Said(Vec<u8>),
    Busy,
    Asleep,
    Refused,
    /// Not answered yet, or an answer to something else.
    NotYet,
}

#[derive(Debug)]
pub(super) struct Line {
    model: &'static Model,
    transaction: u8,
    answers: BTreeMap<Key, Reply>,
    out: Option<Out>,
    /// Whether a write went out.
    wrote: bool,
    /// The guard refused a report: nothing more is sent.
    broken: bool,
}

impl Line {
    pub(super) fn new(model: &'static Model, transaction: u8) -> Self {
        Self {
            model,
            transaction,
            answers: BTreeMap::new(),
            out: None,
            wrote: false,
            broken: false,
        }
    }

    pub(super) fn wrote(&self) -> bool {
        self.wrote
    }

    /// Whether a question with this number is out.
    pub(super) fn is_asking(&self, id: u16) -> bool {
        self.out.as_ref().is_some_and(|o| o.need.key.id == id)
    }

    /// Why nothing usable came.
    pub(super) fn why(&self) -> ReadError {
        if self.broken {
            ReadError::FeatureNotOnModel
        } else {
            ReadError::NoReply
        }
    }

    /// The answer, when it was asked already.
    pub(super) fn heard(&self, key: &Key) -> Option<&Reply> {
        self.answers.get(key)
    }

    pub(super) fn ask(&self, need: Need) -> Walk<Reply> {
        match self.answers.get(&need.key) {
            Some(reply) => Ok(reply.clone()),
            None if self.broken => Ok(Err(No::Silent)),
            None => Err(Halt::Need(Box::new(need))),
        }
    }

    pub(super) fn begin(&mut self, need: Need) -> Option<Exchange> {
        self.out = Some(Out {
            paused: need.pause.is_zero(),
            need,
            sent: false,
            write: false,
            reads: 0,
            questions: 0,
            busy: 0,
            refusals: 0,
        });
        self.go_on()
    }

    /// The next exchange about what is out, when something is.
    pub(super) fn go_on(&mut self) -> Option<Exchange> {
        let out = self.out.as_mut()?;
        if out.sent {
            return Some(Exchange {
                frame: None,
                wait: if out.busy > 0 { PAUSE } else { AGAIN },
                read: true,
            });
        }
        if !out.paused {
            out.paused = true;
            return Some(Exchange {
                frame: None,
                wait: out.need.pause,
                read: false,
            });
        }
        let key = &out.need.key;
        let command = Command::new(key.id, proof::length(key), key.arguments.clone());
        let bytes = report(self.transaction, &command);
        let frame = match &out.need.by {
            None => Frame::new(Family::Razer, bytes),
            Some(by) => Frame::razer_macro(bytes, by),
        };
        let Ok(frame) = frame else {
            self.out = None;
            self.broken = true;
            return None;
        };
        out.write = matches!(frame.command().purpose, Purpose::Change { .. });
        self.wrote |= out.write;
        out.sent = true;
        out.reads = 0;
        out.questions = out.questions.saturating_add(1);
        Some(Exchange {
            wait: if out.write { STORE } else { self.model.wait },
            frame: Some(frame),
            read: true,
        })
    }

    fn take(&mut self, reply: Reply) {
        if let Some(out) = self.out.take() {
            self.answers.insert(out.need.key, reply);
        }
    }

    pub(super) fn answer(&mut self, bytes: &[u8]) {
        let Some(key) = self.out.as_ref().filter(|o| o.sent).map(|o| &o.need.key) else {
            return;
        };
        let heard = hear(self.transaction, key, bytes);
        let Some(out) = self.out.as_mut() else { return };
        let last = out.questions >= QUESTIONS;
        match heard {
            Heard::Said(said) => self.take(Ok(said)),
            // It works on it, or never looked at it. Only the answer is read again, for a limited time: the write is never
            // sent again. When it stays busy nothing counts as said (`is_done`).
            Heard::Busy if out.write => {
                out.busy = out.busy.saturating_add(1);
                if out.busy >= BUSY {
                    self.take(Ok(Vec::new()));
                }
            }
            Heard::Busy => {
                out.busy = out.busy.saturating_add(1);
                if out.busy >= BUSY {
                    return self.take(Err(No::Silent));
                }
                out.sent = false;
                out.paused = false;
                out.need.pause = PAUSE;
                // It answers, so this is not one of the questions without an answer.
                out.questions = 0;
            }
            Heard::Refused => {
                out.refusals = out.refusals.saturating_add(1);
                if out.write || out.refusals >= REFUSALS {
                    return self.take(Err(No::Refused));
                }
                // A refusal of the moment is over after a pause.
                out.sent = false;
                out.paused = false;
                out.need.pause = PAUSE;
            }
            Heard::Asleep if out.write || last => self.take(Err(No::Silent)),
            Heard::Asleep => out.sent = false,
            Heard::NotYet => {
                out.reads = out.reads.saturating_add(1);
                if out.reads < READS {
                    return;
                }
                if out.write || last {
                    self.take(Err(No::Silent));
                } else {
                    out.sent = false;
                }
            }
        }
    }
}

/// What an answer of the mouse with this transaction id says about `key`.
pub(in crate::input::razer::buttons) fn hear(transaction: u8, key: &Key, answer: &[u8]) -> Heard {
    let at = |i: usize| answer.get(i).copied();
    let [class, id] = key.id.to_be_bytes();
    let ours = answer.len() == REPORT
        && at(TRANSACTION) == Some(transaction)
        && (at(CLASS), at(ID)) == (Some(class), Some(id));
    let (true, Some(said)) = (ours, answer.get(ARGS..CHECKSUM)) else {
        return Heard::NotYet;
    };
    match at(STATUS) {
        Some(1 | 3..=5) if names_another(key, said) => Heard::NotYet,
        Some(1) => Heard::Busy,
        Some(2) if at(CHECKSUM) == Some(checksum(answer)) && repeats(key, answer, said) => {
            Heard::Said(said.to_vec())
        }
        Some(3 | 5) => Heard::Refused,
        Some(4) => Heard::Asleep,
        _ => Heard::NotYet,
    }
}

/// Whether an answer that says nothing is about another macro or button than the one that was asked for. One that names
/// nothing at all is taken as an answer.
fn names_another(key: &Key, said: &[u8]) -> bool {
    match key.id {
        proof::STORAGE | proof::COUNT | PROFILES => false,
        _ => {
            let named = said.get(..2);
            named != Some(&[0, 0]) && named != key.arguments.get(..2)
        }
    }
}

/// Whether the answer is about what was asked. Those about the whole memory and the profiles repeat nothing.
fn repeats(key: &Key, answer: &[u8], said: &[u8]) -> bool {
    let same = |n: usize| {
        said.get(..n)
            .is_some_and(|s| key.arguments.get(..n) == Some(s))
    };
    match key.id {
        proof::STORAGE | proof::COUNT | PROFILES => true,
        // Number, offset and how many bytes.
        proof::READ => same(7),
        GET => answer.get(LENGTH) == Some(&ARGS_LEN) && same(2),
        // The number of the macro, or where the list begins.
        _ => same(2),
    }
}
