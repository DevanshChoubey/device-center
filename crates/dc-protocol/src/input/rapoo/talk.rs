//! One question or change at a time.

use std::time::Duration;

use super::super::{Exchange, Family, Frame, Model};
use super::models::line_of;
use super::report::report;

/// How often a question is asked. A mouse that wakes up refuses the first, and one of the dialects loses about four in ten.
const SENDS: u8 = 3;
/// The same for a mouse that loses questions.
const SENDS_LOSSY: u8 = 8;
/// The rest before it is asked again.
const AGAIN: Duration = Duration::from_millis(60);
/// The rest after a change, before it is read again.
const SETTLE: Duration = Duration::from_millis(150);

/// What came of a question.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Heard {
    /// Nothing yet: go on with [`Pending::next`].
    NotYet,
    /// The answer, from its state on.
    Value(Vec<u8>),
    /// The receiver or the mouse says that it does not take this, or stays busy: the mouse sleeps or is out of reach.
    Refused,
    /// No answer came.
    Silence,
}

/// One question or change in progress. It ends by itself.
#[derive(Debug)]
pub(super) struct Pending {
    /// The number of it, as in [`super::SENT`].
    pub(super) command: u16,
    report: Vec<u8>,
    left: u8,
    rest: bool,
    done: bool,
}

impl Pending {
    /// A question; in `profile`, when it is about one.
    pub(super) fn question(model: &Model, command: u16, profile: u8) -> Self {
        let line = line_of(model);
        let left = if line.loses_questions() {
            SENDS_LOSSY
        } else {
            SENDS
        };
        Self {
            command,
            report: report(line, model.plug, command, profile, &[]),
            left,
            rest: false,
            done: false,
        }
    }

    /// `None` when there is nothing more to do, also for a report that the guard does not take.
    pub(super) fn next(&mut self, wait: Duration) -> Option<Exchange> {
        if self.done {
            return None;
        }
        if std::mem::take(&mut self.rest) {
            return Some(resting(AGAIN));
        }
        let frame = Frame::new(Family::Rapoo, self.report.clone()).ok()?;
        self.left = self.left.saturating_sub(1);
        Some(Exchange {
            frame: Some(frame),
            wait,
            read: true,
        })
    }

    pub(super) fn answer(&mut self, answer: &[u8]) -> Heard {
        let body = answer.split_first().map_or(&[][..], |(_, body)| body);
        let heard = match body {
            [1, ..] => Heard::Value(body.to_vec()),
            [] => Heard::Silence,
            _ => Heard::Refused,
        };
        self.done = matches!(heard, Heard::Value(_)) || self.left == 0;
        if self.done {
            return heard;
        }
        self.rest = true;
        Heard::NotYet
    }
}

/// A change. Its answer is not looked at: only what is read afterwards counts. It is sent once.
pub(super) fn change(model: &Model, command: u16, profile: u8, data: &[u8]) -> Option<Exchange> {
    let bytes = report(line_of(model), model.plug, command, profile, data);
    let frame = Frame::new(Family::Rapoo, bytes).ok()?;
    Some(Exchange {
        frame: Some(frame),
        wait: SETTLE,
        read: false,
    })
}

pub(super) fn resting(wait: Duration) -> Exchange {
    Exchange {
        frame: None,
        wait,
        read: false,
    }
}
