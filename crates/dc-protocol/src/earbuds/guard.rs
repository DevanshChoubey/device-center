//! The guard: what may be sent to these earbuds, and what never.
//!
//! [`ask`] and [`change`] are the only ways to bytes. A question must be one of the opening or belong to a setting of the
//! model; a change must be to a value that the model's list has. The bytes are then checked against [`NEVER_SENT`] once more.

use thiserror::Error;

use super::commands::{COMMANDS, QUESTIONS, of};
use super::models::Model;
use super::{Ask, Choice, Protocol, What, frame};

/// Why something is not sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Refused {
    /// The command is on no list, or on the one of what is never sent.
    #[error("device-center does not send this command")]
    Command,
    /// The model does not have the setting, or its value.
    #[error("this model does not have the setting or the value")]
    NotOnModel,
    /// The setting is only shown.
    #[error("{0}")]
    OnlyShown(&'static str),
    /// The change carries other settings with it, and the earbuds have not told those yet.
    #[error("the earbuds have not told what the change would carry with it")]
    NotReadYet,
}

/// A command that is never sent, whatever is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Never {
    /// Whose.
    pub protocol: Protocol,
    /// The command.
    pub command: u16,
    /// What it does.
    pub what: &'static str,
}

const fn never(protocol: Protocol, command: u16, what: &'static str) -> Never {
    Never {
        protocol,
        command,
        what,
    }
}

/// From the documents named at [`super::commands::basis`]. Opening one needs a new yes from the owner.
#[rustfmt::skip]
pub static NEVER_SENT: &[Never] = &[
    never(Protocol::Soundpeats, 0x0305, "factory reset"),
    never(Protocol::Soundpeats, 0x0316, "restart"),
    never(Protocol::Soundpeats, 0x0317, "connects the classic link"),
    never(Protocol::Soundpeats, 0x0322, "voice prompt language: a T3 Pro restarted for ever after it"),
    never(Protocol::Soundpeats, 0x0334, "LE Audio: restarts the earbuds"),
    never(Protocol::Soundpeats, 0x0336, "LE Audio broadcast"),
    never(Protocol::Soundpeats, 0x0339, "LDAC: drops the link and switches two devices"),
    never(Protocol::Soundpeats, 0x033A, "sound in the left earbud"),
    never(Protocol::Soundpeats, 0x033B, "sound in the right earbud"),
    never(Protocol::Soundpeats, 0x033E, "plays sounds to drain water"),
    never(Protocol::Soundpeats, 0x034F, "volume limit"),
    never(Protocol::Soundpeats, 0x0351, "sends an address"),
    never(Protocol::Soundpeats, 0x0352, "names and addresses of the paired phones"),
    never(Protocol::Soundpeats, 0x0353, "connects another phone"),
    never(Protocol::Soundpeats, 0x0363, "fit test: plays a sound in the ear"),
    never(Protocol::Soundpeats, 0x0368, "reset state"),
    never(Protocol::Soundpeats, 0x0378, "Auracast"),
    never(Protocol::Soundpeats, 0x03AC, "resets the gestures"),
    never(Protocol::EarfunGaia, 0x0308, "restart"),
    never(Protocol::EarfunGaia, 0x0316, "renames the earbuds"),
    never(Protocol::EarfunGaia, 0x0329, "connects another device"),
    never(Protocol::EarfunGaia, 0x032A, "disconnects a device"),
    never(Protocol::EarfunGaia, 0x032B, "pairs a new device"),
    never(Protocol::EarfunGaia, 0x032C, "names and addresses of the paired devices"),
    never(Protocol::EarfunGaia, 0x032E, "codecs: restarts the earbuds"),
    never(Protocol::EarfunGaia, 0x0332, "sound in the earbuds"),
    never(Protocol::EarfunGaia, 0x0336, "factory reset"),
    never(Protocol::EarfunGaia, 0x0351, "switches the earbuds off, and the player's keys"),
    never(Protocol::EarfunGaia, 0x0353, "volume limit"),
    never(Protocol::EarfunGaia, 0x0357, "plays on another phone"),
    never(Protocol::EarfunGaia, 0x0358, "names of the paired phones"),
    never(Protocol::EarfunGaia, 0x0359, "serial number"),
    never(Protocol::Earfun, 0x1000, "factory reset"),
    never(Protocol::Earfun, 0x2015, "renames the earbuds"),
    never(Protocol::Earfun, 0x2025, "switches the earbuds off, and the player's keys"),
    never(Protocol::Earfun, 0x2055, "sound in the earbuds"),
    never(Protocol::Earfun, 0x2105, "codecs: restarts the earbuds"),
    never(Protocol::Earfun, 0x2115, "voice prompt language: restarts some models"),
    never(Protocol::Earfun, 0x2150, "names and addresses of the paired devices"),
    never(Protocol::Earfun, 0x2165, "connects another device"),
    never(Protocol::Earfun, 0x2175, "disconnects a device"),
    never(Protocol::Earfun, 0x2185, "pairs a new device"),
    never(Protocol::Earfun, 0x2325, "volume limit"),
];

/// What the command is for, in our words, if it is one that is sent.
#[must_use]
pub fn name_of(protocol: Protocol, id: u16) -> Option<&'static str> {
    QUESTIONS
        .iter()
        .find(|(p, q, _)| *p == protocol && *q == id)
        .map(|(_, _, name)| *name)
        .or_else(|| {
            let of = |c: &&super::commands::Command| c.protocol == protocol;
            let command = COMMANDS.iter().filter(of);
            command.clone().find(|c| c.read == id).map_or_else(
                || {
                    command
                        .clone()
                        .find(|c| c.write == id)
                        .map(|_| "changes a setting")
                },
                |_| Some("reads a setting"),
            )
        })
}

fn encode(protocol: Protocol, ask: &Ask) -> Result<Vec<u8>, Refused> {
    let never = NEVER_SENT
        .iter()
        .any(|n| n.protocol == protocol && n.command == ask.command);
    if never || name_of(protocol, ask.command).is_none() {
        return Err(Refused::Command);
    }
    frame::assemble(protocol, ask.command, &ask.payload).ok_or(Refused::Command)
}

/// The bytes of a question to `model`.
///
/// # Errors
/// [`Refused`].
pub fn ask(model: &Model, ask: &Ask) -> Result<Vec<u8>, Refused> {
    let opening = super::opening(model).contains(ask);
    let setting = model
        .offers()
        .any(|o| super::question(model.protocol, o.what).as_ref() == Some(ask));
    if !(opening || setting) {
        return Err(Refused::NotOnModel);
    }
    encode(model.protocol, ask)
}

/// The bytes that change `what` of `model` to `choice`. `last` is the payload that the earbuds last answered with to the
/// question for it.
///
/// # Errors
/// [`Refused`].
pub fn change(
    model: &Model,
    what: What,
    choice: Choice,
    last: Option<&[u8]>,
) -> Result<Vec<u8>, Refused> {
    let offer = model.offer(what).ok_or(Refused::NotOnModel)?;
    if let Some(why) = offer.only_shown {
        return Err(Refused::OnlyShown(why));
    }
    let byte = offer.byte(choice).ok_or(Refused::NotOnModel)?;
    let ask = super::change(model.protocol, offer, byte, last).ok_or(Refused::NotReadYet)?;
    let length = of(model.protocol, what).map(|c| c.length);
    if length != Some(ask.payload.len()) {
        return Err(Refused::Command);
    }
    encode(model.protocol, &ask)
}

#[cfg(test)]
mod tests;
