//! One question or change at a time.

use std::time::Duration;

use super::super::{Exchange, Family, Frame};
use super::report::{reply, report};

/// How often a question is sent: about one in twenty is not heard (`glorious-model-o3-tools` `518282c7`, `o3.py`, `query`).
const SENDS: u8 = 4;
/// The rest after a change (the same, `write`).
const SETTLE: Duration = Duration::from_millis(150);

/// What came of a question.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Heard {
    /// Nothing yet: go on with [`Pending::next`].
    NotYet,
    /// What the answer says.
    Value(Vec<u8>),
    /// No answer to this came.
    Silence,
}

/// One question or change in progress. It ends by itself.
#[derive(Debug)]
pub(super) struct Pending {
    pub(super) command: u16,
    report: Vec<u8>,
    sends: u8,
    done: bool,
    change: bool,
}

impl Pending {
    /// A question.
    pub(super) fn question(command: u16, data: &[u8]) -> Self {
        Self {
            command,
            report: report(command, data),
            sends: SENDS,
            done: false,
            change: false,
        }
    }

    /// A change: it is sent once, and what counts is what is read afterwards.
    pub(super) fn change(command: u16, data: &[u8]) -> Self {
        Self {
            sends: 1,
            change: true,
            ..Self::question(command, data)
        }
    }

    /// `None` when there is nothing more to do, also for a report that the guard does not take.
    pub(super) fn next(&mut self) -> Option<Exchange> {
        if self.done || self.sends == 0 {
            return None;
        }
        self.sends = self.sends.saturating_sub(1);
        self.done = self.change;
        Some(Exchange {
            frame: Some(Frame::new(Family::Glorious, self.report.clone()).ok()?),
            wait: if self.change { SETTLE } else { Duration::ZERO },
            read: !self.change,
        })
    }

    pub(super) fn is_change(&self) -> bool {
        self.change
    }

    pub(super) fn answer(&mut self, said: &[u8]) -> Heard {
        if let Some(value) = reply(&self.report, said) {
            self.done = true;
            return Heard::Value(value.to_vec());
        }
        if self.sends == 0 {
            self.done = true;
            return Heard::Silence;
        }
        Heard::NotYet
    }
}

pub(super) fn resting(wait: Duration) -> Exchange {
    Exchange {
        frame: None,
        wait,
        read: false,
    }
}
