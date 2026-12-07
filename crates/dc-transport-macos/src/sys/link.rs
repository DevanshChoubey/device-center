//! Connecting and disconnecting a paired device's baseband link, on the `dc-iobluetooth` thread.
//!
//! Every IOBluetooth call here runs in a job on the run-loop thread, as everywhere else in this
//! crate: Apple does not document IOBluetooth objects as safe on other threads.
//!
//! Connect uses the asynchronous `openConnection:` with a target, so the job returns at once and
//! the run loop stays free to deliver the connection notification that confirms the change
//! (derived-doc: objc2-io-bluetooth 0.3.2 `IOBluetoothDevice.rs:760-782`, Apple's header text: with
//! a target "the open connection call is asynchronous and on completion of the `CREATE_CONNECTION`
//! command, the method -connectionComplete:status: will be called on the specified target", read
//! 2026-12-06). Neither the call's answer nor `connectionComplete` is the confirmation: the
//! manager waits for the OS event (rule A5). The completion is only logged.
//!
//! Disconnect uses `closeConnection`, which has no asynchronous form and does not return until the
//! link is closed or the command failed (same file, `:820-828`). It runs on the run-loop thread
//! too: the controller answers an HCI disconnect of a link that is up without paging the remote
//! device, so the stall is short, and the caller stops waiting after `CALL_TIMEOUT` whatever
//! happens. The disconnect notification it causes is delivered on a later turn of the loop.
//!
//! IOBluetooth does not say that it retains the target, so each target is kept in a thread-local
//! list before the call. `connectionComplete` arrives on the main thread (as every IOBluetooth
//! callback does; observed on the owner's Mac, 2026-12-07), so once it ran the target is let go on
//! the main thread, behind that callback, never freed here. A call refused at once issues no command, so no callback will come: its target
//! is dropped from the list right away (derived-doc: same file, `:773-774`: the call returns
//! success "if asynchronous, if the `CREATE_CONNECTION` command was successfully issued").

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyObject, NSObjectProtocol};
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send};
use objc2_foundation::{NSObject, NSString};
use objc2_io_bluetooth::{IOBluetoothDevice, IOBluetoothDeviceAsyncCallbacks};

use super::list::{MacBluetooth, check_ready};
use super::runloop::release_on_main;
use crate::addr::address_string;
use crate::error::{MacError, from_ioreturn};

thread_local! {
    /// Connect targets not freed yet. Touched only on the run-loop thread, by jobs, callbacks
    /// and `on_turn`.
    static TARGETS: RefCell<Vec<Retained<DcConnectTarget>>> = const { RefCell::new(Vec::new()) };
}

/// The target's state: whether its `connectionComplete` arrived. Set on the main thread, read on
/// `dc-iobluetooth`.
pub(super) struct Ivars {
    done: AtomicBool,
}

// Callbacks arrive on another thread than `on_turn`: no `Cell` may come back here.
const _: () = {
    const fn shared_across_threads<T: Send + Sync>() {}
    shared_across_threads::<Ivars>();
};

define_class!(
    // SAFETY: the superclass `NSObject` has no subclassing requirements; the class does not
    // implement `Drop`, and its ivars are `'static`.
    #[unsafe(super(NSObject))]
    #[name = "DcConnectTarget"]
    #[ivars = Ivars]
    pub(super) struct DcConnectTarget;

    unsafe impl NSObjectProtocol for DcConnectTarget {}

    unsafe impl IOBluetoothDeviceAsyncCallbacks for DcConnectTarget {
        #[unsafe(method(remoteNameRequestComplete:status:))]
        fn remote_name_request_complete(&self, _device: Option<&IOBluetoothDevice>, _status: i32) {}

        #[unsafe(method(connectionComplete:status:))]
        fn connection_complete(&self, _device: Option<&IOBluetoothDevice>, status: i32) {
            autoreleasepool(|_| {
                // The status alone: never the address or name.
                tracing::debug!(status = status.cast_unsigned(), "connect attempt completed");
                self.ivars().done.store(true, Ordering::Release);
            });
        }

        #[unsafe(method(sdpQueryComplete:status:))]
        fn sdp_query_complete(&self, _device: Option<&IOBluetoothDevice>, _status: i32) {}
    }
);

