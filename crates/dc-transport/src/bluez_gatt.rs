//! The GATT link of [`LinkProfile::Gatt`](crate::LinkProfile::Gatt) and
//! [`LinkProfile::GattNamed`](crate::LinkProfile::GattNamed) on BlueZ.
//!
//! Some earbuds (Edifier's) put their control channel on a second, LE address next to the classic
//! one that carries audio. That address advertises manufacturer data that starts with the classic
//! address, and only an address that does so is used ([`claims_address`]). The steps, each with a
//! deadline:
//!
//! 1. The classic device must be paired and connected.
//! 2. An LE device BlueZ already knows (and still hears, or is connected to) that claims the
//!    address is used. Otherwise, when the caller allows it, an LE scan runs until one shows up,
//!    at most [`SCAN_LIMIT`]; without one the answer is `ServiceNotFound`.
//! 3. The LE address is connected and its services resolved ([`CONNECT_LIMIT`]).
//! 4. Notifications start on the notify characteristic; every chunk to send is written to the
//!    write characteristic without response.
//!
//! JBL's second address advertises no classic address; it is named after the classic device, so for
//! `GattNamed` the name decides ([`named_after`]) and the session checks the address the device
//! reports. Its writes wait for the device's response.
//!
//! When the link ends the LE address is disconnected; the classic device is never touched.
//!
//! derived-upstream: the steps follow BudsLink `socketByGatt.js` (`_isCandidate` :183-212,
//! `_findPeer` :261-283, `_connectPeer` :317-349, `_startNotify`, `sendMessage` with type
//! `command`), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. Its fallback (a shared address
//! tail, a name prefix) is not taken. The code is ours.

use std::pin::Pin;
use std::time::Duration;

use bluer::gatt::WriteOp;
use bluer::gatt::remote::{Characteristic, CharacteristicWriteRequest};
use bluer::{Adapter, AdapterEvent, Device, DiscoveryFilter, DiscoveryTransport, Uuid};
use dc_protocol::model::Uuid128;
use futures_util::stream::StreamExt;
use tokio::sync::mpsc;
use tokio::time::{Instant, timeout_at};

use crate::bluez::{Stage, map_bluer_error};
use crate::redact::sanitize;
use crate::{BtAddr, Link, TransportError, claims_address, named_after};

/// How long the LE scan for the second address may run.
pub(crate) const SCAN_LIMIT: Duration = Duration::from_secs(30);
/// How long connecting to the second address and resolving its services may take.
pub(crate) const CONNECT_LIMIT: Duration = Duration::from_secs(15);
/// Capacity of each `Link` channel.
const LINK_CAPACITY: usize = 64;

/// How the second address is told from others, and how it is written to.
#[derive(Clone)]
pub(crate) enum Peer {
    /// Its manufacturer data for this company starts with the classic address; written without
    /// response.
    Claims(u16),
    /// It is named after the classic device, called `classic`, with `suffix`; written with
    /// response.
    Named {
        classic: String,
        suffix: &'static str,
    },
}

/// The device's name is left out (rule D7).
impl std::fmt::Debug for Peer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Claims(_) => "Claims",
            Self::Named { .. } => "Named",
        })
    }
}

/// What the link needs from [`LinkProfile::Gatt`](crate::LinkProfile::Gatt).
#[derive(Debug, Clone)]
pub(crate) struct GattTarget {
    pub(crate) classic: BtAddr,
    pub(crate) peer: Peer,
    pub(crate) notify: Uuid128,
    pub(crate) write: Uuid128,
    pub(crate) discover: bool,
}

fn os(e: &bluer::Error) -> TransportError {
    TransportError::Os(sanitize(&e.to_string()))
}

/// Opens the link. `adapter` is powered, and the classic device is paired and connected.
pub(crate) async fn open(
    adapter: Adapter,
    target: GattTarget,
    runtime: &tokio::runtime::Handle,
) -> Result<Link, TransportError> {
    let peer = match known_peer(&adapter, &target).await? {
        Some(peer) => peer,
        None if target.discover => scan_for_peer(&adapter, &target).await?,
        None => return Err(TransportError::ServiceNotFound),
    };
    let deadline = Instant::now()
        .checked_add(CONNECT_LIMIT)
        .unwrap_or_else(Instant::now);
    let ready = async {
        if !peer.is_connected().await.map_err(|e| os(&e))? {
            peer.connect()
                .await
                .map_err(|e| map_bluer_error(&e, Stage::Device))?;
        }
        characteristics(&peer, &target).await
    };
    let (notify, write) = match timeout_at(deadline, ready).await {
        Ok(Ok(found)) => found,
        Ok(Err(e)) => {
            let _ = peer.disconnect().await;
            return Err(e);
        }
        Err(_) => {
            let _ = peer.disconnect().await;
            return Err(TransportError::Timeout);
        }
    };
    let notifications = match notify.notify().await {
        Ok(stream) => stream,
        Err(e) => {
            let _ = peer.disconnect().await;
            return Err(os(&e));
        }
    };
    let op_type = match target.peer {
        Peer::Claims(_) => WriteOp::Command,
        Peer::Named { .. } => WriteOp::Request,
    };
    let (to_host, rx) = mpsc::channel(LINK_CAPACITY);
    let (tx, from_host) = mpsc::channel(LINK_CAPACITY);
    runtime.spawn(supervise(
        peer,
        Box::pin(notifications),
        (write, op_type),
        from_host,
        to_host,
    ));
    Ok(Link { rx, tx })
}

