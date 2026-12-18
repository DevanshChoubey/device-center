// The command numbers are derived from BudsLink (https://github.com/maniacx/BudsLink), opoBuds/opoBudsConfig.js
// (`Cmd` :19-101, `FeatureId` :118-129), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5: see guard/lists.rs.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The OPPO-family wire guard: which requests this app may send, and which it must never send.
//!
//! [`encode`] is the only way a session builds a request to send. It refuses a command that is not
//! on [`SENT`], and one whose payload is not a payload this app builds for it. [`encode_init`] adds
//! the init requests of the paced session ([`INIT_SENT`]): the event codes, the subscription to a
//! part of battery, wearing and noise control, and a batch of reads [`encode`] lets out.
//! [`encode_answer`] is the only way it builds an answer to a request of the earbuds: only the
//! answers on [`ANSWERED`], with the payloads listed there. [`write_off`] says which changes are
//! not made on a model. All of them fail closed.

use thiserror::Error;

use super::frame;
use super::messages::Request;
use super::models::{Feature, OppoModel, all_models};
use crate::wire::Source;

mod lists;

pub use lists::{ANSWERED, INIT_SENT, NEVER_SENT, OFF, SENT, SWITCHES};

/// A command we send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// The command.
    pub command: u16,
    /// BudsLink's name for it (first source).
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

/// A request of the paced session's init that [`SENT`] does not have (`super::init`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InitSent {
    /// The command.
    pub command: u16,
    /// What it asks.
    pub what: &'static str,
    /// Where the command and its payload come from: a `derived-private` key.
    pub source: &'static str,
    /// A second source that gives the same id, if one was found. `None` is "one source": the owner
    /// allowed these without one (ruling of 2026-12-17; `docs/oppo-id-audit.md`).
    pub second: Option<Source>,
}

/// An answer to a request the earbuds send on their own (`super::answer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answered {
    /// The answer's command (the request's with bit 15 set); `None` for the answer `01` to every
    /// command outside groups `01`-`05` and `0F`.
    pub command: Option<u16>,
    /// What the earbuds ask.
    pub what: &'static str,
    /// Where the answer comes from: a `derived-private` key.
    pub source: &'static str,
    /// The second source, if one was found. `None` is "one source": the owner allowed these
    /// answers without one (ruling of 2026-12-17; `docs/oppo-id-audit.md`).
    pub second: Option<Source>,
}

/// The command groups (high byte) whose requests are not answered with `01`
/// (derived-private: PN-OPPO-400).
pub(crate) const KNOWN_GROUPS: [u16; 6] = [0x01, 0x02, 0x03, 0x04, 0x05, 0x0F];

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
    /// The switch; `None` for every setting of the model.
    pub feature: Option<Feature>,
    /// The reason shown to the user.
    pub reason: &'static str,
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
        | (0x0205, [0x03, 0x01, 0x02, 0x03]) => true,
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

/// The frame of a request of the paced session's init: one [`encode`] lets out, or one on
/// [`INIT_SENT`] with the payload listed there.
///
/// # Errors
/// [`Refusal`] for anything else.
pub fn encode_init(command: u16, seq: u8, payload: &[u8]) -> Result<Vec<u8>, Refusal> {
    check_init(command, payload)?;
    frame::assemble(command, seq, payload).map_err(|_| Refusal::Payload(command))
}

/// The events the paced session may subscribe to: battery, wearing, noise control.
const EVENTS: [u8; 3] = [0x01, 0x02, 0x03];

