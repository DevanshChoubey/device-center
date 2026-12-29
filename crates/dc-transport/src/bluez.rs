// Ported from BudsLink (https://github.com/maniacx/BudsLink), profileManager.js and
// socketByProfile.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Linux backend: BlueZ over D-Bus (`bluer`), classic RFCOMM through a registered `Profile1`.
//!
//! Behaviour (derived-upstream: `profileManager.js` `_registerProfile` and `acquireFd`,
//! `socketByProfile.js` `startSocket`):
//! - `paired_devices` reads every adapter that is switched on and returns the paired devices,
//!   sorted by address, with their UUIDs sorted (`adapters`).
//! - `open` checks the device is paired and connected, registers a client `Profile1` for the
//!   service UUID (one for all devices that use it, `profiles`), calls `ConnectProfile`, again
//!   while BlueZ is busy connecting the device, and accepts the matching `NewConnection`, all
//!   within 10 s (no reply: `Timeout`; `ConnectProfile` succeeded but the connection went to
//!   another registration: `ProfileBusy`). Requests nobody waits for are rejected. A reader task sends
//!   chunks of up to 1024 bytes to `Link::rx` (capacity 64), a writer task writes chunks from
//!   `Link::tx`, and a supervisor holding the profile registration rejects any further
//!   connection requests. The link closes when the device closes the stream, an I/O error
//!   occurs, or either half of the `Link` is dropped; the profile stays registered until then.
//! - `events` returns a fresh bounded subscriber (capacity 16) fed by a task that follows every
//!   adapter's devices and reports connection and identity changes of paired devices.
//!   A full queue drops events rather than blocking. The task ends when the receiver is dropped.
//!   It also reports the adapter itself (`TransportEvent::Adapter`: appeared, powered on or off,
//!   removed) and, while there is no adapter, polls for one (`bluez_adapter`), so the stream
//!   stays open for an app started before the controller is ready.
//! - Error messages never contain a device address (see [`crate::redact::sanitize`]).
//!
//! Deviations from upstream: the profile is registered while a link uses it, with `AutoConnect` off (so
//! BlueZ never hands us a connection we did not ask for) and `ConnectProfile` is tried again only
//! after BlueZ answered that it is busy;
//! upstream registers once with `AutoConnect` on and retries on a 700 ms timer.

use std::collections::BTreeMap;
use std::pin::Pin;
use std::time::Duration;

use std::sync::Arc;

use bluer::l2cap::SocketAddr as L2capAddr;
use bluer::{
    Adapter, AdapterEvent, Address, AddressType, Device, DeviceEvent, DeviceProperty, ErrorKind,
    InternalErrorKind, Session, Uuid,
};
use dc_core::steps::{LinkNotes, LinkStep, Permission, RadioHealth, RecordFrom};
use dc_protocol::model::{GFPS_UUID, Uuid128};
use futures_util::stream::{FuturesUnordered, SelectAll, StreamExt};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Instant, timeout_at};

use crate::bluez_adapter::{keep_watching, power_event};
use crate::modalias::modalias_from_pnp;
use crate::radio::{ADAPTER_POLL, PairError, PairSession, ScanSession};
use crate::redact::sanitize;
use crate::{
    BoxFuture, BtAddr, Link, LinkProfile, Listing, PairedDevice, Transport, TransportError,
    TransportEvent, Unread, bluez_gatt, bluez_pair, bluez_scan,
};
use link::{connect_and_accept, supervise, supervise_packets};
use profiles::{Profiles, Registration};
use service::{Follower, Service, Word};

/// Overall limit for `open`: register, connect and accept.
const OPEN_TIMEOUT: Duration = Duration::from_secs(10);
/// After `ConnectProfile` succeeds, how long to wait for our `NewConnection` before concluding
/// another registration took it.
const CONNECT_GRACE: Duration = Duration::from_secs(1);
/// Largest chunk read from the RFCOMM stream at once.
const READ_CHUNK: usize = 1024;
/// Largest L2CAP packet read at once; a longer packet is cut short by the kernel, so this is the
/// most an L2CAP channel can carry (65535).
const PACKET_MAX: usize = 65_535;
/// Capacity of each `Link` channel.
const LINK_CAPACITY: usize = 64;
/// Capacity of each `events()` subscriber.
const EVENT_CAPACITY: usize = 16;
/// The D-Bus error name bluer has no `ErrorKind` for.
const NOT_CONNECTED: &str = "org.bluez.Error.NotConnected";
/// What newer BlueZ answers when the device has no such service.
const PROFILE_UNAVAILABLE: &str = "org.bluez.Error.BREDR.ProfileUnavailable";

