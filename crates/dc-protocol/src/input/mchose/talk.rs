//! One question or change at a time, in each of the four protocols.

use std::collections::BTreeMap;
use std::time::Duration;

use super::super::{Channel, Exchange, Family, Frame, Model};
use super::{A5, G3, HUB, V3, a5, g3, hub, v3};

/// How often a question is asked; each further time only after no answer came.
const SENDS: u8 = 4;
/// The most reports read after one question: a mouse also says things nobody asked for.
const READS: u8 = 16;

/// The answers so far, by the number of the question.
pub(super) type Got = BTreeMap<u16, Vec<u8>>;

/// A question or a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Ask {
    /// Its number, as in [`super::SENT`].
    pub(super) command: u16,
    /// The whole report.
    pub(super) report: Vec<u8>,
    /// For a change, how long the mouse gets to take it; `None` for a question.
    pub(super) settle: Option<Duration>,
}

impl Ask {
    pub(super) fn question(command: u16, report: Vec<u8>) -> Self {
        Self {
            command,
            report,
            settle: None,
        }
    }

    pub(super) fn change(command: u16, report: Vec<u8>, settle: Duration) -> Self {
        Self {
            command,
            report,
            settle: Some(settle),
        }
    }

    /// What `report` says to this question.
    fn reply(&self, variant: u8, report: &[u8]) -> Reply {
        let value = match variant {
            HUB => hub::answer(self.command, report),
            G3 => g3::answer(self.command, report).map(<[u8]>::to_vec),
            V3 => return v3::reply(self.command, &self.report, report),
            A5 => a5::answer(&self.report, report).map(<[u8]>::to_vec),
            _ => None,
        };
        value.map_or(Reply::Other, Reply::Value)
    }
}

/// What one report is to a question.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Reply {
    /// Its value.
    Value(Vec<u8>),
    /// The mouse does not answer this.
    Refused,
    /// Something else, or not yet.
    Other,
}

/// What an answer did.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Heard {
    /// Not the answer: go on with [`Pending::next`].
    NotYet,
    /// The value.
    Value(Vec<u8>),
    /// No usable answer came.
    Silence,
}

/// One question or change in progress. It ends by itself.
#[derive(Debug)]
pub(super) struct Pending {
    model: &'static Model,
    ask: Ask,
    sends: u8,
    reads: u8,
    sent: bool,
    done: bool,
}

impl Pending {
    pub(super) fn new(model: &'static Model, ask: Ask) -> Self {
        Self {
            model,
            ask,
            sends: 0,
            reads: 0,
            sent: false,
            done: false,
        }
    }

    pub(super) fn command(&self) -> u16 {
        self.ask.command
    }

    /// `None` when there is nothing more to do, also for a report that the guard does not take. A change is sent once and
    /// its answer is not read: only what the mouse says afterwards counts.
    pub(super) fn next(&mut self) -> Option<Exchange> {
        if self.done {
            return None;
        }
        let frame = if self.sent {
            None
        } else {
            self.sends = self.sends.saturating_add(1);
            self.reads = 0;
            self.sent = true;
            Some(Frame::new(Family::Mchose, self.ask.report.clone()).ok()?)
        };
        self.done = self.ask.settle.is_some();
        let wait = match self.ask.settle {
            Some(settle) => settle,
            None if frame.is_some() => self.model.wait,
            None => Duration::ZERO,
        };
        Some(Exchange {
            frame,
            wait,
            read: !self.done,
        })
    }

    pub(super) fn answer(&mut self, report: &[u8]) -> Heard {
        match self.ask.reply(self.model.variant, report) {
            Reply::Value(value) => {
                self.done = true;
                return Heard::Value(value);
            }
            Reply::Refused => {
                self.done = true;
                return Heard::Silence;
            }
            Reply::Other => {}
        }
        self.reads = self.reads.saturating_add(1);
        // A feature report is read once for each question; input reports can be others, which the mouse sends by itself.
        let once = !matches!(self.model.channel, Channel::Interrupt { .. });
        if once || report.is_empty() || self.reads >= READS {
            self.sent = false;
            if self.sends >= SENDS {
                self.done = true;
                return Heard::Silence;
            }
        }
        Heard::NotYet
    }
}
