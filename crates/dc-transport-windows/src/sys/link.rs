//! Connecting and disconnecting a paired device: the checks, the device's class and container
//! through WinRT, then the audio driver's one-shot property (`ks.rs`) on a blocking thread.

use tokio::runtime::Handle;
use windows::Devices::Bluetooth::BluetoothDevice;
use windows::Devices::Enumeration::DeviceInformation;
use windows::Foundation::IPropertyValue;
use windows::core::{HSTRING, Interface as _};
use windows_collections::IIterable;

use super::adapter::checked_adapter;
use super::cancel::awaited;
use super::{is_null_result, ks, win_error};
use crate::addr::addr_to_u64;
use crate::audio_link::{may_be_audio, outcome};
use crate::error::WinError;

/// The association endpoint's container, as `PKEY_Device_ContainerId` of its audio endpoints.
const CONTAINER: &str = "System.Devices.Aep.ContainerId";

/// Asks the audio driver to connect (`connect`) or disconnect the paired device at `addr`.
pub(super) async fn change_link(
    handle: &Handle,
    addr: [u8; 6],
    connect: bool,
) -> Result<(), WinError> {
    checked_adapter().await?;
    let device = match awaited!(BluetoothDevice::FromBluetoothAddressAsync(addr_to_u64(
        addr
    ))) {
        Ok(d) => d,
        Err(e) if is_null_result(&e) => return Err(WinError::NotPaired),
        Err(e) => return Err(win_error(&e)),
    };
    let paired = device
        .DeviceInformation()
        .and_then(|i| i.Pairing())
        .and_then(|p| p.IsPaired())
        .map_err(|e| win_error(&e))?;
    if !paired {
        return Err(WinError::NotPaired);
    }
    let major = device
        .ClassOfDevice()
        .and_then(|c| c.MajorClass())
        .ok()
        .map(|m| m.0);
    let container = container_of(&device).await?;
    let (sent, unreadable) = handle
        .spawn_blocking(move || ks::send(container, connect))
        .await
        .map_err(|_| WinError::NoRuntime)??;
    outcome(&sent, unreadable, may_be_audio(major))
}

/// The device's container, asked for explicitly (it is not in the default property set).
pub(super) async fn container_of(device: &BluetoothDevice) -> Result<u128, WinError> {
    let id = device.DeviceId().map_err(|e| win_error(&e))?;
    // The property list is not `Send`, so it is dropped before the await.
    let info = awaited!({
        let wanted = IIterable::<HSTRING>::from(vec![HSTRING::from(CONTAINER)]);
        DeviceInformation::CreateFromIdAsyncAdditionalProperties(&id, &wanted)
    })
    .map_err(|e| win_error(&e))?;
    let guid = info
        .Properties()
        .and_then(|p| p.Lookup(&HSTRING::from(CONTAINER)))
        .and_then(|v| v.cast::<IPropertyValue>())
        .and_then(|v| v.GetGuid())
        .map_err(|e| win_error(&e))?;
    Ok(guid.to_u128())
}
