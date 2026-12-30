//! The device table: listing the OS's paired devices and bringing the table in line.

use std::collections::BTreeMap;
use std::sync::Arc;

use dc_core::{DeviceId, LinkState, Timestamp};
use dc_transport::{BtAddr, PairedDevice, TransportError, Unread};
use tokio::sync::watch;
use tracing::{debug, info_span};

use super::kind::Kind;
use super::refusal::follow_refused;
use super::{Control, Entry, Shared, Supervisors, error_kind, link_change, supervisor};
use crate::device_id::device_id;
use crate::refused::errors_to_refusal;
use crate::{ApiError, DeviceSnapshot};

/// Lists paired devices and brings the device table in line: adds and removes devices, updates
/// names and model matches, and starts a supervisor for every connected Sony v1, Sony v2 or
/// Galaxy device with a session, no supervisor yet and no refusal.
///
/// `recovering` is set when the previous listing failed: a listing that succeeds now clears every
/// refusal (the user may have allowed Bluetooth meanwhile). `events_open` is whether the OS event
/// stream still delivers.
pub(super) async fn relist(
    shared: &Arc<Shared>,
    supervisors: &mut Supervisors,
    recovering: bool,
    events_open: bool,
) -> Result<(), ApiError> {
    for entry in shared.devices().values_mut() {
        entry.link.listing_starts();
    }
    let list = match shared.transport.list().await {
        Ok(list) => list,
        Err(error) => {
            debug!(error = error_kind(&error), "listing paired devices failed");
            if radio_unavailable(&error) {
                adapter_unavailable(shared, events_open);
            }
            return Err(said(&error));
        }
    };
    let now = shared.clock.now();
    let mut changed = Vec::new();
    let mut start = Vec::new();
    {
        let mut devices = shared.devices();
        let id_of = |addr| device_id(&shared.config.id_key, addr);
        let unread: Vec<DeviceId> = list.unread.iter().map(|d| id_of(d.addr)).collect();
        let seen: Vec<DeviceId> = list.devices.iter().map(|d| id_of(d.addr)).collect();
        devices.retain(|id, entry| {
            let keep = seen.contains(id) || unread.contains(id);
            if !keep {
                entry.os_connected.send_replace(false);
                changed.push(*id);
            }
            keep
        });
        if recovering {
            for entry in devices.values_mut() {
                entry.clear_refusal(now);
            }
        }
        for (device, id) in list.unread.iter().zip(unread) {
            upsert_unread(shared, &mut devices, device, id, now, &mut changed);
        }
        for (device, id) in list.devices.iter().zip(seen) {
            if let Some(ready) = upsert(
                shared,
                &mut devices,
                device,
                id,
                Listing { now, events_open },
                &mut changed,
            ) {
                start.push(ready);
            }
        }
    }
    // Added and removed devices; later snapshot changes come through `forward_changes`.
    if !changed.is_empty() {
        for id in changed {
            shared.hub.changed(id);
        }
        (shared.repaint)();
    }
    for (id, addr, kind, state, os_connected, gate) in start {
        let span = info_span!("device", device = %id.short());
        let last_seen = supervisor::connecting(&state);
        supervisors.spawn(supervisor::run(
            Arc::clone(shared),
            supervisor::Target {
                id,
                addr,
                kind,
                last_seen,
            },
            state,
            os_connected,
            gate,
            span,
        ));
    }
    Ok(())
}

/// What is said of a call that failed for no reason with an error of its own.
pub(super) fn said(error: &TransportError) -> ApiError {
    if *error == TransportError::ServiceGone {
        return ApiError::BluetoothServiceGone;
    }
    ApiError::Transport(error.to_string())
}

/// Whether a listing error says the radio itself is off or gone, so no device can be connected.
/// Every other error is a failed read, not evidence about the devices (rule A1). A refusal
/// (`Unsupported`, `PermissionDenied`) says the OS will not tell us, not that the radio is off.
fn radio_unavailable(error: &TransportError) -> bool {
    match error {
        TransportError::AdapterOff
        | TransportError::AdapterMissing
        | TransportError::ServiceGone => true,
        TransportError::NotPaired
        | TransportError::NotConnected
        | TransportError::ProfileBusy
        | TransportError::HeldBySystem
        | TransportError::ConnectionRefused
        | TransportError::Timeout
        | TransportError::NotOnThisPlatform
        | TransportError::ServiceNotFound
        | TransportError::Os(_)
        | TransportError::Unsupported { .. }
        | TransportError::PermissionDenied => false,
    }
}

