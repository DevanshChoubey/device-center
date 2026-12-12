//! Connect and disconnect notifications, and the SDP query that identifies a cold-cache device.
//!
//! The state is thread-local on `dc-iobluetooth`. IOBluetooth delivers the callbacks on the main
//! thread instead (observed: macOS 26, device-center 0.1.10, owner's Mac, 2026-12-07:
//! `sdpQueryComplete:status:` on main with Galaxy Buds Pro; a WH-1000XM4 that connected while the
//! app ran was never seen until a restart; hardware gate HW-M0 had assumed the opposite). So a
//! callback reads only what it is handed (the address, whether it is paired, the status), leaves
//! it in the thread's [`Inbox`], and the thread acts on it at its next turn ([`on_link`],
//! [`on_sdp_complete`]). Objects IOBluetooth calls are let go on the main thread
//! (`release_on_main`), behind any callback running there.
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
use super::runloop::{inbox, release_on_main, wake_after, wake_self};
use crate::audio_rule::{AudioAction, AudioWatch};
use crate::error::MacError;
use crate::fanout::Fanout;
use crate::identity_rule::{
    IDENTITY_TIMEOUT, IdentityAction, IdentityFacts, IdentityOutcome, QueryState, identity_action,
    identity_outcome, identity_timed_out, is_current_target,
};
use crate::inbox::{Inbox, SdpNote};
use crate::notify_rule::{
    POWER_POLL, PowerWatch, RegistrationStreak, notify_event, power_poll_due, registration_due,
    subscription_allowed,
};
use crate::raw::RawEvent;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyObject, NSObject};
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send, sel};
use objc2_io_bluetooth::{IOBluetoothDevice, IOBluetoothUserNotification};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::mpsc;

/// The SDP target's state: whose query it is, and where its answer goes.
struct SdpIvars {
    addr: [u8; 6],
    inbox: Arc<Inbox>,
}

// Callbacks arrive on the main thread: no `RefCell` or `Cell` may come back into these ivars.
const _: () = {
    const fn shared_across_threads<T: Send + Sync>() {}
    shared_across_threads::<Arc<Inbox>>();
    shared_across_threads::<SdpIvars>();
};

define_class!(
    // SAFETY: the superclass `NSObject` has no subclassing requirements; the class does not
    // implement `Drop`, and its ivar is `'static`.
    #[unsafe(super(NSObject))]
    #[name = "DcConnectObserver"]
    #[ivars = Arc<Inbox>]
    struct DcConnectObserver;

    impl DcConnectObserver {
        #[unsafe(method(connected:device:))]
        fn connected(&self, _note: Option<&AnyObject>, device: Option<&IOBluetoothDevice>) {
            autoreleasepool(|_| self.record(device, true));
        }

        #[unsafe(method(disconnected:device:))]
        fn disconnected(&self, _note: Option<&AnyObject>, device: Option<&IOBluetoothDevice>) {
            autoreleasepool(|_| self.record(device, false));
        }
    }
);

impl DcConnectObserver {
    /// Leaves a connect or disconnect for the thread: the address and whether it is paired, read
    /// from the object IOBluetooth handed over, on the thread it handed it over on.
    fn record(&self, device: Option<&IOBluetoothDevice>, connected: bool) {
        let Some(device) = device else {
            return;
        };
        let Some(addr) = device_addr(device) else {
            return;
        };
        // SAFETY: a plain property read on the live device object IOBluetooth passed in.
        let paired = unsafe { device.isPaired() };
        self.ivars().link(addr, connected, paired);
    }
}

