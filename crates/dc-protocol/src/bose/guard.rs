// The functions and their names are derived from BudsLink (boseBudsConfig.js `CommandType` :38-77), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5: see guard/lists.rs.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Bose wire guard: which functions this app may send, with which operators, and which it must
//! never send.
//!
//! The lists are checked in production, not only in tests, at two places on the way out:
//! - [`super::frame::encode`] refuses a frame whose function is on [`NEVER_SENT`], or whose
//!   function and operator together are not on [`SENT`].
//! - [`super::messages::encode_request`], the only way the session builds a frame, also refuses a
//!   request that is turned off for the connected model ([`OFF`], [`NOT_READ`]).
//!
//! Both fail closed, for reads as for writes.

use thiserror::Error;

use super::frame::Operator;
use super::models::{BoseModel, BoseModelId};
use crate::wire::Source;

mod lists;
mod rests_on;

pub use lists::{CNC_SWITCHED, NEVER_SENT, NOT_CONFIRMED, NOT_READ, OFF, SENT};
pub use rests_on::{RESTS_ON, not_tried, prompts_go_by_the_device};

/// One function we deliberately send, with the operators we use on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// The function id.
    pub function: u16,
    /// The operators we send it with.
    pub operators: &'static [Operator],
    /// `BudsLink`'s name for it (first source).
    pub budslink: &'static str,
    /// The second source that agrees on the same id.
    pub second: Source,
}

/// Functions that must never be sent: `first` to `last`, both included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeverSentRange {
    /// The first function id.
    pub first: u16,
    /// The last function id.
    pub last: u16,
    /// The vendor's name for it.
    pub name: &'static str,
    /// What it does.
    pub what: &'static str,
}

/// A function that is not sent to some models, or is only read on them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Off {
    /// The function id.
    pub function: u16,
    /// The models.
    pub models: &'static [BoseModelId],
    /// Only changing it is turned off; it is still read.
    pub read_only: bool,
    /// What the sources say, for the audit (`docs/bose-id-audit.md`).
    pub others: &'static str,
    /// The reason shown to the user.
    pub reason: &'static str,
}

/// Models that are recognised and sent nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotRead {
    /// The models.
    pub models: &'static [BoseModelId],
    /// What the sources say, for the audit (`docs/bose-id-audit.md`).
    pub others: &'static str,
    /// The reason shown to the user.
    pub reason: &'static str,
}

/// Why the guard refused a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Refusal {
    /// The function is on [`NEVER_SENT`].
    #[error("function {function:#06x} ({name}) is never sent")]
    NeverSent {
        /// The function id.
        function: u16,
        /// The vendor's name for it.
        name: &'static str,
    },
    /// The function is turned off for the connected model.
    #[error("{reason}")]
    Disabled {
        /// The reason shown to the user.
        reason: &'static str,
    },
    /// The function and operator are on no list, so they are not ones we send. Fails closed.
    #[error("function {function:#06x} with operator {operator:#04x} is not one this app sends")]
    NotListed {
        /// The function id.
        function: u16,
        /// The operator's code.
        operator: u8,
    },
}

/// Checks a function and operator against the lists: never sent, then sent, else refused.
///
/// # Errors
/// [`Refusal`] for anything that is not a frame we send.
pub fn check(function: u16, operator: Operator) -> Result<(), Refusal> {
    if let Some(never) = NEVER_SENT
        .iter()
        .find(|n| (n.first..=n.last).contains(&function))
    {
        return Err(Refusal::NeverSent {
            function,
            name: never.name,
        });
    }
    let sent = SENT
        .iter()
        .any(|s| s.function == function && s.operators.contains(&operator));
    if sent {
        Ok(())
    } else {
        Err(Refusal::NotListed {
            function,
            operator: operator.code(),
        })
    }
}

fn off(model: &BoseModel, function: u16) -> Option<&'static Off> {
    OFF.iter()
        .find(|o| o.function == function && o.models.contains(&model.id))
}

/// Why nothing at all is sent to `model`, reads included, if it is not. A session with it would
/// wait for an answer to a question that is never asked.
#[must_use]
pub fn nothing_sent(model: &BoseModel) -> Option<&'static str> {
    NOT_READ
        .iter()
        .find(|n| n.models.contains(&model.id))
        .map(|n| n.reason)
}

/// Why `function` is not even read on `model`, if it is not.
#[must_use]
pub fn read_off(model: &BoseModel, function: u16) -> Option<&'static str> {
    nothing_sent(model).or_else(|| {
        off(model, function)
            .filter(|o| !o.read_only)
            .map(|o| o.reason)
    })
}

/// Why `function` is not changed on `model`, if it is not.
#[must_use]
pub fn write_off(model: &BoseModel, function: u16) -> Option<&'static str> {
    nothing_sent(model).or_else(|| off(model, function).map(|o| o.reason))
}

/// Why noise cancelling is not switched on or off on `model`, if it is not. Its level can still be
/// changed there while it is on, unless [`write_off`] says otherwise.
#[must_use]
pub fn cnc_switch_off(model: &BoseModel) -> Option<&'static str> {
    (!CNC_SWITCHED.contains(&model.id)).then_some(NOT_CONFIRMED)
}

/// Checks a function and operator for the connected model: that it is not turned off there. The
/// function and operator themselves are checked by [`check`].
///
/// # Errors
/// [`Refusal::Disabled`] when the frame must not be sent to this model.
pub fn check_model(function: u16, operator: Operator, model: &BoseModel) -> Result<(), Refusal> {
    let reason = if operator == Operator::Get {
        read_off(model, function)
    } else {
        write_off(model, function)
    };
    reason.map_or(Ok(()), |reason| Err(Refusal::Disabled { reason }))
}

#[cfg(test)]
mod tests;
