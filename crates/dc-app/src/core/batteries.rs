//! The wireless devices this app has no Bluetooth session with, for the Batteries page, the tray
//! and the low-battery alerts.
//!
//! This is the one place that puts the sources together: the system's list, the headsets with a
//! USB dongle, whose own entry in the system's list is left out (`dc_api::headsets::beside`), and
//! the mice and keyboards on USB (`dc_api::input_devices::beside`).

use dc_api::DeviceSnapshot;
use dc_api::headsets::{self, HeadsetSnapshot};
use dc_api::input_devices::{self, InputSnapshot};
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

    /// The devices that are not in `own`, by name, with the headsets read over their dongle and the
    /// mice and keyboards read over USB.
    pub(super) fn others(
        &self,
        own: &[DeviceSnapshot],
        headsets: &[HeadsetSnapshot],
        inputs: &[InputSnapshot],
    ) -> Vec<Peripheral> {
        input_devices::beside(inputs, headsets::beside(headsets, self.view.beside(own).1))
    }

    /// Whether the system's list can be read.
    pub(super) fn status(&self) -> SystemStatus {
        self.view.status()
    }
}
