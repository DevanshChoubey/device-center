//! Asking a mouse for its battery, and a receiver that several mice come with first which one it has.

use std::borrow::Cow;

use super::super::{Conversation, Exchange, Found, Model, Plug, Presence};
use super::models::{Mouse, is_shared, mouse, that_is};
use super::talk::{Heard, Pending};
use super::{BATTERY, PAIRED};

/// The first question to `model`.
pub(super) fn first_question(model: &Model) -> Pending {
    if is_shared(model) {
        Pending::question(PAIRED, &[2])
    } else {
        Pending::question(BATTERY, &[])
    }
}

/// The mouse in an answer to [`PAIRED`]: its two USB ids by its cable, after two other bytes.
pub(super) fn who(said: &[u8]) -> Option<&'static Mouse> {
    let [_, _, a, b, c, d, ..] = said else {
        return None;
    };
    that_is((u16::from_be_bytes([*a, *b]), u16::from_be_bytes([*c, *d])))
}

/// Asks for the battery.
#[derive(Debug)]
pub struct Battery {
    model: &'static Model,
    mouse: Option<&'static Mouse>,
    pending: Pending,
    presence: Presence,
    percent: Option<u8>,
    charging: Option<bool>,
}

impl Battery {
    /// For `model`.
    #[must_use]
    pub fn new(model: &'static Model) -> Self {
        Self {
            model,
            mouse: mouse(model),
            pending: first_question(model),
            presence: Presence::NoAnswer,
            percent: None,
            charging: None,
        }
    }

    fn take(&mut self, said: &[u8]) {
        if self.pending.command == PAIRED {
            self.mouse = who(said);
            // The battery is asked for in the same way on every one of them, also on one that is not listed.
            self.pending = Pending::question(BATTERY, &[]);
            return;
        }
        let [charging @ 0..=1, percent @ 0..=100, ..] = said else {
            return;
        };
        self.presence = Presence::On;
        // 0 and not charging is no battery that still answers.
        let there = *percent > 0 || *charging == 1;
        self.percent = there.then_some(*percent);
        self.charging = there.then_some(*charging == 1);
    }
}

impl Conversation for Battery {
    fn next(&mut self) -> Option<Exchange> {
        self.pending.next()
    }

    fn answer(&mut self, report: &[u8]) {
        match self.pending.answer(report) {
            Heard::Value(said) => self.take(&said),
            // The receiver answers for itself; what it says of a mouse that is not there is only that.
            Heard::Busy if self.model.plug == Plug::Receiver => self.presence = Presence::Off,
            Heard::Busy | Heard::Refused | Heard::NotYet => {}
        }
    }

    fn found(&self) -> Vec<Found> {
        let other = self.mouse.filter(|_| is_shared(self.model));
        vec![Found {
            slot: 0,
            kind: self.model.kind,
            name: other.map(|m| Cow::Owned(format!("{} {}", m.maker(), m.name))),
            presence: self.presence,
            percent: self.percent,
            charging: self.charging,
        }]
    }
}
