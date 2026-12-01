//! Connection events: a `DeviceWatcher` over the paired devices, a `ConnectionStatusChanged`
//! handler on each paired `BluetoothDevice`, and the radio's `StateChanged`.
//!
//! WinRT calls the handlers on its own thread pool. A handler only does a non-blocking
//! `try_send` (a full queue drops the notification, as `bluez.rs` does), so Windows is never
//! blocked and no handler awaits. Everything that needs an await (opening a `BluetoothDevice`)
//! runs in one tokio task that owns the registrations; dropping its [`Session`] stops the watcher
//! and removes every handler. No address, name or device ID is ever logged.
//!
//! `pending` until hardware step W-5 to W-9, none of it confirmed by Microsoft's pages (read
//! 2026-12-01):
//! - that `ConnectionStatusChanged` fires for a headphone link that drops on power-off;
//! - that switching the radio off or on reaches us through `Radio.StateChanged` (the transport
//!   contract asks for `Disconnected` or a closed stream when the adapter goes off);
//! - that the paired-state watcher's `Updated` is not noisy (each one makes the manager relist);
//! - that `Stopped` is raised when the watcher aborts (the `DeviceWatcherStatus` page says only
//!   that no further events follow); the radio handler therefore also reads `Status()`;
//! - that the fresh `BluetoothDevice` a listing builds already shows the new `ConnectionStatus`
//!   when our callback fires (a relist right after a callback must see the new state);
//! - that `FromIdAsync` works with the radio off at start (a device not opened is picked up by
//!   the resync on the next radio change);
//! - that the watcher's `Updated` reaches a device that did not open at start, so the retry
//!   (`Followed::should_retry_open`, bounded backoff) can open it (step W-9b).
//! - that `Radio.StateChanged` and a missing adapter behave as the radio retry assumes (step
//!   W-9c): the radio change is reported as `RawEvent::Adapter` even with nothing followed, and
//!   an adapter that is not there at start is looked up again on a bounded backoff.
//!
//! Control signals cannot be lost: `Stopped`, a lost `EnumerationCompleted`, a radio change and
//! a command-queue overflow are flags with a `Notify`, not queue items. An overflow makes the task
//! resync against a fresh listing of the paired IDs.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tokio::runtime::Handle;
use tokio::sync::{Notify, mpsc};
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice};
use windows::Devices::Enumeration::{
    DeviceInformation, DeviceInformationUpdate, DeviceWatcher, DeviceWatcherStatus,
};
use windows::Devices::Radios::Radio;
use windows::Foundation::TypedEventHandler;
use windows::core::{HSTRING, IInspectable};

use super::adapter::default_adapter;
use super::cancel::awaited;
use super::win_error;
use crate::addr::addr_from_u64;
use crate::error::WinError;
use crate::raw::{EVENT_CAPACITY, RawEvent};
use crate::watch_rule::{Followed, ResyncCause, watch_event};

/// Capacity of the queue between WinRT's threads and the watcher task. A full queue drops the
/// notification (logged); a handler never waits.
const COMMAND_CAPACITY: usize = 64;

/// How long one paired device may take to open before it is skipped (a resync retries it).
const DEVICE_OPEN_TIMEOUT: Duration = Duration::from_secs(5);

/// How long the resync's listing of the paired IDs may take. On a timeout the resync is skipped
/// (logged) and the watcher stays alive, so a later `Stopped` is still seen. Our choice.
const RESYNC_LIST_TIMEOUT: Duration = Duration::from_secs(10);

/// A monotonic offset for the retry backoff (any fixed origin works).
fn now() -> Duration {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed()
}

/// Signals that must never be lost, shared with the WinRT handlers.
#[derive(Default)]
struct Signals {
    stopped: AtomicBool,
    /// `EnumerationCompleted` could not be queued.
    enumeration_lost: AtomicBool,
    /// Some command was dropped: the followed set must be repaired from a fresh listing.
    overflow: AtomicBool,
    radio: AtomicBool,
    wake: Notify,
}

impl Signals {
    fn raise(&self, flag: &AtomicBool) {
        flag.store(true, Ordering::SeqCst);
        self.wake.notify_one();
    }
}

/// What a WinRT handler tells the watcher task.
enum Command {
    Added(HSTRING),
    Updated(HSTRING),
    Removed(HSTRING),
    EnumerationCompleted,
}

