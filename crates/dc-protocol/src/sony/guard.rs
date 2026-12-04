// The commands and their names are derived from BudsLink (sonyConfig.js, sonySocketV1.js and
// sonySocketV2.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5): see guard/lists.rs.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Sony wire guard: which commands this app may send, and which it must never send.
//!
//! The lists are checked in production, not only in tests. [`super::frame::encode`] refuses a
//! frame that carries a command not on [`SENT_COMMANDS`] or one on [`NEVER_SENT`], and
//! `v1::Request::payload` and `v2::payload` refuse the same way before a payload exists. The
//! guard fails closed: a command that is on no list is refused too.
//!
//! A Sony command is identified by its protocol dialect, its message kind (Command 1 or
//! Command 2: the two kinds reuse opcodes), its opcode and the inquired type or sub-id byte that
//! follows it. Dialect matters because the same opcode means different things: `0x22` is "power
//! off" on v1 and "get battery" on v2.
//!
//! Rule "Wire safety" (`docs/engineering-rules.md`): every entry of [`SENT_COMMANDS`] names a
//! second source, Gadgetbridge, a vendor-derived client table read on a date (`derived-doc`) or a
//! capture from a real device, that agrees with BudsLink on the same value. A command BudsLink
//! alone supports, or whose second source sends another layout or type, is on
//! [`DISABLED_COMMANDS`] and is refused with a reason until it is verified on hardware. A client
//! that merely does not implement a variant is not a disagreement.

use super::frame::MessageType;
use crate::wire::Source;

mod lists;

pub use lists::{DISABLED_COMMANDS, NEVER_SENT, SENT_COMMANDS};

/// Which Sony protocol dialect a command belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    /// Protocol v1 (`sonySocketV1.js`).
    V1,
    /// Protocol v2 (`sonySocketV2.js`).
    V2,
}

/// Which dialects a denylist entry applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Protocol v1 only.
    V1,
    /// Protocol v2 only.
    V2,
    /// Both dialects.
    Both,
}

impl Scope {
    fn covers(self, dialect: Dialect) -> bool {
        matches!(
            (self, dialect),
            (Scope::Both, _) | (Scope::V1, Dialect::V1) | (Scope::V2, Dialect::V2)
        )
    }
}

/// One command we deliberately send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SentCommand {
    /// The protocol dialect.
    pub dialect: Dialect,
    /// The message kind it is sent as.
    pub kind: MessageType,
    /// The opcode byte (first payload byte).
    pub opcode: u8,
    /// The inquired type or sub-id byte (second payload byte).
    pub sub: u8,
    /// BudsLink's name for it (first source).
    pub budslink: &'static str,
    /// The second, independent source that agrees on the same value.
    pub second: Source,
}

/// A command that is built but turned off, with the reason shown to the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisabledCommand {
    /// The protocol dialect.
    pub dialect: Dialect,
    /// The message kind it would be sent as.
    pub kind: MessageType,
    /// The opcode byte.
    pub opcode: u8,
    /// The sub-id byte.
    pub sub: u8,
    /// BudsLink's name for it.
    pub budslink: &'static str,
    /// What the other sources have instead, for the audit (`docs/sony-id-audit.md`).
    pub others: &'static str,
    /// The reason shown in the app and the CLI.
    pub reason: &'static str,
}

/// A command that must never be sent: one opcode and sub-id, or an opcode with every sub-id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeverSentCommand {
    /// The dialects it applies to.
    pub scope: Scope,
    /// The message kind it travels as.
    pub kind: MessageType,
    /// The opcode byte.
    pub opcode: u8,
    /// The sub-id byte it is refused for, or `None` for every sub-id of the opcode (and for a
    /// payload with no sub-id).
    pub sub: Option<u8>,
    /// The upstream name, copied exactly.
    pub name: &'static str,
    /// What it does, and where the name comes from.
    pub source: &'static str,
}

/// Why the guard refused a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The opcode (with this sub-id, where the entry names one) is on [`NEVER_SENT`].
    NeverSent {
        /// The opcode.
        opcode: u8,
        /// Its upstream name.
        name: &'static str,
    },
    /// The command is on [`DISABLED_COMMANDS`]: built upstream, turned off here.
    Disabled {
        /// The reason shown to the user.
        reason: &'static str,
    },
    /// The command is on no list, so it is not one we send. Fails closed.
    NotListed {
        /// The opcode, if the payload had one.
        opcode: Option<u8>,
        /// The sub-id, if the payload had one.
        sub: Option<u8>,
    },
}

/// The upstream name of a command that must never be sent, if this opcode and sub-id of this kind
/// and dialect is on [`NEVER_SENT`]. An entry with no sub-id covers every sub-id, and a payload
/// with no sub-id.
#[must_use]
pub fn never_sent(
    dialect: Dialect,
    kind: MessageType,
    opcode: u8,
    sub: Option<u8>,
) -> Option<&'static str> {
    NEVER_SENT
        .iter()
        .find(|n| {
            n.scope.covers(dialect)
                && n.kind == kind
                && n.opcode == opcode
                && n.sub.is_none_or(|s| Some(s) == sub)
        })
        .map(|n| n.name)
}

/// The guard. Checks a frame's kind and payload against the lists, in this order: never sent,
/// sent, disabled, else refused (fails closed).
///
/// An ACK with an empty payload passes; an ACK that carries a payload, and a frame of an unknown
/// kind, are refused.
///
/// # Errors
/// [`Refusal`] for anything that is not a command we send.
pub fn check(dialect: Dialect, kind: MessageType, payload: &[u8]) -> Result<(), Refusal> {
    match kind {
        MessageType::Ack if payload.is_empty() => return Ok(()),
        MessageType::Ack | MessageType::Unknown(_) => {
            return Err(Refusal::NotListed {
                opcode: payload.first().copied(),
                sub: payload.get(1).copied(),
            });
        }
        MessageType::Command1 | MessageType::Command2 => {}
    }
    let opcode = payload.first().copied();
    let sub = payload.get(1).copied();
    let (Some(op), Some(sb)) = (opcode, sub) else {
        // A command with no sub-id byte is not one we build.
        return match opcode.and_then(|op| never_sent(dialect, kind, op, sub).map(|name| (op, name)))
        {
            Some((opcode, name)) => Err(Refusal::NeverSent { opcode, name }),
            None => Err(Refusal::NotListed { opcode, sub }),
        };
    };
    if let Some(name) = never_sent(dialect, kind, op, Some(sb)) {
        return Err(Refusal::NeverSent { opcode: op, name });
    }
    if SENT_COMMANDS
        .iter()
        .any(|c| c.dialect == dialect && c.kind == kind && c.opcode == op && c.sub == sb)
    {
        return Ok(());
    }
    if let Some(d) = DISABLED_COMMANDS
        .iter()
        .find(|d| d.dialect == dialect && d.kind == kind && d.opcode == op && d.sub == sb)
    {
        return Err(Refusal::Disabled { reason: d.reason });
    }
    Err(Refusal::NotListed { opcode, sub })
}

#[cfg(test)]
mod tests;