/// Where in the BlueZ flow an error came from; the same BlueZ error means different things at
/// different calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    /// Finding or querying the adapter.
    Adapter,
    /// Finding, querying, connecting or disconnecting a device.
    Device,
    /// `ProfileManager1.RegisterProfile`.
    Register,
    /// `Device1.ConnectProfile` and accepting the connection.
    Connect,
}

/// The BlueZ `Modalias` form, `{source}:v{vendor}p{product}d{device}` in upper-case hex.
///
/// `bluetooth` and `usb` go through [`modalias_from_pnp`], the form shared with the other
/// backends; any other source, or a value over 0xFFFF, keeps this plain formatting.
pub(crate) fn modalias_string(source: &str, vendor: u32, product: u32, device: u32) -> String {
    let id = match source {
        "bluetooth" => Some(1u16),
        "usb" => Some(2u16),
        _ => None,
    };
    if let (Some(id), Ok(v), Ok(p), Ok(d)) = (
        id,
        u16::try_from(vendor),
        u16::try_from(product),
        u16::try_from(device),
    ) && let Some(text) = modalias_from_pnp(id, v, p, d)
    {
        return text;
    }
    format!("{source}:v{vendor:04X}p{product:04X}d{device:04X}")
}

/// Whether `kind` at `stage` means another connection holds the profile.
///
/// - Register: `NotPermitted`/`AlreadyExists` are what BlueZ answers when the UUID is already
///   registered (upstream treats both as "held by another app").
/// - Connect: `InProgress` (a connect for this service is under way), `AlreadyConnected` (the
///   service is already connected; our profile was registered by this very `open`, so the
///   connection belongs to another holder or an earlier link that is still open, which must be
///   dropped first either way), `NotAvailable` (no free service for the UUID), and a message
///   containing "busy" (BlueZ's `br-connection-busy`).
fn is_busy(kind: &ErrorKind, message: &str, stage: Stage) -> bool {
    match stage {
        Stage::Register => matches!(kind, ErrorKind::NotPermitted | ErrorKind::AlreadyExists),
        Stage::Connect => {
            message.to_ascii_lowercase().contains("busy")
                || matches!(
                    kind,
                    ErrorKind::InProgress | ErrorKind::AlreadyConnected | ErrorKind::NotAvailable
                )
        }
        Stage::Adapter | Stage::Device => false,
    }
}

/// Whether a failed connect was refused by the device: the socket ended with `ECONNREFUSED`.
///
/// derived-doc: BlueZ answers `Failed` with "br-connection-refused" (bluez `fc302ab` src/error.c
/// `btd_error_bredr_str`) or, in older versions, `strerror` (bluez 5.55 src/device.c
/// `device_profile_connected`). Linux gives that code when the device answers an RFCOMM connect
/// with DM or DISC (net/bluetooth/rfcomm/core.c `rfcomm_recv_dm`, `rfcomm_recv_disc`) or an L2CAP
/// connect with a result other than success or pending (`l2cap_core.c` `l2cap_connect_create_rsp`).
/// It gives the same code when authentication with the device fails, which nothing here can tell
/// apart.
fn is_refused(kind: &ErrorKind, message: &str) -> bool {
    *kind == ErrorKind::Failed && matches!(message, "br-connection-refused" | "Connection refused")
}