/// Starts the watcher task on `handle` and returns the event stream. The task ends, and the
/// stream with it, when the receiver is dropped or the watcher stops by itself.
pub(super) fn events(handle: &Handle) -> mpsc::Receiver<RawEvent> {
    let (tx, rx) = mpsc::channel(EVENT_CAPACITY);
    handle.spawn(run(tx));
    rx
}

/// Queues `event`; a full queue drops it.
fn emit(tx: &mpsc::Sender<RawEvent>, event: RawEvent) {
    if tx.try_send(event).is_err() {
        tracing::debug!("event queue full or closed; event dropped");
    }
}

/// Queues a command, in order. A full queue sets the overflow flag (and a lost
/// `EnumerationCompleted` its own), so the task repairs the state instead of missing it.
fn command(tx: &mpsc::Sender<Command>, signals: &Signals, command: Command) {
    let enumeration = matches!(command, Command::EnumerationCompleted);
    if tx.try_send(command).is_err() {
        tracing::debug!("watcher command queue full or closed; the task will resync");
        if enumeration {
            signals.raise(&signals.enumeration_lost);
        }
        signals.raise(&signals.overflow);
    }
}

/// The watcher and every registration that must be undone, undone on drop.
struct Session {
    watcher: DeviceWatcher,
    added: Option<i64>,
    updated: Option<i64>,
    removed: Option<i64>,
    enumerated: Option<i64>,
    stopped: Option<i64>,
    radio: Option<(Radio, i64)>,
    /// Followed devices by device interface ID, each with its `ConnectionStatusChanged` token.
    devices: BTreeMap<String, (BluetoothDevice, i64)>,
}

