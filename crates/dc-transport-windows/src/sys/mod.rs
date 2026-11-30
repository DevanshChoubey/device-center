//! The WinRT calls: adapter state, listing and forget. Tests never reach this module (rule E5);
//! the hardware checklist covers it.

mod adapter;
mod cancel;
mod forget;
mod list;
mod open;

use windows::core::Error;

use crate::error::{WinError, from_hresult};

/// Maps a WinRT error to a [`WinError`]; no OS string is kept.
pub(crate) fn win_error(e: &Error) -> WinError {
    from_hresult(e.code().0.cast_unsigned())
}

/// A null object comes back as an error with code 0 (`windows_core::Error::empty`).
pub(crate) fn is_null_result(e: &Error) -> bool {
    e.code().0 == 0
}

/// The Windows Bluetooth stack: the default adapter, checked on every call.
#[derive(Clone)]
pub struct WinBluetooth {
    _private: (),
}

impl std::fmt::Debug for WinBluetooth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WinBluetooth").finish_non_exhaustive()
    }
}

impl WinBluetooth {
    /// Looks up the default adapter.
    ///
    /// Fails only on [`WinError::AdapterMissing`] or an HRESULT from that lookup. It does not
    /// check the radio or classic support: those surface from `paired_devices` and `forget`,
    /// so the manager keeps running and recovers when the user turns Bluetooth on.
    ///
    /// # Errors
    /// No default adapter, or the lookup's HRESULT.
    pub async fn new() -> Result<Self, WinError> {
        adapter::default_adapter().await?;
        Ok(Self { _private: () })
    }

    /// Lists the paired devices. Checks the adapter first.
    ///
    /// # Errors
    /// The adapter is missing, off or has no classic Bluetooth, or Windows refuses the listing.
    pub async fn paired_devices(&self) -> Result<Vec<crate::RawDevice>, WinError> {
        list::paired_devices().await
    }

    /// Removes the pairing of the device at `addr`. Checks the adapter first.
    ///
    /// # Errors
    /// [`WinError::NotPaired`] if Windows does not know the address; the adapter errors of
    /// `paired_devices`; or Windows' own failure.
    pub async fn forget(&self, addr: [u8; 6]) -> Result<(), WinError> {
        forget::forget(addr).await
    }

    /// Opens an RFCOMM link to the service `service` (UUID bytes in text order) of the device at
    /// `addr`, within `OPEN_TIMEOUT`. Dropping the future, or either half of the link, closes the
    /// socket. Needs a running tokio runtime: the link's tasks are spawned on it.
    ///
    /// # Errors
    /// [`WinError::NotPaired`], [`WinError::NotConnected`], [`WinError::ServiceNotFound`], the
    /// `BluetoothError` mapping, [`WinError::Timeout`] or Windows' own failure.
    pub async fn open_rfcomm(
        &self,
        addr: [u8; 6],
        service: [u8; 16],
    ) -> Result<crate::RawLink, WinError> {
        open::open_rfcomm(addr, service).await
    }
}