/// Maps a bluer error at `stage` to a [`TransportError`]. Anything without a typed meaning
/// becomes [`TransportError::Os`] with every address masked.
pub(crate) fn map_bluer_error(e: &bluer::Error, stage: Stage) -> TransportError {
    if is_busy(&e.kind, &e.message, stage) {
        return TransportError::ProfileBusy;
    }
    if stage == Stage::Connect && is_refused(&e.kind, &e.message) {
        return TransportError::ConnectionRefused;
    }
    if matches!(e.kind, ErrorKind::NotFound | ErrorKind::DoesNotExist) {
        match stage {
            Stage::Adapter => return TransportError::AdapterMissing,
            Stage::Device => return TransportError::NotPaired,
            Stage::Register | Stage::Connect => {}
        }
    }
    typed_kind(&e.kind).unwrap_or_else(|| TransportError::Os(sanitize(&e.to_string())))
}

/// Kinds with one meaning at every stage.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "bluer::ErrorKind is a foreign #[non_exhaustive] enum"
)]
fn typed_kind(kind: &ErrorKind) -> Option<TransportError> {
    match kind {
        ErrorKind::Internal(InternalErrorKind::DBus(name))
            if bluez_scan::NOT_RUNNING.contains(&name.as_str()) =>
        {
            Some(TransportError::ServiceGone)
        }
        // BlueZ src/device.c `device_connect_profiles` answers NotReady when the adapter is not
        // powered (ERR_BREDR_CONN_ADAPTER_NOT_POWERED).
        ErrorKind::NotReady => Some(TransportError::AdapterOff),
        ErrorKind::Internal(InternalErrorKind::DBus(name)) if name == NOT_CONNECTED => {
            Some(TransportError::NotConnected)
        }
        ErrorKind::Internal(InternalErrorKind::DBus(name)) if name == PROFILE_UNAVAILABLE => {
            Some(TransportError::ServiceNotFound)
        }
        _ => None,
    }
}

/// What a device event means for `events()` subscribers, updating the paired-state map.
///
/// Only devices in `paired` with `true` produce events: connection changes, and changes of
/// name, alias, UUIDs or modalias. A change of the paired state itself is reported as
/// [`TransportEvent::Changed`].
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "bluer::DeviceProperty is a foreign #[non_exhaustive] enum"
)]
fn device_event(
    paired: &mut BTreeMap<Address, bool>,
    address: Address,
    event: &DeviceEvent,
) -> Option<TransportEvent> {
    let DeviceEvent::PropertyChanged(property) = event;
    let was_paired = paired.get_mut(&address)?;
    let addr = BtAddr(address.0);
    match property {
        DeviceProperty::Paired(now) => {
            let changed = *was_paired != *now;
            *was_paired = *now;
            changed.then_some(TransportEvent::Changed(addr))
        }
        DeviceProperty::Connected(true) if *was_paired => Some(TransportEvent::Connected(addr)),
        DeviceProperty::Connected(false) if *was_paired => Some(TransportEvent::Disconnected(addr)),
        DeviceProperty::Name(_)
        | DeviceProperty::Alias(_)
        | DeviceProperty::Uuids(_)
        | DeviceProperty::Modalias(_)
        | DeviceProperty::ServicesResolved(true)
            if *was_paired =>
        {
            Some(TransportEvent::Changed(addr))
        }
        _ => None,
    }
}

/// How far `ConnectProfile` got when `open` stopped waiting without a stream of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConnectState {
    /// No reply yet.
    Pending,
    /// BlueZ reported the profile connected.
    Succeeded,
}

/// The error when `open` gives up waiting for its `NewConnection`.
///
/// BlueZ answers `ConnectProfile` only after the profile that received `NewConnection` has
/// answered it (`profile.c` `new_conn_reply`), and bluer answers it only after we accept. So a
/// successful `ConnectProfile` with no request of ours means another registration took the
/// connection: [`TransportError::ProfileBusy`]. Without even a reply it is a plain timeout.
fn no_stream_error(state: ConnectState) -> TransportError {
    match state {
        ConnectState::Pending => TransportError::Timeout,
        ConnectState::Succeeded => TransportError::ProfileBusy,
    }
}

type DeviceStream = Pin<Box<dyn futures_util::Stream<Item = (Address, DeviceEvent)> + Send>>;

