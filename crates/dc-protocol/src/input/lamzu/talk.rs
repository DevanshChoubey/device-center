//! One question or change at a time.

use std::time::Duration;

use super::super::{Exchange, Family, Frame};
use super::report::{Reply, reply, report};

/// How often a question is sent. The first answer after a change can be an older one (`DenzoNL/lamzuctl` `d16e85ae`, `PROTOCOL.md` 202).
const SENDS: u8 = 4;
/// How often the answer is read again before the mouse is said to sleep: about half a second, as Lamzu's app waits.
const READS: u8 = 30;
/// The rest between two readings, and before the first.
const PACE: Duration = Duration::from_millis(15);

/// What came of a question.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Heard {
    /// Nothing yet: go on with [`Pending::next`].
    NotYet,
    /// The answer, from what the command has with it on.
    Value(Vec<u8>),
    /// It stays busy: the mouse sleeps or is out of reach.
    Busy,
    /// It does not take this.
    Refused,
}

/// One question or change in progress. It ends by itself.
#[derive(Debug)]
pub(super) struct Pending {
    /// The number of it, as in [`super::SENT`].
    pub(super) command: u16,
    report: Vec<u8>,
    sends: u8,
    reads: u8,
    send: bool,
    done: bool,
}

impl Pending {
    /// A question.
    pub(super) fn question(command: u16, data: &[u8]) -> Self {
        Self {
            sends: SENDS,
            ..Self::change(command, data)
        }
    }

    /// A change: it is sent once.
    pub(super) fn change(command: u16, data: &[u8]) -> Self {
        Self {
            command,
            report: report(command, data),
            sends: 1,
            reads: 0,
            send: true,
            done: false,
        }
    }

    /// `None` when there is nothing more to do, also for a report that the guard does not take.
    pub(super) fn next(&mut self) -> Option<Exchange> {
        if self.done {
            return None;
        }
        let frame = if std::mem::take(&mut self.send) {
            self.sends = self.sends.saturating_sub(1);
            Some(Frame::new(Family::Lamzu, self.report.clone()).ok()?)
        } else {
            None
        };
        Some(Exchange {
            frame,
            wait: PACE,
            read: true,
        })
    }

    pub(super) fn answer(&mut self, said: &[u8]) -> Heard {
        self.reads = self.reads.saturating_add(1);
        let heard = match reply(&self.report, said) {
            Reply::Value(value) => Heard::Value(value),
            Reply::Busy if self.reads < READS => return Heard::NotYet,
            Reply::Busy => Heard::Busy,
            Reply::Other if self.sends > 0 => {
                self.send = true;
                return Heard::NotYet;
            }
            Reply::Other => Heard::Refused,
        };
        self.done = true;
        heard
    }
}

pub(super) fn resting(wait: Duration) -> Exchange {
    Exchange {
        frame: None,
        wait,
        read: false,
    }
}
