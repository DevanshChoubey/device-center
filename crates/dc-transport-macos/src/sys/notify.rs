//! Connect and disconnect notifications, and the SDP query that identifies a cold-cache device.
//!
//! Everything here runs on the `dc-iobluetooth` thread: the state is thread-local, and the
//! callbacks IOBluetooth makes arrive on that thread's run loop (hardware gate HW-M0).
//!
//! Lifetime rules, as for the RFCOMM delegate (M4a):
//! - Every callback body runs in its own autorelease pool.
//! - Nothing is unregistered or freed inside a callback. A callback only queues the work (a
//!   retired notification, a teardown request) and wakes the loop; [`on_turn`] does it at the
//!   next perform callback, a later turn than any notification callback.
//! - An SDP target that timed out is leaked on purpose: IOBluetooth may still message it, and a
//!   leak is safe where a use-after-free is not.
//!
//! No Bluetooth address or device name reaches a log line.

use super::list::{device_addr, has_cached_services};
use super::runloop::{wake_after, wake_self};
use crate::fanout::Fanout;
use crate::identity_rule::{
    IDENTITY_TIMEOUT, IdentityAction, IdentityFacts, IdentityOutcome, QueryState, identity_action,
    identity_outcome, identity_timed_out,
};
use crate::notify_rule::notify_event;
use crate::raw::RawEvent;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyObject, NSObject};
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send, sel};
use objc2_io_bluetooth::{IOBluetoothDevice, IOBluetoothUserNotification};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::time::Instant;
use tokio::sync::mpsc;

define_class!(
    // SAFETY: the superclass `NSObject` has no subclassing requirements; the class does not
    // implement `Drop` and has no ivars.
    #[unsafe(super(NSObject))]
    #[name = "DcConnectObserver"]
    struct DcConnectObserver;

    impl DcConnectObserver {
        #[unsafe(method(connected:device:))]
        fn connected(&self, _note: Option<&AnyObject>, device: Option<&IOBluetoothDevice>) {
            autoreleasepool(|_| {
                if let Some(device) = device {
                    on_connected(device);
                }
            });
        }

        #[unsafe(method(disconnected:device:))]
        fn disconnected(&self, _note: Option<&AnyObject>, device: Option<&IOBluetoothDevice>) {
            autoreleasepool(|_| {
                if let Some(device) = device {
                    on_disconnected(device);
                }
            });
        }
    }
);

define_class!(
    // SAFETY: the superclass `NSObject` has no subclassing requirements; the class does not
    // implement `Drop`, and its ivar (the device address) is `'static`.
    #[unsafe(super(NSObject))]
    #[name = "DcSdpTarget"]
    #[ivars = [u8; 6]]
    struct DcSdpTarget;

    impl DcSdpTarget {
        #[unsafe(method(sdpQueryComplete:status:))]
        fn sdp_query_complete(&self, _device: Option<&IOBluetoothDevice>, status: i32) {
            autoreleasepool(|_| on_sdp_complete(*self.ivars(), status));
        }
    }
);

/// One running identification query.
struct Query {
    target: Retained<DcSdpTarget>,
    started: Instant,
}

/// The notification registrations, the subscribers and the queries of this thread.
#[derive(Default)]
struct NotifyState {
    fanout: Fanout<RawEvent>,
    /// Paired addresses already announced to subscribers.
    seen: BTreeSet<[u8; 6]>,
    observer: Option<Retained<DcConnectObserver>>,
    connect: Option<Retained<IOBluetoothUserNotification>>,
    /// The per-device disconnect notifications.
    disconnect: HashMap<[u8; 6], Retained<IOBluetoothUserNotification>>,
    /// Notifications to unregister on the next turn (never inside their own callback).
    retired_notes: Vec<Retained<IOBluetoothUserNotification>>,
    /// Targets of finished queries, freed on the next turn.
    retired_targets: Vec<Retained<DcSdpTarget>>,
    queries: HashMap<[u8; 6], Query>,
    /// Addresses whose query finished or failed on this connection.
    tried: BTreeSet<[u8; 6]>,
}

