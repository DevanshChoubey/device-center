//! One question or change at a time.

use std::collections::BTreeMap;
use std::time::Duration;

use super::super::{Channel, Exchange, Family, Frame, Model};
use super::report::{reply, report};
use super::{LIGHT, PAIRS, SENSOR};

/// How often a question is asked. A mouse that wakes up often refuses the first, and one behind a receiver can leave it without an
/// answer (`RIGStats` `0cc3106d`, `docs/control-architecture.md` 1875; `OpenMouse` `docs/asus-harpe-ace-mini.md`, "Sleep and refusals").
const SENDS: u8 = 3;
/// How long a mouse gets to wake up before it is asked again.
const WAKING: Duration = Duration::from_millis(40);
/// The most reports read after one question: a mouse also says things nobody asked for, and a receiver repeats an older answer.
const READS: u8 = 8;
/// The rest after a change, before anything else is sent. A receiver drops what comes at once.
const SETTLE: Duration = Duration::from_millis(60);

/// The same after one whose answer nobody read: the helper program closes the interface after a change. It is longer than an answer took
/// by the Omni receiver ([`super::LIMIT`]).
const UNHEARD: Duration = Duration::from_millis(300);

/// The answers so far, without the number of the report, by command and by what selects a part of it.
pub(super) type Got = BTreeMap<(u16, u8), Vec<u8>>;

/// What an answer has for `command` and `part`; empty for one that did not come.
pub(super) fn said(got: &Got, command: u16, part: u8) -> Option<&[u8]> {
    let answer = got.get(&(command, part)).map(Vec::as_slice);
    answer.filter(|a| !a.is_empty())
}

/// What one report is to a question.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Reply {
    /// The answer, without the number of the report.
    Value(Vec<u8>),
    /// The mouse sleeps, is out of reach, or does not take it.
    Refused,
    /// Something else, or not yet.
    Other,
}

/// A question or a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Ask {
    /// Its number, as in [`super::SENT`], and what selects a part of it.
    pub(super) what: (u16, u8),
    rest: Vec<u8>,
    change: bool,
}

impl Ask {
    /// A question. Only those for the sensor and the light have a `part`; others get `rest` as it is.
    pub(super) fn question(command: u16, part: u8) -> Self {
        let rest = match command {
            SENSOR | LIGHT => vec![part],
            super::BOOSTER => vec![2],
            _ => Vec::new(),
        };
        Self {
            what: (command, part),
            rest,
            change: false,
        }
    }

    pub(super) fn change(command: u16, rest: Vec<u8>) -> Self {
        Self {
            what: (command, 0),
            rest,
            change: true,
        }
    }
}

/// What an answer did.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Heard {
    /// Not the answer: go on with [`Pending::next`].
    NotYet,
    /// The answer. For a change, the mouse repeated it.
    Value(Vec<u8>),
    /// It refused.
    Refused,
    /// No usable answer came.
    Silence,
}

/// One question or change in progress. It ends by itself.
#[derive(Debug)]
pub(super) struct Pending {
    pub(super) ask: Ask,
    report: Vec<u8>,
    any_zone: bool,
    sends: u8,
    reads: u8,
    next: Next,
}

/// What a [`Pending`] does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Next {
    /// It is sent.
    Send,
    /// The mouse refused, and gets a moment before it is asked again ([`WAKING`]).
    Wake,
    /// The answer is read.
    Hear,
    Done,
}

impl Pending {
    /// `any_zone`: see [`reply`].
    pub(super) fn new(model: &Model, ask: Ask, any_zone: bool) -> Self {
        Self {
            report: report(number(model), ask.what.0, &ask.rest),
            ask,
            any_zone,
            sends: 0,
            reads: 0,
            next: Next::Send,
        }
    }

    /// `None` when there is nothing more to do, also for a report that the guard does not take. A change is sent once.
    pub(super) fn next(&mut self) -> Option<Exchange> {
        match self.next {
            Next::Send => {}
            Next::Wake => {
                self.next = Next::Send;
                return Some(resting(WAKING));
            }
            Next::Hear => {
                return Some(Exchange {
                    frame: None,
                    wait: Duration::ZERO,
                    read: true,
                });
            }
            Next::Done => return None,
        }
        let frame = Frame::new(Family::Asus, self.report.clone()).ok()?;
        self.sends = self.sends.saturating_add(1);
        self.reads = 0;
        self.next = Next::Hear;
        Some(Exchange {
            frame: Some(frame),
            wait: Duration::ZERO,
            read: true,
        })
    }

    pub(super) fn answer(&mut self, report: &[u8]) -> Heard {
        match reply(&self.report, report, self.any_zone) {
            Reply::Value(value) => {
                self.next = Next::Done;
                return Heard::Value(value);
            }
            Reply::Refused => return self.again(Heard::Refused),
            Reply::Other => {}
        }
        self.reads = self.reads.saturating_add(1);
        if report.is_empty() || self.reads >= READS {
            return self.again(Heard::Silence);
        }
        Heard::NotYet
    }

    /// Asks once more, or ends with `heard`. The receiver itself has nothing to wake up.
    fn again(&mut self, heard: Heard) -> Heard {
        if self.ask.change
            || self.sends >= SENDS
            || self.ask.what.0 == PAIRS && heard == Heard::Refused
        {
            self.next = Next::Done;
            return heard;
        }
        self.next = if heard == Heard::Refused {
            Next::Wake
        } else {
            Next::Send
        };
        Heard::NotYet
    }
}

/// The rest after a change, whose answer was `heard` or not.
pub(super) fn settled(heard: bool) -> Duration {
    if heard { SETTLE } else { UNHEARD }
}

pub(super) fn resting(wait: Duration) -> Exchange {
    Exchange {
        frame: None,
        wait,
        read: false,
    }
}

/// The number of the reports to the mouse on the interface of `model`.
fn number(model: &Model) -> u8 {
    match model.channel {
        Channel::Interrupt { reports, .. } => reports.last().map_or(0, |r| r.0),
        Channel::Feature(_)
        | Channel::Both { .. }
        | Channel::Numbered(_)
        | Channel::Fetched { .. }
        | Channel::Commands { .. } => 0,
    }
}
