//! Changes that nothing can confirm: the device says that a report came, never how it is set now, and there is no question
//! for it. Approved by the owner on 2026-12-26 ("Build all three"), as rule H2 in `docs/engineering-rules.md` describes it ("Send").
//!
//! What was sent is never shown as what the device has. There is no old value, so nothing can be put back. The commands are on lists of
//! their own, and only [`Frame::unread`] checks them, for the one model. Some have the same bytes as a change of a sister model that can be
//! read back; no trial, scene or action uses these. [`Frame::new`] never takes a command that saves.
//!
//! [`keep`] sends the command that makes a mouse write what it has now into its memory.

use super::guard::{Frame, Sent};
use super::{Exchange, Family, Model, logitech, steelseries};
use dc_core::input::Colour;

pub use super::steelseries::screen::{
    can_show, fits_screen_link, has_screen, is_screen_link, screen, screen_model,
};

/// What can be sent to a device that never says how it is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Unread {
    /// How often it reports to the computer, in Hz.
    PollingRate,
    /// Its resolution in both directions. It takes the place of all its stages.
    Dpi,
    /// Minutes without use until it sleeps; 0 is never.
    SleepAfter,
    /// Seconds without use until its lights get dark; 0 is never. The same command sets full brightness.
    DimAfter,
    /// The colour of the upper light of its strip, by its number in [`LIGHT_COLOURS`]. Not kept without power.
    TopLight,
    /// The same of the middle one.
    MiddleLight,
    /// The same of the lower one.
    BottomLight,
}

/// The colours that can be sent to a light, each with its red, green and blue; the first is dark.
pub const LIGHT_COLOURS: &[(&str, [u8; 3])] = &[
    ("off", [0, 0, 0]),
    ("red", [255, 0, 0]),
    ("orange", [255, 128, 0]),
    ("yellow", [255, 255, 0]),
    ("green", [0, 255, 0]),
    ("cyan", [0, 255, 255]),
    ("blue", [0, 0, 255]),
    ("purple", [128, 0, 255]),
    ("pink", [255, 0, 128]),
    ("white", [255, 255, 255]),
];

/// One of them, with the values that are offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnreadOffer {
    /// What it is.
    pub what: Unread,
    /// The values, the lowest first.
    pub values: &'static [u16],
}

/// How sending ended, as far as anybody can say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivered {
    /// Nothing was sent.
    NotSent,
    /// It said that the report came. Whether it does what it says nobody knows.
    Received,
    /// It went out, and nothing came back.
    Silent,
    /// The device slept or was out of reach.
    Asleep,
}

/// Every command of this kind that is sent to `family`, with its sources.
#[must_use]
pub fn sent(family: Family) -> &'static [Sent] {
    match family {
        Family::SteelSeries => steelseries::unread::SENT,
        Family::Logitech => logitech::extras::LEAVES,
        Family::Razer
        | Family::RongYuan
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Atk
        | Family::Mchose
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula
        | Family::Wooting
        | Family::MchoseHe
        | Family::Via => &[],
    }
}

/// What can be sent to `model`. Empty for one that can say how it is set.
#[must_use]
pub fn offers(model: &Model) -> &'static [UnreadOffer] {
    match model.family {
        Family::SteelSeries => steelseries::unread::offers(model.product),
        Family::Razer
        | Family::RongYuan
        | Family::Logitech
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Atk
        | Family::Mchose
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula
        | Family::Wooting
        | Family::MchoseHe
        | Family::Via => &[],
    }
}

/// Whether `model` can be told to keep what it has now, where it would else be lost.
#[must_use]
pub fn can_keep(model: &Model) -> bool {
    model.family == Family::SteelSeries && steelseries::unread::keeps(model.product)
}

/// Sends one of the offered values, once. `None` for a value or model that is not offered.
#[must_use]
pub fn send(model: &'static Model, what: Unread, value: u16) -> Option<Delivery> {
    let offered = |o: &UnreadOffer| o.what == what && o.values.contains(&value);
    if !offers(model).iter().any(offered) {
        return None;
    }
    let bytes = steelseries::unread::report(model, what, value)?;
    Delivery::new(model, bytes)
}

/// Tells `model` to keep what it has now, once.
#[must_use]
pub fn keep(model: &'static Model) -> Option<Delivery> {
    let bytes = can_keep(model).then(|| steelseries::unread::keep(model.product))?;
    Delivery::new(model, bytes)
}

/// What the lights of a keyboard are told that never says which colours they have. Without power it shows its own lights again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lights {
    /// Every key shows this colour; black is dark.
    One(Colour),
    /// Its own lights again, as they were before the first colour.
    Own,
}

/// Whether the lights of `model` can only be told, and never say what they show.
#[must_use]
pub fn only_told(model: &Model) -> bool {
    steelseries::analog::is(model)
}

/// Whether one of `model` with this firmware can be told that, or why not.
///
/// # Errors
/// The reason, to be shown.
pub fn can_be_told(model: &Model, firmware: Option<u16>) -> Result<(), &'static str> {
    if only_told(model) {
        steelseries::analog::lights::can(firmware)
    } else {
        Err("this model tells itself what its lights show")
    }
}

/// Whether somebody is known to have told this model to show its own lights again. One colour was sent to each of them.
#[must_use]
pub fn own_lights_tried(model: &Model) -> bool {
    steelseries::analog::lights::own_tried(model)
}

/// Everything that is sent to tell `model` that, once each. No answer comes. `None` when it cannot be told.
#[must_use]
pub fn tell(model: &Model, firmware: Option<u16>, lights: Lights) -> Option<Vec<Exchange>> {
    can_be_told(model, firmware).ok()?;
    let reports = steelseries::analog::lights::reports(match lights {
        Lights::One(colour) => Some(colour),
        Lights::Own => None,
    });
    let exchange = |bytes| {
        Some(Exchange {
            frame: Some(Frame::unread(model, bytes).ok()?),
            wait: steelseries::analog::lights::TAKES,
            read: false,
        })
    };
    reports.into_iter().map(exchange).collect()
}

/// One report on its way, and what comes back.
#[derive(Debug)]
pub struct Delivery {
    model: &'static Model,
    frame: Option<Frame>,
    command: u8,
    reads: u8,
    end: Delivered,
}

/// How often an answer is read: that the receiver has no mouse can come just before it.
const READS: u8 = 4;

impl Delivery {
    fn new(model: &'static Model, bytes: Vec<u8>) -> Option<Self> {
        let command = *bytes.get(1)?;
        let frame = Frame::unread(model, bytes).ok()?;
        Some(Self {
            model,
            frame: Some(frame),
            command,
            reads: 0,
            end: Delivered::NotSent,
        })
    }

    /// What to do next; `None` when it is over.
    pub fn step(&mut self) -> Option<Exchange> {
        let over = self.end == Delivered::Received || self.reads >= READS;
        if over {
            return None;
        }
        let frame = self.frame.take();
        if frame.is_some() {
            self.end = Delivered::Silent;
        }
        Some(Exchange {
            frame,
            wait: self.model.wait,
            read: true,
        })
    }

    /// The answer of the last exchange; empty when none came.
    pub fn answer(&mut self, report: &[u8]) {
        self.reads = self.reads.saturating_add(1);
        match report {
            [0, command, 0, ..] if *command == self.command => self.end = Delivered::Received,
            [0, 0x40, 0xFF, ..] => self.end = Delivered::Asleep,
            // Something the mouse said by itself.
            _ => {}
        }
    }

    /// How it ended.
    #[must_use]
    pub fn end(&self) -> Delivered {
        self.end
    }
}

#[cfg(test)]
mod tests;
