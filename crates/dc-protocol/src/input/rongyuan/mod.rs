//! Keyboards and mice on `RongYuan` hardware: `MonsGeek`, Akko and others. None is listed yet, so nothing is
//! opened and nothing is sent.

use super::guard::{NeverSent, Sent};
use super::{Conversation, Exchange, Found, Model};

/// The devices and receivers that are known.
pub static MODELS: &[Model] = &[];

/// Every command we send.
pub static SENT: &[Sent] = &[];

/// Commands that must never be sent.
pub static NEVER_SENT: &[NeverSent] = &[];

/// The command of `bytes`, when it is exactly a report we build.
#[must_use]
pub fn command_of(_bytes: &[u8]) -> Option<u16> {
    None
}

/// Asks a receiver for the batteries of its devices.
#[derive(Debug)]
pub struct Battery;

impl Battery {
    pub(super) fn new(_model: &'static Model) -> Self {
        Self
    }
}

impl Conversation for Battery {
    fn next(&mut self) -> Option<Exchange> {
        None
    }

    fn answer(&mut self, _report: &[u8]) {}

    fn found(&self) -> Vec<Found> {
        Vec::new()
    }
}
