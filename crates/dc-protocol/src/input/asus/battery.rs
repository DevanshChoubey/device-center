//! Asking a mouse for its battery, and through the Omni receiver first which mouse it is.

use std::borrow::Cow;

use super::super::{Conversation, Exchange, Found, Model, Plug, Presence};
use super::models::{Level, OMNI_RECEIVER, behind_omni, name_of, traits};
use super::talk::{Ask, Heard, Pending};
use super::{MOUSE, PAIRS, POWER, PROFILE};

/// How many devices the Omni receiver can tell of: as many as one report holds.
const PLACES: usize = 14;

/// The mouse in an answer to [`PAIRS`]: two bytes with the number of devices, then four for each: its number, low byte first, the number
/// of its reports, and one that is not known. `None` when it carries none.
pub(super) fn paired(answer: &[u8]) -> Option<u16> {
    let devices = answer.get(4..)?.as_chunks::<4>().0;
    let mut there = devices.iter().take(PLACES).take_while(|d| d[..2] != [0, 0]);
    let mouse = there.find(|d| d[2] == MOUSE)?;
    Some(u16::from_le_bytes([mouse[0], mouse[1]]))
}

/// The first question to `model`: what the Omni receiver carries, or for the battery. A mouse without one is asked which profile it
/// uses, which also says that it is there.
pub(super) fn first_question(model: &Model) -> Ask {
    if model.product == OMNI_RECEIVER {
        return Ask::question(PAIRS, 0);
    }
    Ask::question(question_to(model.product), 0)
}

fn question_to(product: u16) -> u16 {
    if traits(product).is_some_and(|t| t.level == Level::None) {
        PROFILE
    } else {
        POWER
    }
}

/// The battery in an answer to [`POWER`], and whether it charges.
fn power(level: Level, said: &[u8]) -> (Option<u8>, Option<bool>) {
    let charging = match said.get(9) {
        Some(0) => Some(false),
        Some(1) => Some(true),
        Some(_) | None => None,
    };
    let at = if level == Level::QuartersLater { 6 } else { 4 };
    let number = said.get(at).copied();
    let percent = match level {
        Level::None => None,
        Level::Percent => number.filter(|n| (1..=100).contains(n)),
        // From 1 to 4 it could be quarters.
        Level::PercentUnless => number.filter(|n| (5..=100).contains(n)),
        Level::Quarters | Level::QuartersLater => number
            .filter(|n| (1..=4).contains(n))
            .map(|n| n.saturating_mul(25)),
    };
    (percent, charging)
}

/// Asks for the battery.
#[derive(Debug)]
pub struct Battery {
    model: &'static Model,
    /// The mouse, by the id of its cable or its own receiver; behind the Omni receiver only once that has said it.
    mouse: Option<u16>,
    pending: Pending,
    presence: Presence,
    percent: Option<u8>,
    charging: Option<bool>,
    /// The Omni receiver said that it carries no mouse.
    empty: bool,
}

impl Battery {
    /// For `model`.
    #[must_use]
    pub fn new(model: &'static Model) -> Self {
        Self {
            model,
            mouse: (model.product != OMNI_RECEIVER).then_some(model.product),
            pending: Pending::new(model, first_question(model), false),
            presence: Presence::NoAnswer,
            percent: None,
            charging: None,
            empty: false,
        }
    }

    fn take(&mut self, said: &[u8]) {
        if self.pending.ask.what.0 == PAIRS {
            let Some(number) = paired(said) else {
                self.empty = true;
                return;
            };
            self.mouse = behind_omni(number);
            // One we do not know is not asked: how it counts its battery is not known.
            if let Some(mouse) = self.mouse {
                let ask = Ask::question(question_to(mouse), 0);
                self.pending = Pending::new(self.model, ask, false);
            }
            return;
        }
        self.presence = Presence::On;
        if self.pending.ask.what.0 != POWER {
            return;
        }
        let level = self.mouse.and_then(traits).map_or(Level::None, |t| t.level);
        (self.percent, self.charging) = power(level, said);
        // 0 and not charging: the receiver answers for a mouse that is not there. G-Helper `ddece35f`, `AsusMouse.cs` 868.
        let nothing = said.get(4..7) == Some(&[0; 3]) && self.charging != Some(true);
        if nothing && self.model.plug == Plug::Receiver {
            self.presence = Presence::Off;
        }
    }
}

impl Conversation for Battery {
    fn next(&mut self) -> Option<Exchange> {
        self.pending.next()
    }

    fn answer(&mut self, report: &[u8]) {
        match self.pending.answer(report) {
            Heard::Value(said) => self.take(&said),
            Heard::Refused if self.model.plug == Plug::Receiver => self.presence = Presence::Off,
            Heard::Refused | Heard::Silence | Heard::NotYet => {}
        }
    }

    fn found(&self) -> Vec<Found> {
        if self.empty {
            return Vec::new();
        }
        let behind = self.model.product == OMNI_RECEIVER;
        let name = self.mouse.filter(|_| behind).and_then(name_of);
        vec![Found {
            slot: 0,
            kind: self.model.kind,
            name: name.map(|n| Cow::Owned(format!("{} {n}", self.model.maker))),
            presence: self.presence,
            percent: self.percent,
            charging: self.charging,
        }]
    }
}