impl Session {
    /// Creates the watcher over the paired devices and registers its handlers; not started yet.
    fn open(cmd: &mpsc::Sender<Command>, signals: &Arc<Signals>) -> Result<Self, WinError> {
        let selector =
            BluetoothDevice::GetDeviceSelectorFromPairingState(true).map_err(|e| win_error(&e))?;
        let watcher =
            DeviceInformation::CreateWatcherAqsFilter(&selector).map_err(|e| win_error(&e))?;
        let mut me = Self {
            watcher,
            added: None,
            updated: None,
            removed: None,
            enumerated: None,
            stopped: None,
            radio: None,
            devices: BTreeMap::new(),
        };
        let tx = cmd.clone();
        let sig = Arc::clone(signals);
        me.added = Some(
            me.watcher
                .Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(
                    move |_, info| {
                        if let Some(id) = info.as_ref().and_then(|i| i.Id().ok()) {
                            command(&tx, &sig, Command::Added(id));
                        }
                        Ok(())
                    },
                ))
                .map_err(|e| win_error(&e))?,
        );
        let tx = cmd.clone();
        let sig = Arc::clone(signals);
        me.updated = Some(
            me.watcher
                .Updated(
                    &TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(
                        move |_, update| {
                            if let Some(id) = update.as_ref().and_then(|u| u.Id().ok()) {
                                command(&tx, &sig, Command::Updated(id));
                            }
                            Ok(())
                        },
                    ),
                )
                .map_err(|e| win_error(&e))?,
        );
        let tx = cmd.clone();
        let sig = Arc::clone(signals);
        me.removed = Some(
            me.watcher
                .Removed(
                    &TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(
                        move |_, update| {
                            if let Some(id) = update.as_ref().and_then(|u| u.Id().ok()) {
                                command(&tx, &sig, Command::Removed(id));
                            }
                            Ok(())
                        },
                    ),
                )
                .map_err(|e| win_error(&e))?,
        );
        me.register_lifecycle(cmd, signals)?;
        Ok(me)
    }

    /// Registers `EnumerationCompleted` (queued, in order) and `Stopped` (a flag).
    fn register_lifecycle(
        &mut self,
        cmd: &mpsc::Sender<Command>,
        signals: &Arc<Signals>,
    ) -> Result<(), WinError> {
        let tx = cmd.clone();
        let sig = Arc::clone(signals);
        self.enumerated = Some(
            self.watcher
                .EnumerationCompleted(&TypedEventHandler::<DeviceWatcher, IInspectable>::new(
                    move |_, _| {
                        command(&tx, &sig, Command::EnumerationCompleted);
                        Ok(())
                    },
                ))
                .map_err(|e| win_error(&e))?,
        );
        let sig = Arc::clone(signals);
        self.stopped = Some(
            self.watcher
                .Stopped(&TypedEventHandler::<DeviceWatcher, IInspectable>::new(
                    move |_, _| {
                        sig.raise(&sig.stopped);
                        Ok(())
                    },
                ))
                .map_err(|e| win_error(&e))?,
        );
        Ok(())
    }

    /// Follows the default adapter's radio, so a switch-off or switch-on is reported (contract
    /// clause 1 of `TransportEvent::Adapter`). Returns whether it is followed; `false` means no
    /// adapter or radio yet, which the caller retries on a backoff (clause 3). Device events work
    /// without it.
    async fn follow_radio(&mut self, signals: &Arc<Signals>) -> bool {
        if self.radio.is_some() {
            return true;
        }
        let radio = match default_adapter().await {
            Ok(adapter) => match awaited!(adapter.GetRadioAsync()) {
                Ok(radio) => radio,
                Err(e) => {
                    tracing::debug!(code = ?win_error(&e), "no radio to follow");
                    return false;
                }
            },
            Err(e) => {
                tracing::debug!(error = %e, "no adapter to follow");
                return false;
            }
        };
        let sig = Arc::clone(signals);
        let handler = TypedEventHandler::<Radio, IInspectable>::new(move |_, _| {
            sig.raise(&sig.radio);
            Ok(())
        });
        match radio.StateChanged(&handler) {
            Ok(token) => {
                self.radio = Some((radio, token));
                true
            }
            Err(e) => {
                tracing::debug!(code = ?win_error(&e), "radio state not followed");
                false
            }
        }
    }

    /// Registers the connection handler on `device`, replacing an earlier one for the same ID.
    fn follow_device(
        &mut self,
        id: &str,
        device: BluetoothDevice,
        addr: [u8; 6],
        tx: &mpsc::Sender<RawEvent>,
    ) -> Result<(), WinError> {
        self.unfollow_device(id);
        let tx = tx.clone();
        let handler = TypedEventHandler::<BluetoothDevice, IInspectable>::new(move |sender, _| {
            // A status that cannot be read is reported as a change, so the manager lists again
            // instead of guessing a state (rule A1).
            let connected = sender
                .as_ref()
                .and_then(|d| d.ConnectionStatus().ok())
                .map(|s| s == BluetoothConnectionStatus::Connected);
            if let Some(event) = watch_event(addr, Some(true), true, connected) {
                emit(&tx, event);
            }
            Ok(())
        });
        let token = device
            .ConnectionStatusChanged(&handler)
            .map_err(|e| win_error(&e))?;
        self.devices.insert(id.to_owned(), (device, token));
        Ok(())
    }

    fn unfollow_device(&mut self, id: &str) {
        if let Some((device, token)) = self.devices.remove(id) {
            // A failed removal cannot be handled; the device is dropped either way.
            let _ = device.RemoveConnectionStatusChanged(token);
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Stop first so no new notification starts, then remove every handler. A drop cannot
        // report a failed call, and `Stop` on a watcher that never started is expected to fail.
        let _ = self.watcher.Stop();
        let watcher = &self.watcher;
        if let Some(t) = self.added.take() {
            let _ = watcher.RemoveAdded(t);
        }
        if let Some(t) = self.updated.take() {
            let _ = watcher.RemoveUpdated(t);
        }
        if let Some(t) = self.removed.take() {
            let _ = watcher.RemoveRemoved(t);
        }
        if let Some(t) = self.enumerated.take() {
            let _ = watcher.RemoveEnumerationCompleted(t);
        }
        if let Some(t) = self.stopped.take() {
            let _ = watcher.RemoveStopped(t);
        }
        if let Some((radio, token)) = self.radio.take() {
            let _ = radio.RemoveStateChanged(token);
        }
        for (device, token) in std::mem::take(&mut self.devices).into_values() {
            let _ = device.RemoveConnectionStatusChanged(token);
        }
    }
}

