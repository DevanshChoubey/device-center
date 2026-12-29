//! Which mouse is there, and its battery.

use std::borrow::Cow;

use super::super::{Conversation, Exchange, Found, Model, Plug, Presence};
use super::models::{Mouse, by_cable, that_says};
use super::talk::{Heard, Pending};
use super::{BATTERY, NAME, RECEIVER};

/// Asks for the battery.
#[derive(Debug)]
pub struct Battery {
    model: &'static Model,
    mouse: Option<&'static Mouse>,
    pending: Option<Pending>,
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
            mouse: by_cable(model),
            pending: Some(Pending::question(BATTERY, &[])),
            presence: Presence::NoAnswer,
            percent: None,
            charging: None,
        }
    }

    fn is_receiver(&self) -> bool {
        self.model.plug == Plug::Receiver
    }

    /// What is asked after `command` said `value`.
    fn take(&mut self, command: u16, value: &[u8]) -> Option<Pending> {
        match command {
            BATTERY => {
                self.presence = Presence::On;
                (self.percent, self.charging) = level(value);
                self.is_receiver().then(|| Pending::question(NAME, &[1]))
            }
            NAME => {
                self.mouse = that_says(value);
                None
            }
            // The receiver is there and its mouse says nothing.
            _ => {
                self.presence = Presence::Off;
                None
            }
        }
    }
}

/// The level and whether it charges, of two batteries with four bytes each: state, percent and two for the voltage. Glorious CORE shows the second, the
/// one that is built in; the first is the one that can be taken out of a Model O 3 (`glorious-linux` `821955be`, `src/v3.rs` 185-197 and `README.md`,
/// "Model O3 Wireless"). A state of 0 is none.
fn level(value: &[u8]) -> (Option<u8>, Option<bool>) {
    let (both, _) = value.as_chunks::<4>();
    let there = both.iter().take(2).rev().find(|b| b[0] != 0);
    let Some([state @ 1..=3, percent @ 1..=100, _, _]) = there else {
        return (None, None);
    };
    (Some(*percent), Some(*state == 1))
}

impl Conversation for Battery {
    fn next(&mut self) -> Option<Exchange> {
        self.pending.as_mut()?.next()
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(mut pending) = self.pending.take() else {
            return;
        };
        self.pending = match pending.answer(report) {
            Heard::NotYet => Some(pending),
            Heard::Value(value) => self.take(pending.command, &value),
            Heard::Silence if pending.command == BATTERY && self.is_receiver() => {
                Some(Pending::question(RECEIVER, &[]))
            }
            Heard::Silence => None,
        };
    }

    fn found(&self) -> Vec<Found> {
        vec![Found {
            slot: 0,
            kind: self.model.kind,
            name: self.mouse.map(|m| Cow::Borrowed(m.name)),
            presence: self.presence,
            percent: self.percent,
            charging: self.charging,
        }]
    }
}
