//! Whether the mouse is there, which one it is, and its battery.

use std::borrow::Cow;

use super::super::{Conversation, Exchange, Found, Model, Plug, Presence};
use super::models::{Mouse, that_is};
use super::talk::{Heard, Pending};
use super::{BATTERY, CHARGING, ONLINE, PAIRED};

/// The first question to `model`: a receiver answers for a mouse that is not there, too, and says so here.
pub(super) fn first_question(model: &Model) -> Pending {
    let first = match model.plug {
        Plug::Receiver => ONLINE,
        Plug::Cable | Plug::Bluetooth => BATTERY,
    };
    Pending::question(first, 0, &[])
}

/// The mouse in an answer to [`PAIRED`].
pub(super) fn who(said: &[u8]) -> Option<&'static Mouse> {
    let [low, high, ..] = said else {
        return None;
    };
    that_is(u16::from_le_bytes([*low, *high]))
}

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
            mouse: that_is(model.product),
            pending: Some(first_question(model)),
            presence: Presence::NoAnswer,
            percent: None,
            charging: None,
        }
    }

    /// What is asked after `command` said `value`.
    fn take(&mut self, command: u16, value: &[u8]) -> Option<u16> {
        let first = value.first().copied();
        match command {
            ONLINE => match first {
                Some(1) => Some(PAIRED),
                Some(0) => {
                    self.presence = Presence::Off;
                    None
                }
                _ => None,
            },
            PAIRED => {
                self.mouse = who(value);
                Some(BATTERY)
            }
            BATTERY => {
                self.presence = Presence::On;
                // 0 is also what is said of a level that is not known.
                self.percent = first.filter(|p| (1..=100).contains(p));
                Some(CHARGING)
            }
            _ => {
                self.charging = match first {
                    Some(0) => Some(false),
                    Some(1) => Some(true),
                    _ => None,
                };
                None
            }
        }
    }
}

impl Conversation for Battery {
    fn next(&mut self) -> Option<Exchange> {
        self.pending.as_mut()?.next()
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(mut pending) = self.pending.take() else {
            return;
        };
        let next = match pending.answer(report) {
            Heard::NotYet => {
                self.pending = Some(pending);
                return;
            }
            Heard::Value(value) => self.take(pending.command, &value),
            // Which mouse it is need not be known for its battery.
            Heard::Silence if pending.command == PAIRED => Some(BATTERY),
            Heard::Silence => None,
        };
        self.pending = next.map(|c| Pending::question(c, 0, &[]));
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
