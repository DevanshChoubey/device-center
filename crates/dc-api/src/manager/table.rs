//! The device table: listing the OS's paired devices and bringing the table in line.

use std::collections::BTreeMap;
use std::sync::Arc;

use dc_core::{DeviceId, LinkState, Timestamp};
use dc_transport::{BtAddr, PairedDevice};
use tokio::sync::watch;
use tracing::{debug, info_span};

use super::kind::Kind;
use super::refusal::follow_refused;
use super::{Control, Entry, Shared, Supervisors, error_kind, supervisor};
use crate::device_id::device_id;
use crate::{ApiError, DeviceSnapshot};

/// Lists paired devices and brings the device table in line: adds and removes devices, updates
/// names and model matches, and starts a supervisor for every connected Sony v1 device without
/// one.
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
    let list = match shared.transport.paired_devices().await {
        Ok(list) => list,
        Err(error) => {
            debug!(error = error_kind(&error), "listing paired devices failed");
            return Err(ApiError::Transport(error.to_string()));
        }
    };
    let now = shared.clock.now();
    let mut changed = Vec::new();
    let mut start = Vec::new();
    {
        let mut devices = shared.devices();
        let seen: Vec<DeviceId> = list
            .iter()
            .map(|d| device_id(&shared.config.id_key, d.addr))
            .collect();
        devices.retain(|id, entry| {
            let keep = seen.contains(id);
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
        for (device, id) in list.iter().zip(seen) {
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
    for (id, addr, kind, state, os_connected) in start {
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
            span,
        ));
    }
    Ok(())
}

type Start = (
    DeviceId,
    BtAddr,
    supervisor::SessionKind,
    watch::Sender<DeviceSnapshot>,
    watch::Receiver<bool>,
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
            state,
            control: Control::Idle,
            os_connected: watch::Sender::new(device.connected),
            supervised: false,
            refused: None,
        }
    });
    entry.os_connected.send_replace(device.connected);
    if entry.kind != kind && !entry.supervised {
        debug!(device = %id.short(), ?kind, "model match changed");
        entry.kind = kind;
        entry
            .state
            .send_replace(kind.snapshot(id, device.name.clone(), since));
        // The refusal describes the OS or adapter, not the model, so it stands; the rebuilt
        // snapshot shows it again.
        if let (Some(reason), Kind::SonyV1 { model, profile }) = (entry.refused, kind) {
            let session = supervisor::SessionKind::SonyV1 { model, profile };
            entry.state.send_modify(|s| session.refused(s, reason));
        }
    }
    let name = device.name.clone();
    entry.state.send_if_modified(|s| {
        let renamed = s.name != name;
        if renamed {
            s.name = name;
        }
        renamed
    });
    match entry.kind {
        Kind::NotRecognised | Kind::NeedsModalias | Kind::SonyV2(_) => {
            entry
                .state
                .send_if_modified(|s| os_link(&mut s.link, device.connected, now));
            None
        }
        Kind::SonyV1 { model, profile } => {
            let session = supervisor::SessionKind::SonyV1 { model, profile };
            if entry.refused.is_some() {
                follow_refused(entry, session, device.connected, listing);
                None
            } else if device.connected && !entry.supervised {
                entry.supervised = true;
                Some((
                    id,
                    entry.addr,
                    session,
                    entry.state.clone(),
                    entry.os_connected.subscribe(),
                ))
            } else {
                None
            }
        }
    }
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
