// Ported from BudsLink (https://github.com/maniacx/BudsLink), profileManager.js and
// socketByProfile.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Linux backend: BlueZ over D-Bus (`bluer`), classic RFCOMM through a registered `Profile1`.
//!
//! Behaviour (derived-upstream: `profileManager.js` `_registerProfile` and `acquireFd`,
//! `socketByProfile.js` `startSocket`):
//! - `paired_devices` reads the default adapter and returns its paired devices, sorted by
//!   address, with their UUIDs sorted.
//! - `open` checks the device is paired and connected, registers a client `Profile1` for the
//!   service UUID, calls `ConnectProfile` and accepts the matching `NewConnection`, all within
//!   10 s (no reply: `Timeout`; `ConnectProfile` succeeded but the connection went to another
//!   registration: `ProfileBusy`). Requests for other devices are rejected. A reader task sends
//!   chunks of up to 1024 bytes to `Link::rx` (capacity 64), a writer task writes chunks from
//!   `Link::tx`, and a supervisor holding the profile registration rejects any further
//!   connection requests. The link closes when the device closes the stream, an I/O error
//!   occurs, or either half of the `Link` is dropped; the profile stays registered until then.
//! - `events` returns a fresh bounded subscriber (capacity 16) fed by a task that follows the
//!   default adapter's devices and reports connection and identity changes of paired devices.
//!   A full queue drops events rather than blocking. The task ends when the receiver is dropped,
//!   and the receiver yields `None` if BlueZ stops reporting (no adapter, adapter removed).
//! - Error messages never contain a device address (see [`sanitize`]).
//!
//! Deviations from upstream: the profile is registered per `open` with `AutoConnect` off (so
//! BlueZ never hands us a connection we did not ask for) and `ConnectProfile` is tried once;
//! upstream registers once with `AutoConnect` on and retries on a 700 ms timer.

use std::collections::BTreeMap;
use std::pin::Pin;
use std::time::Duration;

use std::sync::Arc;

use bluer::l2cap::{SeqPacket, SocketAddr as L2capAddr};
use bluer::rfcomm::stream::{OwnedReadHalf, OwnedWriteHalf};
use bluer::rfcomm::{Profile, ProfileHandle, ReqError, Role, Stream};
use bluer::{
    Adapter, AdapterEvent, Address, AddressType, Device, DeviceEvent, DeviceProperty, ErrorKind,
    InternalErrorKind, Session, Uuid,
};
use dc_protocol::model::Uuid128;
use futures_util::stream::{SelectAll, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Instant, sleep_until, timeout_at};

use crate::radio::{PairError, PairSession, ScanSession};
use crate::{
    BoxFuture, BtAddr, Link, LinkProfile, PairedDevice, Transport, TransportError, TransportEvent,
    bluez_gatt, bluez_pair, bluez_scan,
};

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
pub(crate) fn modalias_string(source: &str, vendor: u32, product: u32, device: u32) -> String {
    format!("{source}:v{vendor:04X}p{product:04X}d{device:04X}")
}