/// Whether BlueZ still hears or holds `device`: a known LE device it stopped hearing has no RSSI,
/// and connecting to it waits for the whole timeout.
async fn reachable(device: &Device) -> bool {
    let heard = device.rssi().await.ok().flatten().is_some();
    heard || device.is_connected().await.unwrap_or(false)
}

/// Whether `device` is the classic device's second address.
async fn claims(device: &Device, target: &GattTarget) -> bool {
    if device.address().0 == target.classic.0 {
        return false;
    }
    match &target.peer {
        Peer::Claims(manufacturer) => {
            let data = device.manufacturer_data().await.ok().flatten();
            data.as_ref()
                .and_then(|m| m.get(manufacturer))
                .is_some_and(|d| claims_address(d, target.classic))
        }
        Peer::Named { classic, suffix } => {
            let name = device.name().await.ok().flatten();
            name.is_some_and(|name| named_after(&name, classic, suffix))
        }
    }
}

/// A device BlueZ already knows that claims the address and is reachable.
async fn known_peer(
    adapter: &Adapter,
    target: &GattTarget,
) -> Result<Option<Device>, TransportError> {
    let addresses = adapter
        .device_addresses()
        .await
        .map_err(|e| map_bluer_error(&e, Stage::Adapter))?;
    for address in addresses {
        let Ok(device) = adapter.device(address) else {
            continue;
        };
        if claims(&device, target).await && reachable(&device).await {
            return Ok(Some(device));
        }
    }
    Ok(None)
}

/// Scans LE until a device that claims the address shows up, by [`SCAN_LIMIT`]; `ServiceNotFound`
/// if none did. The scan stops when the stream is dropped.
async fn scan_for_peer(adapter: &Adapter, target: &GattTarget) -> Result<Device, TransportError> {
    let deadline = Instant::now()
        .checked_add(SCAN_LIMIT)
        .unwrap_or_else(Instant::now);
    let scan = async {
        adapter
            .set_discovery_filter(DiscoveryFilter {
                transport: DiscoveryTransport::Le,
                ..DiscoveryFilter::default()
            })
            .await
            .map_err(|e| map_bluer_error(&e, Stage::Adapter))?;
        let mut events = adapter
            .discover_devices_with_changes()
            .await
            .map_err(|e| map_bluer_error(&e, Stage::Adapter))?;
        while let Some(event) = events.next().await {
            let AdapterEvent::DeviceAdded(address) = event else {
                continue;
            };
            let Ok(device) = adapter.device(address) else {
                continue;
            };
            // The stream starts with every device BlueZ knows, heard or not: an address left from
            // an earlier link blocked an X5 Pro's connect (BudsLink pull request 76). Being heard
            // is a property change, which reports the device again.
            if claims(&device, target).await && reachable(&device).await {
                return Ok(device);
            }
        }
        Err(TransportError::ServiceNotFound)
    };
    // A scan that found nothing in time means the device has no such address.
    timeout_at(deadline, scan)
        .await
        .map_err(|_| TransportError::ServiceNotFound)?
}

fn same(uuid: Uuid, ours: Uuid128) -> bool {
    uuid == Uuid::from_bytes(ours.0)
}

/// The notify and write characteristics of the second address.
async fn characteristics(
    peer: &Device,
    target: &GattTarget,
) -> Result<(Characteristic, Characteristic), TransportError> {
    let mut notify = None;
    let mut write = None;
    for service in peer.services().await.map_err(|e| os(&e))? {
        for c in service.characteristics().await.map_err(|e| os(&e))? {
            let Ok(uuid) = c.uuid().await else { continue };
            if notify.is_none() && same(uuid, target.notify) {
                notify = Some(c);
            } else if write.is_none() && same(uuid, target.write) {
                write = Some(c);
            }
        }
    }
    match (notify, write) {
        (Some(n), Some(w)) => Ok((n, w)),
        (None, _) | (_, None) => Err(TransportError::ServiceNotFound),
    }
}

/// Runs the link until either side ends, then disconnects the second address.
async fn supervise(
    peer: Device,
    mut notifications: Pin<Box<dyn futures_util::Stream<Item = Vec<u8>> + Send>>,
    (write, op_type): (Characteristic, WriteOp),
    mut from_host: mpsc::Receiver<Vec<u8>>,
    to_host: mpsc::Sender<Vec<u8>>,
) {
    let request = CharacteristicWriteRequest {
        op_type,
        ..CharacteristicWriteRequest::default()
    };
    loop {
        tokio::select! {
            () = to_host.closed() => break,
            value = notifications.next() => {
                let Some(value) = value else { break };
                if to_host.send(value).await.is_err() {
                    break;
                }
            }
            chunk = from_host.recv() => {
                let Some(chunk) = chunk else { break };
                if write.write_ext(&chunk, &request).await.is_err() {
                    break;
                }
            }
        }
    }
    let _ = peer.disconnect().await;
}
