//! Earbuds and headphones of makers whose settings are a short list: SOUNDPEATS, `EarFun`, 1MORE, Technics,
//! Moondrop, Motorola, Baseus, Haylou, QCY and TOZO, the older Pixel Buds, Beats over the serial port, and JBL's models with Airoha's
//! chips.
//!
//! Each maker has a wire format of its own ([`frame`]), its commands ([`commands`]) and its models ([`models`]). What a model
//! has is a list of [`Offer`]s: a setting and the values it takes, in our words. Everything above this crate works on that
//! list, so a new maker needs nothing there but its name.
//!
//! [`guard`] is the only way to bytes that may be sent. Where each fact is from: `docs/earbuds-id-audit.md`. No code was
//! copied from any of the projects.

pub mod commands;
pub mod eq;
pub mod frame;
pub mod guard;
pub mod models;
pub mod onemore_eq;
pub mod readable;
pub mod scrub;

mod baseus;
mod beats;
mod earfun;
mod haylou;
mod jbl;
mod moondrop;
mod motorola;
pub mod motorola_eq;
mod onemore;
mod pixel;
mod qcy;
mod shokz;
mod skullcandy;
mod soundpeats;
mod technics;
mod tozo;
mod tozo_airoha;
pub mod tozo_eq;
mod words;

pub use words::{Choice, Key, Preset, Press, Side, What};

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
    /// 1MORE: frames with a sequence number and an XOR.
    OneMore,
    /// Moondrop: GAIA frames of the vendor 001D, where the number has a feature, a kind and a command.
    Moondrop,
    /// Motorola: frames between the words `HEAD` and `TAIL`.
    Motorola,
    /// Baseus: a number and a payload, with nothing that says how long it is.
    Baseus,
    /// Baseus' models that wrap those messages with a length and a CRC.
    BaseusWrapped,
    /// Technics: Airoha's RACE frames with Panasonic's commands. Other makers' devices with the same chip take other
    /// meanings from the same numbers, so the model id comes before anything else.
    Technics,
    /// Haylou: `AA BB CC … DD EE FF`.
    Haylou,
    /// QCY's older models with `JieLi`'s chips: the chip maker's frames, `FE DC BA … EF`.
    Qcy,
    /// QCY's newer ones: the same frames, with QCY's own items for everything.
    QcyNew,
    /// QCY's models with other chips: `FF`, a length and QCY's own items; the batteries, the firmware and the gestures on
    /// characteristics of their own.
    QcyItems,
    /// The oldest of those with noise control: the same, with one byte for it.
    QcyItemsOld,
    /// TOZO: a command, a length, a payload and its sum.
    Tozo,
    /// The Pixel Buds of 2020: a group, a code, a length and a protobuf.
    Pixel2020,
    /// The Pixel Buds A-Series: the same, with its settings under another number.
    PixelA,
    /// Beats: `FF B2`, a length, a sequence number, a command, a payload and a CRC.
    Beats,
    /// JBL's models with Airoha's chips, as long as the chip is not known: RACE frames, and only the question for it.
    JblChip,
    /// The same with one of the oldest chips.
    JblAb155,
    /// The same with an AB1562 or AB1563.
    JblAb1562,
    /// The same with a later chip.
    JblAb158,
    /// Shokz: fields of four bytes behind a length and a CRC.
    Shokz,
    /// The same on the `OpenMeet2`, whose mute reminder has numbers of its own.
    ShokzMeet2,
    /// TOZO's products on Airoha's SDK.
    TozoAiroha,
    /// Skullcandy's Rail and Rail ANC: Airoha's RACE with the maker's own noise states.
    SkullcandyRail,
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
    /// The version alone, where another answer names the model.
    Version(String),
    /// The model id alone, where another answer has the firmware.
    Model(String),
    /// A battery.
    Battery(Cell),
    /// Which earbud leads.
    Leader(Side),
    /// The battery of the leading earbud, or of the other one.
    Role {
        /// It is the leading one.
        leads: bool,
        /// 1 to 100, or `None` when it is not known.
        level: Option<u8>,
    },
    /// The chip, which decides the commands: the model goes on in this form. `None` for a chip whose commands are not known.
    Form(Option<Protocol>),
    /// The byte a setting has.
    Setting(What, u8),
    /// An equalizer curve the earbuds can say, with each band's frequency in tenths of a hertz.
    Curve(eq::Curve, Vec<u32>),
    /// The question was understood and refused.
    Refused,
}

/// The settings of `protocol` that one question answers belong together; this is the question for `what`.
#[must_use]
pub fn question(protocol: Protocol, what: What) -> Option<Ask> {
    commands::of(protocol, what).map(|c| match (protocol, what) {
        (Protocol::Technics, What::Equalizer) => technics::bank(),
        (
            Protocol::JblAb155
            | Protocol::JblAb1562
            | Protocol::JblAb158
            | Protocol::TozoAiroha
            | Protocol::SkullcandyRail,
            _,
        ) => jbl::question(what, c.read),
        (_, _) => Ask::read(c.read),
    })
}