/// Whether `window` is an address `XX?XX?XX?XX?XX?XX` with `?` one of `:` or `_` throughout.
fn is_address(window: &[u8]) -> bool {
    let Some(&sep) = window.get(2) else {
        return false;
    };
    window.len() == 17
        && (sep == b':' || sep == b'_')
        && window.iter().enumerate().all(|(i, &b)| {
            if i % 3 == 2 {
                b == sep
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

/// Replaces every Bluetooth address in `message` (`AA:BB:..` or the D-Bus path form
/// `AA_BB_..`) with `**:**:..` / `**_**_..`, so errors can be shown and logged (rule D7).
pub(crate) fn sanitize(message: &str) -> String {
    let bytes = message.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while let Some(&b) = bytes.get(i) {
        let end = i.saturating_add(17);
        let window = bytes.get(i..end).unwrap_or_default();
        let before_ok = i
            .checked_sub(1)
            .and_then(|p| bytes.get(p))
            .is_none_or(|c| !c.is_ascii_alphanumeric());
        let after_ok = bytes.get(end).is_none_or(|c| !c.is_ascii_alphanumeric());
        if before_ok && after_ok && is_address(window) {
            let sep = window.get(2).copied().unwrap_or(b':');
            for part in 0..6 {
                if part > 0 {
                    out.push(sep);
                }
                out.extend_from_slice(b"**");
            }
            i = end;
        } else {
            out.push(b);
            i = i.saturating_add(1);
        }
    }
    // Only ASCII ranges were replaced, so the bytes are still UTF-8.
    String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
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

/// Maps a bluer error at `stage` to a [`TransportError`]. Anything without a typed meaning
/// becomes [`TransportError::Os`] with every address masked.
pub(crate) fn map_bluer_error(e: &bluer::Error, stage: Stage) -> TransportError {
    if is_busy(&e.kind, &e.message, stage) {
        return TransportError::ProfileBusy;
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
        // BlueZ src/device.c `device_connect_profiles` answers NotReady when the adapter is not
        // powered (ERR_BREDR_CONN_ADAPTER_NOT_POWERED).
        ErrorKind::NotReady => Some(TransportError::AdapterOff),
        ErrorKind::Internal(InternalErrorKind::DBus(name)) if name == NOT_CONNECTED => {
            Some(TransportError::NotConnected)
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
    session: Session,
    runtime: Handle,
    /// Serialises pairings (see `bluez_pair`); shared by clones, since a pairing is per adapter.
    pair_slot: std::sync::Arc<bluez_pair::PairSlot>,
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
            session,
            runtime: Handle::current(),
            pair_slot: std::sync::Arc::default(),
        })
    }

    async fn adapter(&self) -> Result<Adapter, TransportError> {
        let adapter = self
            .session
            .default_adapter()
            .await
            .map_err(|e| map_bluer_error(&e, Stage::Adapter))?;
        if adapter
            .is_powered()
            .await
            .map_err(|e| map_bluer_error(&e, Stage::Adapter))?
        {
            Ok(adapter)
        } else {
            Err(TransportError::AdapterOff)
        }
    }

    /// The paired device at `addr`.
    async fn paired(&self, addr: BtAddr) -> Result<Device, TransportError> {
        let dev_err = |e: bluer::Error| map_bluer_error(&e, Stage::Device);
        let device = self
            .adapter()
            .await?
            .device(Address(addr.0))
            .map_err(dev_err)?;
        if device.is_paired().await.map_err(dev_err)? {
            Ok(device)
        } else {
            Err(TransportError::NotPaired)
        }
    }

    /// The device, if it is paired and connected.
    async fn connected(&self, address: Address) -> Result<Device, TransportError> {
        let dev_err = |e: bluer::Error| map_bluer_error(&e, Stage::Device);
        let adapter = self.adapter().await?;
        let device = adapter.device(address).map_err(dev_err)?;
        if !device.is_paired().await.map_err(dev_err)? {
            return Err(TransportError::NotPaired);
        }
        if !device.is_connected().await.map_err(dev_err)? {
            return Err(TransportError::NotConnected);
        }
        Ok(device)
    }

    /// Opens an L2CAP channel to `psm` on a device that is paired and connected, so the connect
    /// never pages a device that is away.
    async fn open_l2cap(&self, address: Address, psm: u16) -> Result<Link, TransportError> {
        let deadline = Instant::now()
            .checked_add(OPEN_TIMEOUT)
            .unwrap_or_else(Instant::now);
        timeout_at(deadline, self.connected(address))
            .await
            .map_err(|_| TransportError::Timeout)??;
        let target = L2capAddr::new(address, AddressType::BrEdr, psm);
        let packets = timeout_at(deadline, SeqPacket::connect(target))
            .await
            .map_err(|_| TransportError::Timeout)?
            .map_err(|e| TransportError::Os(sanitize(&e.to_string())))?;
        let (to_host, rx) = mpsc::channel(LINK_CAPACITY);
        let (tx, from_host) = mpsc::channel(LINK_CAPACITY);
        self.runtime
            .spawn(supervise_packets(Arc::new(packets), from_host, to_host));
        Ok(Link { rx, tx })
    }

    /// Opens a GATT link on the second address of a device that is paired and connected.
    async fn open_gatt(&self, target: bluez_gatt::GattTarget) -> Result<Link, TransportError> {
        let deadline = Instant::now()
            .checked_add(OPEN_TIMEOUT)
            .unwrap_or_else(Instant::now);
        timeout_at(deadline, self.connected(Address(target.classic.0)))
            .await
            .map_err(|_| TransportError::Timeout)??;
        let adapter = self.adapter().await?;
        bluez_gatt::open(adapter, target, &self.runtime).await
    }

    /// Checks the device and registers the client profile for `uuid`.
    async fn prepare(
        &self,
        address: Address,
        uuid: Uuid,
    ) -> Result<(Device, ProfileHandle), TransportError> {
        let device = self.connected(address).await?;
        // BlueZ refuses a second registration of a UUID with NotPermitted ("UUID already
        // registered", `profile.c` `register_profile`), which maps to ProfileBusy.
        let handle = self
            .session
            .register_profile(Profile {
                uuid,
                name: Some("device-center".to_owned()),
                role: Some(Role::Client),
                require_authentication: Some(false),
                require_authorization: Some(false),
                auto_connect: Some(false),
                ..Profile::default()
            })
            .await
            .map_err(|e| map_bluer_error(&e, Stage::Register))?;
        Ok((device, handle))
    }
}

/// Calls `ConnectProfile` and accepts our `NewConnection`, by `deadline`.
///
/// Both run together: bluer answers BlueZ's `NewConnection` only after we accept or reject, and
/// BlueZ holds the `ConnectProfile` reply until then. Requests for other devices are rejected.
async fn connect_and_accept(
    device: &Device,
    mut handle: ProfileHandle,
    uuid: Uuid,
    deadline: Instant,
) -> Result<(Stream, ProfileHandle), TransportError> {
    let address = device.address();
    let conn_err = |e: bluer::Error| map_bluer_error(&e, Stage::Connect);
    let connect = device.connect_profile(&uuid);
    tokio::pin!(connect);
    let mut state = ConnectState::Pending;
    let give_up = sleep_until(deadline);
    tokio::pin!(give_up);
    loop {
        tokio::select! {
            result = &mut connect, if state == ConnectState::Pending => {
                result.map_err(conn_err)?;
                state = ConnectState::Succeeded;
                // Our request, if any, is already queued; allow a short grace for ordering.
                let grace = Instant::now().checked_add(CONNECT_GRACE).unwrap_or(deadline);
                give_up.as_mut().reset(grace.min(deadline));
            }
            request = handle.next() => {
                let Some(request) = request else {
                    return Err(TransportError::Os("BlueZ released the profile".to_owned()));
                };
                if request.device() != address {
                    request.reject(ReqError::Rejected);
                    continue;
                }
                let stream = request.accept().map_err(conn_err)?;
                return Ok((stream, handle));
            }
            () = &mut give_up => return Err(no_stream_error(state)),
        }
    }
}

/// Runs a link: one task reads, one writes, and this supervisor owns the profile registration.
///
/// The link ends when the device closes the stream, on an I/O error, or when either half of the
/// `Link` is dropped (the reader watches `rx` closing even while blocked, the writer ends when
/// `tx` is dropped). The supervisor then aborts both tasks, which drops the socket halves, and
/// drops the profile, which unregisters it. Further `NewConnection` requests to this profile are
/// rejected so BlueZ never waits on them.
async fn supervise(
    stream: Stream,
    mut profile: ProfileHandle,
    from_host: mpsc::Receiver<Vec<u8>>,
    to_host: mpsc::Sender<Vec<u8>>,
) {
    let (reader, writer) = stream.into_split();
    let mut reading = tokio::spawn(read_loop(reader, to_host));
    let mut writing = tokio::spawn(write_loop(writer, from_host));
    loop {
        tokio::select! {
            _ = &mut reading => break,
            _ = &mut writing => break,
            request = profile.next() => match request {
                Some(request) => request.reject(ReqError::Rejected),
                None => break,
            },
        }
    }
    reading.abort();
    writing.abort();
    drop(profile);
}

/// Device to host: chunks of up to [`READ_CHUNK`] bytes, until EOF, an error or `rx` closing.
async fn read_loop(mut reader: OwnedReadHalf, to_host: mpsc::Sender<Vec<u8>>) {
    let mut buf = [0u8; READ_CHUNK];
    loop {
        tokio::select! {
            () = to_host.closed() => break,
            read = reader.read(&mut buf) => {
                let Ok(n) = read else { break };
                let Some(chunk) = buf.get(..n).filter(|c| !c.is_empty()) else { break };
                // Fails as soon as `rx` is dropped, even while the queue is full.
                if to_host.send(chunk.to_vec()).await.is_err() {
                    break;
                }
            }
        }
    }
}

/// Runs an L2CAP link: one task receives, one sends, each chunk one packet. It ends as
/// [`supervise`] does, and dropping both tasks closes the channel.
async fn supervise_packets(
    packets: Arc<SeqPacket>,
    from_host: mpsc::Receiver<Vec<u8>>,
    to_host: mpsc::Sender<Vec<u8>>,
) {
    let mut receiving = tokio::spawn(receive_packets(Arc::clone(&packets), to_host));
    let mut sending = tokio::spawn(send_packets(packets, from_host));
    tokio::select! {
        _ = &mut receiving => {}
        _ = &mut sending => {}
    }
    receiving.abort();
    sending.abort();
}

/// Device to host: one packet per chunk, until the channel closes, an error or `rx` closing.
async fn receive_packets(packets: Arc<SeqPacket>, to_host: mpsc::Sender<Vec<u8>>) {
    let mut buf = vec![0u8; PACKET_MAX];
    loop {
        tokio::select! {
            () = to_host.closed() => break,
            received = packets.recv(&mut buf) => {
                let Ok(n) = received else { break };
                let Some(packet) = buf.get(..n).filter(|p| !p.is_empty()) else { break };
                if to_host.send(packet.to_vec()).await.is_err() {
                    break;
                }
            }
        }
    }
}

/// Host to device: each chunk is sent as one packet, until `tx` is dropped or a send fails.
async fn send_packets(packets: Arc<SeqPacket>, mut from_host: mpsc::Receiver<Vec<u8>>) {
    while let Some(chunk) = from_host.recv().await {
        if packets.send(&chunk).await.is_err() {
            break;
        }
    }
}

/// Host to device, until `tx` is dropped or a write fails.
async fn write_loop(mut writer: OwnedWriteHalf, mut from_host: mpsc::Receiver<Vec<u8>>) {
    while let Some(chunk) = from_host.recv().await {
        if writer.write_all(&chunk).await.is_err() {
            break;
        }
    }
    let _ = writer.shutdown().await;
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

fn emit(tx: &mpsc::Sender<TransportEvent>, event: TransportEvent) {
    // A full queue drops the event rather than blocking the backend.
    let _ = tx.try_send(event);
}

/// Feeds `tx` until BlueZ stops reporting. The caller stops it when `tx` closes.
async fn watch(session: Session, tx: &mpsc::Sender<TransportEvent>) {
    let Ok(adapter) = session.default_adapter().await else {
        return;
    };
    let Ok(adapter_events) = adapter.events().await else {
        return;
    };
    let mut adapter_events = Box::pin(adapter_events);
    let mut followed = Followed::default();
    for address in adapter.device_addresses().await.unwrap_or_default() {
        follow(&adapter, address, &mut followed).await;
    }
    loop {
        tokio::select! {
            event = adapter_events.next() => match event {
                None => return,
                Some(AdapterEvent::DeviceAdded(address)) => {
                    let known = followed.paired.contains_key(&address);
                    if follow(&adapter, address, &mut followed).await && !known {
                        emit(tx, TransportEvent::Changed(BtAddr(address.0)));
                    }
                }
                Some(AdapterEvent::DeviceRemoved(address)) => {
                    if followed.untrack(address) {
                        emit(tx, TransportEvent::Changed(BtAddr(address.0)));
                    }
                }
                Some(AdapterEvent::PropertyChanged(_)) => {}
            },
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
        Box::pin(async move {
            let adapter = self.adapter().await?;
            let addresses = adapter
                .device_addresses()
                .await
                .map_err(|e| map_bluer_error(&e, Stage::Adapter))?;
            let mut out = Vec::new();
            for address in addresses {
                let device = adapter
                    .device(address)
                    .map_err(|e| map_bluer_error(&e, Stage::Device))?;
                match describe(&device, address).await {
                    Ok(Some(found)) => out.push(found),
                    // Unpaired, or removed between listing and querying.
                    Ok(None) | Err(TransportError::NotPaired) => {}
                    Err(e) => return Err(e),
                }
            }
            out.sort_by_key(|d| d.addr.0);
            Ok(out)
        })
    }

    fn open(
        &self,
        addr: BtAddr,
        profile: LinkProfile,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        Box::pin(async move {
            let service = match profile {
                LinkProfile::Rfcomm { service } => service,
                LinkProfile::L2cap { psm } => return self.open_l2cap(Address(addr.0), psm).await,
                LinkProfile::Gatt {
                    manufacturer,
                    notify,
                    write,
                    discover,
                } => {
                    let target = bluez_gatt::GattTarget {
                        classic: addr,
                        manufacturer,
                        notify,
                        write,
                        discover,
                    };
                    return self.open_gatt(target).await;
                }
            };
            let deadline = Instant::now()
                .checked_add(OPEN_TIMEOUT)
                .unwrap_or_else(Instant::now);
            let uuid = Uuid::from_bytes(service.0);
            let (device, handle) = timeout_at(deadline, self.prepare(Address(addr.0), uuid))
                .await
                .map_err(|_| TransportError::Timeout)??;
            let (stream, handle) = connect_and_accept(&device, handle, uuid, deadline).await?;
            let (to_host, rx) = mpsc::channel(LINK_CAPACITY);
            let (tx, from_host) = mpsc::channel(LINK_CAPACITY);
            self.runtime
                .spawn(supervise(stream, handle, from_host, to_host));
            Ok(Link { rx, tx })
        })
    }

    fn forget(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move {
            let adapter = self.adapter().await?;
            // BlueZ `Adapter1.RemoveDevice` removes the pairing and disconnects the device
            // (bluer 0.17.4 src/adapter.rs `remove_device`); it answers `DoesNotExist` for an
            // unknown device, which `Stage::Device` maps to `NotPaired`.
            adapter
                .remove_device(Address(addr.0))
                .await
                .map_err(|e| map_bluer_error(&e, Stage::Device))
        })
    }

    fn connect(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move {
            let device = self.paired(addr).await?;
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
            let device = self.paired(addr).await?;
            device
                .disconnect()
                .await
                .map_err(|e| map_bluer_error(&e, Stage::Device))
        })
    }

    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        let (tx, rx) = mpsc::channel(EVENT_CAPACITY);
        let session = self.session.clone();
        self.runtime.spawn(async move {
            tokio::select! {
                () = tx.closed() => {}
                () = watch(session, &tx) => {}
            }
        });
        rx
    }

    fn scan(&self) -> BoxFuture<'_, ScanSession> {
        bluez_scan::scan(&self.runtime)
    }

    fn pair(&self, addr: BtAddr) -> BoxFuture<'_, Result<PairSession, PairError>> {
        bluez_pair::pair(&self.session, &self.runtime, &self.pair_slot, addr)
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
    Ok(Some(PairedDevice {
        addr: BtAddr(address.0),
        name,
        modalias,
        uuids,
        connected,
    }))
}

#[cfg(test)]
mod tests {
    use bluer::{Error, ErrorKind, InternalErrorKind};

    use super::*;
    use crate::TransportEvent;

    fn err(kind: ErrorKind, message: &str) -> Error {
        Error {
            kind,
            message: message.to_owned(),
        }
    }

    #[test]
    fn modalias_format_matches_bluez() {
        // derived-upstream: BudsLink cfg/WH-1000XM4.js `modaliasPrefix: 'v054Cp0D58'`, matched by
        // substring against BlueZ's Modalias in sonyDevice.js (c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5);
        // the `source:vXXXXpXXXXdXXXX` layout (4 hex digits each) is what bluer 0.17.4 src/lib.rs
        // `impl FromStr for Modalias` parses. d0C00 is a test input, not a real version.
        assert_eq!(
            modalias_string("bluetooth", 0x054C, 0x0D58, 0x0C00),
            "bluetooth:v054Cp0D58d0C00"
        );
        assert_eq!(modalias_string("usb", 0x1, 0x2, 0x3), "usb:v0001p0002d0003");
    }

    #[test]
    fn busy_profile_maps_to_typed_error() {
        // derived-upstream: profileManager.js `_registerProfile`
        // (c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5) treats org.bluez.Error.NotPermitted and
        // AlreadyExists from RegisterProfile as "profile held by another app".
        for kind in [ErrorKind::NotPermitted, ErrorKind::AlreadyExists] {
            assert_eq!(
                map_bluer_error(&err(kind.clone(), ""), Stage::Register),
                TransportError::ProfileBusy,
                "{kind:?}"
            );
        }
        // derived-doc: https://raw.githubusercontent.com/bluez/bluez/master/doc/org.bluez.Device.rst
        // (read 2026-11-29) lists InProgress and NotAvailable for ConnectProfile; src/device.c
        // `device_connect_profiles` returns InProgress with ERR_BREDR_CONN_BUSY. Reading all three
        // (and AlreadyConnected) as "profile held elsewhere" is our own specified mapping, not an
        // upstream or documented value: upstream profileManager.js (c7d169b) retries any
        // ConnectProfile failure on a 700 ms timer and names no error kinds.
        for kind in [
            ErrorKind::InProgress,
            ErrorKind::AlreadyConnected,
            ErrorKind::NotAvailable,
        ] {
            assert_eq!(
                map_bluer_error(&err(kind.clone(), ""), Stage::Connect),
                TransportError::ProfileBusy,
                "{kind:?}"
            );
        }
        // "br-connection-busy" is BlueZ's Failed message while another link is being set up
        // (derived-upstream: profileManager.js `acquireFd` comment, same commit).
        assert_eq!(
            map_bluer_error(
                &err(ErrorKind::Failed, "br-connection-busy"),
                Stage::Connect
            ),
            TransportError::ProfileBusy
        );
    }

    #[test]
    fn busy_kinds_are_not_busy_outside_their_stage() {
        // Behaviour defined here (stage-aware mapping): AlreadyExists is only a profile conflict at
        // RegisterProfile, InProgress only at ConnectProfile.
        assert!(matches!(
            map_bluer_error(&err(ErrorKind::AlreadyExists, "x"), Stage::Device),
            TransportError::Os(_)
        ));
        assert!(matches!(
            map_bluer_error(&err(ErrorKind::InProgress, "x"), Stage::Register),
            TransportError::Os(_)
        ));
    }

    #[test]
    fn other_kinds_map_to_typed_errors() {
        // derived-doc: https://raw.githubusercontent.com/bluez/bluez/master/src/device.c (read
        // 2026-11-29): `device_connect_profiles` returns NotReady with
        // ERR_BREDR_CONN_ADAPTER_NOT_POWERED when the adapter is off. NotConnected: BlueZ's
        // org.bluez.Error.NotConnected, which bluer 0.17.4 `From<dbus::Error>` keeps as
        // Internal(DBus(name)). The Os text is bluer's `Error` Display ("{kind}: {message}").
        assert_eq!(
            // bluer has no NotConnected kind; it carries unknown BlueZ names as Internal(DBus).
            map_bluer_error(
                &err(
                    ErrorKind::Internal(InternalErrorKind::DBus(
                        "org.bluez.Error.NotConnected".to_owned()
                    )),
                    ""
                ),
                Stage::Connect
            ),
            TransportError::NotConnected
        );
        assert_eq!(
            map_bluer_error(&err(ErrorKind::NotReady, ""), Stage::Connect),
            TransportError::AdapterOff
        );
        assert_eq!(
            map_bluer_error(
                &err(ErrorKind::Failed, "Input/output error"),
                Stage::Connect
            ),
            TransportError::Os("Bluetooth operation failed: Input/output error".to_owned())
        );
    }

    #[test]
    fn os_errors_never_carry_an_address() {
        // Test data: locally administered address range (rule E8).
        let e = err(
            ErrorKind::Failed,
            "device /org/bluez/hci0/dev_02_00_00_00_00_01 at 02:00:00:00:00:01 failed",
        );
        let TransportError::Os(message) = map_bluer_error(&e, Stage::Connect) else {
            panic!("expected Os");
        };
        assert!(!message.contains("02_00_00_00_00_01"), "{message}");
        assert!(!message.contains("02:00:00:00:00:01"), "{message}");
        // The kind's Display can embed text too.
        let e = err(
            ErrorKind::InvalidAddress("02:00:00:00:00:01".to_owned()),
            "",
        );
        let TransportError::Os(message) = map_bluer_error(&e, Stage::Device) else {
            panic!("expected Os");
        };
        assert!(!message.contains("02:00:00:00:00:01"), "{message}");
    }

    #[test]
    fn adapter_and_device_lookups_map_not_found() {
        // derived-upstream (bluer 0.17.4, the dependency): src/lib.rs `From<dbus::Error>` maps
        // org.freedesktop.DBus.Error.UnknownObject to NotFound; src/session.rs
        // `default_adapter` returns NotFound when there is no adapter; DoesNotExist is BlueZ's
        // org.bluez.Error.DoesNotExist ("Bluetooth device does not exist", src/lib.rs).
        assert_eq!(
            map_bluer_error(&err(ErrorKind::NotFound, ""), Stage::Adapter),
            TransportError::AdapterMissing
        );
        for kind in [ErrorKind::NotFound, ErrorKind::DoesNotExist] {
            assert_eq!(
                map_bluer_error(&err(kind, ""), Stage::Device),
                TransportError::NotPaired
            );
        }
    }

    const A: Address = Address([2, 0, 0, 0, 0, 1]);
    const B: Address = Address([2, 0, 0, 0, 0, 2]);

    fn prop(p: DeviceProperty) -> DeviceEvent {
        DeviceEvent::PropertyChanged(p)
    }

    #[test]
    fn device_events_follow_paired_devices_only() {
        // Behaviour defined here (Transport::events contract): only paired devices produce events.
        let mut paired = BTreeMap::from([(A, true), (B, false)]);
        let a = BtAddr(A.0);
        assert_eq!(
            device_event(&mut paired, A, &prop(DeviceProperty::Connected(true))),
            Some(TransportEvent::Connected(a))
        );
        assert_eq!(
            device_event(&mut paired, A, &prop(DeviceProperty::Connected(false))),
            Some(TransportEvent::Disconnected(a))
        );
        assert_eq!(
            device_event(
                &mut paired,
                A,
                &prop(DeviceProperty::Name("Test Buds".to_owned()))
            ),
            Some(TransportEvent::Changed(a))
        );
        assert_eq!(
            device_event(&mut paired, A, &prop(DeviceProperty::Rssi(-40))),
            None
        );
        assert_eq!(
            device_event(&mut paired, B, &prop(DeviceProperty::Connected(true))),
            None
        );
        // B pairs: reported as a change, then followed.
        assert_eq!(
            device_event(&mut paired, B, &prop(DeviceProperty::Paired(true))),
            Some(TransportEvent::Changed(BtAddr(B.0)))
        );
        assert_eq!(
            device_event(&mut paired, B, &prop(DeviceProperty::Connected(true))),
            Some(TransportEvent::Connected(BtAddr(B.0)))
        );
        // A unpairs: reported once, then ignored.
        assert_eq!(
            device_event(&mut paired, A, &prop(DeviceProperty::Paired(false))),
            Some(TransportEvent::Changed(a))
        );
        assert_eq!(
            device_event(&mut paired, A, &prop(DeviceProperty::Connected(true))),
            None
        );
        // An unknown device is ignored.
        assert_eq!(
            device_event(
                &mut paired,
                Address([2, 0, 0, 0, 0, 3]),
                &prop(DeviceProperty::Connected(true))
            ),
            None
        );
    }

    #[test]
    fn missing_connection_after_connect_ok_is_busy() {
        // derived-doc: https://raw.githubusercontent.com/bluez/bluez/master/src/profile.c (read
        // 2026-11-29): `ext_connect` sends NewConnection and `new_conn_reply` calls
        // `btd_service_connecting_complete` only once that call is answered, so a successful
        // ConnectProfile means some registration accepted the connection. If it was not ours,
        // another holder has the channel. No reply at all is a plain timeout.
        assert_eq!(
            no_stream_error(ConnectState::Succeeded),
            TransportError::ProfileBusy
        );
        assert_eq!(
            no_stream_error(ConnectState::Pending),
            TransportError::Timeout
        );
    }

    #[tokio::test]
    async fn removed_device_stream_is_dropped() {
        // Behaviour defined here (events contract): a removed device's stream ends, so adding
        // it again never doubles its events.
        let mut followed = Followed::default();
        followed.track(A, true, futures_util::stream::pending());
        assert!(followed.untrack(A));
        assert!(!followed.untrack(A));
        let next = tokio::time::timeout(Duration::from_millis(100), followed.streams.next()).await;
        assert!(matches!(next, Ok(None)), "the removed stream must end");
        followed.track(
            A,
            true,
            futures_util::stream::iter([prop(DeviceProperty::Connected(true))]),
        );
        let mut seen = 0;
        while let Ok(Some(_)) =
            tokio::time::timeout(Duration::from_millis(100), followed.streams.next()).await
        {
            seen += 1;
        }
        assert_eq!(seen, 1);
    }

    #[test]
    fn sanitize_masks_both_address_forms() {
        assert_eq!(
            sanitize("/org/bluez/hci0/dev_02_00_00_00_0A_ff/x and 02:00:00:00:0a:FF."),
            "/org/bluez/hci0/dev_**_**_**_**_**_**/x and **:**:**:**:**:**."
        );
        // Not addresses: too short, mixed separators, part of a longer hex run.
        for keep in [
            "02:00:00:00:00",
            "02:00_00:00:00:01",
            "002:00:00:00:00:01x",
            "ab",
        ] {
            assert_eq!(sanitize(keep), keep);
        }
    }
}