/// The devices `events()` follows: whether each is paired, and its event stream, which ends when
/// its stop sender is dropped.
#[derive(Default)]
struct Followed {
    paired: BTreeMap<Address, bool>,
    stops: BTreeMap<Address, oneshot::Sender<()>>,
    streams: SelectAll<DeviceStream>,
}

impl Followed {
    /// Starts following `address` with its device event stream.
    fn track<S>(&mut self, address: Address, is_paired: bool, events: S)
    where
        S: futures_util::Stream<Item = DeviceEvent> + Send + 'static,
    {
        let (stop, stopped) = oneshot::channel();
        self.paired.insert(address, is_paired);
        self.stops.insert(address, stop);
        self.streams.push(Box::pin(
            events.take_until(stopped).map(move |e| (address, e)),
        ));
    }

    /// Stops following `address` and ends its stream. Returns whether it was paired.
    fn untrack(&mut self, address: Address) -> bool {
        self.stops.remove(&address);
        self.paired.remove(&address) == Some(true)
    }
}

/// The [`Transport`] for Linux, talking to BlueZ over the D-Bus system bus.
///
/// Cheap to clone; clones share the D-Bus session. A scan opens a D-Bus connection of its own
/// (see `bluez_scan`), so that ending it, or clearing an orphaned discovery, can close it.
#[derive(Clone)]
pub struct BluezTransport {
    service: Service,
    runtime: Handle,
    /// Serialises pairings (see `bluez_pair`); shared by clones, since a pairing is per adapter.
    pair_slot: std::sync::Arc<bluez_pair::PairSlot>,
    /// The profiles registered for open links; shared by clones.
    profiles: Arc<Profiles>,
    /// The devices an L2CAP connect is pending to; shared by clones.
    connecting: l2cap::Pending,
    /// The LE address each GATT device was last reached on; shared by clones.
    last_peers: Arc<bluez_gatt::LastPeers>,
}

impl std::fmt::Debug for BluezTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BluezTransport").finish_non_exhaustive()
    }
}

impl BluezTransport {
    /// Connects to BlueZ on the D-Bus system bus. Must be called inside a tokio runtime; the
    /// backend's tasks run on that runtime.
    ///
    /// # Errors
    ///
    /// [`TransportError::Os`] when the system bus cannot be reached.
    pub async fn new() -> Result<Self, TransportError> {
        let session = Session::new()
            .await
            .map_err(|e| map_bluer_error(&e, Stage::Adapter))?;
        Ok(Self {
            service: Service::new(session),
            runtime: Handle::current(),
            pair_slot: std::sync::Arc::default(),
            profiles: Arc::default(),
            connecting: l2cap::Pending::default(),
            last_peers: Arc::default(),
        })
    }

    /// The paired device at `addr`, on the adapter it is connected to, if any.
    async fn paired(&self, address: Address) -> Result<Device, TransportError> {
        let found = adapters::paired_as(&self.service.asked()?, address).await?;
        found.into_iter().next().ok_or(TransportError::NotPaired)
    }

    /// The device, if it is paired and connected.
    async fn connected(&self, address: Address) -> Result<Device, TransportError> {
        let device = self.paired(address).await?;
        let connected = device.is_connected().await;
        if !connected.map_err(|e| map_bluer_error(&e, Stage::Device))? {
            return Err(TransportError::NotConnected);
        }
        Ok(device)
    }

    /// The adapter `device` is on.
    fn adapter_of(&self, device: &Device) -> Result<Adapter, TransportError> {
        self.service
            .session()
            .adapter(device.adapter_name())
            .map_err(|e| map_bluer_error(&e, Stage::Adapter))
    }

