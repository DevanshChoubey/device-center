//! Asking a mouse for its battery, and through a receiver whether it is there at all.

use std::borrow::Cow;
use std::time::Duration;

use super::super::{Channel, Conversation, Exchange, Family, Found, Frame, Model, Presence};
use super::{G3, HUB, g3, hub, v3, wireless};

/// How often a question is sent before the device counts as silent.
const SENDS: u8 = 4;
/// The most reports read for one question, so that one that sends without end does not keep us.
const READS: u8 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Said {
    presence: Presence,
    percent: Option<u8>,
    charging: Option<bool>,
    /// The mouse's own product id, where the answer says it.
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
}

/// One step of an answer.
enum Step {
    /// Not an answer.
    Other,
    /// The receiver reaches the mouse: the battery is next.
    Linked,
    /// The end.
    End(Said),
}

/// Asks for the battery.
#[derive(Debug)]
pub struct Battery {
    model: &'static Model,
    /// A G3 receiver is first asked whether it reaches its mouse.
    link: bool,
    sends: u8,
    reads: u8,
    waiting: bool,
    end: Option<Said>,
}

impl Battery {
    /// For `model`.
    #[must_use]
    pub fn new(model: &'static Model) -> Self {
        Self {
            model,
            link: model.variant == G3 && wireless(model),
            sends: 0,
            reads: 0,
            waiting: false,
            end: None,
        }
    }

    fn question(&self) -> Vec<u8> {
        match self.model.variant {
            HUB => hub::question(hub::BATTERY),
            G3 if self.link => g3::question(g3::LINK),
            G3 => g3::question(g3::BATTERY),
            _ => v3::question(),
        }
    }

    fn step(&self, report: &[u8]) -> Step {
        let receiver = wireless(self.model);
        let off = Step::End(Said::only(Presence::Off));
        match self.model.variant {
            HUB => match hub::answer(hub::BATTERY, report).and_then(|d| hub::power(&d)) {
                Some(p) if receiver && !p.linked => off,
                Some(p) => Step::End(Said {
                    presence: Presence::On,
                    percent: p.percent,
                    charging: p.charging,
                    product: Some(p.product),
                }),
                None => Step::Other,
            },
            G3 if self.link => match g3::answer(g3::LINK, report).and_then(|b| b.get(8)) {
                Some(1) => Step::Linked,
                Some(0) => off,
                _ => Step::Other,
            },
            G3 => match g3::answer(g3::BATTERY, report) {
                Some(body) => Step::End(Said {
                    presence: Presence::On,
                    percent: body.get(8).copied().filter(|p| (1..=100).contains(p)),
                    charging: body.get(9).map(|c| *c != 0),
                    product: None,
                }),
                None => Step::Other,
            },
            _ => match v3::power(report) {
                Some(p) if receiver && !p.linked => off,
                Some(p) => Step::End(Said {
                    presence: Presence::On,
                    percent: p.percent,
                    charging: p.charging,
                    product: None,
                }),
                None => Step::Other,
            },
        }
    }

    /// What the answers said; [`Presence::NoAnswer`] until they are complete.
    fn said(&self) -> Said {
        self.end.unwrap_or(Said::only(Presence::NoAnswer))
    }

    /// The mouse's own product id, when it is there and said it.
    #[must_use]
    pub fn product(&self) -> Option<u16> {
        self.said().product
    }

    /// Whether the mouse answered and is there.
    #[must_use]
    pub fn is_there(&self) -> bool {
        self.said().presence == Presence::On
    }

    fn again(&mut self) {
        self.waiting = false;
        if self.sends >= SENDS {
            self.end = Some(Said::only(Presence::NoAnswer));
        }
    }
}

impl Conversation for Battery {
    fn next(&mut self) -> Option<Exchange> {
        if self.end.is_some() {
            return None;
        }
        if self.waiting {
            return Some(Exchange {
                frame: None,
                wait: Duration::ZERO,
                read: true,
            });
        }
        let frame = Frame::new(Family::Mchose, self.question()).ok()?;
        self.sends = self.sends.saturating_add(1);
        self.reads = 0;
        self.waiting = true;
        Some(Exchange {
            frame: Some(frame),
            wait: self.model.wait,
            read: true,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        if self.end.is_some() {
            return;
        }
        if report.is_empty() {
            return self.again();
        }
        self.reads = self.reads.saturating_add(1);
        match self.step(report) {
            Step::End(said) => self.end = Some(said),
            Step::Linked => (self.link, self.sends, self.waiting) = (false, 0, false),
            // A feature report is read once for each time it was asked for.
            Step::Other if matches!(self.model.channel, Channel::Numbered(_)) => self.again(),
            Step::Other if self.reads >= READS => self.again(),
            Step::Other => {}
        }
    }

    fn found(&self) -> Vec<Found> {
        let said = self.said();
        let name = said.product.filter(|_| wireless(self.model));
        vec![Found {
            slot: 0,
            kind: self.model.kind,
            name: name.and_then(super::models::name_of).map(Cow::Borrowed),
            presence: said.presence,
            percent: said.percent,
            charging: said.charging,
        }]
    }
}
