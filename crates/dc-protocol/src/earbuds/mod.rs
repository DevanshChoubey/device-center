//! Earbuds and headphones of makers whose settings are a short list: SOUNDPEATS and `EarFun` so far.
//!
//! Each maker has a wire format of its own ([`frame`]), its commands ([`commands`]) and its models ([`models`]). What a model
//! has is a list of [`Offer`]s: a setting and the values it takes, in our words. Everything above this crate works on that
//! list, so a new maker needs nothing there but its name.
//!
//! [`guard`] is the only way to bytes that may be sent. Where each fact is from: `docs/earbuds-id-audit.md`. No code was
//! copied from any of the projects.

pub mod commands;
pub mod frame;
pub mod guard;
pub mod models;
pub mod scrub;

mod earfun;
mod soundpeats;
mod words;

pub use words::{Choice, Key, Press, Side, What};

use dc_core::Part;

/// How a maker's earbuds are talked to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Protocol {
    /// SOUNDPEATS: GAIA frames of the vendor 000A.
    Soundpeats,
    /// `EarFun` models with a Qualcomm chip: the same frames, other commands.
    EarfunGaia,
    /// Other `EarFun` models: a frame of `EarFun`'s own, `EF … FE`.
    Earfun,
}

/// A setting of a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer {
    /// Which one.
    pub what: What,
    /// The values it takes, in the order of the page, with the byte of each.
    pub values: &'static [(Choice, u8)],
    /// Why it is only shown, or `None` when it can be changed.
    pub only_shown: Option<&'static str>,
}

impl Offer {
    /// The byte of `choice`, if the setting takes it.
    #[must_use]
    pub fn byte(&self, choice: Choice) -> Option<u8> {
        self.values
            .iter()
            .find(|(c, _)| *c == choice)
            .map(|(_, b)| *b)
    }

    /// What `byte` stands for. One that is not in the list is [`Choice::Unknown`].
    #[must_use]
    pub fn choice(&self, byte: u8) -> Choice {
        self.values
            .iter()
            .find(|(_, b)| *b == byte)
            .map_or(Choice::Unknown(byte), |(c, _)| *c)
    }
}

/// Something to send: a command and what follows it. Only [`guard`] makes bytes of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// The command.
    pub command: u16,
    /// Its payload.
    pub payload: Vec<u8>,
}

impl Ask {
    /// A question without payload.
    #[must_use]
    pub const fn read(command: u16) -> Self {
        Self {
            command,
            payload: Vec::new(),
        }
    }
}

/// A battery level as it is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    /// Which battery.
    pub part: Part,
    /// 1 to 100, or `None` when the earbuds say that they do not know.
    pub level: Option<u8>,
    /// Whether it charges, where the earbuds say.
    pub charging: Option<bool>,
}

/// Something a message says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    /// The firmware: the code that names the model, where there is one, and the version.
    Firmware {
        /// The code.
        code: Option<String>,
        /// The version.
        version: String,
    },
    /// A battery.
    Battery(Cell),
    /// The byte a setting has.
    Setting(What, u8),
    /// The question was understood and refused.
    Refused,
}

/// The settings of `protocol` that one question answers belong together; this is the question for `what`.
#[must_use]
pub fn question(protocol: Protocol, what: What) -> Option<Ask> {
    commands::of(protocol, what).map(|c| Ask::read(c.read))
}

/// What to ask first: what names the model, and the batteries.
#[must_use]
pub fn opening(model: &models::Model) -> Vec<Ask> {
    match model.protocol {
        Protocol::Soundpeats => soundpeats::opening(model),
        Protocol::EarfunGaia => earfun::gaia_opening(model),
        Protocol::Earfun => earfun::own_opening(model),
    }
}

/// What `frame` says of `model`. Empty for a message that says nothing we know.
#[must_use]
pub fn heard(model: &models::Model, frame: &frame::Frame) -> Vec<Heard> {
    match model.protocol {
        Protocol::Soundpeats => soundpeats::heard(model, frame),
        Protocol::EarfunGaia => earfun::gaia_heard(model, frame),
        Protocol::Earfun => earfun::own_heard(model, frame),
    }
}

/// The change of `offer` to `byte`. `last` is what the earbuds last answered to the question for it: some changes carry
/// other settings with them, which must go back as they were.
#[must_use]
pub(crate) fn change(
    protocol: Protocol,
    offer: &Offer,
    byte: u8,
    last: Option<&[u8]>,
) -> Option<Ask> {
    let command = commands::of(protocol, offer.what)?.write;
    let payload = match protocol {
        Protocol::Soundpeats => soundpeats::change(offer.what, byte),
        Protocol::EarfunGaia => earfun::gaia_change(offer.what, byte),
        Protocol::Earfun => earfun::own_change(offer.what, byte, last),
    }?;
    Some(Ask { command, payload })
}

/// A percentage, or not known for 0 and for anything above 100.
fn level(raw: u8) -> Option<u8> {
    (1..=100).contains(&raw).then_some(raw)
}

/// Text from the earbuds, short and printable, or `None`.
fn text(bytes: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?;
    let text = text.trim_matches(['\0', ' ']);
    let fine = !text.is_empty() && text.len() <= 48 && text.chars().all(|c| c.is_ascii_graphic());
    fine.then(|| text.to_owned())
}

#[cfg(test)]
mod tests;
