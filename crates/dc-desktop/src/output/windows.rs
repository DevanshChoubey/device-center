//! The default output through Core Audio (`dc-desktop-windows`): the default render endpoint's
//! container, matched to a paired Bluetooth device.

use dc_desktop_windows::output::{bluetooth_of, default_output};

use super::{Output, Outputs};
use crate::DesktopError;
use crate::mic::{DeviceIds, parse_address};

/// Windows' default output.
#[derive(Debug)]
pub(super) struct WindowsOutput {
    ids: DeviceIds,
}

impl WindowsOutput {
    pub(super) fn new(ids: DeviceIds) -> Self {
        Self { ids }
    }
}

impl Outputs for WindowsOutput {
    fn read(&mut self) -> Result<Output, DesktopError> {
        let output = default_output().map_err(|e| DesktopError::Refused(e.to_string()))?;
        if output == dc_desktop_windows::output::DefaultOutput::NoDefault {
            return Ok(Output::NoDefault);
        }
        let devices = dc_desktop_windows::bluetooth_devices()
            .map_err(|e| DesktopError::Refused(e.to_string()))?;
        Ok(bluetooth_of(output, &devices)
            .and_then(|d| parse_address(&d.address))
            .map_or(Output::NotBluetooth, |a| Output::Bluetooth(self.ids.of(a))))
    }
}
