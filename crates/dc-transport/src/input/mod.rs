//! Mice and keyboards on USB, and some on Bluetooth: finds the listed ones and exchanges reports with them.
//!
//! Only [`Frame`]s are sent, and only to the listed interface of a listed device
//! (`dc_protocol::input`). On Linux, Windows and macOS.

use std::fmt;
use std::time::Duration;

use dc_protocol::input::{Frame, Model};

use crate::hid::SystemEntry;

pub use crate::hid::HidError;

/// An advanced-key report can fit several Wooting models. Check the open device
/// before handing the bytes to the OS, even when its report size is correct.
fn report_for<'a>(frame: &'a Frame, model: &Model) -> Result<&'a [u8], HidError> {
    frame
        .fits_wooting(model)
        .then(|| frame.bytes())
        .ok_or(HidError::NotTheListedInterface)
}

#[cfg(target_os = "linux")]
mod bluetooth;
#[cfg(any(test, target_os = "linux", windows))]
mod fetch;
#[cfg(target_os = "linux")]
mod helper;
#[cfg(target_os = "linux")]
mod hidraw;
#[cfg(any(test, target_os = "linux", target_os = "macos"))]
mod listed;
mod listing;
#[cfg(any(test, target_os = "macos"))]
mod macos;
mod recorded;
#[cfg(any(test, target_os = "linux", target_os = "macos", windows))]
mod unread;
#[cfg(any(windows, test))]
pub(crate) mod windows;

#[cfg(target_os = "linux")]
pub use hidraw::HidrawInput;
pub use listing::{Listed, Way, connected};
#[cfg(target_os = "macos")]
pub use macos::MacInput;
pub use recorded::{RecordedInput, RecordingError};
#[cfg(windows)]
pub use windows::WindowsInput;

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
    /// What its descriptor says; `None` where the system does not show it.
    pub layout: Option<Layout>,
}

/// What an interface says of itself, for the report of "Check my device".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// Its number.
    pub number: u8,
    /// The usage page and usage of each top-level collection, in order.
    pub collections: Vec<(u16, u16)>,
}

impl fmt::Debug for Interface {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Without the identity and the name (rule D7). On Windows the node is an identity, too: its path is made
        // for this very device.
        let mut out = f.debug_struct("Interface");
        out.field("model", &self.model.name);
        if cfg!(not(windows)) {
            out.field("node", &self.node);
        }
        out.finish_non_exhaustive()
    }
}

/// A device behind a listed interface, as the system has it.
#[derive(Clone, PartialEq, Eq)]
pub struct SystemDevice {
    /// Its slot at the receiver, with the number the device has in the receiver's own reports; `None` for a device
    /// on its cable or on Bluetooth, which is the interface's only one.
    pub slot: Option<u8>,
    /// Tells it from another one that is in this slot later. Personal data (rule D7): it goes into a keyed id and
    /// nowhere else.
    pub identity: Vec<u8>,
    /// Its entries in the system's list of batteries; none while the system knows no battery of it.
    pub batteries: Vec<SystemEntry>,
}

impl fmt::Debug for SystemDevice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Without the identity (rule D7).
        f.debug_struct("SystemDevice")
            .field("slot", &self.slot)
            .field("batteries", &self.batteries)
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

    /// Whether a driver of the system reads the batteries behind `interface`. They are then not asked here.
    fn system_has_battery(&self, _interface: &Interface) -> bool {
        false
    }

    /// The devices behind `interface` that the system made one of its own for, each with its slot. `None` when the
    /// system does not say for certain which is which. Asks the devices nothing.
    fn system_devices(&self, _interface: &Interface) -> Option<Vec<SystemDevice>> {
        None
    }

    /// Whether the system would let this user open `interface`, as far as it says so without opening it.
    ///
    /// # Errors
    /// [`HidError`], for one that it would not.
    fn may_open(&self, _interface: &Interface) -> Result<(), HidError> {
        Ok(())
    }

    /// Opens `interface`, after checking again that it is the listed one.
    ///
    /// # Errors
    /// [`HidError`].
    fn open(&self, interface: &Interface) -> Result<Box<dyn InputLink>, HidError>;

    /// Open only for sending a temporary picture and handing the screen back. The system must
    /// check both unnumbered reports on the same listed interface, even if ordinary key settings need just one.
    ///
    /// # Errors
    /// [`HidError`] when the model, interface or pair of reports cannot be verified or opened.
    fn open_screen(&self, _interface: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        Err(HidError::NotTheListedInterface)
    }
}

/// Check the listed device's identity before looking for its additional screen reports.
#[cfg(any(target_os = "linux", target_os = "macos", windows, test))]
fn for_screen(interface: &Interface) -> Result<&'static Model, HidError> {
    if interface.ids != (interface.model.vendor, interface.model.product) {
        return Err(HidError::NotTheListedInterface);
    }
    dc_protocol::input::unread::screen_model(interface.model).ok_or(HidError::NotTheListedInterface)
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

    /// Waits at most `wait` for a report that the device sends by itself, such as that a button is held. Empty when
    /// none came. Only for reports ([`dc_protocol::input::Channel::Interrupt`]); a link that cannot wait for less
    /// than its usual time waits that.
    ///
    /// # Errors
    /// [`HidError`].
    fn listen(&mut self, wait: Duration) -> Result<Vec<u8>, HidError> {
        let _ = wait;
        self.fetch()
    }

    /// The version that the USB device says it has (`bcdDevice`): `0x0416` is 4.16. `None` when the system does not tell, and on
    /// Bluetooth.
    fn firmware(&self) -> Option<u16> {
        None
    }
}

/// The mice and keyboards of this computer.
///
/// # Errors
/// [`HidError::NotOnThisPlatform`] on any other system.
pub fn system_input() -> Result<Box<dyn InputBus>, HidError> {
    #[cfg(target_os = "linux")]
    {
        Ok(Box::new(HidrawInput::system()))
    }
    #[cfg(windows)]
    {
        Ok(Box::new(WindowsInput))
    }
    #[cfg(target_os = "macos")]
    {
        Ok(Box::new(MacInput))
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        Err(HidError::NotOnThisPlatform)
    }
}

/// Makes macOS ask the person for the "Input Monitoring" permission, if they never answered that, and waits for the
/// answer; whether it is there afterwards. Nothing else in this crate ever makes macOS ask.
///
/// Only for a click of the person, and never on the main thread.
///
/// # Errors
/// [`HidError::NotOnThisPlatform`] elsewhere: no other system has such a permission.
pub fn ask_for_access() -> Result<bool, HidError> {
    #[cfg(target_os = "macos")]
    {
        Ok(dc_transport_macos::request_input_access())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err(HidError::NotOnThisPlatform)
    }
}
