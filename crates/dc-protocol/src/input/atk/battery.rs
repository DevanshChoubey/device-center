//! Which mouse is there, and its battery.

use std::borrow::Cow;

use super::talk::{Ask, Heard, Pending};
use super::{Identity, V1, protocol};
use crate::input::{Conversation, Exchange, Found, Kind, Model, Plug, Presence};

/// Asks one mouse, or the one behind a receiver, who it is and how full it is.
///
/// Its battery counts only after it has said who it is: that is the sign that it speaks this protocol and is there.
pub struct Battery {
    model: &'static Model,
    pending: Option<Pending>,
    identity: Option<Identity>,
    presence: Presence,
    percent: Option<u8>,
    charging: Option<bool>,
}

impl Battery {
    /// Starts with `model`.
    #[must_use]
    pub fn new(model: &'static Model) -> Self {
        let first = match (protocol(model), model.plug) {
            (V1, Plug::Receiver) => Ask::Online,
            (V1, _) => Ask::Identity,
            (_, Plug::Receiver) => Ask::Link,
            _ => Ask::IdentityAt { behind: false },
        };
        Self {
            model,
            pending: Some(Pending::new(first)),
            identity: None,
            presence: Presence::NoAnswer,
            percent: None,
            charging: None,
        }
    }

    fn behind(&self) -> bool {
        self.model.plug == Plug::Receiver
    }

    /// What to ask after `asked` answered with `value`.
    fn take(&mut self, asked: &Ask, value: &[u8]) -> Option<Ask> {
        let behind = self.behind();
        match asked {
            Ask::Online | Ask::Link => match value.first() {
                Some(1) if *asked == Ask::Online => Some(Ask::Identity),
                Some(1) => Some(Ask::IdentityAt { behind }),
                Some(0) => {
                    self.presence = Presence::Off;
                    None
                }
                _ => None,
            },
            Ask::Identity => {
                self.identity = first_identity(value);
                self.identity.map(|_| Ask::Battery)
            }
            // The receiver answers some questions for a sleeping mouse from what it saw last; this one it cannot.
            Ask::IdentityAt { .. } => {
                self.identity = second_identity(value);
                self.identity.map(|_| Ask::Config { behind })
            }
            Ask::Config { .. } => Some(Ask::BatteryAt { behind }),
            Ask::Battery => {
                self.presence = Presence::On;
                self.percent = percent(value.first());
                self.charging = flag(value.get(1));
                None
            }
            Ask::BatteryAt { .. } => {
                self.presence = Presence::On;
                self.percent = percent(value.first());
                Some(Ask::Charging { behind })
            }
            Ask::Charging { .. } => {
                self.charging = flag(value.first());
                None
            }
            _ => None,
        }
    }
}

/// The two numbers in an answer of the first protocol.
pub(super) fn first_identity(value: &[u8]) -> Option<Identity> {
    match value {
        [cid, mid, ..] => Some(Identity {
            cid: *cid,
            mid: u32::from(*mid),
        }),
        _ => None,
    }
}

/// And of the second.
pub(super) fn second_identity(value: &[u8]) -> Option<Identity> {
    match value {
        [_, cid, a, b, c, d, ..] => Some(Identity {
            cid: *cid,
            mid: u32::from_le_bytes([*a, *b, *c, *d]),
        }),
        _ => None,
    }
}

/// The percentage the mouse itself reports. 0 is not shown: it cannot be told from "not known".
fn percent(byte: Option<&u8>) -> Option<u8> {
    byte.copied().filter(|p| (1..=100).contains(p))
}

fn flag(byte: Option<&u8>) -> Option<bool> {
    match byte {
        Some(0) => Some(false),
        Some(1) => Some(true),
        _ => None,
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
        self.pending = match pending.answer(report) {
            Heard::NotYet => Some(pending),
            Heard::Value(value) => self.take(pending.ask(), &value).map(Pending::new),
            Heard::Silence => None,
        };
    }

    fn found(&self) -> Vec<Found> {
        let name = self.identity.and_then(|i| i.name(self.model));
        vec![Found {
            slot: 0,
            kind: Kind::Mouse,
            name: name.map(Cow::Borrowed),
            presence: self.presence,
            percent: self.percent,
            charging: self.charging,
        }]
    }
}