    /// Opens an L2CAP channel to `psm` on a device that is paired and connected, so the connect
    /// never pages a device that is away. The device's audio may connect first (`audio`).
    async fn open_l2cap(&self, address: Address, psm: u16) -> Result<Link, TransportError> {
        let device = timeout_at(open_deadline(), self.connected(address))
            .await
            .map_err(|_| TransportError::Timeout)??;
        audio::settled(&device).await;
        // Not from "any" adapter: with two, the kernel takes the first, which need not be the
        // one the device is connected to.
        let from = self
            .adapter_of(&device)?
            .address()
            .await
            .map_err(|e| map_bluer_error(&e, Stage::Adapter))?;
        let from = L2capAddr::new(from, AddressType::BrEdr, 0);
        let target = L2capAddr::new(address, AddressType::BrEdr, psm);
        let connecting = l2cap::connect(&self.runtime, &self.connecting, from, target);
        let packets = timeout_at(open_deadline(), connecting)
            .await
            .map_err(|_| TransportError::Timeout)??;
        let (to_host, rx) = mpsc::channel(LINK_CAPACITY);
        let (tx, from_host) = mpsc::channel(LINK_CAPACITY);
        self.runtime
            .spawn(supervise_packets(Arc::new(packets), from_host, to_host));
        Ok(Link { rx, tx })
    }

    /// The name the paired and connected device at `address` has itself (not one the user gave it here).
    async fn name_of(&self, address: Address) -> Result<String, TransportError> {
        let name = timeout_at(open_deadline(), async {
            let device = self.connected(address).await?;
            device
                .name()
                .await
                .map_err(|e| map_bluer_error(&e, Stage::Device))
        });
        name.await
            .map_err(|_| TransportError::Timeout)??
            .ok_or(TransportError::ServiceNotFound)
    }

    /// Opens a GATT link on the second address of a device that is paired and connected.
    async fn open_gatt(&self, target: bluez_gatt::GattTarget) -> Result<Link, TransportError> {
        let device = timeout_at(open_deadline(), self.connected(Address(target.classic.0)))
            .await
            .map_err(|_| TransportError::Timeout)??;
        let adapter = self.adapter_of(&device)?;
        bluez_gatt::open(adapter, target, &self.last_peers, &self.runtime).await
    }

    /// Checks the device and takes a share of the client profile for `uuid`.
    async fn prepare(
        &self,
        address: Address,
        uuid: Uuid,
        notes: &LinkNotes,
    ) -> Result<(Device, Registration), TransportError> {
        let device = self.connected(address).await?;
        notes.note(LinkStep::DeviceReady);
        let profile = Arc::clone(&self.profiles)
            .acquire(self.service.asked()?, uuid, address)
            .await?;
        Ok((device, profile))
    }
}

/// [`OPEN_TIMEOUT`] from now.
fn open_deadline() -> Instant {
    let now = Instant::now();
    now.checked_add(OPEN_TIMEOUT).unwrap_or(now)
}

/// Follows `address` unless it already is. Returns whether it is paired. A device that cannot
/// be queried is not followed.
async fn follow(adapter: &Adapter, address: Address, followed: &mut Followed) -> bool {
    if let Some(&is_paired) = followed.paired.get(&address) {
        return is_paired;
    }
    let Ok(device) = adapter.device(address) else {
        return false;
    };
    let (Ok(is_paired), Ok(events)) = (device.is_paired().await, device.events().await) else {
        return false;
    };
    followed.track(address, is_paired, events);
    is_paired
}

pub(crate) fn emit(tx: &mpsc::Sender<TransportEvent>, event: TransportEvent) {
    // A full queue drops the event rather than blocking the backend.
    let _ = tx.try_send(event);
}

/// Feeds `tx` until the caller drops the future: the adapters' own changes (clause 1 to 3 of the
/// [`TransportEvent::Adapter`] contract, also while no adapter exists yet) and, for each
/// adapter present, its devices.
async fn watch(session: Session, tx: &mpsc::Sender<TransportEvent>) {
    keep_watching(
        tx,
        || {
            let session = session.clone();
            async move { adapters::preferred(&session).await.ok() }
        },
        ADAPTER_POLL,
        |_| follow_all(&session, tx),
    )
    .await;
}

