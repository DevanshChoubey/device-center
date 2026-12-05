//! The paired Bluetooth devices with their containers, through WinRT (no `unsafe`).

use std::sync::mpsc::sync_channel;
use std::time::Duration;

use windows::Devices::Bluetooth::BluetoothDevice as WinDevice;
use windows::Devices::Enumeration::DeviceInformation;
use windows::Foundation::IPropertyValue;
use windows::core::{HSTRING, Interface as _};
use windows_collections::IIterable;
use windows_future::IAsyncOperation;

use crate::{AudioError, BluetoothDevice, Guid};

const ADDRESS: &str = "System.Devices.Aep.DeviceAddress";
const CONTAINER: &str = "System.Devices.Aep.ContainerId";
/// A listing that does not complete in this time is taken as failed.
const TIMEOUT: Duration = Duration::from_secs(3);

fn error(call: &'static str, e: &windows::core::Error) -> AudioError {
    AudioError::new(call, e.code().0.cast_unsigned())
}

/// Each paired Bluetooth device whose address and container Windows gives; one without them is
/// left out.
///
/// # Errors
/// When the listing fails or does not complete in time.
pub fn bluetooth_devices() -> Result<Vec<BluetoothDevice>, AudioError> {
    let selector = WinDevice::GetDeviceSelectorFromPairingState(true)
        .map_err(|e| error("BluetoothDevice::GetDeviceSelectorFromPairingState", &e))?;
    let wanted = IIterable::<HSTRING>::from(vec![HSTRING::from(ADDRESS), HSTRING::from(CONTAINER)]);
    let operation =
        DeviceInformation::FindAllAsyncAqsFilterAndAdditionalProperties(&selector, &wanted)
            .map_err(|e| error("DeviceInformation::FindAllAsync", &e))?;
    let infos = wait(&operation).ok_or(AudioError::new(
        "DeviceInformation::FindAllAsync",
        0x8000_000E,
    ))?;
    Ok(infos
        .into_iter()
        .filter_map(|info| {
            let props = info.Properties().ok()?;
            let address = props
                .Lookup(&HSTRING::from(ADDRESS))
                .ok()?
                .cast::<IPropertyValue>()
                .ok()?
                .GetString()
                .ok()?
                .to_string_lossy();
            let container = props
                .Lookup(&HSTRING::from(CONTAINER))
                .ok()?
                .cast::<IPropertyValue>()
                .ok()?
                .GetGuid()
                .ok()?;
            Some(BluetoothDevice {
                address,
                container: Guid(container.to_u128()),
            })
        })
        .collect())
}

/// Waits at most [`TIMEOUT`] for `op`. `None` when it failed or did not complete in time.
fn wait<T>(op: &IAsyncOperation<T>) -> Option<T>
where
    T: windows_core::RuntimeType + Send + 'static,
{
    let (tx, rx) = sync_channel(1);
    op.when(move |result| {
        let _ignored = tx.try_send(result.ok());
    })
    .ok()?;
    rx.recv_timeout(TIMEOUT).ok().flatten()
}
