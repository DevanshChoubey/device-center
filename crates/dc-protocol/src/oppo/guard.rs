// The command numbers are derived from BudsLink (https://github.com/maniacx/BudsLink), opoBuds/opoBudsConfig.js
// (`Cmd` :19-101, `FeatureId` :118-129), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5: see guard/lists.rs.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The OPPO-family wire guard: which requests this app may send, and which it must never send.
//!
//! [`encode`] is the only way a session builds bytes to send. It refuses a command that is not on
//! [`SENT`], and one whose payload is not a payload this app builds for it. [`write_off`] says
//! which changes are not made on a model. Both fail closed.

use thiserror::Error;

use super::frame;
use super::messages::Request;
use super::models::{Feature, OppoModel, all_models};
use crate::wire::Source;

mod lists;

pub use lists::{NEVER_SENT, OFF, SENT, SWITCHES};

/// A command we send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// The command.
    pub command: u16,
    /// The first source: BudsLink's name for it, or, for a command BudsLink does not send, the key
    /// of the private notes that give it (`PN-OPPO-<n>`).
    pub budslink: &'static str,
    /// The second source that gives the same number.
    pub second: Source,
}

/// A feature switch we change with command `0x0403`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Switch {
    /// The switch.
    pub feature: Feature,
    /// BudsLink's name for it (first source).
    pub budslink: &'static str,
    /// The second source that gives the same number.
    pub second: Source,
}

/// Commands that must never be sent: `first` to `last`, both included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeverSent {
    /// The first command.
    pub first: u16,
    /// The last command.
    pub last: u16,
    /// What they are called.
    pub name: &'static str,
    /// What they do.
    pub what: &'static str,
}

/// A change that is not made on some models; the setting is still read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Off {
    /// The product ids; empty for every model.
    pub models: &'static [u32],
    /// What is not changed.
    pub what: Target,
    /// The reason shown to the user.
    pub reason: &'static str,
}

/// What an [`Off`] row turns off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Every setting of the model.
    Every,
    /// One feature switch.
    Switch(Feature),
    /// The equalizer preset.
    Equalizer,
    /// The noise control mode.
    NoiseControl,
}

/// Why the guard refused a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Refusal {
    /// The command is on [`NEVER_SENT`].
    #[error("{0} is never sent")]
    NeverSent(&'static str),
    /// The command is not on [`SENT`].
    #[error("command {0:#06x} is not one this app sends")]
    NotListed(u16),
    /// The payload is not one this app builds for the command.
    #[error("payload of command {0:#06x} is not one this app sends")]
    Payload(u16),
}

/// The frame of a request, if it may be sent.
///
/// # Errors
/// [`Refusal`] for anything that is not a request we send.
pub fn encode(command: u16, seq: u8, payload: &[u8]) -> Result<Vec<u8>, Refusal> {
    check(command, payload)?;
    frame::assemble(command, seq, payload).map_err(|_| Refusal::Payload(command))
}

fn check(command: u16, payload: &[u8]) -> Result<(), Refusal> {
    if let Some(never) = NEVER_SENT
        .iter()
        .find(|n| (n.first..=n.last).contains(&command))
    {
        return Err(Refusal::NeverSent(never.name));
    }
    if !SENT.iter().any(|s| s.command == command) {
        return Err(Refusal::NotListed(command));
    }
    let known = match (command, payload) {
        (0x0100 | 0x0103 | 0x0105 | 0x0106 | 0x010F | 0x0124, [])
        | (0x010C, [0x01, 0x01])
        | (0x0205, [0x03, 0x01, 0x02, 0x03])
        // The answer to the earbuds' time request: a zero status and four bytes of time.
        | (0x8500, [0x00, _, _, _, _]) => true,
        (0x010D, [count, ids @ ..]) => {
            usize::from(*count) == ids.len() && ids.iter().all(|id| Feature::from_id(*id).is_some())
        }
        (0x0403, [id, 0x00 | 0x01]) => SWITCHES.iter().any(|s| s.feature.id() == *id),
        (0x0404, [0x01, 0x01, mode @ ..]) => {
            all_models().flat_map(|m| m.noise).any(|n| n.set == mode)
        }
        (0x0406, [preset]) => *preset <= 0x03,
        (0x041B, [0xFB, 0x05, level]) => (-5..=5).contains(&i8::from_le_bytes([*level])),
        _ => false,
    };
    if known {
        Ok(())
    } else {
        Err(Refusal::Payload(command))
    }
}

/// Why no change is sent to a model no owner has confirmed ([`OppoModel::is_unconfirmed`]): it
/// is read, never written.
pub const NOT_CONFIRMED: &str =
    "changes are not confirmed on this model yet, so this app only reads its settings";

/// Why `request` is not sent to `model`, if it changes something and is not: [`NOT_CONFIRMED`] on
/// an unconfirmed model, else the reason of the first [`OFF`] row that covers it.
#[must_use]
pub fn write_off(model: &OppoModel, request: &Request) -> Option<&'static str> {
    off_in(OFF, model, request)
}

/// [`write_off`] over the rows `offs`.
fn off_in(offs: &[Off], model: &OppoModel, request: &Request) -> Option<&'static str> {
    let target = match request {
        Request::SetFeatureSwitch(feature, _) => Some(Target::Switch(*feature)),
        Request::SetEqPreset(_) => Some(Target::Equalizer),
        Request::SetNoiseControl(_) => Some(Target::NoiseControl),
        Request::SetBassLevel(_) => None,
        Request::Handshake
        | Request::RegisterNotification
        | Request::ProductId
        | Request::Version
        | Request::Battery
        | Request::NoiseControl
        | Request::FeatureSwitches(_)
        | Request::EqPreset
        | Request::BassLevel => return None,
    };
    if model.is_unconfirmed() {
        return Some(NOT_CONFIRMED);
    }
    offs.iter()
        .find(|o| {
            (o.models.is_empty() || o.models.contains(&model.product_id))
                && (o.what == Target::Every || Some(o.what) == target)
        })
        .map(|o| o.reason)
}

#[cfg(test)]
mod tests;
