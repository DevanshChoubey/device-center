//! Find my earbuds in the app's state (gaps G129 and G142): what the row, the banner and the dialog
//! ask for, the same for every brand this app rings. [`crate::finds`] keeps what is in flight.

use dc_api::oppo::FindAction;
use dc_api::{ApiError, Confirmation, DeviceSnapshot, FIND_EFFECT, GalaxySetting, Setting};
use dc_core::DeviceId;

use super::AppCore;
use crate::finds::{FindAsk, Ring};
use crate::view::galaxy::find::{FindControl, FindRow, find_row, unsent_note};
use crate::view::oppo::find::{self as oppo, End, STOP_SETTING};
use crate::view::time::Now;

impl AppCore {
    /// Whether a dialog that confirms an action is open.
    pub(super) fn dialog_open(&self) -> bool {
        self.forget_dialog.is_some()
            || self.finds.dialog().is_some()
            || self.input_devices.put_back_dialog().is_some()
            || self.input_devices.delete_dialog().is_some()
            || self.input_devices.keep_dialog().is_some()
            || self.input_devices.leave_dialog().is_some()
            || self.headsets.keep_dialog().is_some()
            || self.headsets.virtuoso.dialog().is_some()
            || self.keep_dialog().is_some()
            || self.two_devices_dialog().is_some()
    }

    fn device(&self, id: DeviceId) -> Option<&DeviceSnapshot> {
        self.devices.iter().find(|d| d.id == id)
    }

    fn find_now(&self) -> Now {
        let (at, tz) = self.now();
        Now { at, tz }
    }

    /// The "Find My Buds…" row of a Galaxy device.
    pub fn find_row(&self, device: &DeviceSnapshot) -> Option<FindRow> {
        let ask = self.finds.of(device.id);
        let pending = self.writes.pending(device.id);
        find_row(device, &ask, pending, &self.find_now())
    }

    /// Whether the device's row offers to start the sound now.
    fn find_offered(&self, device: &DeviceSnapshot) -> bool {
        if device.galaxy.is_some() {
            return self
                .find_row(device)
                .is_some_and(|row| row.control == FindControl::Open);
        }
        oppo::row(device, self.find_ring(device.id), None, &self.find_now())
            .is_some_and(|row| row.end == End::Open)
    }

    /// Opens the find-my-earbuds dialog, only while the device's row offers it. The confirmation
    /// (rule A4) is made here, from the snapshot the dialog shows. Returns whether it opened.
    pub(crate) fn open_find(&mut self, id: DeviceId) -> bool {
        if self.dialog_open() || self.manager.is_none() {
            return false;
        }
        let Some(device) = self.device(id).filter(|d| self.find_offered(d)) else {
            return false;
        };
        let confirmation = Confirmation::shown(device, FIND_EFFECT);
        self.finds.open(id, confirmation)
    }

    /// The device the open find-my-earbuds dialog is for, as the latest snapshot has it. The
    /// dialog closes when its device disconnects or leaves the list.
    pub fn find_dialog(&self) -> Option<&DeviceSnapshot> {
        self.device(self.finds.dialog()?)
    }

    /// Confirms the open dialog: one start, with the confirmation it was opened with. The session
    /// checks again what it can (on Galaxy earbuds that none is worn: one may have gone in since the
    /// dialog opened). Returns whether it was asked for.
    pub(crate) fn confirm_find(&mut self) -> bool {
        self.finds.confirm(self.manager.as_ref())
    }

    /// Stops the sound of a device whose earbuds may be ringing. It needs no confirmation, and can
    /// be asked for again at any time. Returns whether it was asked for.
    pub(crate) fn stop_find(&mut self, id: DeviceId) -> bool {
        let Some(device) = self.device(id) else {
            return false;
        };
        let stop = if device.galaxy.is_some() {
            Setting::Galaxy(GalaxySetting::Find(FindAction::Stop))
        } else {
            STOP_SETTING
        };
        self.finds.stop(self.manager.as_ref(), id, stop)
    }

    /// What was asked of the device's sound and not answered, and what was refused.
    pub fn find_ask(&self, id: DeviceId) -> FindAsk {
        self.finds.of(id)
    }

    /// What is known of the sound on earbuds that answer a start; `None` when nothing may be
    /// ringing.
    pub fn find_ring(&self, id: DeviceId) -> Option<Ring> {
        let sound = self.device(id)?.find_sound();
        Ring::of(sound, &self.finds.of(id))
    }

    /// Why the device's last start was refused, with nothing played, until its link changes or it
    /// is asked again.
    pub fn find_refusal(&self, id: DeviceId) -> Option<ApiError> {
        match self.finds.of(id).refused {
            Some((FindAction::Start, error)) => Some(error),
            Some((FindAction::Stop, _)) | None => None,
        }
    }

    /// The note beside the device's name while a stop could not be sent, which its snapshot cannot
    /// say.
    pub fn find_note(&self, id: DeviceId) -> Option<&'static str> {
        unsent_note(self.device(id)?, &self.finds.of(id))
    }
}
