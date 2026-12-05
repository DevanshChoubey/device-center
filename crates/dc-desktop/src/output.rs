//! Which device this computer plays sound to: the system's default output, for the target of a
//! shortcut (feature 8, gap G122(b)). Read when a shortcut is pressed, never kept.
//!
//! - Linux: PipeWire's `default.audio.sink`, through `pw-dump`; a Bluetooth sink's node carries
//!   `api.bluez5.address`.
//! - Windows: Core Audio's default render endpoint, matched to a paired Bluetooth device by its
//!   container (`dc-desktop-windows`).
//! - macOS: Core Audio's default output device; a Bluetooth device's unique id begins with its
//!   address (`dc-desktop-macos`).
//!
//! A Bluetooth output is named by its [`DeviceId`], made from the address with [`DeviceIds`] at
//! once (rule D7); no address is logged. Anything that is not a Bluetooth device is
//! [`Output::NotBluetooth`], and a system that names no default output [`Output::NoDefault`]: for
//! a shortcut both mean "unclear", and nothing is changed.

use dc_core::DeviceId;

use crate::DesktopError;
#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
use crate::mic::DeviceIds;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
mod pipewire;
#[cfg(windows)]
mod windows;

/// What this computer plays sound to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    /// A Bluetooth device.
    Bluetooth(DeviceId),
    /// Something that is not a Bluetooth device (speakers, a USB or HDMI output).
    NotBluetooth,
    /// The system names no default output.
    NoDefault,
}

/// One way to read the default output. Blocking: the desktop thread calls it.
pub trait Outputs: Send {
    /// What this computer plays sound to now.
    ///
    /// # Errors
    /// [`DesktopError::NoService`] when the sound system cannot be read by an app (Linux
    /// without PipeWire); [`DesktopError::Refused`] or [`DesktopError::Io`] when it did not
    /// answer.
    fn read(&mut self) -> Result<Output, DesktopError>;
}

/// This system's default output: PipeWire on Linux, Core Audio on Windows and macOS. Nothing is
/// asked of the system here.
#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
#[must_use]
pub fn for_this_system(ids: DeviceIds) -> Option<Box<dyn Outputs>> {
    #[cfg(target_os = "linux")]
    {
        Some(Box::new(pipewire::PipeWireOutput::new(ids)))
    }
    #[cfg(windows)]
    {
        Some(Box::new(windows::WindowsOutput::new(ids)))
    }
    #[cfg(target_os = "macos")]
    {
        Some(Box::new(macos::MacOutput::new(ids)))
    }
}
