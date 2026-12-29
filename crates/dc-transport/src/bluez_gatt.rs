//! The GATT link of [`LinkProfile::Gatt`](crate::LinkProfile::Gatt) and
//! [`LinkProfile::GattNamed`](crate::LinkProfile::GattNamed) on BlueZ.
//!
//! Some earbuds (Edifier's) put their control channel on a second, LE address next to the classic
//! one that carries audio. That address advertises manufacturer data that names the classic
//! address, each maker in its own way, and only an address that does so is used
//! ([`AddressClaim`]). The steps, each with a deadline:
//!
//! 1. The classic device must be paired and connected.
//! 2. An LE device BlueZ already knows (and still hears, or is connected to) that claims the
//!    address is used. Otherwise, when the caller allows it, an LE scan runs until one shows up,
//!    at most [`SCAN_LIMIT`]. When it does not allow a scan, the LE address the last open used is
//!    connected once without being heard ([`LastPeers`]). Without either the answer is
//!    `ServiceNotFound`.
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

use std::collections::BTreeMap;
use std::pin::Pin;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use bluer::gatt::WriteOp;
use bluer::gatt::remote::{Characteristic, CharacteristicWriteRequest};
use bluer::{Adapter, AdapterEvent, Address, Device, DiscoveryFilter, DiscoveryTransport, Uuid};
use dc_protocol::address::AddressClaim;
use dc_protocol::model::Uuid128;
use futures_util::stream::StreamExt;
use tokio::sync::mpsc;
use tokio::time::{Instant, timeout_at};

use crate::bluez::{Stage, map_bluer_error};
use crate::redact::sanitize;
use crate::{BtAddr, Link, TransportError, named_after};

/// How long the LE scan for the second address may run.
pub(crate) const SCAN_LIMIT: Duration = Duration::from_secs(30);
/// How long connecting to the second address and resolving its services may take.
pub(crate) const CONNECT_LIMIT: Duration = Duration::from_secs(15);
/// Capacity of each `Link` channel.
const LINK_CAPACITY: usize = 64;

/// How the second address is told from others, and how it is written to.
#[derive(Clone)]
pub(crate) enum Peer {
    /// Its manufacturer data names the classic address in this way; written without response.
    Claims(AddressClaim),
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
    pub(crate) service: Option<Uuid128>,
    pub(crate) notify: Uuid128,
    pub(crate) write: Uuid128,
    pub(crate) discover: bool,
}

/// The LE address each classic device was last connected on, for one direct connect to it.
///
/// `BlueZ` forgets the signal strength of every address it found when discovery stops, and sets it
/// for none while no discovery runs (derived-doc: bluez `fc302ab` src/adapter.c
/// `discovery_cleanup`, `btd_adapter_device_found`). So after a link dropped, or a first connect
/// failed, its address is not [`in_reach`] although the device is there. An open that may discover
/// forgets the address: it starts a new search.
#[derive(Default)]
pub(crate) struct LastPeers(Mutex<BTreeMap<[u8; 6], Address>>);

impl LastPeers {
    fn map(&self) -> MutexGuard<'_, BTreeMap<[u8; 6], Address>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn used(&self, classic: BtAddr, peer: Address) {
        self.map().insert(classic.0, peer);
    }

    /// The address, which is not given out again until it is [`Self::used`] again.
    fn take(&self, classic: BtAddr) -> Option<Address> {
        self.map().remove(&classic.0)
    }

    fn forget(&self, classic: BtAddr) {
        self.map().remove(&classic.0);
    }
}

fn os(e: &bluer::Error) -> TransportError {
    TransportError::Os(sanitize(&e.to_string()))
}

