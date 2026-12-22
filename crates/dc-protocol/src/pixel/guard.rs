// The method and setting ids are derived from BudsLink (https://github.com/maniacx/BudsLink),
// googleBuds/googleBudsConfig.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5: see guard/lists.rs.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Pixel Buds wire guard: which requests this app may send, and which it must never send.
//!
//! [`encode`] is the only way a session builds bytes to send. It refuses everything that is not a
//! plain request to the Maestro service for a method on [`METHODS`], with a payload that method
//! takes: nothing for a subscription, one setting on [`SETTINGS`] for a read, and for a write one
//! of its settings marked as written, with a value the buds have. It fails closed.

use thiserror::Error;

use super::eq::EqBands;
use super::extra;
use super::hdlc::{self, Channel};
use super::proto::{Field, WireValue, fields};
use super::rpc::{self, MAESTRO_SERVICE, Method, PacketType, RpcPacket, Status};

mod lists;

pub use lists::{METHODS, NEVER_SENT, SETTINGS};

/// Where a second source, besides BudsLink, gives the same name and number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Second {
    /// The name as written there.
    pub name: &'static str,
    /// The file at a pinned commit, with a line anchor.
    pub url: &'static str,
    /// The date it was read.
    pub date: &'static str,
}

/// A method we call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SentMethod {
    /// The method.
    pub method: Method,
    /// BudsLink's name for it (first source).
    pub budslink: &'static str,
    /// The second source. Its name hashes to the method id.
    pub second: Second,
}

/// A setting we read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SentSetting {
    /// The setting number.
    pub id: u32,
    /// Whether we also write it.
    pub written: bool,
    /// BudsLink's name for it (first source), if it has the setting.
    pub budslink: Option<&'static str>,
    /// The name in `maestro_pw.proto` of qzed/pbpctrl, the first source where BudsLink has none.
    pub pbpctrl: Option<&'static str>,
    /// The second source.
    pub second: Second,
}

/// A method of the buds that must never be called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeverSent {
    /// The service id.
    pub service: u32,
    /// The method id.
    pub method: u32,
    /// The name of the method.
    pub name: &'static str,
    /// What it does.
    pub what: &'static str,
}

/// Why the guard refused a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Refusal {
    /// The method is on [`NEVER_SENT`].
    #[error("{0} is never called")]
    NeverSent(&'static str),
    /// Not a plain request to a method we call.
    #[error("packet is not a request this app sends")]
    NotListed,
    /// The setting is not one we read, or not one we write.
    #[error("setting {0} is not one this app sends")]
    Setting(u32),
    /// The payload is not what the method or the setting takes.
    #[error("payload is not one this app sends")]
    Payload,
}

/// The HDLC frame of `packet`, if it may be sent.
///
/// # Errors
/// [`Refusal`] for anything that is not a request we send.
pub fn encode(channel: Channel, packet: &RpcPacket) -> Result<Vec<u8>, Refusal> {
    check(packet)?;
    if packet.channel != channel.id() {
        return Err(Refusal::NotListed);
    }
    Ok(hdlc::assemble(channel, &rpc::assemble(packet)))
}

fn check(packet: &RpcPacket) -> Result<(), Refusal> {
    if let Some(never) = NEVER_SENT
        .iter()
        .find(|n| n.service == packet.service && n.method == packet.method.id())
    {
        return Err(Refusal::NeverSent(never.name));
    }
    if packet.service != MAESTRO_SERVICE
        || packet.kind != PacketType::Request
        || packet.status != Status::Ok
        || !METHODS.iter().any(|m| m.method == packet.method)
    {
        return Err(Refusal::NotListed);
    }
    match packet.method {
        Method::SubscribeRuntimeInfo | Method::SubscribeSettingsChanges => {
            if packet.payload.is_empty() {
                Ok(())
            } else {
                Err(Refusal::Payload)
            }
        }
        Method::ReadSetting => read(&packet.payload),
        Method::WriteSetting => write(&packet.payload),
        Method::GetSoftwareInfo | Method::Unknown(_) => Err(Refusal::NotListed),
    }
}

/// The one field of a message that has exactly one.
fn only(message: &[u8]) -> Result<Field<'_>, Refusal> {
    let all = fields(message).map_err(|_| Refusal::Payload)?;
    match all.as_slice() {
        [field] => Ok(*field),
        _ => Err(Refusal::Payload),
    }
}

/// `4: <setting number>`.
fn read(payload: &[u8]) -> Result<(), Refusal> {
    let field = only(payload)?;
    let (4, WireValue::Varint(number)) = (field.number, field.value) else {
        return Err(Refusal::Payload);
    };
    let id = u32::try_from(number).map_err(|_| Refusal::Payload)?;
    if SETTINGS.iter().any(|s| s.id == id) {
        Ok(())
    } else {
        Err(Refusal::Setting(id))
    }
}

/// `4: { <setting number>: <value> }`.
fn write(payload: &[u8]) -> Result<(), Refusal> {
    let field = only(payload)?;
    let (4, WireValue::Bytes(setting)) = (field.number, field.value) else {
        return Err(Refusal::Payload);
    };
    let setting = only(setting)?;
    if !SETTINGS.iter().any(|s| s.id == setting.number && s.written) {
        return Err(Refusal::Setting(setting.number));
    }
    let known = match (setting.number, setting.value) {
        // 1 to 4: off, noise cancelling, transparency, adaptive.
        (13, WireValue::Varint(mode)) => (1..=4).contains(&mode),
        (2 | 4 | 11 | 15 | 19 | 22 | 27 | 28, WireValue::Varint(on)) => on <= 1,
        // 1 is off and 2 is on.
        (29, WireValue::Varint(on)) => (1..=2).contains(&on),
        (17, WireValue::Varint(balance)) => balance <= extra::BALANCE_WIRE_MAX,
        (7, WireValue::Bytes(actions)) => extra::hold_is_sendable(actions),
        (12, WireValue::Bytes(modes)) => gesture_loop(modes),
        (16, WireValue::Bytes(bands)) => equalizer(bands),
        _ => false,
    };
    if known { Ok(()) } else { Err(Refusal::Payload) }
}

/// The four flags of the press-and-hold modes, in order, with at least two of them on (Google's app
/// never leaves fewer, `docs/pixel-id-audit.md`).
fn gesture_loop(message: &[u8]) -> bool {
    let Ok(all) = fields(message) else {
        return false;
    };
    let flag = |field: &Field<'_>, number| {
        field.number == number && matches!(field.value, WireValue::Varint(0 | 1))
    };
    let on = all.iter().filter(|f| f.value == WireValue::Varint(1));
    all.len() == 4 && all.iter().zip(1_u32..).all(|(f, n)| flag(f, n)) && on.count() >= 2
}

/// Five gains, in order, each finite and -6 to 6 dB.
fn equalizer(message: &[u8]) -> bool {
    let Ok(all) = fields(message) else {
        return false;
    };
    let mut bits = [0; 5];
    if all.len() != bits.len() {
        return false;
    }
    for ((slot, field), number) in bits.iter_mut().zip(&all).zip(1_u32..) {
        let (true, WireValue::Fixed32(raw)) = (field.number == number, field.value) else {
            return false;
        };
        *slot = u32::from_le_bytes(raw);
    }
    EqBands::from_bits(bits).is_ok()
}

#[cfg(test)]
mod tests;