/// The adapter is off or missing: no device without a supervisor can still be connected, so each
/// shows as not connected instead of keeping the link it had. A supervisor owns its device's link
/// and readings and moves them itself (`Lost` with dated values when the link drops), so those
/// entries are left alone; a `Lost` link is already not shown as connected and keeps its dated
/// values.
///
/// A refused device has no supervisor. Its connection has ended, so its refusal ends too (a later
/// connection is a new one), unless the event stream is closed: then the refusal stays, so no
/// open happens, and the device already shows as not connected.
fn adapter_unavailable(shared: &Arc<Shared>, events_open: bool) {
    let now = shared.clock.now();
    for entry in shared.devices().values_mut() {
        // Told to a supervisor too: one with no link open has nothing else that ends.
        entry.os_connected.send_replace(false);
        if entry.supervised {
            continue;
        }
        if events_open {
            entry.clear_refusal(now);
        }
        let kind = entry.kind;
        entry.state.send_if_modified(|s| {
            let last_seen = match s.link {
                LinkState::Connected { .. } | LinkState::Connecting => now,
                LinkState::Reconnecting { lost_at } => lost_at,
                LinkState::Lost { .. } | LinkState::NotConnected { .. } => return false,
            };
            s.link = LinkState::NotConnected {
                last_seen: Some(last_seen),
            };
            kind.unreadable(s);
            true
        });
    }
}

type Start = (
    DeviceId,
    BtAddr,
    supervisor::SessionKind,
    watch::Sender<DeviceSnapshot>,
    watch::Receiver<bool>,
    link_change::Gate,
);

/// What a listing knows beyond the devices in it.
#[derive(Clone, Copy)]
pub(super) struct Listing {
    /// When it was made.
    pub(super) now: Timestamp,
    /// Whether the OS event stream still delivers.
    pub(super) events_open: bool,
}

/// Adds or updates one listed device. Returns what a new supervisor needs, if one should start.
fn upsert(
    shared: &Arc<Shared>,
    devices: &mut BTreeMap<DeviceId, Entry>,
    device: &PairedDevice,
    id: DeviceId,
    listing: Listing,
    changed: &mut Vec<DeviceId>,
) -> Option<Start> {
    let now = listing.now;
    let kind = Kind::of(device);
    // Never the name or the address (D7): only the short id identifies the device.
    debug!(
        device = %id.short(),
        modalias = ?device.modalias,
        uuids = ?device.uuids,
        result = kind.label(),
        model = ?kind.model_name(),
        "listed"
    );
    let since = device.connected.then_some(now);
    let entry = devices.entry(id).or_insert_with(|| {
        debug!(device = %id.short(), ?kind, "device listed");
        changed.push(id);
        let state = watch::Sender::new(kind.snapshot(id, device.name.clone(), since));
        forward_changes(shared, id, &state);
        Entry {
            addr: device.addr,
            kind,
            ids: None,
            state,
            control: Control::Idle,
            os_connected: watch::Sender::new(device.connected),
            supervised: false,
            unread: false,
            refused: None,
            link: link_change::LinkRequests::new(),
        }
    });
    entry.ids = device.modalias.as_deref().and_then(ids_in).or(entry.ids);
    entry.os_connected.send_replace(device.connected);
    entry.link.listed(device.connected);
    if (entry.kind != kind || entry.unread) && !entry.supervised {
        debug!(device = %id.short(), ?kind, "model match changed");
        entry.kind = kind;
        entry.unread = false;
        entry
            .state
            .send_replace(kind.snapshot(id, device.name.clone(), since));
        // The refusal describes the OS or adapter, not the model, so it stands; the rebuilt
        // snapshot shows it again.
        if let (Some(reason), Some(session)) = (entry.refused, kind.session()) {
            entry.state.send_modify(|s| session.refused(s, reason));
        }
    }
    show_apple_link(shared, entry, id);
    let name = device.name.clone();
    entry.state.send_if_modified(|s| {
        let renamed = s.name != name;
        if renamed {
            s.name = name;
        }
        renamed
    });
    // No session reads this kind (not recognised, not identified yet, a Soundcore model turned
    // off), or none may start here: the link follows the OS.
    let Some(session) = entry.kind.session().filter(|_| !shared.config.passive) else {
        return follow_os_link(entry, device.connected, now);
    };
    if entry.refused.is_some() {
        follow_refused(entry, session, device.connected, listing);
        None
    } else {
        start_when_connected(id, entry, device.connected, session)
    }
}

/// Where the link is chosen by the person, what a device without a supervisor shows of it. One
/// with a supervisor says it itself.
fn show_apple_link(shared: &Shared, entry: &Entry, id: DeviceId) {
    if entry.supervised
        || !shared.config.asks_before_apples_link
        || !matches!(entry.kind, Kind::Airpods(_))
    {
        return;
    }
    let link = shared.apple_links.shown(id);
    entry.state.send_if_modified(|s| {
        s.airpods.as_mut().is_some_and(|a| {
            let changed = a.link.as_ref() != Some(&link);
            a.link = Some(link);
            changed
        })
    });
}

