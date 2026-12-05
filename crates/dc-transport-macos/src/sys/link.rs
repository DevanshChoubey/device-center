//! Connecting and disconnecting a paired device's baseband link.
//!
//! `openConnection` and `closeConnection` are synchronous: each returns only when the link is up
//! (or down) or the attempt failed, after the page timeout at worst (derived-doc: objc2-io-bluetooth
//! 0.3.2 `IOBluetoothDevice.rs:743-828`, Apple's header text, read 2026-12-06). So they run on a
//! blocking thread of the runtime `start` captured, never on the `dc-iobluetooth` thread, whose
//! run loop delivers the connection events that confirm the change. The device is looked up,
//! used and released on that blocking thread, inside one autorelease pool. IOBluetooth may hand
//! back the same shared device object the run-loop thread uses (`open.rs`, `notify.rs`); Apple
//! does not document whether these two calls are safe off its thread, so the hardware checks
//! (M-14) watch for a call that never returns and for events that stop meanwhile. The
//! alternative, `openConnection:` with a target on the run-loop thread, keeps every IOBluetooth
//! call on one thread but needs a delegate class; it is the fallback if M-14 fails.
//!
//! A call's answer only says what macOS did with the attempt; the manager waits for the connection
//! event (rule A5).

use objc2::rc::{Retained, autoreleasepool};
use objc2_foundation::NSString;
use objc2_io_bluetooth::IOBluetoothDevice;

use super::list::{MacBluetooth, check_ready};
use crate::addr::address_string;
use crate::error::{MacError, from_ioreturn};

impl MacBluetooth {
    /// Asks macOS to open the baseband link to the paired device at `addr`. The checks run on the
    /// IOBluetooth thread first; the call itself on a blocking thread.
    ///
    /// # Errors
    /// `PermissionDenied`, `AdapterMissing`, `AdapterOff`, `NotPaired`, or the `IOReturn` of the
    /// call; `Stopped` when the blocking thread could not run it.
    pub async fn connect(&self, addr: [u8; 6]) -> Result<(), MacError> {
        self.change_link(addr, true).await
    }

    /// Asks macOS to close the baseband link to the paired device at `addr`, as
    /// [`MacBluetooth::connect`] opens it.
    ///
    /// # Errors
    /// As [`MacBluetooth::connect`].
    pub async fn disconnect(&self, addr: [u8; 6]) -> Result<(), MacError> {
        self.change_link(addr, false).await
    }

    async fn change_link(&self, addr: [u8; 6], connect: bool) -> Result<(), MacError> {
        self.call(move || paired_device(addr).map(drop)).await?;
        self.handle
            .spawn_blocking(move || autoreleasepool(|_| change_here(addr, connect)))
            .await
            .map_err(|_| MacError::Stopped)?
    }
}

/// The paired device at `addr`, after the authorization and power checks.
fn paired_device(addr: [u8; 6]) -> Result<Retained<IOBluetoothDevice>, MacError> {
    check_ready()?;
    let text = NSString::from_str(&address_string(addr));
    // SAFETY: a class method taking a live string; nil (no such device) is read as `None`.
    let device = unsafe { IOBluetoothDevice::deviceWithAddressString(Some(&text)) }
        .ok_or(MacError::NotPaired)?;
    // SAFETY: a plain property read on a live device object.
    if unsafe { device.isPaired() } {
        Ok(device)
    } else {
        Err(MacError::NotPaired)
    }
}

/// Opens (`connect`) or closes the link on the calling thread, which blocks until macOS answers.
fn change_here(addr: [u8; 6], connect: bool) -> Result<(), MacError> {
    let text = NSString::from_str(&address_string(addr));
    // SAFETY: a class method taking a live string; nil (no such device) is read as `None`.
    let device = unsafe { IOBluetoothDevice::deviceWithAddressString(Some(&text)) }
        .ok_or(MacError::NotPaired)?;
    let status = if connect {
        // SAFETY: a method with no arguments on a live device object made on this thread; it
        // blocks this (blocking-pool) thread until the link is up or the attempt failed.
        unsafe { device.openConnection() }
    } else {
        // SAFETY: as `openConnection`, until the link is down or the attempt failed.
        unsafe { device.closeConnection() }
    };
    from_ioreturn(status).map_or(Ok(()), Err)
}
