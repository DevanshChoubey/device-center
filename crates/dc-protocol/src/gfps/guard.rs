// The codes are derived from BudsLink (https://github.com/maniacx/BudsLink), gfpsConfig.js
// (MessageGroup and codes, lines 7-23), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5: see guard/lists.rs.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Fast Pair wire guard: which messages this app may send, and which it must never send.
//!
//! [`super::frame::encode`], the only way a session builds bytes to send, refuses a message that is
//! on [`NEVER_SENT`], one that is not on [`SENT`], and one whose payload is not as long as the one
//! real devices were seen to accept. It fails closed, for reads as for writes.

use thiserror::Error;

use super::frame::Frame;
use crate::wire::Source;

mod lists;

pub use lists::{NEVER_SENT, SENT};

/// One message we deliberately send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// The message group.
    pub group: u8,
    /// The code within the group.
    pub code: u8,
    /// The exact payload length.
    pub len: usize,
    /// BudsLink's name for it (first source).
    pub budslink: &'static str,
    /// The second source that agrees on the same group and code.
    pub second: Source,
}

/// Messages that must never be sent: codes `first` to `last` of a group, both included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeverSent {
    /// The message group.
    pub group: u8,
    /// The first code.
    pub first: u8,
    /// The last code.
    pub last: u8,
    /// The specification's name for it.
    pub name: &'static str,
    /// What it does.
    pub what: &'static str,
}

/// Why the guard refused a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Refusal {
    /// The message is on [`NEVER_SENT`].
    #[error("message {group:#04x} {code:#04x} ({name}) is never sent")]
    NeverSent {
        /// The message group.
        group: u8,
        /// The code.
        code: u8,
        /// The specification's name for it.
        name: &'static str,
    },
    /// The message is on no list, so it is not one we send. Fails closed.
    #[error("message {group:#04x} {code:#04x} is not one this app sends")]
    NotListed {
        /// The message group.
        group: u8,
        /// The code.
        code: u8,
    },
    /// The payload is not as long as the one this message has.
    #[error("message {group:#04x} {code:#04x} is not sent with {len} bytes")]
    Length {
        /// The message group.
        group: u8,
        /// The code.
        code: u8,
        /// The payload length.
        len: usize,
    },
}

/// Checks a frame against the lists: never sent, then sent, else refused.
///
/// # Errors
/// [`Refusal`] for anything that is not a message we send.
pub fn check(frame: &Frame) -> Result<(), Refusal> {
    let (group, code, len) = (frame.group, frame.code, frame.payload.len());
    if let Some(never) = NEVER_SENT
        .iter()
        .find(|n| n.group == group && (n.first..=n.last).contains(&code))
    {
        return Err(Refusal::NeverSent {
            group,
            code,
            name: never.name,
        });
    }
    match SENT.iter().find(|s| s.group == group && s.code == code) {
        None => Err(Refusal::NotListed { group, code }),
        Some(sent) if sent.len != len => Err(Refusal::Length { group, code, len }),
        Some(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests;
