//! Lights that are only told ([`dc_api::input_devices::ToldLights`]), as the hub holds them: what is on its way for "One
//! colour on all devices", and how it ended.

use std::collections::BTreeMap;

use dc_api::ApiError;
use dc_api::input_devices::Lights;
use dc_core::{DeviceId, Timestamp};

use super::{Answer, InputHub};

enum Told {
    Waits(Answer<Timestamp>),
    Ended(Result<Timestamp, ApiError>),
}

#[derive(Default)]
pub(super) struct ToldDesk(BTreeMap<DeviceId, Told>);

impl InputHub {
    /// Tells a keyboard what its lights show; [`Self::take_told`] says how that ended.
    pub(crate) fn tell_lights(&mut self, id: DeviceId, lights: Lights) {
        let told = match &self.service {
            Some(service) => Told::Waits(service.tell_lights(id, lights)),
            None => Told::Ended(Err(ApiError::NotConnected)),
        };
        self.told.0.insert(id, told);
    }

    /// How that ended, once; `None` while it is on its way.
    pub(crate) fn take_told(&mut self, id: DeviceId) -> Option<Result<Timestamp, ApiError>> {
        match self.told.0.remove(&id) {
            Some(Told::Ended(end)) => Some(end),
            Some(waits @ Told::Waits(_)) => {
                self.told.0.insert(id, waits);
                None
            }
            None => Some(Err(ApiError::NotConnected)),
        }
    }

    /// Takes the answers that came. Returns whether anything changed.
    pub(super) fn poll_told(&mut self) -> bool {
        let mut changed = false;
        for told in self.told.0.values_mut() {
            if let Told::Waits(answer) = told
                && let Some(end) = answer()
            {
                *told = Told::Ended(end);
                changed = true;
            }
        }
        changed
    }
}
