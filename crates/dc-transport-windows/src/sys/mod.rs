//! The WinRT calls: adapter state, listing, forget, connect and disconnect. Tests never reach this
//! module (rule E5); the hardware checklist covers it.

mod adapter;
mod cancel;
// The Win32 modules need unsafe; the WinRT modules stay under the crate's deny.
#[allow(unsafe_code, reason = "Win32 console FFI")]
mod console;
mod forget;
// USB HID: configuration manager, hid.dll and overlapped transfers.
#[allow(unsafe_code, reason = "Win32 HID FFI")]
mod hid;
// The audio driver's one-shot connect and disconnect go through Core Audio and kernel streaming,
// COM APIs whose every call is unsafe in the windows crate; only this module gets the allowance.
#[allow(unsafe_code, reason = "Core Audio and kernel-streaming COM FFI")]
mod ks;
mod link;
mod list;
mod open;
// Game controllers: properties of the configuration manager, and XInput.
#[allow(unsafe_code, reason = "Win32 configuration manager and XInput FFI")]
mod pads;
#[allow(unsafe_code, reason = "Win32 clock FFI")]
mod slept;
mod watch;

use std::future::Future;
use std::time::Duration;

use dc_core::steps::LinkNotes;
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use windows::core::Error;

pub use self::console::attach_parent_console;
pub use self::hid::{FeatureLink, ReportLink, hid_collections, next_reports};
pub use self::pads::{pads, slots};
pub use self::slept::slept_so_far;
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
    /// Captures the runtime. It looks up no adapter: a missing or switched-off one surfaces from
    /// `paired_devices` and `forget` (which check it every time), and the watcher follows its
    /// radio and retries until it appears, so an app started at login before the adapter is ready
    /// keeps running and recovers (contract clause 3 of `TransportEvent::Adapter`).
    ///
    /// Fails only with [`WinError::NoRuntime`]. Needs a running tokio runtime, whose handle it
    /// keeps.
    ///
    /// # Errors
    /// No tokio runtime is running.
    pub fn new() -> Result<Self, WinError> {
        let handle = Handle::try_current().map_err(|_| WinError::NoRuntime)?;
        Ok(Self { handle })
    }

    /// Lists the paired devices, and those that could not be read. Checks the adapter first.
    ///
    /// # Errors
    /// The adapter is missing, off or has no classic Bluetooth, or Windows refuses the listing.
    pub async fn paired_devices(
        &self,
    ) -> Result<(Vec<crate::RawDevice>, Vec<crate::RawUnread>), WinError> {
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

    /// Asks Windows' Bluetooth audio driver to connect the paired device at `addr`. Checks the
    /// adapter first. `Ok` means only that the driver made an attempt; the connection event
    /// confirms it. The Core Audio calls run on a blocking thread of the runtime `new` captured.
    ///
    /// # Errors
    /// [`WinError::NotPaired`]; the adapter errors of `paired_devices`; [`WinError::NotAudio`] for
    /// a device that is not an audio device; [`WinError::NoAudioEndpoint`] for one whose audio
    /// endpoints Windows does not list; or Windows' own failure.
    pub async fn connect(&self, addr: [u8; 6]) -> Result<(), WinError> {
        link::change_link(&self.handle, addr, true).await
    }

    /// Asks Windows' Bluetooth audio driver to disconnect the device at `addr`; it stays paired.
    /// As [`WinBluetooth::connect`].
    ///
    /// # Errors
    /// As [`WinBluetooth::connect`].
    pub async fn disconnect(&self, addr: [u8; 6]) -> Result<(), WinError> {
        link::change_link(&self.handle, addr, false).await
    }

    /// Opens an RFCOMM link to the service `service` (UUID bytes in text order) of the device at
    /// `addr`, within `OPEN_TIMEOUT`. Dropping the future, or either half of the link, closes the
    /// socket. The link's tasks run on the runtime `new` captured.
    ///
    /// # Errors
    /// [`WinError::NotPaired`], [`WinError::NotConnected`], [`WinError::ServiceNotFound`], the
    /// `BluetoothError` mapping, [`WinError::Timeout`] or Windows' own failure.
    ///
    /// Each step on the way, and how the link ends, is told to `notes`.
    pub async fn open_rfcomm(
        &self,
        addr: [u8; 6],
        service: [u8; 16],
        notes: LinkNotes,
    ) -> Result<crate::RawLink, WinError> {
        open::open_rfcomm(&self.handle, addr, service, notes).await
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

/// The version of Windows as it tells every app: the four parts of `DeviceFamilyVersion`, a number of
/// 64 bits written as text.
///
/// derived-doc: MicrosoftDocs/winrt-api `windows.system.profile/analyticsversioninfo_devicefamilyversion.md`
/// (read 2026-12-23).
#[must_use]
pub fn system_version() -> Option<String> {
    let info = windows::System::Profile::AnalyticsInfo::VersionInfo().ok()?;
    let version = info.DeviceFamilyVersion().ok()?.to_string();
    crate::raw::version_of(&version)
}