/// What to ask first: what names the model, and the batteries.
#[must_use]
pub fn opening(model: &models::Model) -> Vec<Ask> {
    match model.protocol {
        Protocol::Soundpeats => soundpeats::opening(model),
        Protocol::EarfunGaia => earfun::gaia_opening(model),
        Protocol::Earfun => earfun::own_opening(model),
        Protocol::OneMore => onemore::opening(),
        Protocol::Moondrop => moondrop::opening(model),
        Protocol::Motorola => motorola::opening(),
        Protocol::Baseus | Protocol::BaseusWrapped => baseus::opening(model),
        Protocol::Technics => vec![Ask::read(technics::MODEL)],
        Protocol::Haylou => haylou::opening(),
        Protocol::Qcy | Protocol::QcyNew | Protocol::QcyItems | Protocol::QcyItemsOld => {
            qcy::opening(model.protocol)
        }
        Protocol::Tozo => tozo::opening(),
        Protocol::Pixel2020 | Protocol::PixelA => pixel::opening(),
        Protocol::Beats => beats::opening(),
        Protocol::Shokz | Protocol::ShokzMeet2 => shokz::opening(),
        Protocol::SkullcandyRail => skullcandy::opening(),
        Protocol::TozoAiroha => tozo_airoha::opening(),
        Protocol::JblChip | Protocol::JblAb155 | Protocol::JblAb1562 | Protocol::JblAb158 => {
            jbl::opening(model.protocol)
        }
    }
}

/// Whether the battery of the earbud that does not lead is asked for. Where it is not, the model does not report it: it is
/// reached through a command that passes others on, or only after asking to be told of changes, and neither is sent.
#[must_use]
pub const fn asks_the_other_earbud(protocol: Protocol) -> bool {
    !matches!(
        protocol,
        Protocol::TozoAiroha | Protocol::SkullcandyRail | Protocol::JblAb1562
    )
}

/// What to ask as soon as the model is known: the batteries, where they are not in the opening.
#[must_use]
pub fn batteries(model: &models::Model) -> Vec<Ask> {
    match model.protocol {
        Protocol::Soundpeats
        | Protocol::EarfunGaia
        | Protocol::Earfun
        | Protocol::OneMore
        | Protocol::Moondrop
        | Protocol::Motorola
        | Protocol::Baseus
        | Protocol::BaseusWrapped
        | Protocol::Haylou
        | Protocol::Qcy
        | Protocol::QcyNew
        | Protocol::QcyItems
        | Protocol::QcyItemsOld
        | Protocol::Tozo
        | Protocol::Pixel2020
        | Protocol::PixelA
        | Protocol::JblChip
        | Protocol::TozoAiroha
        | Protocol::SkullcandyRail => Vec::new(),
        Protocol::Beats => beats::batteries(),
        Protocol::Shokz | Protocol::ShokzMeet2 => shokz::batteries(model),
        Protocol::JblAb155 | Protocol::JblAb1562 | Protocol::JblAb158 => jbl::batteries(model),
        Protocol::Technics => technics::batteries(model),
    }
}

/// Whether the maker's firmware version is read. Technics' is asked for with a number of the firmware updates, and Motorola's
/// comes with the serial numbers, so those are not. How the Haylou S40 tells its own is not known.
#[must_use]
pub const fn tells_firmware(protocol: Protocol) -> bool {
    match protocol {
        Protocol::Soundpeats
        | Protocol::EarfunGaia
        | Protocol::Earfun
        | Protocol::OneMore
        | Protocol::Moondrop
        | Protocol::Baseus
        | Protocol::BaseusWrapped
        | Protocol::Qcy
        | Protocol::QcyNew
        | Protocol::QcyItems
        | Protocol::QcyItemsOld
        | Protocol::Tozo
        | Protocol::Pixel2020
        | Protocol::PixelA
        | Protocol::JblChip
        | Protocol::JblAb155
        | Protocol::JblAb1562
        | Protocol::JblAb158
        | Protocol::Shokz
        | Protocol::ShokzMeet2 => true,
        // Beats tell it in a block with the serial numbers.
        Protocol::Motorola
        | Protocol::Technics
        | Protocol::Haylou
        | Protocol::Beats
        | Protocol::TozoAiroha
        | Protocol::SkullcandyRail => false,
    }
}

