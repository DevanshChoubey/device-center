//! The seam to the USB dongles of gaming headsets: finding them, and exchanging HID reports.
//!
//! A [`HidBus`] lists only the dongles in `dc_protocol::headsets::models`, and only their one listed
//! interface. A [`HidLink`] writes nothing but a [`Frame`], which only the headset guard can make
//! (rule H1). On Linux the bus is `Hidraw`, on Windows `WindowsHid`; there is
//! none on macOS yet. Tests replay [`RecordedHid`].

use std::fmt;
use std::time::Duration;

use dc_protocol::headsets::BatteryReport;
use dc_protocol::headsets::guard::Frame;
use dc_protocol::headsets::models::Model;
use thiserror::Error;

#[cfg(target_os = "linux")]
pub(crate) mod hidraw;
mod recorded;
#[cfg(any(windows, test))]
mod windows;

#[cfg(target_os = "linux")]
pub use hidraw::Hidraw;
pub use recorded::{RecordedHid, RecordingError};
#[cfg(windows)]
pub use windows::WindowsHid;

/// Why a dongle could not be listed, opened or used.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum HidError {
    /// The system does not let this user open the dongle: the udev rule is not installed, or the
    /// dongle was plugged in before it was.
    #[error("the system does not let this user open the device")]
    PermissionDenied,
    /// The dongle is no longer there.
    #[error("the device was unplugged")]
    Unplugged,
    /// What is there now is not the listed interface that was found before.
    #[error("the device is not the one that was found")]
    NotTheListedInterface,
    /// The system reported an error.
    #[error("the system could not reach the device: {0}")]
    Os(String),
    /// There is no way to reach a dongle on this system yet.
    #[error("headsets with a USB dongle are only supported on Linux and Windows for now")]
    NotOnThisPlatform,
}

/// A listed dongle that is plugged in.
#[derive(Clone, PartialEq, Eq)]
pub struct Dongle {
    /// What it is.
    pub model: &'static Model,
    /// Its USB product id.
    pub product: u16,
    /// Tells this dongle from another of the same model, on every run: its ids, the USB
    /// port and its serial number, if it has one. Personal data (rule D7): it goes into a keyed id and nowhere else.
    pub identity: Vec<u8>,
    /// Which node of the bus it is.
    pub node: String,
    /// The number of its USB interface.
    pub interface: u8,
    /// The length the interface declares for the report we send, without its id.
    pub report_len: usize,
}

impl fmt::Debug for Dongle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Without the identity (rule D7). On Windows the node is one, too: its path is made for this very dongle.
        let mut out = f.debug_struct("Dongle");
        out.field("model", &self.model.name);
        if cfg!(not(windows)) {
            out.field("node", &self.node);
        }
        out.finish_non_exhaustive()
    }
}

/// An entry of the kernel's own list of batteries for a dongle (`/sys/class/power_supply`).
#[derive(Clone, PartialEq, Eq)]
pub struct SystemEntry {
    /// The kernel's name of the entry.
    pub name: String,
    /// The serial numbers the system may tell it by, the one it prefers first; empty for none.
    /// Personal data, as [`Dongle::identity`].
    pub serials: Vec<String>,
}

impl fmt::Debug for SystemEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Without the serial numbers (rule D7).
        f.debug_struct("SystemEntry")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// Finds and opens dongles.
pub trait HidBus: Send {
    /// The listed dongles that are plugged in, in a stable order. Asks the devices nothing.
    ///
    /// # Errors
    /// When the system cannot be asked. A dongle that cannot be read is left out.
    fn dongles(&self) -> Result<Vec<Dongle>, HidError>;

    /// What a driver of the system already knows about the headset's battery, if it has a level.
    fn system_battery(&self, dongle: &Dongle) -> Option<BatteryReport>;

    /// The system's own entries for the headset's battery, whether or not they have a level. Asks the
    /// device nothing.
    fn system_entries(&self, dongle: &Dongle) -> Vec<SystemEntry>;

    /// Opens the listed interface of `dongle`, after checking again that it is the listed one.
    ///
    /// # Errors
    /// [`HidError`].
    fn open(&self, dongle: &Dongle) -> Result<Box<dyn HidLink>, HidError>;
}

/// An open interface of a dongle. It closes when dropped.
pub trait HidLink: Send {
    /// Writes one report.
    ///
    /// # Errors
    /// [`HidError`].
    fn write(&mut self, frame: &Frame) -> Result<(), HidError>;

    /// The next report, waiting at most `limit`; `None` when none came.
    ///
    /// # Errors
    /// [`HidError`].
    fn read(&mut self, limit: Duration) -> Result<Option<Vec<u8>>, HidError>;

    /// Sends one feature report.
    ///
    /// # Errors
    /// [`HidError`].
    fn set_feature(&mut self, frame: &Frame) -> Result<(), HidError>;

    /// Waits `after`, then fetches the feature report `report`, with its number in front.
    ///
    /// # Errors
    /// [`HidError`].
    fn feature_report(&mut self, report: u8, after: Duration) -> Result<Option<Vec<u8>>, HidError>;

    /// Waits `after`, then asks for the input report `report` (`GET_REPORT`), for a device that does not
    /// send its replies by itself. The report has its number in front. `None` when there is nothing to ask
    /// for.
    ///
    /// # Errors
    /// [`HidError`].
    fn input_report(&mut self, report: u8, after: Duration) -> Result<Option<Vec<u8>>, HidError>;
}

/// The dongles of this computer.
///
/// # Errors
/// [`HidError::NotOnThisPlatform`] on macOS.
pub fn system_hid() -> Result<Box<dyn HidBus>, HidError> {
    #[cfg(target_os = "linux")]
    {
        Ok(Box::new(Hidraw::system()))
    }
    #[cfg(windows)]
    {
        Ok(Box::new(WindowsHid))
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        Err(HidError::NotOnThisPlatform)
    }
}