thread_local! {
    static NOTIFY: RefCell<NotifyState> = RefCell::new(NotifyState::default());
}

/// Runs `f` on the thread's state; `None` if it is already borrowed (a re-entrant callback).
fn with_state<R>(f: impl FnOnce(&mut NotifyState) -> R) -> Option<R> {
    NOTIFY.with(|state| state.try_borrow_mut().ok().map(|mut s| f(&mut s)))
}

/// Sends events to the subscribers; when none is left, asks for the teardown on the next turn.
fn emit(events: Vec<RawEvent>) {
    let empty = with_state(|s| {
        for event in events {
            s.fanout.emit(event);
        }
        s.fanout.is_empty()
    });
    if empty == Some(true) {
        wake_self();
    }
}

/// Adds a subscriber, registering for connect notifications when it is the first.
///
/// A subscriber that cannot be served (Bluetooth off, permission denied, no notification) is
/// dropped, so its stream is closed rather than silently empty (rule A1).
pub(super) fn subscribe(tx: mpsc::Sender<RawEvent>) {
    if let Err(error) = super::list::check_ready() {
        tracing::debug!(kind = ?error, "event subscription refused");
        return;
    }
    if !ensure_registered() {
        tracing::debug!("event subscription refused: no connect notification");
        return;
    }
    with_state(|s| s.fanout.attach(tx));
    // Devices connected before we registered still need their disconnect notification and, when
    // their service records are not cached, their identification query.
    // SAFETY: a class method with no arguments, called on the run-loop thread after the checks.
    let paired = unsafe { IOBluetoothDevice::pairedDevices() };
    for object in paired.iter().flat_map(|array| array.iter()) {
        let Ok(device) = object.downcast::<IOBluetoothDevice>() else {
            continue;
        };
        // SAFETY: a plain property read on a live device object.
        let paired = unsafe { device.isPaired() };
        // SAFETY: a plain property read on a live device object.
        let connected = unsafe { device.isConnected() };
        if paired && connected {
            watch_disconnect(&device);
            maybe_identify(&device);
        }
    }
}

/// Registers for connect notifications once; `false` when macOS gave no notification.
fn ensure_registered() -> bool {
    match with_state(|s| s.connect.is_some()) {
        Some(true) => return true,
        None => return false,
        Some(false) => {}
    }
    let observer: Retained<DcConnectObserver> = {
        let this = DcConnectObserver::alloc().set_ivars(());
        // SAFETY: `init` on a freshly allocated object whose ivars are set, as `define_class!`
        // requires; `NSObject`'s `init` takes no arguments and returns the same object.
        unsafe { msg_send![super(this), init] }
    };
    let as_object: &AnyObject = &observer;
    // SAFETY: the observer implements `connected:device:` with the two arguments IOBluetooth
    // documents for connect notifications (the notification, then the device); derived-doc:
    // objc2-io-bluetooth 0.3.2 `IOBluetoothDevice.rs` `registerForConnectNotifications:selector:`
    // (read 2026-12-01). The observer is kept in the thread's state until after the notification
    // is unregistered.
    let note = unsafe {
        IOBluetoothDevice::registerForConnectNotifications_selector(
            Some(as_object),
            Some(sel!(connected:device:)),
        )
    };
    let Some(note) = note else {
        return false;
    };
    with_state(|s| {
        s.observer = Some(observer);
        s.connect = Some(note);
    })
    .is_some()
}