/// Runs [`watch`] while the Bluetooth service is there, and says so when it is not any more.
async fn watch_service(service: &Service, profiles: &Profiles, tx: &mpsc::Sender<TransportEvent>) {
    loop {
        let Some(mut follower) = Follower::start().await else {
            return watch(service.session(), tx).await;
        };
        loop {
            let word = tokio::select! {
                word = follower.next() => word,
                () = watch(service.session(), tx), if !service.is_gone() => return,
            };
            let was_gone = service.is_gone();
            service.is(word != Word::There);
            // Waited for: this one must not be dropped, or old state stays shown (rule A1).
            let _closed = tx.send(TransportEvent::Adapter).await;
            if !was_gone {
                // The next one does not know what was registered with this one.
                profiles.forget().await;
            }
            if word == Word::NoBus {
                break;
            }
        }
        drop(follower);
        service.connect_again(ADAPTER_POLL).await;
        service.is(false);
    }
}

/// Follows every adapter until one comes or goes. `false` when none could be followed.
async fn follow_all(session: &Session, tx: &mpsc::Sender<TransportEvent>) -> bool {
    // Subscribed before listing, so an adapter that appears between the two is not missed.
    let Ok(changes) = session.events().await else {
        return false;
    };
    let mut changes = Box::pin(changes);
    let Ok(names) = session.adapter_names().await else {
        return false;
    };
    let mut following: FuturesUnordered<_> = names
        .iter()
        .filter_map(|name| session.adapter(name).ok())
        .map(|adapter| follow_adapter(adapter, tx))
        .collect();
    loop {
        tokio::select! {
            _ = changes.next() => return true,
            ended = following.next() => match ended {
                Some(true) => return true,
                // This one could not be followed; the others may be.
                Some(false) => {}
                None => return false,
            },
        }
    }
}

/// Follows one adapter's power and devices until BlueZ stops reporting it. `false` when it could
/// not subscribe at all.
async fn follow_adapter(adapter: Adapter, tx: &mpsc::Sender<TransportEvent>) -> bool {
    let Ok(adapter_events) = adapter.events().await else {
        return false;
    };
    let mut adapter_events = Box::pin(adapter_events);
    let mut followed = Followed::default();
    for address in adapter.device_addresses().await.unwrap_or_default() {
        follow(&adapter, address, &mut followed).await;
    }
    loop {
        tokio::select! {
            event = adapter_events.next() => {
                let Some(event) = event else {
                    return true;
                };
                if let Some(power) = power_event(&event) {
                    emit(tx, power);
                }
                match event {
                    AdapterEvent::DeviceAdded(address) => {
                        let known = followed.paired.contains_key(&address);
                        if follow(&adapter, address, &mut followed).await && !known {
                            emit(tx, TransportEvent::Changed(BtAddr(address.0)));
                        }
                    }
                    AdapterEvent::DeviceRemoved(address) => {
                        if followed.untrack(address) {
                            emit(tx, TransportEvent::Changed(BtAddr(address.0)));
                        }
                    }
                    AdapterEvent::PropertyChanged(_) => {}
                }
            }
            Some((address, event)) = followed.streams.next(), if !followed.streams.is_empty() => {
                if let Some(event) = device_event(&mut followed.paired, address, &event) {
                    emit(tx, event);
                }
            }
        }
    }
}

