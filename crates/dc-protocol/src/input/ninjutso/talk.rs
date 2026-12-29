//! One question or change at a time.

use std::time::Duration;

use super::super::{Exchange, Family, Frame};
use super::report::{reply, report};

/// How often a question is sent: an answer can be missing or an older one, and a TEN needed five after its rate was changed (`ninjutso-rs`
/// `3865bc40`, `src/device.rs` 24-31).
const SENDS: u8 = 6;
/// The rest before each further time.
const AGAIN: Duration = Duration::from_millis(60);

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
    /// The stage that is asked for; 0 for every other question.
    pub(super) stage: u8,
    report: Vec<u8>,
    sends: u8,
    rest: bool,
    done: bool,
    change: bool,
}

impl Pending {
    /// A question.
    pub(super) fn question(command: u16, profile: u8, data: &[u8]) -> Self {
        Self {
            command,
            stage: data.first().copied().unwrap_or(0),
            report: report(command, profile, data),
            sends: SENDS,
            rest: false,
            done: false,
            change: false,
        }
    }

    /// A change: it is sent once, and what counts is what is read afterwards.
    pub(super) fn change(command: u16, profile: u8, data: &[u8]) -> Self {
        Self {
            sends: 1,
            change: true,
            ..Self::question(command, profile, data)
        }
    }

    /// `None` when there is nothing more to do, also for a report that the guard does not take.
    pub(super) fn next(&mut self) -> Option<Exchange> {
        if self.done || self.sends == 0 {
            return None;
        }
        if std::mem::take(&mut self.rest) {
            return Some(resting(AGAIN));
        }
        self.sends = self.sends.saturating_sub(1);
        self.done = self.change;
        Some(Exchange {
            frame: Some(Frame::new(Family::Ninjutso, self.report.clone()).ok()?),
            wait: if self.change { AGAIN } else { Duration::ZERO },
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
        self.rest = true;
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
