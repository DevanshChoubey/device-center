//! The default output through Core Audio (`dc-desktop-macos`): a Bluetooth device's unique id
//! begins with its address.

use dc_desktop_macos::output::default_output;

use super::{Output, Outputs};
use crate::DesktopError;
use crate::mic::{DeviceIds, parse_address};

/// The Mac's default output.
#[derive(Debug)]
pub(super) struct MacOutput {
    ids: DeviceIds,
}

impl MacOutput {
    pub(super) fn new(ids: DeviceIds) -> Self {
        Self { ids }
    }
}

impl Outputs for MacOutput {
    fn read(&mut self) -> Result<Output, DesktopError> {
        let Some(device) = default_output().map_err(|e| DesktopError::Refused(e.to_string()))?
        else {
            return Ok(Output::NoDefault);
        };
        Ok(device
            .bluetooth_uid()
            .and_then(parse_address)
            .map_or(Output::NotBluetooth, |a| Output::Bluetooth(self.ids.of(a))))
    }
}