impl Transport for BluezTransport {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        Box::pin(async move { self.list().await?.complete() })
    }

    fn list(&self) -> BoxFuture<'_, Result<Listing, TransportError>> {
        Box::pin(async move {
            let mut out = BTreeMap::new();
            let mut listing = Listing::default();
            for adapter in adapters::powered(&self.service.asked()?).await? {
                let addresses = adapter
                    .device_addresses()
                    .await
                    .map_err(|e| map_bluer_error(&e, Stage::Adapter))?;
                for address in addresses {
                    let device = adapter
                        .device(address)
                        .map_err(|e| map_bluer_error(&e, Stage::Device))?;
                    match describe(&device, address).await {
                        Ok(Some(found)) => adapters::add(&mut out, found),
                        // Unpaired, or removed between listing and querying.
                        Ok(None) | Err(TransportError::NotPaired) => {}
                        Err(error) => listing.add_unread(Unread {
                            addr: BtAddr(address.0),
                            name: device.name().await.ok().flatten(),
                            connected: device.is_connected().await.unwrap_or(false),
                            error,
                        })?,
                    }
                }
            }
            // Read on another adapter.
            listing.unread.retain(|d| !out.contains_key(&d.addr.0));
            listing.devices = out.into_values().collect();
            Ok(listing)
        })
    }

    fn open(
        &self,
        addr: BtAddr,
        profile: LinkProfile,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        self.open_noted(addr, profile, LinkNotes::none())
    }

    fn health(&self) -> BoxFuture<'_, RadioHealth> {
        Box::pin(async move {
            let on = match self.service.asked() {
                Ok(session) => adapters::powered(&session).await.map(|_| ()),
                Err(gone) => Err(gone),
            };
            RadioHealth {
                // BlueZ asks nobody.
                permission: Permission::NotNeeded,
                radio: crate::health_of(&on).radio,
            }
        })
    }

    fn open_noted(
        &self,
        addr: BtAddr,
        profile: LinkProfile,
        notes: LinkNotes,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        Box::pin(async move {
            let service = match profile {
                LinkProfile::Rfcomm { service } => service,
                LinkProfile::L2cap { psm } => return self.open_l2cap(Address(addr.0), psm).await,
                LinkProfile::Gatt {
                    claim,
                    service,
                    notify,
                    write,
                    asides,
                    discover,
                } => {
                    let target = bluez_gatt::GattTarget {
                        classic: addr,
                        peer: bluez_gatt::Peer::Claims(claim),
                        service,
                        notify,
                        write,
                        asides,
                        discover,
                    };
                    return self.open_gatt(target).await;
                }
                LinkProfile::GattNamed {
                    suffix,
                    notify,
                    write,
                    discover,
                } => {
                    let target = bluez_gatt::GattTarget {
                        classic: addr,
                        peer: bluez_gatt::Peer::Named {
                            classic: self.name_of(Address(addr.0)).await?,
                            suffix,
                        },
                        service: None,
                        notify,
                        write,
                        asides: &[],
                        discover,
                    };
                    return self.open_gatt(target).await;
                }
            };
            let deadline = open_deadline();
            let uuid = Uuid::from_bytes(service.0);
            let (device, handle) =
                timeout_at(deadline, self.prepare(Address(addr.0), uuid, &notes))
                    .await
                    .map_err(|_| TransportError::Timeout)??;
            notes.note(LinkStep::Opening);
            let opened = connect_and_accept(&device, handle, uuid, deadline, &notes).await;
            let (stream, handle) = match opened {
                Err(TransportError::ProfileBusy)
                    if service == GFPS_UUID && held::by_bluez(&device).await =>
                {
                    return Err(TransportError::HeldBySystem);
                }
                opened => opened?,
            };
            // BlueZ looks the service up on its own; the open channel tells its number.
            notes.note(LinkStep::ServiceFound {
                channel: stream.peer_addr().ok().map(|a| a.channel),
                from: RecordFrom::NotSaid,
            });
            notes.note(LinkStep::Opened);
            let (to_host, rx) = mpsc::channel(LINK_CAPACITY);
            let (tx, from_host) = mpsc::channel(LINK_CAPACITY);
            self.runtime
                .spawn(supervise(stream, handle, from_host, to_host, notes));
            Ok(Link { rx, tx })
        })
    }

    fn forget(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move {
            let address = Address(addr.0);
            let found = adapters::paired_as(&self.service.asked()?, address).await?;
            if found.is_empty() {
                return Err(TransportError::NotPaired);
            }
            // BlueZ `Adapter1.RemoveDevice` removes the pairing and disconnects the device
            // (bluer 0.17.4 src/adapter.rs `remove_device`); it answers `DoesNotExist` for an
            // unknown device, which `Stage::Device` maps to `NotPaired`.
            for device in found {
                self.adapter_of(&device)?
                    .remove_device(address)
                    .await
                    .map_err(|e| map_bluer_error(&e, Stage::Device))?;
            }
            Ok(())
        })
    }

    fn connect(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move {
            let device = self.paired(Address(addr.0)).await?;
            device
                .connect()
                .await
                .map_err(|e| map_bluer_error(&e, Stage::Device))
        })
    }

    fn disconnect(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move {
            // Also cancels a `Connect` BlueZ has not answered yet (bluer 0.17.4 src/device.rs
            // `disconnect`).
            let device = self.paired(Address(addr.0)).await?;
            device
                .disconnect()
                .await
                .map_err(|e| map_bluer_error(&e, Stage::Device))
        })
    }

    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        let (tx, rx) = mpsc::channel(EVENT_CAPACITY);
        let (service, profiles) = (self.service.clone(), Arc::clone(&self.profiles));
        self.runtime.spawn(async move {
            tokio::select! {
                () = tx.closed() => {}
                () = watch_service(&service, &profiles, &tx) => {}
            }
        });
        rx
    }

    fn scan(&self) -> BoxFuture<'_, ScanSession> {
        bluez_scan::scan(&self.runtime)
    }

    fn pair(&self, addr: BtAddr) -> BoxFuture<'_, Result<PairSession, PairError>> {
        let session = self.service.session();
        Box::pin(
            async move { bluez_pair::pair(&session, &self.runtime, &self.pair_slot, addr).await },
        )
    }
}

