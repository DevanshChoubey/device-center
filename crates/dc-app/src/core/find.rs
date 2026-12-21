//! Find my earbuds in the app's state (gap G142): what the row, the banner and the dialog ask for.
//! [`crate::finds`] keeps what is in flight.

use dc_api::{ApiError, Confirmation, DeviceSnapshot, FIND_EFFECT};
use dc_core::{DeviceId, LinkState};

use super::AppCore;
use crate::finds::Ring;
use crate::view::oppo::find::{STOP_SETTING, offered};

impl AppCore {
    /// Whether a dialog that confirms an action is open.
    pub(super) fn dialog_open(&self) -> bool {
        self.forget_dialog.is_some() || self.finds.dialog().is_some()
    }

    /// Opens the find-my-earbuds dialog for a connected device this app rings, whose earbuds it
    /// did not already ask to ring. The confirmation (rule A4) is made here, from the snapshot the
    /// dialog shows. Returns whether it opened.
    pub(crate) fn open_find(&mut self, id: DeviceId) -> bool {
        if self.dialog_open() || self.manager.is_none() {
            return false;
        }
        let Some(device) = self
            .devices
            .iter()
            .find(|d| d.id == id && offered(d) && matches!(d.link, LinkState::Connected { .. }))
        else {
            return false;
        };
        let confirmation = Confirmation::shown(device, FIND_EFFECT);
        self.finds.open(id, confirmation)
    }

    /// The device the open find-my-earbuds dialog is for, as the latest snapshot has it. The
    /// dialog closes when its device disconnects or leaves the list.
    pub fn find_dialog(&self) -> Option<&DeviceSnapshot> {
        let id = self.finds.dialog()?;
        self.devices.iter().find(|d| d.id == id)
    }

    /// Confirms the open dialog: one start, with the confirmation it was opened with. Returns
    /// whether it was sent.
    pub(crate) fn confirm_find(&mut self) -> bool {
        let Some(manager) = &self.manager else {
            self.finds.cancel();
            return false;
        };
        self.finds.confirm(manager)
    }

    /// Stops the sound of a device whose earbuds may be ringing. It needs no confirmation. Returns
    /// whether it was sent.
    pub(crate) fn stop_find(&mut self, id: DeviceId) -> bool {
        let Some(manager) = &self.manager else {
            return false;
        };
        self.finds.stop(manager, id, STOP_SETTING)
    }

    /// What is known of the sound on the device; `None` when nothing may be ringing.
    pub fn find_ring(&self, id: DeviceId) -> Option<Ring> {
        self.finds.ring(id)
    }

    /// Why the device's last start was refused, with nothing played, until its link changes or it
    /// is asked again.
    pub fn find_refusal(&self, id: DeviceId) -> Option<&ApiError> {
        self.finds.refusal(id)
    }
}
