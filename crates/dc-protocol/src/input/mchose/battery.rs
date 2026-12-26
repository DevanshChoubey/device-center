//! Asking a mouse for its battery, and through a receiver whether it is there at all.

use std::borrow::Cow;

use super::super::{Conversation, Exchange, Found, Model, Plug, Presence};
use super::talk::{Ask, Heard, Pending};
use super::{A5, G3, HUB, V3, a5, g3, hub, models, v3};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Said {
    presence: Presence,
    percent: Option<u8>,
    charging: Option<bool>,
    /// The mouse's own number, where the answer says it and it is that of its model.
    product: Option<u16>,
}

impl Said {
    const fn only(presence: Presence) -> Self {
        Self {
            presence,
            percent: None,
            charging: None,
            product: None,
        }
    }

    const fn on(percent: Option<u8>, charging: Option<bool>) -> Self {
        Self {
            presence: Presence::On,
            percent,
            charging,
            product: None,
        }
    }
}

/// Asks for the battery.
#[derive(Debug)]
pub struct Battery {
    model: &'static Model,
    pending: Pending,
    said: Said,
}

/// The first question to `model`, which also says whether the mouse is there and which it is, as far as it says that.
pub(super) fn first_question(model: &Model) -> Ask {
    let (command, report) = match model.variant {
        HUB => (hub::BATTERY, hub::report(hub::BATTERY, &[])),
        G3 if model.plug == Plug::Receiver => (g3::LINK, g3::question(g3::LINK)),
        G3 => (g3::BATTERY, g3::question(g3::BATTERY)),
        V3 => (v3::INFO, v3::report(v3::INFO, &[])),
        _ => (a5::FIRMWARE, a5::report(a5::FIRMWARE, &[])),
    };
    Ask::question(command, report)
}

/// Which mouse answered `value` to [`first_question`]. `None` when it is not there, or is none we know. A V3 mouse behind a
/// receiver does not say it: it is then the receiver.
pub(super) fn identified(model: &Model, value: &[u8]) -> Option<u16> {
    let receiver = model.plug == Plug::Receiver;
    match model.variant {
        HUB => {
            let power = hub::power(value)?;
            // On a cable it is the one that is plugged in, whatever it calls itself.
            let product = if receiver {
                power.product
            } else {
                model.product
            };
            (power.linked || !receiver).then_some(product)
        }
        V3 => {
            let there = v3::power(value).is_some_and(|p| p.linked);
            (there || !receiver).then_some(model.product)
        }
        A5 if receiver => a5::product(value).filter(|p| models::name_of(*p).is_some()),
        _ => Some(model.product),
    }
}

impl Battery {
    /// For `model`.
    #[must_use]
    pub fn new(model: &'static Model) -> Self {
        Self {
            model,
            pending: Pending::new(model, first_question(model)),
            said: Said::only(Presence::NoAnswer),
        }
    }

    fn ask(&mut self, command: u16, report: Vec<u8>) {
        self.pending = Pending::new(self.model, Ask::question(command, report));
    }

    fn take(&mut self, value: &[u8]) {
        let receiver = self.model.plug == Plug::Receiver;
        let at = |i: usize| value.get(i).copied();
        self.said = match self.pending.command() {
            hub::BATTERY => match hub::power(value) {
                Some(p) if receiver && !p.linked => Said::only(Presence::Off),
                Some(p) => Said {
                    product: Some(p.product),
                    ..Said::on(p.percent, p.charging)
                },
                None => return,
            },
            v3::INFO if value == v3::AWAY => Said::only(if receiver {
                Presence::Off
            } else {
                Presence::NoAnswer
            }),
            v3::INFO => match v3::power(value) {
                Some(p) if receiver && !p.linked => Said::only(Presence::Off),
                Some(p) => Said::on(p.percent, p.charging),
                None => return,
            },
            g3::LINK if at(8) == Some(1) => {
                return self.ask(g3::BATTERY, g3::question(g3::BATTERY));
            }
            g3::LINK => Said::only(Presence::Off),
            g3::BATTERY => Said::on(percent(at(8)), charging(at(9))),
            a5::FIRMWARE => {
                self.said.product = a5::product(value);
                return self.ask(a5::BATTERY, a5::report(a5::BATTERY, &[]));
            }
            a5::BATTERY => Said {
                product: self.said.product,
                ..Said::on(percent(at(1)), charging(at(0)))
            },
            _ => return,
        };
    }
}

fn percent(byte: Option<u8>) -> Option<u8> {
    byte.filter(|p| (1..=100).contains(p))
}

fn charging(byte: Option<u8>) -> Option<bool> {
    match byte? {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

impl Conversation for Battery {
    fn next(&mut self) -> Option<Exchange> {
        self.pending.next()
    }

    fn answer(&mut self, report: &[u8]) {
        if let Heard::Value(value) = self.pending.answer(report) {
            self.take(&value);
        }
    }

    fn found(&self) -> Vec<Found> {
        let there = self.said.presence == Presence::On;
        let behind = there && self.model.plug == Plug::Receiver;
        let name = self
            .said
            .product
            .filter(|_| behind)
            .and_then(models::name_of);
        vec![Found {
            slot: 0,
            kind: self.model.kind,
            name: name.map(|n| Cow::Owned(format!("{} {n}", self.model.maker))),
            presence: self.said.presence,
            percent: self.said.percent,
            charging: self.said.charging,
        }]
    }
}
