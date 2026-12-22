//! The wireless devices this app has no Bluetooth session with, for the Batteries page, the tray
//! and the low-battery alerts.
//!
//! This is the one place that puts the sources together. A headset's own USB dongle
//! (`dc_api::peripherals::Source::HeadsetDongle`) is a second source: when dc-api lists those, they
//! join in [`Batteries::others`], and the system's entry of the same dongle is left out there.

use dc_api::DeviceSnapshot;
use dc_api::peripherals::{Peripheral, SystemBatteries, SystemStatus, SystemView};

/// The other devices' batteries, as last read.
pub(super) struct Batteries {
    system: SystemBatteries,
    view: SystemView,
    /// `view` has been taken in once: until then it is news, whatever it shows.
    taken: bool,
}

impl Batteries {
    pub(super) fn new(system: SystemBatteries) -> Self {
        let view = system.view();
        Self {
            system,
            view,
            taken: false,
        }
    }

    /// Takes in what the reader's thread read. Returns whether it shows something else than before
    /// (a level read again and found the same is no change).
    pub(super) fn poll(&mut self) -> bool {
        let view = self.system.view();
        let same = self.taken && view.shows_the_same(&self.view);
        self.taken = true;
        self.view = view;
        !same
    }

    /// The devices that are not in `own`, by name.
    pub(super) fn others(&self, own: &[DeviceSnapshot]) -> Vec<Peripheral> {
        self.view.beside(own).1
    }

    /// Whether the system's list can be read.
    pub(super) fn status(&self) -> SystemStatus {
        self.view.status()
    }
}
