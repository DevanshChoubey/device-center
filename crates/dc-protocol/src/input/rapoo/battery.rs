//! Asking a mouse for its battery, and a receiver first which mouse it has.

use std::borrow::Cow;

use super::super::{Conversation, Exchange, Found, Model, Plug, Presence};
use super::models::{Line, Mouse, line_of, mouse, that_is};
use super::talk::{Heard, Pending};
use super::{BATTERY, INFO};

/// The first question to `model`: by a receiver of an `nRF54` mouse which mouse it has, else for the battery.
pub(super) fn first_question(model: &Model) -> Pending {
    let asks = line_of(model) == Line::Nordic && model.plug == Plug::Receiver;
    Pending::question(model, if asks { INFO } else { BATTERY }, 0)
}

/// The mouse in an answer to [`INFO`]: the state, the version in two bytes, two zeros, and the id that it has by its cable.
pub(super) fn who(said: &[u8]) -> Option<&'static Mouse> {
    let [1, _, _, 0, 0, low, high, ..] = said else {
        return None;
    };
    that_is(u16::from_le_bytes([*low, *high])).filter(|m| m.line == Line::Nordic)
}

/// Asks for the battery.
#[derive(Debug)]
pub struct Battery {
    model: &'static Model,
    /// The mouse, as far as it is known.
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
            mouse: mouse(model.product),
            pending: first_question(model),
            presence: Presence::NoAnswer,
            percent: None,
            charging: None,
        }
    }

    fn take(&mut self, said: &[u8]) {
        if self.pending.command == INFO {
            self.mouse = who(said);
            // Behind this receiver is a mouse we do not know: it is there, and that is all.
            self.presence = Presence::On;
            if self.mouse.is_some() {
                self.pending = Pending::question(self.model, BATTERY, 0);
            }
            return;
        }
        // The state, 1 without and 2 with the charger, and the percentage. Any other answer has 0 or a version in the second place.
        let [1, power @ 1..=3, percent @ 0..=100, rest @ ..] = said else {
            return;
        };
        let line = line_of(self.model);
        // On this one another answer can have the last battery in its head.
        if line == Line::Office && rest.iter().any(|b| *b != 0) {
            return;
        }
        self.presence = Presence::On;
        // By the cable 1 also stands for "not known": `baoru0908/rapoo-vt2-hid-protocol` `132cb3c5`, `docs/battery.md` 5. 0 is no
        // battery that still answers.
        let least = if self.model.plug == Plug::Cable { 2 } else { 1 };
        self.percent = (*percent >= least).then_some(*percent);
        self.charging = match power {
            1 if self.model.charging => Some(false),
            2 if self.model.charging => Some(true),
            _ => None,
        };
    }
}

impl Conversation for Battery {
    fn next(&mut self) -> Option<Exchange> {
        self.pending.next(self.model.wait)
    }

    fn answer(&mut self, report: &[u8]) {
        match self.pending.answer(report) {
            Heard::Value(said) => self.take(&said),
            // A receiver says so of a mouse that sleeps, is switched off or uses its cable.
            Heard::Refused
                if self.model.plug == Plug::Receiver && self.presence != Presence::On =>
            {
                self.presence = Presence::Off;
            }
            Heard::Refused | Heard::Silence | Heard::NotYet => {}
        }
    }

    fn found(&self) -> Vec<Found> {
        let other = self.mouse.filter(|m| m.name != self.model.name);
        vec![Found {
            slot: 0,
            kind: self.model.kind,
            name: other.map(|m| Cow::Owned(format!("{} {}", self.model.maker, m.name))),
            presence: self.presence,
            percent: self.percent,
            charging: self.charging,
        }]
    }
}