/// Opens the link. `adapter` is powered, and the classic device is paired and connected.
pub(crate) async fn open(
    adapter: Adapter,
    target: GattTarget,
    last: &LastPeers,
    runtime: &tokio::runtime::Handle,
) -> Result<Link, TransportError> {
    if target.discover {
        last.forget(target.classic);
    }
    let found = match known_peer(&adapter, &target).await? {
        None if target.discover => Some(scan_for_peer(&adapter, &target).await?),
        found => found,
    };
    let peer = if let Some(peer) = found {
        last.used(target.classic, peer.address());
        peer
    } else {
        last_peer(&adapter, target.classic, last).await?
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
    last.used(target.classic, peer.address());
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

/// What BlueZ knows of an LE device at one moment.
#[derive(Debug, Clone, Copy)]
struct Seen<'a> {
    address: BtAddr,
    /// The manufacturer data, by company.
    data: &'a [(u16, &'a [u8])],
    /// The signal strength; `None` when BlueZ does not hear the device.
    rssi: Option<i16>,
    connected: bool,
}

/// Whether to connect to `seen` as the second address of `classic`: it is another address, it claims
/// the classic one, and BlueZ hears or holds it. BlueZ remembers a device it stopped hearing, without
/// an RSSI, and connecting to that waits for the whole timeout.
fn is_peer(seen: Seen<'_>, claim: AddressClaim, classic: BtAddr) -> bool {
    let named = |(company, data): &(u16, &[u8])| claim.names(*company, data, classic.0);
    seen.address != classic && seen.data.iter().any(named) && in_reach(seen)
}

/// [`is_peer`] for a second address that is only named after the classic device: `named` says
/// whether it is.
fn is_named_peer(seen: Seen<'_>, named: bool, classic: BtAddr) -> bool {
    seen.address != classic && named && in_reach(seen)
}

/// Whether BlueZ hears the device now or holds a link to it.
fn in_reach(seen: Seen<'_>) -> bool {
    seen.rssi.is_some() || seen.connected
}

/// Whether what BlueZ says about `device` now makes it the peer. A property it cannot read counts as
/// missing.
async fn usable(device: &Device, target: &GattTarget) -> bool {
    let seen = Seen {
        address: BtAddr(device.address().0),
        data: &[],
        rssi: device.rssi().await.ok().flatten(),
        connected: device.is_connected().await.unwrap_or(false),
    };
    match &target.peer {
        Peer::Claims(claim) => {
            let data = device.manufacturer_data().await.ok().flatten();
            let data: Vec<_> = data
                .iter()
                .flatten()
                .map(|(company, data)| (*company, data.as_slice()))
                .collect();
            is_peer(
                Seen {
                    data: &data,
                    ..seen
                },
                *claim,
                target.classic,
            )
        }
        Peer::Named { classic, suffix } => {
            let name = device.name().await.ok().flatten();
            let named = name.is_some_and(|name| named_after(&name, classic, suffix));
            is_named_peer(seen, named, target.classic)
        }
    }
}

