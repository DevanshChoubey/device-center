//! The default adapter and its radio.

use windows::Devices::Bluetooth::BluetoothAdapter;

use super::cancel::awaited;
use super::{is_null_result, win_error};
use crate::error::WinError;
use crate::listing::{adapter_lookup_error, radio_state};

/// The default adapter. A null result is `AdapterMissing`; any other failure keeps its own typed
/// mapping (`adapter_lookup_error`).
pub(super) async fn default_adapter() -> Result<BluetoothAdapter, WinError> {
    awaited!(BluetoothAdapter::GetDefaultAsync())
        .map_err(|e| adapter_lookup_error(e.code().0.cast_unsigned()))
}

/// The default adapter, after checking classic support and the radio, at the start of every
/// listing and forget (as `bluez.rs` `adapter()` does).
pub(super) async fn checked_adapter() -> Result<BluetoothAdapter, WinError> {
    let adapter = default_adapter().await?;
    if !adapter.IsClassicSupported().map_err(|e| win_error(&e))? {
        return Err(WinError::NoClassic);
    }
    let radio = match awaited!(adapter.GetRadioAsync()) {
        Ok(radio) => Some(radio),
        Err(e) if is_null_result(&e) => None,
        Err(e) => return Err(win_error(&e)),
    };
    let raw = match radio {
        Some(r) => Some(r.State().map_err(|e| win_error(&e))?.0),
        None => None,
    };
    radio_state(raw)?;
    Ok(adapter)
}