/// What `frame` says of `model`. Empty for a message that says nothing we know.
#[must_use]
pub fn heard(model: &models::Model, frame: &frame::Frame) -> Vec<Heard> {
    if let Some((curve, frequencies)) =
        readable::form(model).and_then(|f| f.read(frame.command, &frame.payload))
    {
        return vec![Heard::Curve(curve, frequencies)];
    }
    match model.protocol {
        Protocol::Soundpeats => soundpeats::heard(model, frame),
        Protocol::EarfunGaia => earfun::gaia_heard(model, frame),
        Protocol::Earfun => earfun::own_heard(model, frame),
        Protocol::OneMore => onemore::heard(model, frame),
        Protocol::Moondrop => moondrop::heard(frame),
        Protocol::Motorola => motorola::heard(frame),
        Protocol::Baseus | Protocol::BaseusWrapped => baseus::heard(model, frame),
        Protocol::Technics => technics::heard(model, frame),
        Protocol::Haylou => haylou::heard(frame),
        Protocol::Qcy | Protocol::QcyNew | Protocol::QcyItems | Protocol::QcyItemsOld => {
            qcy::heard(model, frame)
        }
        Protocol::Tozo => tozo::heard(model, frame),
        Protocol::Pixel2020 | Protocol::PixelA => pixel::heard(frame.command, &frame.payload),
        Protocol::Beats => beats::heard(model, frame.command, &frame.payload),
        Protocol::Shokz | Protocol::ShokzMeet2 => shokz::heard(model, frame),
        Protocol::SkullcandyRail => skullcandy::heard(model, frame),
        Protocol::TozoAiroha => tozo_airoha::heard(model, frame),
        Protocol::JblChip | Protocol::JblAb155 | Protocol::JblAb1562 | Protocol::JblAb158 => {
            jbl::heard(model, frame)
        }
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
        Protocol::OneMore => onemore::change(offer.what, byte),
        Protocol::Moondrop => moondrop::change(offer.what, byte),
        Protocol::Motorola => motorola::change(offer.what, byte),
        Protocol::Baseus | Protocol::BaseusWrapped => Some(baseus::change(offer.what, byte, last)),
        Protocol::Technics => technics::change(offer.what, byte, last),
        Protocol::Haylou | Protocol::Beats => Some(vec![byte]),
        Protocol::Shokz | Protocol::ShokzMeet2 => Some(shokz::change(offer.what, byte)),
        // Noise control of these is closed, and they have nothing else to change.
        Protocol::SkullcandyRail | Protocol::TozoAiroha => None,
        Protocol::Qcy | Protocol::QcyNew | Protocol::QcyItems => {
            qcy::change(offer.what, byte, last)
        }
        Protocol::QcyItemsOld if offer.what == What::Noise => qcy::old_change(byte, last),
        Protocol::QcyItemsOld => qcy::change(offer.what, byte, last),
        Protocol::Tozo => return tozo::change(command, offer.what, byte, last),
        Protocol::Pixel2020 | Protocol::PixelA => Some(pixel::change(offer.what, byte)),
        Protocol::JblChip | Protocol::JblAb155 | Protocol::JblAb1562 | Protocol::JblAb158 => {
            jbl::change(protocol, offer.what, byte, last)
        }
    }?;
    Some(Ask { command, payload })
}

/// Whether what `new` tells takes the place of what `old` told, for a change that carries it. QCY's noise control is kept for
/// each mode: a strength is told only while its mode is on.
#[must_use]
pub fn replaces(protocol: Protocol, new: &frame::Frame, old: &frame::Frame) -> bool {
    new.command == old.command
        && (!is_qcy_noise(protocol, new.command) || qcy::same_mode(&new.payload, &old.payload))
}

/// What goes with a change of `what` to `choice`, of what the earbuds told on this link.
#[must_use]
pub fn carried<'a>(
    model: &models::Model,
    what: What,
    choice: Choice,
    told: &'a [frame::Frame],
) -> Option<&'a [u8]> {
    let command = question(model.protocol, what)?.command;
    let mut told = told.iter().filter(|f| f.command == command);
    let one = if is_qcy_noise(model.protocol, command) {
        let byte = model.offer(what)?.byte(choice)?;
        told.find(|f| heard(model, f).contains(&Heard::Setting(what, byte)))
    } else {
        told.next()
    };
    one.map(|f| f.payload.as_slice())
}

fn is_qcy_noise(protocol: Protocol, command: u16) -> bool {
    let noise = commands::of(protocol, What::Noise).map(|c| c.read);
    let qcy = matches!(
        protocol,
        Protocol::Qcy | Protocol::QcyNew | Protocol::QcyItems | Protocol::QcyItemsOld
    );
    qcy && noise == Some(command)
}

/// A percentage, or not known for 0 and for anything above 100.
const fn level(raw: u8) -> Option<u8> {
    if raw >= 1 && raw <= 100 {
        Some(raw)
    } else {
        None
    }
}

/// Text from the earbuds, short and printable, or `None`.
fn text(bytes: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?;
    let text = text.trim_matches(['\0', ' ']);
    let fine = !text.is_empty() && text.len() <= 48 && text.chars().all(|c| c.is_ascii_graphic());
    fine.then(|| text.to_owned())
}

#[cfg(test)]
mod baseus_tests;
#[cfg(test)]
mod jbl_tests;
#[cfg(test)]
mod le_tests;
#[cfg(test)]
mod serial_tests;
#[cfg(test)]
mod shokz_tests;
#[cfg(test)]
mod skullcandy_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tozo_airoha_tests;