/// The device the last open used, once, if BlueZ still has it: it removes an unpaired one some time
/// after its link ended.
async fn last_peer(
    adapter: &Adapter,
    classic: BtAddr,
    last: &LastPeers,
) -> Result<Device, TransportError> {
    let address = last.take(classic).ok_or(TransportError::ServiceNotFound)?;
    let known = adapter
        .device_addresses()
        .await
        .map_err(|e| map_bluer_error(&e, Stage::Adapter))?;
    if !known.contains(&address) {
        return Err(TransportError::ServiceNotFound);
    }
    adapter
        .device(address)
        .map_err(|e| map_bluer_error(&e, Stage::Adapter))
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
        if usable(&device, target).await {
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
            if usable(&device, target).await {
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
        if let Some(only) = target.service
            && !service.uuid().await.is_ok_and(|uuid| same(uuid, only))
        {
            continue;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    const CLASSIC: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);
    const LE: BtAddr = BtAddr([2, 0, 0, 0, 0, 2]);
    /// Manufacturer data that starts with the classic address (`claims_address`; BudsLink
    /// `socketByGatt.js` `_isCandidate` :183-212, c7d169b). The rest is ours.
    const CLAIM: &[u8] = &[2, 0, 0, 0, 0, 1, 0x64];
    const EDIFIER: AddressClaim = AddressClaim::Starts(0x07E0);

    fn seen(rssi: Option<i16>, connected: bool) -> Seen<'static> {
        Seen {
            address: LE,
            data: &[(0x07E0, CLAIM)],
            rssi,
            connected,
        }
    }

    // An Edifier X5 Pro's second address, kept by BlueZ from an earlier link and no longer heard, was
    // connected to and used up the attempt (BudsLink pull request 76, read 2026-12-21).
    #[test]
    fn a_remembered_address_that_is_not_heard_is_not_used() {
        assert!(!is_peer(seen(None, false), EDIFIER, CLASSIC));
    }

    #[test]
    fn an_address_that_is_heard_or_connected_is_used() {
        assert!(is_peer(seen(Some(-60), false), EDIFIER, CLASSIC));
        // A connected device stops advertising, so it has no RSSI.
        assert!(is_peer(seen(None, true), EDIFIER, CLASSIC));
        assert!(is_peer(seen(Some(-60), true), EDIFIER, CLASSIC));
    }

    #[test]
    fn only_an_address_that_claims_the_classic_one_is_used() {
        let heard = seen(Some(-60), true);
        assert!(!is_peer(Seen { data: &[], ..heard }, EDIFIER, CLASSIC));
        let other = Seen {
            data: &[(0x07E0, &[2, 0, 0, 0, 0, 9, 0x64])],
            ..heard
        };
        assert!(!is_peer(other, EDIFIER, CLASSIC));
        let itself = Seen {
            address: CLASSIC,
            ..heard
        };
        assert!(!is_peer(itself, EDIFIER, CLASSIC));
    }

    // The manufacturer data may hold several companies' parts: any one that names the paired address counts, each in its
    // maker's way (`dc_protocol::address` has the layouts).
    #[test]
    fn an_address_is_claimed_in_the_makers_own_way() {
        let tozo: &[u8] = &[0, 0, 0, 1, 0xB3, b'W', b'R', 0x0E];
        let heard = Seen {
            data: &[(0x004C, CLAIM), (0x0002, tozo)],
            ..seen(Some(-60), false)
        };
        assert!(is_peer(heard, AddressClaim::Tozo, CLASSIC));
        assert!(!is_peer(heard, AddressClaim::Qcy, CLASSIC));
        assert!(!is_peer(heard, EDIFIER, CLASSIC));
    }

    // Owner ruling on #156 (one discovery per connection) and the coordinator's decision of
    // 2026-12-22 (one direct connect to the address last used). `BlueZ` forgets the signal
    // strength of every address when discovery stops (bluez `fc302ab` src/adapter.c
    // `discovery_cleanup`), so without this a second open never finds its peer.
    #[test]
    fn the_address_last_used_is_given_out_once_until_a_link_uses_it_again() {
        let last = LastPeers::default();
        let le = Address(LE.0);
        assert_eq!(last.take(CLASSIC), None);
        last.used(CLASSIC, le);
        assert_eq!(last.take(LE), None, "another device's");
        assert_eq!(last.take(CLASSIC), Some(le));
        assert_eq!(last.take(CLASSIC), None);
        // An open that may discover starts a new search: nothing from before it counts.
        last.used(CLASSIC, le);
        last.forget(CLASSIC);
        assert_eq!(last.take(CLASSIC), None);
    }

    // The rules above hold for an address known by its name too: another address, and one BlueZ
    // hears or holds now.
    #[test]
    fn a_peer_known_by_its_name_is_another_address_in_reach() {
        for (rssi, connected, peer) in [
            (Some(-60), false, true),
            (None, true, true),
            (None, false, false),
        ] {
            assert_eq!(is_named_peer(seen(rssi, connected), true, CLASSIC), peer);
            assert!(!is_named_peer(seen(rssi, connected), false, CLASSIC));
            assert!(!is_named_peer(seen(rssi, connected), true, LE));
        }
    }
}