/// The watcher task: owns the session until the receiver drops or the watcher stops.
async fn run(tx: mpsc::Sender<RawEvent>) {
    let (cmd_tx, mut cmd_rx) = mpsc::channel(COMMAND_CAPACITY);
    let signals = Arc::new(Signals::default());
    let mut session = match Session::open(&cmd_tx, &signals) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!(error = %e, "connection watcher could not be created; no events");
            return;
        }
    };
    let mut followed = Followed::new();
    // Rule D4: every await that can take long is raced with the receiver closing.
    tokio::select! {
        () = tx.closed() => return,
        found = session.follow_radio(&signals) => {
            if !found {
                followed.radio_missing(now());
            }
        }
    }
    if let Err(e) = session.watcher.Start() {
        tracing::warn!(error = ?win_error(&e), "connection watcher did not start; no events");
        return;
    }
    tracing::debug!("connection watcher started");
    // Contract clause 2: armed. A radio change before this point is not lost.
    emit(&tx, RawEvent::Adapter);
    loop {
        tokio::select! {
            () = tx.closed() => break,
            keep_going = step(&mut session, &mut followed, &tx, &signals, &mut cmd_rx) => {
                if !keep_going {
                    break;
                }
            }
        }
    }
    tracing::debug!("connection watcher closing");
}

/// Handles the signals, then waits for and applies one command. `false` ends the stream.
async fn step(
    session: &mut Session,
    followed: &mut Followed,
    tx: &mpsc::Sender<RawEvent>,
    signals: &Arc<Signals>,
    cmd_rx: &mut mpsc::Receiver<Command>,
) -> bool {
    if signals.stopped.load(Ordering::SeqCst) {
        tracing::warn!("connection watcher stopped; the event stream ends");
        return false;
    }
    if signals.radio.swap(false, Ordering::SeqCst) {
        if session.watcher.Status().ok() == Some(DeviceWatcherStatus::Aborted) {
            tracing::warn!("connection watcher aborted; the event stream ends");
            return false;
        }
        // Contract clause 1: the radio change itself is reported first, so a listing error clears
        // at once and also when nothing is paired or followed. Then the set is repaired (a device
        // not opened at start is retried) and, when that changed it, listed once more.
        emit(tx, RawEvent::Adapter);
        if resync(session, followed, tx, ResyncCause::Radio).await {
            emit(tx, RawEvent::Adapter);
        }
    }
    if signals.overflow.swap(false, Ordering::SeqCst)
        && resync(session, followed, tx, ResyncCause::Overflow).await
    {
        emit(tx, RawEvent::Adapter);
    }
    if signals.enumeration_lost.swap(false, Ordering::SeqCst)
        && let Some(event) = followed.enumeration_completed()
    {
        emit(tx, event);
    }
    let due_in = followed.next_deadline().map(|at| at.saturating_sub(now()));
    tokio::select! {
        () = signals.wake.notified() => {}
        () = sleep_until_due(due_in) => retry_due(session, followed, tx, signals).await,
        next = cmd_rx.recv() => match next {
            Some(next) => apply(next, session, followed, tx).await,
            None => return false,
        },
    }
    true
}

/// Waits until `after` has passed (one timer for every retry); never when nothing is due.
async fn sleep_until_due(after: Option<Duration>) {
    match after {
        Some(after) => {
            let now = tokio::time::Instant::now();
            tokio::time::sleep_until(now.checked_add(after).unwrap_or(now)).await;
        }
        None => std::future::pending::<()>().await,
    }
}

/// Runs the retries that came due: each unopened device an `Updated` asked for, the resync whose
/// listing failed, and the radio lookup.
async fn retry_due(
    session: &mut Session,
    followed: &mut Followed,
    tx: &mpsc::Sender<RawEvent>,
    signals: &Arc<Signals>,
) {
    let due = followed.take_due(now());
    for id in due.open {
        added(&HSTRING::from(id), session, followed, tx).await;
    }
    if due.resync && resync(session, followed, tx, ResyncCause::Overflow).await {
        emit(tx, RawEvent::Adapter);
    }
    if due.radio {
        if session.follow_radio(signals).await {
            followed.radio_found();
            // The adapter appeared: the radio handler's own path reports it and repairs the set.
            signals.raise(&signals.radio);
        } else {
            followed.radio_missing(now());
        }
    }
}

/// Applies one command.
async fn apply(
    next: Command,
    session: &mut Session,
    followed: &mut Followed,
    tx: &mpsc::Sender<RawEvent>,
) {
    match next {
        Command::Added(id) => added(&id, session, followed, tx).await,
        Command::Updated(id) => {
            let key = id.to_string();
            if let Some(event) = followed.updated(&key) {
                emit(tx, event);
            } else if followed.should_retry_open(&key, now()) {
                // It did not open before: try again, so its connection changes are seen.
                added(&id, session, followed, tx).await;
            } else {
                // Inside the backoff window: not dropped, retried once when the window ends.
                followed.defer_retry(&key);
            }
        }
        Command::Removed(id) => {
            let id = id.to_string();
            session.unfollow_device(&id);
            if let Some(event) = followed.removed(&id) {
                emit(tx, event);
            }
        }
        Command::EnumerationCompleted => {
            if let Some(event) = followed.enumeration_completed() {
                emit(tx, event);
            }
        }
    }
}