/// Reads one device's facts; `None` when it is not paired.
async fn describe(
    device: &Device,
    address: Address,
) -> Result<Option<PairedDevice>, TransportError> {
    let dev_err = |e: bluer::Error| map_bluer_error(&e, Stage::Device);
    if !device.is_paired().await.map_err(dev_err)? {
        return Ok(None);
    }
    let name = device.name().await.map_err(dev_err)?;
    let mut uuids: Vec<Uuid128> = device
        .uuids()
        .await
        .map_err(dev_err)?
        .unwrap_or_default()
        .iter()
        .map(|u| Uuid128(*u.as_bytes()))
        .collect();
    uuids.sort_by_key(|u| u.0);
    // A malformed modalias is an unknown one.
    let modalias = device
        .modalias()
        .await
        .ok()
        .flatten()
        .map(|m| modalias_string(&m.source, m.vendor, m.product, m.device));
    let connected = device.is_connected().await.map_err(dev_err)?;
    // A property that cannot be read counts as "not resolved": the device then stays "not
    // identified yet" rather than being guessed as read (rule A1).
    let services_resolved = device.is_services_resolved().await.unwrap_or(false);
    Ok(Some(paired_from_facts(BluezFacts {
        addr: BtAddr(address.0),
        name,
        modalias,
        uuids,
        connected,
        services_resolved,
    })))
}

/// What BlueZ told us about one paired device.
#[derive(Debug)]
struct BluezFacts {
    addr: BtAddr,
    name: Option<String>,
    modalias: Option<String>,
    uuids: Vec<Uuid128>,
    connected: bool,
    /// BlueZ's `ServicesResolved`: it finished reading the device's service records.
    services_resolved: bool,
}

/// Whether BlueZ read this device's identity, so empty `uuids` and `modalias` mean "none" and not
/// "unread".
///
/// The same rule as the WinRT backend's `identity_read` (`dc-transport-windows`), on the facts both
/// have: a device that left something in the cache is read. With nothing cached, only a connected
/// device whose services were resolved (BlueZ) or whose uncached query answered (WinRT) is read; a
/// disconnected or unresolved one is "not identified yet", never "no services" (rule A1). Parity is
/// pinned by `identity_rule_matches_the_windows_backend`.
fn identity_known(
    connected: bool,
    services_resolved: bool,
    uuids: usize,
    has_modalias: bool,
) -> bool {
    uuids > 0 || has_modalias || (connected && services_resolved)
}

fn paired_from_facts(f: BluezFacts) -> PairedDevice {
    PairedDevice {
        identity_known: identity_known(
            f.connected,
            f.services_resolved,
            f.uuids.len(),
            f.modalias.is_some(),
        ),
        addr: f.addr,
        name: f.name,
        modalias: f.modalias,
        uuids: f.uuids,
        connected: f.connected,
    }
}

pub(crate) mod adapters;
mod audio;
mod held;
mod l2cap;
mod link;
mod profiles;
mod service;
#[cfg(test)]
mod tests;