define_class!(
    // SAFETY: the superclass `NSObject` has no subclassing requirements; the class does not
    // implement `Drop`, and its ivars are `'static`.
    #[unsafe(super(NSObject))]
    #[name = "DcSdpTarget"]
    #[ivars = SdpIvars]
    struct DcSdpTarget;

    impl DcSdpTarget {
        #[unsafe(method(sdpQueryComplete:status:))]
        fn sdp_query_complete(&self, _device: Option<&IOBluetoothDevice>, status: i32) {
            let target = std::ptr::from_ref(self) as usize;
            let ivars = self.ivars();
            autoreleasepool(|_| ivars.inbox.sdp_complete(ivars.addr, SdpNote { target, status }));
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
    queries: HashMap<[u8; 6], Query>,
    /// Addresses whose query finished or failed on this connection.
    tried: BTreeSet<[u8; 6]>,
    /// What the power poll last saw, to report changes (`TransportEvent::Adapter`).
    power: PowerWatch,
    /// Failed registration polls with the adapter ready, for the one warning per streak.
    registration: RegistrationStreak,
    /// When the next power poll is due; `None` while nothing is subscribed.
    next_power_poll: Option<Instant>,
    /// Which devices' audio macOS dropped while our channel held their link (`audio_rule.rs`).
    audio: AudioWatch,
    /// What the last audio reading logged, so a line is logged only when it changes.
    audio_logged: Option<AudioSummary>,
}

/// One audio reading as counts, never addresses (rule D7): whether it could be made, how many
/// devices we hold a channel to, and how many of those have audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AudioSummary {
    known: bool,
    held: usize,
    held_with_audio: usize,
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

/// Adds a subscriber, registering for connect notifications when it is the first, and starts the
/// power poll that reports the adapter itself (`RawEvent::Adapter`).
///
/// A subscriber that cannot be served for a permanent reason (permission denied or unknown, no
/// notification while the adapter is ready) is dropped, so its stream is closed rather than
/// silently empty (rule A1). A switched-off or missing adapter is not permanent: the subscriber
/// stays, and the poll registers and attaches the devices when the adapter is ready.
pub(super) fn subscribe(tx: mpsc::Sender<RawEvent>) {
    let ready = super::list::check_ready();
    if let Err(error) = &ready
        && !subscription_allowed(error)
    {
        tracing::debug!(kind = ?error, "event subscription refused");
        return;
    }
    let registered = ensure_registered();
    if !registered && ready.is_ok() {
        tracing::debug!("event subscription refused: no connect notification");
        return;
    }
    with_state(|s| {
        s.fanout.attach(tx);
        // A new stream gets its own first report (contract clause 2).
        s.power = PowerWatch::default();
        s.registration = RegistrationStreak::default();
    });
    if registered {
        attach_existing();
    }
    poll_power();
}

/// Devices connected before we registered still need their disconnect notification and, when
/// their service records are not cached, their identification query.
fn attach_existing() {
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

/// Reads the adapter's readiness, reports a change to the subscribers, and schedules the next
/// poll. When the adapter has become usable, it also registers for connect notifications (a
/// start without an adapter could not) and picks up the devices already connected.
fn poll_power() {
    let ready = super::list::check_ready();
    let event = with_state(|s| {
        s.next_power_poll = Instant::now().checked_add(POWER_POLL);
        s.power.observe(&ready)
    })
    .flatten();
    let usable = matches!(ready, Ok(()) | Err(MacError::AdapterOff));
    let registered = with_state(|s| s.connect.is_some()).unwrap_or(false);
    if event.is_some() && usable {
        if ensure_registered() {
            attach_existing();
        }
    } else if registration_due(&ready, registered) {
        // An earlier attempt failed while the adapter was usable: try again on every poll, since
        // macOS gives no notification when it becomes possible (review m13).
        if ensure_registered() {
            attach_existing();
        } else {
            tracing::debug!("connect notification not registered yet; retrying at the next poll");
        }
    }
    let registered = with_state(|s| s.connect.is_some()).unwrap_or(false);
    let warn = with_state(|s| s.registration.observe(&ready, registered)).unwrap_or(false);
    if warn {
        // Not silent after all (review r3): the stream stays open and keeps retrying, but
        // connect events for idle devices are missed until a registration succeeds.
        tracing::warn!(
            "connect notifications still not registered after about 60 s with Bluetooth ready; \
             device connects are not reported until a later poll succeeds"
        );
    }
    if let Some(event) = event {
        emit(vec![event]);
    }
    poll_audio();
    wake_after(POWER_POLL);
}

/// Reads which Bluetooth devices have audio, while we hold a channel or a release is latched, and
/// acts on the audio rule (`audio_rule.rs`). A release is latched by the rule before anything
/// here runs, then reported, then the device's channels are closed: the listing the report causes
/// already lists the device as not connected, and the supervisor that sees its channel end finds
/// it so, rather than opening it again.
fn poll_audio() {
    let held = super::open::held_addresses();
    if with_state(|s| s.audio.wanted(&held)) != Some(true) {
        return;
    }
    let audio = super::audio::bluetooth_audio();
    let summary = AudioSummary {
        known: audio.is_some(),
        held: held.len(),
        held_with_audio: audio
            .as_ref()
            .map_or(0, |audio| held.intersection(audio).count()),
    };
    let changed = with_state(|s| s.audio_logged.replace(summary) != Some(summary));
    if changed == Some(true) {
        // For the owner's checklist (row M-22): when a held device's audio leaves and returns.
        tracing::debug!(
            known = summary.known,
            held = summary.held,
            held_with_audio = summary.held_with_audio,
            "audio reading"
        );
    }
    let now = Instant::now();
    let actions = with_state(|s| s.audio.observe(audio.as_ref(), &held, now)).unwrap_or_default();
    for action in actions {
        match action {
            AudioAction::Release(addr) => {
                tracing::info!(
                    "macOS dropped a device's audio while our control channel held its link; \
                     closing the channel and listing the device as not connected"
                );
                emit(vec![RawEvent::Disconnected(addr)]);
                super::open::close_device(addr);
            }
            AudioAction::Back(addr) => {
                tracing::info!("the audio of a device we let go is back; listing it as connected");
                emit(vec![RawEvent::Connected(addr)]);
            }
        }
    }
}

/// Whether macOS dropped the audio of `addr` and we let it go: listed as not connected and not
/// opened until IOBluetooth reports its link again or its audio is back.
pub(super) fn audio_released(addr: [u8; 6]) -> bool {
    with_state(|s| s.audio.released(addr)).unwrap_or(false)
}

/// Registers for connect notifications once; `false` when macOS gave no notification.
fn ensure_registered() -> bool {
    match with_state(|s| s.connect.is_some()) {
        Some(true) => return true,
        None => return false,
        Some(false) => {}
    }
    let Some(inbox) = inbox() else {
        return false;
    };
    let observer: Retained<DcConnectObserver> = {
        let this = DcConnectObserver::alloc().set_ivars(inbox);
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

/// Acts on a connect (`connected: true`) or disconnect notification the inbox held, on the
/// run-loop thread.
pub(super) fn on_link(addr: [u8; 6], connected: bool, paired: bool) {
    if connected {
        on_connected(addr, paired);
    } else {
        on_disconnected(addr, paired);
    }
}

fn on_connected(addr: [u8; 6], paired: bool) {
    let events = with_state(|s| {
        s.tried.remove(&addr);
        s.audio.link_changed(addr);
        notify_event(&mut s.seen, addr, paired, true)
    })
    .unwrap_or_default();
    let mut dropped = false;
    if paired && let Some(device) = device_for(addr) {
        watch_disconnect(&device);
        // The disconnect notification is registered a turn after the connect callback: a device
        // that dropped in between would get none, and stay shown as connected.
        // SAFETY: a plain property read on a live device object.
        dropped = !unsafe { device.isConnected() };
        if !dropped {
            maybe_identify(&device);
        }
    }
    emit(events);
    if dropped {
        on_disconnected(addr, paired);
    }
}

fn on_disconnected(addr: [u8; 6], paired: bool) {
    let events = with_state(|s| {
        s.tried.remove(&addr);
        s.audio.link_changed(addr);
        // The query of the ended connection is abandoned (review m3): the next connection may
        // start its own. IOBluetooth may still message the old target, so it is leaked, and its
        // late callback is ignored by `is_current_target`.
        if let Some(query) = s.queries.remove(&addr) {
            std::mem::forget(query.target);
        }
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
    let Some(inbox) = inbox() else {
        return;
    };
    let target: Retained<DcSdpTarget> = {
        let this = DcSdpTarget::alloc().set_ivars(SdpIvars { addr, inbox });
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

/// Acts on a finished identification query the inbox held, on the run-loop thread.
pub(super) fn on_sdp_complete(addr: [u8; 6], note: SdpNote) {
    let SdpNote { target: me, status } = note;
    // Only the stored query's own callback counts (review I3): a late callback of a timed-out or
    // abandoned target must not touch the newer query for the same address.
    let query = with_state(|s| {
        let current = s
            .queries
            .get(&addr)
            .is_some_and(|q| is_current_target(Retained::as_ptr(&q.target) as usize, me));
        if current {
            s.queries.remove(&addr)
        } else {
            None
        }
    })
    .flatten();
    let Some(query) = query else {
        tracing::debug!("a stale identification callback was ignored");
        return;
    };
    let cached = device_for(addr).is_some_and(|device| has_cached_services(&device));
    let outcome = identity_outcome(status, cached);
    with_state(|s| {
        s.tried.insert(addr);
    });
    // Let go behind the callback that may still be returning on the main thread.
    release_on_main(query.target);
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
    let Some((notes, timed_out, idle)) = with_state(|s| {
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
    let due = with_state(|s| {
        let due = !s.fanout.is_empty() && power_poll_due(s.next_power_poll, Instant::now());
        if s.fanout.is_empty() {
            s.next_power_poll = None;
        }
        due
    });
    if due == Some(true) {
        poll_power();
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
    // Let go only after every notification that names it is unregistered, and on the main
    // thread, behind any of its callbacks running there.
    if let Some(observer) = observer {
        release_on_main(observer);
    }
}

/// Runs once when the thread's loop ends: unregisters everything and leaks nothing but the
/// targets of queries still running.
pub(super) fn shutdown() {
    // Retired notifications first: the observer is released only after every notification that
    // names it is unregistered (review m1).
    let rest = with_state(|s| {
        (
            std::mem::take(&mut s.retired_notes),
            std::mem::take(&mut s.queries),
        )
    });
    if let Some((notes, queries)) = rest {
        for note in notes {
            // SAFETY: the notification is live and unregistered once; it left the state.
            unsafe { note.unregister() };
        }
        for (_, query) in queries {
            std::mem::forget(query.target);
        }
    }
    teardown();
}

#[cfg(test)]
mod tests {
    use super::*;

    struct OnAnotherThread(Retained<DcSdpTarget>);
    // SAFETY: test only. The ivars are `Send + Sync` (asserted above) and Objective-C reference
    // counting is atomic; IOBluetooth calls the target on the main thread.
    unsafe impl Send for OnAnotherThread {}

    #[test]
    #[allow(
        clippy::semicolon_if_nothing_returned,
        reason = "msg_send needs the unit return type spelled out"
    )]
    fn an_sdp_completion_on_another_thread_reaches_the_inbox() {
        // observed: `sdpQueryComplete:status:` arrives on the main thread (macOS 26, Galaxy Buds
        // Pro on the owner's Mac, 2026-12-07).
        let inbox = Arc::new(Inbox::new(Arc::new(|| {})));
        let addr = [1, 2, 3, 4, 5, 6];
        let target: Retained<DcSdpTarget> = {
            let this = DcSdpTarget::alloc().set_ivars(SdpIvars {
                addr,
                inbox: Arc::clone(&inbox),
            });
            // SAFETY: `init` on a freshly allocated object whose ivars are set.
            unsafe { msg_send![super(this), init] }
        };
        let me = Retained::as_ptr(&target) as usize;
        let there = OnAnotherThread(target);
        std::thread::spawn(move || {
            let there = there;
            let t: &DcSdpTarget = &there.0;
            // SAFETY: the selector and argument types the class implements; nil device.
            let (): () = unsafe {
                msg_send![t, sdpQueryComplete: None::<&IOBluetoothDevice>, status: 0_i32]
            };
        })
        .join()
        .unwrap();
        assert_eq!(
            inbox.take().sdp.get(&addr),
            Some(&SdpNote {
                target: me,
                status: 0
            })
        );
    }
}
