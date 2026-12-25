//! Every mouse and keyboard that is connected, also those no family of ours can talk with.
//!
//! Only what the system says of them is read. No device is opened or asked anything. Linux only for now.

use std::fmt;

use dc_protocol::input::{Kind, Model};

use crate::hid::{HidError, SystemEntry};

#[cfg(target_os = "linux")]
mod sysfs;

#[cfg(target_os = "linux")]
pub(super) use sysfs::{batteries, hid_name, ids_on, own_identity, slot_of, uevent, unique};

/// How a device is connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Way {
    /// USB: its cable, or a receiver of its own. The system does not say which, nor whether a device behind a
    /// receiver is on.
    Usb,
    /// A receiver that the system knows as one, with the devices behind it. It lists those paired with it, also
    /// one that is off.
    Receiver,
    /// Bluetooth.
    Bluetooth,
}

/// A mouse or keyboard that is connected.
#[derive(Clone, PartialEq, Eq)]
pub struct Listed {
    /// The name the system has for it, made safe to show; `None` when it has none.
    pub name: Option<String>,
    /// What it is. For one that is both, what its first interface is.
    pub kind: Kind,
    /// How it is connected.
    pub way: Way,
    /// Its vendor and product id.
    pub ids: (u16, u16),
    /// Tells it from another of the same model, on every run. For a device on USB it is that of
    /// [`super::Interface::identity`]. Personal data (rule D7): it goes into a keyed id and nowhere else.
    pub identity: Vec<u8>,
    /// For [`Way::Receiver`], the identity of the receiver.
    pub receiver: Option<Vec<u8>>,
    /// Its slot at that receiver, as in [`super::SystemDevice::slot`]; `None` when the system does not say it.
    pub slot: Option<u8>,
    /// What it, or its receiver, is to the families of `dc_protocol::input`; `None` when none of them knows it.
    pub model: Option<&'static Model>,
    /// Its entries in the system's list of batteries.
    pub batteries: Vec<SystemEntry>,
}

impl fmt::Debug for Listed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Without the name and the identities (rule D7).
        f.debug_struct("Listed")
            .field("kind", &self.kind)
            .field("way", &self.way)
            .field("ids", &self.ids)
            .finish_non_exhaustive()
    }
}

/// The mice and keyboards of this computer, in a stable order.
///
/// # Errors
/// [`HidError::NotOnThisPlatform`] on Windows and macOS; [`HidError::Os`] when the system cannot be asked. A
/// device that cannot be read is left out.
pub fn connected() -> Result<Vec<Listed>, HidError> {
    #[cfg(target_os = "linux")]
    {
        sysfs::connected_at(std::path::Path::new("/sys"))
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err(HidError::NotOnThisPlatform)
    }
}
