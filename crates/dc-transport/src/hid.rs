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

/// The USB serial number in an identity of this crate ([`Dongle::identity`], [`crate::input::Interface::identity`]), without the place where the
/// device is plugged in. `None` when it has none. Personal data (rule D7), like the identity.
#[must_use]
pub fn serial_number(identity: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(identity).ok()?;
    let number = match text.rsplit_once(" serial ") {
        Some((_, number)) => number,
        // Windows: the instance id of the USB device. One that the system made up, for a device without a number, has an "&" in it
        // (derived-doc: windows-driver-docs c779498a, `install/instance-ids.md`, read 2026-12-23).
        None => text
            .split_once(r" usb USB\VID_")
            .and_then(|(_, rest)| rest.split_once('\\'))
            .map(|(_, own)| own)
            .filter(|own| !own.contains('&'))?,
    };
    Some(number.trim().to_owned()).filter(|n| !n.is_empty())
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

#[cfg(test)]
mod serial_tests {
    use super::serial_number;

    // Made up, in the shapes that the three systems' `identity` functions build.
    #[test]
    fn a_serial_number_is_the_same_in_every_port() {
        let of = |text: &str| serial_number(text.as_bytes());
        let number = Some("MADE-UP 1".to_owned());
        assert_eq!(of("1b1c:1b4c port 1-2 serial MADE-UP 1"), number);
        assert_eq!(of("1b1c:1b4c port 3-4.1 serial MADE-UP 1"), number);
        assert_eq!(of("1b1c:1b4c location 0112 serial MADE-UP 1"), number);
        assert_eq!(of("1b1c:1b4c port 1-2 serial "), None);
        assert_eq!(
            of(r"1b1c:1b4c usb USB\VID_1B1C&PID_1B4C\MADEUP1"),
            Some("MADEUP1".to_owned())
        );
        // One that Windows made from the place.
        assert_eq!(of(r"1b1c:1b4c usb USB\VID_1B1C&PID_1B4C\5&2F0&0&3"), None);
        assert_eq!(of("recorded 1b4c"), None);
        assert_eq!(serial_number(&[0xFF, 0xFE]), None);
    }
}
