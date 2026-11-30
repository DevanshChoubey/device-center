//! Where the window is.

use dc_core::DeviceId;

/// A page of one device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SubPage {
    /// Noise control, equalizer and sound settings.
    Sound,
    /// Touch and button controls.
    Controls,
    /// Battery per part.
    Battery,
    /// Model, firmware and the other facts about the device.
    About,
}

/// The page the window shows. The connection page is not routed to: it is part of the device
/// page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Route {
    /// The list of devices.
    Home,
    /// One device.
    Device(DeviceId),
    /// A page of one device.
    Sub(DeviceId, SubPage),
    /// The app's own settings.
    Settings,
}
