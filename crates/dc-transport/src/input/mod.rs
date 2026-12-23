//! Mice and keyboards on USB: finds the listed ones and exchanges reports with them.
//!
//! Only [`Frame`]s are sent, and only to the listed interface of a listed device
//! (`dc_protocol::input`). Linux only for now.

use std::fmt;

use dc_protocol::input::{Frame, Model};

pub use crate::hid::HidError;

#[cfg(target_os = "linux")]
mod hidraw;
mod listing;
mod recorded;

#[cfg(target_os = "linux")]
pub use hidraw::HidrawInput;
pub use listing::{Listed, Way, connected};
pub use recorded::{RecordedInput, RecordingError};

/// A listed interface that is plugged in.
#[derive(Clone, PartialEq, Eq)]
pub struct Interface {
    /// What it is.
    pub model: &'static Model,
    /// Its USB vendor and product id.
    pub ids: (u16, u16),
    /// The name the system has for it, made safe to show. Only for one that no list of ids has: a `model` that was
    /// recognised by the descriptor stands for many. Personal data like the identity.
    pub name: Option<String>,
    /// Tells it from another of the same model, on every run: its ids, the USB port and its serial number, if it
    /// has one. Personal data (rule D7): it goes into a keyed id and nowhere else.
    pub identity: Vec<u8>,
    /// Which node of the bus it is.
    pub node: String,
}

impl fmt::Debug for Interface {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Without the identity and the name (rule D7).
        f.debug_struct("Interface")
            .field("model", &self.model.name)
            .field("node", &self.node)
            .finish_non_exhaustive()
    }
}

/// Finds and opens the devices.
pub trait InputBus: Send {
    /// The listed interfaces that are plugged in, in a stable order. Asks the devices nothing.
    ///
    /// # Errors
    /// When the system cannot be asked. A device that cannot be read is left out.
    fn interfaces(&self) -> Result<Vec<Interface>, HidError>;

    /// Opens `interface`, after checking again that it is the listed one.
    ///
    /// # Errors
    /// [`HidError`].
    fn open(&self, interface: &Interface) -> Result<Box<dyn InputLink>, HidError>;
}

/// An open interface. It closes when dropped.
pub trait InputLink: Send {
    /// Sends a report ([`dc_protocol::input::Channel`]).
    ///
    /// # Errors
    /// [`HidError`].
    fn send(&mut self, frame: &Frame) -> Result<(), HidError>;

    /// Reads the answer: the feature report, or the next input report. Empty when no input report came in time.
    ///
    /// # Errors
    /// [`HidError`].
    fn fetch(&mut self) -> Result<Vec<u8>, HidError>;
}

/// The mice and keyboards of this computer.
///
/// # Errors
/// [`HidError::NotOnThisPlatform`] on Windows and macOS.
pub fn system_input() -> Result<Box<dyn InputBus>, HidError> {
    #[cfg(target_os = "linux")]
    {
        Ok(Box::new(HidrawInput::system()))
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err(HidError::NotOnThisPlatform)
    }
}