/// Registers the disconnect notification of a connected device, if it has none yet.
fn watch_disconnect(device: &IOBluetoothDevice) {
    let Some(addr) = device_addr(device) else {
        return;
    };
    let observer = with_state(|s| {
        if s.disconnect.contains_key(&addr) {
            None
        } else {
            s.observer.clone()
        }
    })
    .flatten();
    let Some(observer) = observer else {
        return;
    };
    let as_object: &AnyObject = &observer;
    // SAFETY: the observer implements `disconnected:device:` with the two arguments IOBluetooth
    // documents for disconnect notifications (the notification, then the device); derived-doc:
    // objc2-io-bluetooth 0.3.2 `IOBluetoothDevice.rs` `registerForDisconnectNotification:selector:`
    // (read 2026-12-01). The observer outlives the notification (see `teardown`).
    let note = unsafe {
        device.registerForDisconnectNotification_selector(
            Some(as_object),
            Some(sel!(disconnected:device:)),
        )
    };
    if let Some(note) = note {
        with_state(|s| s.disconnect.insert(addr, note));
    }
}

fn on_connected(device: &IOBluetoothDevice) {
    let Some(addr) = device_addr(device) else {
        return;
    };
    // SAFETY: a plain property read on a live device object.
    let paired = unsafe { device.isPaired() };
    let events = with_state(|s| {
        s.tried.remove(&addr);
        notify_event(&mut s.seen, addr, paired, true)
    })
    .unwrap_or_default();
    if paired {
        watch_disconnect(device);
        maybe_identify(device);
    }
    emit(events);
}

fn on_disconnected(device: &IOBluetoothDevice) {
    let Some(addr) = device_addr(device) else {
        return;
    };
    // SAFETY: a plain property read on a live device object.
    let paired = unsafe { device.isPaired() };
    let events = with_state(|s| {
        s.tried.remove(&addr);
        if let Some(note) = s.disconnect.remove(&addr) {
            s.retired_notes.push(note);
        }
        notify_event(&mut s.seen, addr, paired, false)
    })
    .unwrap_or_default();
    emit(events);
    // The finished notification is unregistered on the next turn, not inside its own callback.
    wake_self();
}

/// Starts one SDP query for a connected, paired device whose service records are not cached.
/// Never fails the caller: a refused query leaves the device "not identified yet".
pub(super) fn maybe_identify(device: &IOBluetoothDevice) {
    let Some(addr) = device_addr(device) else {
        return;
    };
    // SAFETY: a plain property read on a live device object.
    let connected = unsafe { device.isConnected() };
    let cached = has_cached_services(device);
    let Some(query) = with_state(|s| {
        if s.queries.contains_key(&addr) {
            QueryState::InFlight
        } else if s.tried.contains(&addr) {
            QueryState::Tried
        } else {
            QueryState::Idle
        }
    }) else {
        return;
    };
    let facts = IdentityFacts {
        connected,
        cached,
        query,
    };
    match identity_action(facts) {
        IdentityAction::Skip => {}
        IdentityAction::Query => start_query(device, addr),
    }
}

fn start_query(device: &IOBluetoothDevice, addr: [u8; 6]) {
    let target: Retained<DcSdpTarget> = {
        let this = DcSdpTarget::alloc().set_ivars(addr);
        // SAFETY: `init` on a freshly allocated object whose ivars are set, as `define_class!`
        // requires; `NSObject`'s `init` takes no arguments and returns the same object.
        unsafe { msg_send![super(this), init] }
    };
    let as_object: &AnyObject = &target;
    // SAFETY: a plain call on a live device; the target implements `sdpQueryComplete:status:`,
    // which IOBluetooth calls on it when the query ends (derived-doc: objc2-io-bluetooth 0.3.2
    // `IOBluetoothDevice.rs` `performSDPQuery:`, read 2026-12-01). The target is kept in the
    // thread's state until the callback or the deadline, and leaked on a timeout.
    let status = unsafe { device.performSDPQuery(Some(as_object)) };
    if let Some(error) = crate::error::from_ioreturn(status) {
        tracing::debug!(kind = ?error, "identification query refused");
        with_state(|s| s.tried.insert(addr));
        return;
    }
    with_state(|s| {
        s.queries.insert(
            addr,
            Query {
                target,
                started: Instant::now(),
            },
        );
    });
    // A run-loop turn at the deadline, so a silent query is given up without other traffic.
    wake_after(IDENTITY_TIMEOUT);
}