/// Repairs the followed set from a fresh listing of the paired IDs (a notification was lost, or
/// the radio changed). Returns whether one more relist is due, which `Followed::relist_after`
/// decides: always after an overflow (a dropped `Updated` leaves the set as it was), after a
/// radio change only when the set changed. A failed or timed-out listing schedules its own retry
/// on a backoff, so the repair is not lost, and asks for no relist now.
async fn resync(
    session: &mut Session,
    followed: &mut Followed,
    tx: &mpsc::Sender<RawEvent>,
    cause: ResyncCause,
) -> bool {
    let Some(now_paired) = paired_ids().await else {
        followed.resync_failed(now());
        return false;
    };
    followed.resync_done();
    let (to_follow, dropped) = followed.resync(&now_paired);
    let changed = !to_follow.is_empty() || !dropped.is_empty();
    for (id, addr) in dropped {
        session.unfollow_device(&id);
        emit(tx, RawEvent::Changed(addr));
    }
    for id in to_follow {
        added(&HSTRING::from(id), session, followed, tx).await;
    }
    Followed::relist_after(cause, changed)
}

/// The IDs of the paired devices now, or `None` (logged) if Windows does not list them.
async fn paired_ids() -> Option<BTreeSet<String>> {
    let selector = match BluetoothDevice::GetDeviceSelectorFromPairingState(true) {
        Ok(selector) => selector,
        Err(e) => {
            tracing::debug!(error = ?win_error(&e), "paired selector not built for a resync");
            return None;
        }
    };
    // The task is spawned on the captured runtime, so a timer context exists. A stalled listing
    // must not hold the task: it would hide a later `Stopped`.
    let listed = tokio::time::timeout(RESYNC_LIST_TIMEOUT, async {
        awaited!(DeviceInformation::FindAllAsyncAqsFilter(&selector))
    })
    .await;
    match listed {
        Ok(Ok(infos)) => {
            // The collection's iterator is `!Send`; it is consumed before any await.
            let ids: Vec<DeviceInformation> = infos.into_iter().collect();
            Some(
                ids.iter()
                    .filter_map(|i| i.Id().ok())
                    .map(|id| id.to_string())
                    .collect(),
            )
        }
        Ok(Err(e)) => {
            tracing::debug!(error = ?win_error(&e), "paired devices not listed for a resync");
            None
        }
        Err(_) => {
            tracing::debug!("paired devices listing timed out for a resync; the watcher goes on");
            None
        }
    }
}

/// A paired device appeared: open it, follow its connection, and report it once enumerated.
async fn added(
    id: &HSTRING,
    session: &mut Session,
    followed: &mut Followed,
    tx: &mpsc::Sender<RawEvent>,
) {
    // This task is spawned on the captured runtime, so a timer context exists. A device that
    // does not open in time is skipped (logged); a resync or a later `Updated` retries it.
    let opened = tokio::time::timeout(DEVICE_OPEN_TIMEOUT, async {
        awaited!(BluetoothDevice::FromIdAsync(id))
    })
    .await;
    let device = match opened {
        Ok(Ok(device)) => device,
        Ok(Err(e)) => {
            tracing::debug!(error = ?win_error(&e), "paired device not opened; not followed");
            followed.open_failed(&id.to_string(), now());
            return;
        }
        Err(_) => {
            tracing::debug!("paired device open timed out; not followed");
            followed.open_failed(&id.to_string(), now());
            return;
        }
    };
    let key = id.to_string();
    let Some(addr) = device.BluetoothAddress().ok().and_then(addr_from_u64) else {
        tracing::debug!("paired device has no readable address; not followed");
        followed.open_failed(&key, now());
        return;
    };
    let event = match session.follow_device(&key, device, addr, tx) {
        Ok(()) => followed.added(&key, addr),
        Err(e) => {
            // No handler: the device is not followed, so a later `Updated` or resync retries it,
            // but it is still reported, as a new device must be listed.
            tracing::debug!(error = ?e, "connection changes of a paired device are not followed");
            followed.added_without_handler(&key, addr, now())
        }
    };
    if let Some(event) = event {
        emit(tx, event);
    }
}
