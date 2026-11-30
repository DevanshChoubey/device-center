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
//! - that the paired-state watcher's `Updated` is not noisy (each one makes the manager relist).

use std::collections::BTreeMap;

use tokio::runtime::Handle;
use tokio::sync::mpsc;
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
use crate::raw::{EVENT_CAPACITY, REQUERY_TIMEOUT, RawEvent};
use crate::watch_rule::{Followed, watch_event};

/// Capacity of the queue between WinRT's threads and the watcher task. A full queue drops the
/// notification (logged); a handler never waits.
const COMMAND_CAPACITY: usize = 64;

/// What a WinRT handler tells the watcher task.
enum Command {
    Added(HSTRING),
    Updated(HSTRING),
    Removed(HSTRING),
    EnumerationCompleted,
    Stopped,
    RadioChanged,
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

fn command(tx: &mpsc::Sender<Command>, command: Command) {
    if tx.try_send(command).is_err() {
        tracing::debug!("watcher command queue full or closed; notification dropped");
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
    fn open(cmd: &mpsc::Sender<Command>) -> Result<Self, WinError> {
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
        me.added = Some(
            me.watcher
                .Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(
                    move |_, info| {
                        if let Some(id) = info.as_ref().and_then(|i| i.Id().ok()) {
                            command(&tx, Command::Added(id));
                        }
                        Ok(())
                    },
                ))
                .map_err(|e| win_error(&e))?,
        );
        let tx = cmd.clone();
        me.updated = Some(
            me.watcher
                .Updated(
                    &TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(
                        move |_, update| {
                            if let Some(id) = update.as_ref().and_then(|u| u.Id().ok()) {
                                command(&tx, Command::Updated(id));
                            }
                            Ok(())
                        },
                    ),
                )
                .map_err(|e| win_error(&e))?,
        );
        let tx = cmd.clone();
        me.removed = Some(
            me.watcher
                .Removed(
                    &TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(
                        move |_, update| {
                            if let Some(id) = update.as_ref().and_then(|u| u.Id().ok()) {
                                command(&tx, Command::Removed(id));
                            }
                            Ok(())
                        },
                    ),
                )
                .map_err(|e| win_error(&e))?,
        );
        let tx = cmd.clone();
        me.enumerated = Some(
            me.watcher
                .EnumerationCompleted(&TypedEventHandler::<DeviceWatcher, IInspectable>::new(
                    move |_, _| {
                        command(&tx, Command::EnumerationCompleted);
                        Ok(())
                    },
                ))
                .map_err(|e| win_error(&e))?,
        );
        let tx = cmd.clone();
        me.stopped = Some(
            me.watcher
                .Stopped(&TypedEventHandler::<DeviceWatcher, IInspectable>::new(
                    move |_, _| {
                        command(&tx, Command::Stopped);
                        Ok(())
                    },
                ))
                .map_err(|e| win_error(&e))?,
        );
        Ok(me)
    }

    /// Follows the default adapter's radio, so a switch-off or switch-on makes the manager list
    /// again. Best effort: without a radio the device events still work.
    async fn follow_radio(&mut self, cmd: &mpsc::Sender<Command>) {
        let radio = match default_adapter().await {
            Ok(adapter) => match awaited!(adapter.GetRadioAsync()) {
                Ok(radio) => radio,
                Err(e) => {
                    tracing::debug!(code = ?win_error(&e), "no radio to follow");
                    return;
                }
            },
            Err(e) => {
                tracing::debug!(error = %e, "no adapter to follow");
                return;
            }
        };
        let tx = cmd.clone();
        let handler = TypedEventHandler::<Radio, IInspectable>::new(move |_, _| {
            command(&tx, Command::RadioChanged);
            Ok(())
        });
        match radio.StateChanged(&handler) {
            Ok(token) => self.radio = Some((radio, token)),
            Err(e) => tracing::debug!(code = ?win_error(&e), "radio state not followed"),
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
    let mut session = match Session::open(&cmd_tx) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!(error = %e, "connection watcher could not be created; no events");
            return;
        }
    };
    session.follow_radio(&cmd_tx).await;
    if let Err(e) = session.watcher.Start() {
        tracing::warn!(error = ?win_error(&e), "connection watcher did not start; no events");
        return;
    }
    tracing::debug!("connection watcher started");
    let mut followed = Followed::new();
    loop {
        tokio::select! {
            () = tx.closed() => break,
            next = cmd_rx.recv() => match next {
                Some(Command::Stopped) => {
                    let status = session.watcher.Status().ok();
                    let aborted = status == Some(DeviceWatcherStatus::Aborted);
                    tracing::warn!(aborted, "connection watcher stopped; the event stream ends");
                    break;
                }
                Some(next) => apply(next, &mut session, &mut followed, &tx).await,
                None => break,
            },
        }
    }
    tracing::debug!("connection watcher closing");
}

/// Applies one notification. `Stopped` is handled by the caller.
async fn apply(
    next: Command,
    session: &mut Session,
    followed: &mut Followed,
    tx: &mpsc::Sender<RawEvent>,
) {
    match next {
        Command::Added(id) => added(&id, session, followed, tx).await,
        Command::Updated(id) => {
            if let Some(event) = followed.updated(&id.to_string()) {
                emit(tx, event);
            }
        }
        Command::Removed(id) => {
            let id = id.to_string();
            session.unfollow_device(&id);
            if let Some((_, Some(event))) = followed.removed(&id) {
                emit(tx, event);
            }
        }
        Command::EnumerationCompleted => followed.enumeration_completed(),
        Command::RadioChanged => {
            // The radio went on or off: every followed device is listed again.
            for addr in followed.addrs() {
                emit(tx, RawEvent::Changed(addr));
            }
        }
        Command::Stopped => {}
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
    // does not open in time is skipped (logged), not waited for.
    let opened = tokio::time::timeout(REQUERY_TIMEOUT, async {
        awaited!(BluetoothDevice::FromIdAsync(id))
    })
    .await;
    let device = match opened {
        Ok(Ok(device)) => device,
        Ok(Err(e)) => {
            tracing::debug!(error = ?win_error(&e), "paired device not opened; not followed");
            return;
        }
        Err(_) => {
            tracing::debug!("paired device open timed out; not followed");
            return;
        }
    };
    let Some(addr) = device.BluetoothAddress().ok().and_then(addr_from_u64) else {
        return;
    };
    let key = id.to_string();
    if let Err(e) = session.follow_device(&key, device, addr, tx) {
        tracing::debug!(error = ?e, "connection changes of a paired device are not followed");
    }
    if let Some(event) = followed.added(&key, addr) {
        emit(tx, event);
    }
}
