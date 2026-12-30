//! Systems without the local connection: no app is ever found, and nothing listens.

use std::convert::Infallible;

use dc_core::DeviceId;

use super::{Claim, ControlError, Kept, Show};
use crate::{DeviceManager, DeviceSnapshot, LinkChange, Repaint, Setting, Ticket, WriteOutcome};

/// Never made on this system.
#[derive(Debug)]
pub struct Listener(Infallible);

/// Never made on this system.
#[derive(Debug)]
pub struct Client(Infallible);

/// There is no place to listen on this system.
#[must_use]
pub fn claim() -> Claim {
    Claim::NoPlace("not available on this system yet".to_owned())
}

#[expect(missing_docs, reason = "documented on the Unix client")]
impl Client {
    /// No app is ever found here.
    ///
    /// # Errors
    ///
    /// Never; the `Result` matches the Unix client.
    pub fn find(_wake: Repaint) -> Result<Option<Self>, ControlError> {
        Ok(None)
    }

    pub fn closed(&self) -> bool {
        match self.0 {}
    }

    pub fn devices(&self) -> Vec<DeviceSnapshot> {
        match self.0 {}
    }

    pub fn listed(&self) -> Ticket<()> {
        match self.0 {}
    }

    pub fn set(&self, _id: &DeviceId, _setting: Setting) -> Ticket<WriteOutcome> {
        match self.0 {}
    }

    pub fn connect(&self, _id: &DeviceId) -> Ticket<LinkChange> {
        match self.0 {}
    }

    pub fn disconnect(&self, _id: &DeviceId) -> Ticket<LinkChange> {
        match self.0 {}
    }

    pub fn set_apple_link(&self, _id: &DeviceId, _on: bool) -> Ticket<()> {
        match self.0 {}
    }

    pub fn check(&self, _id: &DeviceId) -> Ticket<crate::check::Report> {
        match self.0 {}
    }

    pub fn show(&self) -> Ticket<()> {
        match self.0 {}
    }

    pub fn last_connected(&self) -> Ticket<Option<DeviceId>> {
        match self.0 {}
    }
}

impl DeviceManager {
    /// Never called on this system.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the same signature as the Unix server, which keeps the listener"
    )]
    pub fn serve(&self, listener: Listener, _show: Show) {
        match listener.0 {}
    }

    /// Never called on this system.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the same signature as the Unix server, which keeps the listener"
    )]
    pub fn serve_with(&self, listener: Listener, _show: Show, _kept: Kept) {
        match listener.0 {}
    }
}