impl DcConnectTarget {
    fn new() -> Retained<Self> {
        let this = Self::alloc().set_ivars(Ivars {
            done: AtomicBool::new(false),
        });
        // SAFETY: `init` on a freshly allocated object whose ivars are set, as `define_class!`
        // requires; `NSObject`'s `init` takes no arguments and returns the same object.
        unsafe { msg_send![super(this), init] }
    }
}

/// Lets go of the targets whose completion arrived, on the main thread (called from the run
/// loop's perform callback).
pub(super) fn on_turn() {
    let done: Vec<Retained<DcConnectTarget>> = TARGETS.with(|targets| {
        targets.try_borrow_mut().map_or_default(|mut list| {
            let (done, waiting) = std::mem::take(&mut *list)
                .into_iter()
                .partition(|t| t.ivars().done.load(Ordering::Acquire));
            *list = waiting;
            done
        })
    });
    if !done.is_empty() {
        release_on_main(done);
    }
}

impl MacBluetooth {
    /// Asks macOS to open the baseband link to the paired device at `addr`. Returns once the
    /// request is issued; the connection notification confirms it.
    ///
    /// # Errors
    /// `PermissionDenied`, `AdapterMissing`, `AdapterOff`, `NotPaired`, or the `IOReturn` of the
    /// call; `Timeout` or `Stopped` from the IOBluetooth thread.
    pub async fn connect(&self, addr: [u8; 6]) -> Result<(), MacError> {
        self.call(move || open_link(addr)).await
    }

    /// Asks macOS to close the baseband link to the paired device at `addr`; it stays paired.
    ///
    /// # Errors
    /// As [`MacBluetooth::connect`].
    pub async fn disconnect(&self, addr: [u8; 6]) -> Result<(), MacError> {
        self.call(move || close_link(addr)).await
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

fn open_link(addr: [u8; 6]) -> Result<(), MacError> {
    let device = paired_device(addr)?;
    let target = DcConnectTarget::new();
    // Kept before the call, so the callback can never reach a freed target.
    let kept = TARGETS.with(|targets| {
        targets
            .try_borrow_mut()
            .map(|mut list| list.push(target.clone()))
            .is_ok()
    });
    if !kept {
        return Err(MacError::Stopped);
    }
    let any: &AnyObject = &target;
    // SAFETY: a live device and a live target that implements `connectionComplete:status:`, the
    // method this call sends; `TARGETS` keeps the target alive until that callback has run.
    let status = unsafe { device.openConnection_(Some(any)) };
    match from_ioreturn(status) {
        None => Ok(()),
        Some(error) => {
            // Refused at once: no command was issued, so no callback will reach the target.
            TARGETS.with(|targets| {
                if let Ok(mut list) = targets.try_borrow_mut() {
                    list.retain(|t| !std::ptr::eq(Retained::as_ptr(t), Retained::as_ptr(&target)));
                }
            });
            Err(error)
        }
    }
}

fn close_link(addr: [u8; 6]) -> Result<(), MacError> {
    let device = paired_device(addr)?;
    // SAFETY: a method with no arguments on a live device object, on the run-loop thread (the
    // module text says why its short wait is acceptable here).
    let status = unsafe { device.closeConnection() };
    from_ioreturn(status).map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct OnAnotherThread(Retained<DcConnectTarget>);
    // SAFETY: test only. The ivars are `Send + Sync` (asserted above) and Objective-C reference
    // counting is atomic; IOBluetooth calls the target on the main thread.
    unsafe impl Send for OnAnotherThread {}

    #[test]
    #[allow(
        clippy::semicolon_if_nothing_returned,
        reason = "msg_send needs the unit return type spelled out"
    )]
    fn a_completion_on_another_thread_is_seen_here() {
        // observed: IOBluetooth delivers its callbacks on the main thread (owner's Mac,
        // 2026-12-07); the flag must be seen by `on_turn` on dc-iobluetooth.
        let target = DcConnectTarget::new();
        let there = OnAnotherThread(target.clone());
        std::thread::spawn(move || {
            let there = there;
            let t: &DcConnectTarget = &there.0;
            // SAFETY: the selector and argument types the class implements; nil device.
            let (): () = unsafe {
                msg_send![t, connectionComplete: None::<&IOBluetoothDevice>, status: 0_i32]
            };
        })
        .join()
        .unwrap();
        assert!(target.ivars().done.load(Ordering::Acquire));
    }
}
