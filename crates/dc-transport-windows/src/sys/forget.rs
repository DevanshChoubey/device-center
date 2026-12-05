//! Removing a pairing.

use windows::Devices::Bluetooth::BluetoothDevice;

use super::adapter::checked_adapter;
use super::cancel::awaited;
use super::{is_null_result, win_error};
use crate::addr::addr_to_u64;
use crate::error::{WinError, from_unpair_status};

pub(super) async fn forget(addr: [u8; 6]) -> Result<(), WinError> {
    checked_adapter().await?;
    let device = match awaited!(BluetoothDevice::FromBluetoothAddressAsync(addr_to_u64(
        addr
    ))) {
        Ok(d) => d,
        Err(e) if is_null_result(&e) => return Err(WinError::NotPaired),
        Err(e) => return Err(win_error(&e)),
    };
    let pairing = device
        .DeviceInformation()
        .and_then(|i| i.Pairing())
        .map_err(|e| win_error(&e))?;
    let result = awaited!(pairing.UnpairAsync()).map_err(|e| win_error(&e))?;
    from_unpair_status(result.Status().map_err(|e| win_error(&e))?.0)
}