fn check_init(command: u16, payload: &[u8]) -> Result<(), Refusal> {
    if let Some(never) = NEVER_SENT
        .iter()
        .find(|n| (n.first..=n.last).contains(&command))
    {
        return Err(Refusal::NeverSent(never.name));
    }
    if !INIT_SENT.iter().any(|s| s.command == command) {
        return check(command, payload);
    }
    let known = match (command, payload) {
        (0x0200, []) => true,
        (0x0201, [code]) => EVENTS.contains(code),
        (0x0205, [count, codes @ ..]) => {
            usize::from(*count) == codes.len()
                && !codes.is_empty()
                && codes.iter().all(|c| EVENTS.contains(c))
                && codes.windows(2).all(|w| matches!(w, [a, b] if a < b))
        }
        (0x012F, [count, reads @ ..]) => batch_reads(reads) == Some(usize::from(*count)),
        _ => false,
    };
    if known {
        Ok(())
    } else {
        Err(Refusal::Payload(command))
    }
}

/// The number of reads in a batch payload, if each is a read (`0x01xx`) [`check`] lets out and
/// nothing is left over.
fn batch_reads(mut rest: &[u8]) -> Option<usize> {
    let mut n = 0usize;
    while !rest.is_empty() {
        let [c0, c1, l0, l1, tail @ ..] = rest else {
            return None;
        };
        let command = u16::from_le_bytes([*c0, *c1]);
        let len = usize::from(u16::from_le_bytes([*l0, *l1]));
        let payload = tail.get(..len)?;
        if command >> 8 != 0x01 || check(command, payload).is_err() {
            return None;
        }
        rest = tail.get(len..)?;
        n = n.checked_add(1)?;
    }
    Some(n)
}

/// The frame of an answer to a request of the earbuds, if it is one on [`ANSWERED`].
///
/// # Errors
/// [`Refusal::NotListed`] for a command that is not an answer on the list,
/// [`Refusal::Payload`] for a payload that is not the listed one, or too long for a frame.
pub fn encode_answer(command: u16, seq: u8, payload: &[u8]) -> Result<Vec<u8>, Refusal> {
    check_answer(command, payload)?;
    frame::assemble(command, seq, payload).map_err(|_| Refusal::Payload(command))
}

fn check_answer(command: u16, payload: &[u8]) -> Result<(), Refusal> {
    let request = command & 0x7FFF;
    if let Some(never) = NEVER_SENT
        .iter()
        .find(|n| (n.first..=n.last).contains(&request))
    {
        return Err(Refusal::NeverSent(never.name));
    }
    let unknown_group = command & 0x8000 != 0 && !KNOWN_GROUPS.contains(&(request >> 8));
    let listed = ANSWERED.iter().any(|a| match a.command {
        Some(c) => c == command,
        None => unknown_group,
    });
    if !listed {
        return Err(Refusal::NotListed(command));
    }
    let known = match (command, payload) {
        (0x8500, [0x00, _, _, _, _])
        | (0x850C, [0x00, 0x01, 0x00])
        | (0x851C, [0x00, 0x00, 0x00])
        | (0x851D, [0x01])
        | (0x8204, [0x00, 0xF2] | [0x00 | 0x01, 0xF4]) => true,
        (0x8204, [0x00, 0xF4, text @ ..]) => {
            text == b"{}"
                || (text.starts_with(b"{\"cmd\":\"")
                    && matches!(super::json::cmd_of(text), super::json::Scan::Cmd(_)))
        }
        (_, [0x01]) => unknown_group,
        _ => false,
    };
    if known {
        Ok(())
    } else {
        Err(Refusal::Payload(command))
    }
}

/// Why `request` is not sent to `model`, if it changes something and is not.
#[must_use]
pub fn write_off(model: &OppoModel, request: &Request) -> Option<&'static str> {
    let feature = match request {
        Request::SetFeatureSwitch(feature, _) => Some(*feature),
        Request::SetNoiseControl(_) | Request::SetEqPreset(_) | Request::SetBassLevel(_) => None,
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
    OFF.iter()
        .find(|o| {
            (o.models.is_empty() || o.models.contains(&model.product_id))
                && (o.feature.is_none() || o.feature == feature)
        })
        .map(|o| o.reason)
}

#[cfg(test)]
mod tests;
