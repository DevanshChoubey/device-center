//! "Connect to two devices" of a Bose device, turned off: a sensitive action (rule A4), because it disconnects the other
//! device and that can be this computer. And siren detection of Galaxy Buds, turned off: a safety feature. The change waits here for the person's yes, whoever asked for it: a page, a
//! shortcut or the tray.

use dc_api::bose::bose_asks_first;
use dc_api::{DeviceSnapshot, Setting, galaxy_asks_first};
use dc_core::{DeviceId, LinkState};

use super::AppCore;

/// What the person is asked: the change, and what it does.
#[derive(Debug, Clone, Copy)]
pub(super) struct Asked {
    device: DeviceId,
    setting: Setting,
    effect: &'static str,
}

impl AppCore {
    /// Opens the question when `setting` needs one. Returns whether it does; nothing is sent then.
    pub(super) fn asks_before(&mut self, id: DeviceId, setting: Setting) -> bool {
        let device = self.devices.iter().find(|d| d.id == id);
        let effect = device.and_then(|d| {
            if let Setting::Bose(change) = setting {
                bose_asks_first(d, change)
            } else if let Setting::Galaxy(change) = &setting {
                galaxy_asks_first(d, change)
            } else {
                None
            }
        });
        let Some(effect) = effect else {
            return false;
        };
        if !self.dialog_open() {
            self.two_devices = Some(Asked {
                device: id,
                setting,
                effect,
            });
        }
        true
    }

    /// The device the open question is about, the change, and what it does; `None` when it is not connected any more.
    pub fn two_devices_dialog(&self) -> Option<(&DeviceSnapshot, Setting, &'static str)> {
        let asked = self.two_devices?;
        let device = self.devices.iter().find(|d| d.id == asked.device)?;
        matches!(device.link, LinkState::Connected { .. }).then_some((
            device,
            asked.setting,
            asked.effect,
        ))
    }

    /// The person said yes: the change is sent, once.
    pub(crate) fn confirm_two_devices(&mut self) {
        let connected = self.two_devices_dialog().is_some();
        if let Some(asked) = self.two_devices.take().filter(|_| connected) {
            self.write_now(asked.device, asked.setting);
        }
    }

    /// Closes a question about a device that went away, so it does not come back with the device.
    pub(super) fn close_two_devices(&mut self) {
        if self.two_devices.is_some() && self.two_devices_dialog().is_none() {
            self.two_devices = None;
        }
    }
}