fn on_sdp_complete(addr: [u8; 6], status: i32) {
    let Some(query) = with_state(|s| s.queries.remove(&addr)).flatten() else {
        return;
    };
    let cached = device_for(addr).is_some_and(|device| has_cached_services(&device));
    let outcome = identity_outcome(status, cached);
    with_state(|s| {
        s.tried.insert(addr);
        s.retired_targets.push(query.target);
    });
    match outcome {
        IdentityOutcome::Identified => emit(vec![RawEvent::Changed(addr)]),
        IdentityOutcome::Failed(error) => {
            tracing::debug!(kind = ?error, "identification query failed; device stays not identified yet");
        }
    }
    wake_self();
}

/// The device object for `addr`, if macOS knows it.
fn device_for(addr: [u8; 6]) -> Option<Retained<IOBluetoothDevice>> {
    let text = objc2_foundation::NSString::from_str(&crate::addr::address_string(addr));
    // SAFETY: a class method taking a live string; nil (no such device) is read as `None`.
    unsafe { IOBluetoothDevice::deviceWithAddressString(Some(&text)) }
}

/// Runs at the start of every perform callback (a later turn than any notification callback):
/// frees retired notifications and targets, gives up timed-out queries, and tears the
/// registrations down once no subscriber is left.
pub(super) fn on_turn() {
    let Some((notes, targets, timed_out, idle)) = with_state(|s| {
        s.fanout.prune();
        let timed_out: Vec<[u8; 6]> = s
            .queries
            .iter()
            .filter(|(_, q)| identity_timed_out(q.started.elapsed()))
            .map(|(addr, _)| *addr)
            .collect();
        for addr in &timed_out {
            if let Some(query) = s.queries.remove(addr) {
                // IOBluetooth may still message the target: leak it rather than free it.
                std::mem::forget(query.target);
            }
            s.tried.insert(*addr);
        }
        (
            std::mem::take(&mut s.retired_notes),
            std::mem::take(&mut s.retired_targets),
            timed_out.len(),
            s.fanout.is_empty() && s.connect.is_some(),
        )
    }) else {
        return;
    };
    for note in notes {
        // SAFETY: the notification is live and unregistered once; it was removed from the state.
        unsafe { note.unregister() };
    }
    drop(targets);
    if timed_out > 0 {
        tracing::debug!(
            kind = ?crate::error::MacError::Timeout,
            count = timed_out,
            "identification queries timed out; devices stay not identified yet"
        );
    }
    if idle {
        teardown();
    }
}

/// Unregisters every notification and releases the observer (the fan-out is empty).
fn teardown() {
    let Some((connect, disconnect, observer)) = with_state(|s| {
        s.seen.clear();
        (
            s.connect.take(),
            std::mem::take(&mut s.disconnect),
            s.observer.take(),
        )
    }) else {
        return;
    };
    for note in connect.into_iter().chain(disconnect.into_values()) {
        // SAFETY: the notification is live and unregistered once; it was removed from the state.
        unsafe { note.unregister() };
    }
    // Released only after every notification that names it is unregistered.
    drop(observer);
}

/// Runs once when the thread's loop ends: unregisters everything and leaks nothing but the
/// targets of queries still running.
pub(super) fn shutdown() {
    teardown();
    let rest = with_state(|s| {
        let notes = std::mem::take(&mut s.retired_notes);
        let queries = std::mem::take(&mut s.queries);
        (notes, queries)
    });
    if let Some((notes, queries)) = rest {
        for note in notes {
            // SAFETY: the notification is live and unregistered once.
            unsafe { note.unregister() };
        }
        for (_, query) in queries {
            std::mem::forget(query.target);
        }
    }
}
