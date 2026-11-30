//! The WinRT calls: adapter state, listing and forget. Tests never reach this module (rule E5);
//! the hardware checklist covers it.

mod adapter;
mod cancel;
mod forget;
mod list;
mod open;
mod watch;

use std::future::Future;
use std::time::Duration;

use tokio::runtime::Handle;
use tokio::sync::mpsc;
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
    /// The runtime the link and watcher tasks run on, captured by `new` so a later call from
    /// another executor cannot panic on a missing reactor.
    handle: Handle,
}

/// A timeout whose timer is registered with `handle`, so the future can be polled by any executor.
pub(crate) fn timeout<F: Future>(
    handle: &Handle,
    after: Duration,
    future: F,
) -> tokio::time::Timeout<F> {
    let _entered = handle.enter();
    tokio::time::timeout(after, future)
}

impl std::fmt::Debug for WinBluetooth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WinBluetooth").finish_non_exhaustive()
    }
}

impl WinBluetooth {
    /// Looks up the default adapter.
    ///
    /// Fails only on [`WinError::AdapterMissing`], [`WinError::NoRuntime`] or an HRESULT from
    /// that lookup. Needs a running tokio runtime, whose handle it keeps. It does not
    /// check the radio or classic support: those surface from `paired_devices` and `forget`,
    /// so the manager keeps running and recovers when the user turns Bluetooth on.
    ///
    /// # Errors
    /// No default adapter, no runtime, or the lookup's HRESULT.
    pub async fn new() -> Result<Self, WinError> {
        let handle = Handle::try_current().map_err(|_| WinError::NoRuntime)?;
        adapter::default_adapter().await?;
        Ok(Self { handle })
    }

    /// Lists the paired devices. Checks the adapter first.
    ///
    /// # Errors
    /// The adapter is missing, off or has no classic Bluetooth, or Windows refuses the listing.
    pub async fn paired_devices(&self) -> Result<Vec<crate::RawDevice>, WinError> {
        list::paired_devices(&self.handle).await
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
    /// socket. The link's tasks run on the runtime `new` captured.
    ///
    /// # Errors
    /// [`WinError::NotPaired`], [`WinError::NotConnected`], [`WinError::ServiceNotFound`], the
    /// `BluetoothError` mapping, [`WinError::Timeout`] or Windows' own failure.
    pub async fn open_rfcomm(
        &self,
        addr: [u8; 6],
        service: [u8; 16],
    ) -> Result<crate::RawLink, WinError> {
        open::open_rfcomm(&self.handle, addr, service).await
    }

    /// Watches the paired devices: a connected or disconnected device, and any other change to
    /// one, arrive as [`crate::RawEvent`]s on a bounded queue (`EVENT_CAPACITY`; a full queue
    /// drops the event, never blocks Windows). The watcher stops when the receiver is dropped;
    /// the receiver yields `None` if the watcher aborts. Runs on the runtime `new` captured.
    #[must_use]
    pub fn events(&self) -> mpsc::Receiver<crate::RawEvent> {
        watch::events(&self.handle)
    }
}