/// The numbers of the maker and the product in a modalias: `bluetooth:v054Cp0D58d0C00`.
fn ids_in(modalias: &str) -> Option<(u16, u16)> {
    let (_, rest) = modalias.split_once(":v")?;
    let number = |at: std::ops::Range<usize>| u16::from_str_radix(rest.get(at)?, 16).ok();
    (rest.get(4..5)? == "p").then_some(())?;
    Some((number(0..4)?, number(5..9)?))
}

/// Whether a device is listed without its facts.
pub(super) fn any_unread(shared: &Shared) -> bool {
    shared.devices().values().any(|entry| entry.unread)
}

/// A device the OS failed to read. One listed before keeps what it shows, and its supervisor: a
/// failed read is no evidence about the device (rule A1). A new one is listed as not identified,
/// with the error as the reason of every reading.
fn upsert_unread(
    shared: &Arc<Shared>,
    devices: &mut BTreeMap<DeviceId, Entry>,
    device: &Unread,
    id: DeviceId,
    now: Timestamp,
    changed: &mut Vec<DeviceId>,
) {
    debug!(device = %id.short(), error = error_kind(&device.error), "device not read");
    if let Some(entry) = devices.get_mut(&id) {
        if entry.unread {
            entry.os_connected.send_replace(device.connected);
            follow_os_link(entry, device.connected, now);
        }
        return;
    }
    let kind = Kind::NotIdentifiedYet;
    let mut snapshot = kind.snapshot(id, device.name.clone(), device.connected.then_some(now));
    errors_to_refusal(&mut snapshot, &device.error.to_string());
    let state = watch::Sender::new(snapshot);
    forward_changes(shared, id, &state);
    changed.push(id);
    devices.insert(
        id,
        Entry {
            addr: device.addr,
            kind,
            ids: None,
            state,
            control: Control::Idle,
            os_connected: watch::Sender::new(device.connected),
            supervised: false,
            unread: true,
            refused: None,
            link: link_change::LinkRequests::new(),
        },
    );
}

/// A device no session reads: only its link is shown, as the system reports it.
fn follow_os_link(entry: &Entry, connected: bool, now: Timestamp) -> Option<Start> {
    entry
        .state
        .send_if_modified(|s| os_link(&mut s.link, connected, now));
    None
}

/// What a new supervisor needs, if the device is connected and has none yet.
fn start_when_connected(
    id: DeviceId,
    entry: &mut Entry,
    connected: bool,
    kind: supervisor::SessionKind,
) -> Option<Start> {
    if !connected || entry.supervised || !entry.link.may_open() {
        return None;
    }
    entry.supervised = true;
    Some((
        id,
        entry.addr,
        kind,
        entry.state.clone(),
        entry.os_connected.subscribe(),
        entry.link.gate(),
    ))
}

/// The link of a device without a session follows what the OS reports. Returns whether it
/// changed.
pub(super) fn os_link(link: &mut LinkState, connected: bool, now: Timestamp) -> bool {
    let next = match (*link, connected) {
        (LinkState::Connected { .. }, true) | (LinkState::NotConnected { .. }, false) => {
            return false;
        }
        (
            LinkState::Connecting
            | LinkState::Reconnecting { .. }
            | LinkState::Lost { .. }
            | LinkState::NotConnected { .. },
            true,
        ) => LinkState::Connected { since: now },
        (
            LinkState::Connected { .. }
            | LinkState::Connecting
            | LinkState::Reconnecting { .. }
            | LinkState::Lost { .. },
            false,
        ) => LinkState::NotConnected {
            last_seen: Some(now),
        },
    };
    *link = next;
    true
}

/// Reports every change of the device's snapshot to subscribers and the front end, until the
/// device is removed.
fn forward_changes(shared: &Arc<Shared>, id: DeviceId, state: &watch::Sender<DeviceSnapshot>) {
    let mut rx = state.subscribe();
    let hub = Arc::clone(&shared.hub);
    let repaint = Arc::clone(&shared.repaint);
    shared.runtime.spawn(async move {
        while rx.changed().await.is_ok() {
            hub.changed(id);
            repaint();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::ids_in;

    // derived-upstream: BlueZ `src/shared/util.c` `bt_modalias` writes `bluetooth:v%04Xp%04Xd%04X` and `usb:...`
    // (as in dc-transport's `modalias.rs`); 054C and 0D58 are the WH-1000XM4's (BudsLink cfg/WH-1000XM4.js, c7d169b).
    #[test]
    fn the_numbers_of_a_modalias() {
        assert_eq!(ids_in("bluetooth:v054Cp0D58d0C00"), Some((0x054C, 0x0D58)));
        assert_eq!(ids_in("usb:v0001p0002d0003"), Some((1, 2)));
        for other in [
            "",
            "bluetooth:v054C",
            "bluetooth:v054Cx0D58d0C00",
            "bluetooth:v05é",
            "v054Cp0D58",
        ] {
            assert_eq!(ids_in(other), None, "{other}");
        }
    }
}
