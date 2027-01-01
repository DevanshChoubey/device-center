//! BlueZ scanning: bluer's discovery stream turned into [`ScanEvent`]s.
//!
//! The decisions are pure and unit-tested ([`SeenFilter`], [`ScanSupervisor`], [`adapter_from`]);
//! the bluer glue below them only reads properties, feeds the pure parts and runs their actions.
//!
//! Provenance of the listing rule:
//! ```text
//! derived-doc: BlueZ doc/org.bluez.Adapter.rst `SetDiscoveryFilter` (Transport "auto": "use LE,
//! BREDR, or both"; filters of several clients are merged, so each client checks results),
//! doc/org.bluez.Device.rst `Class`, `Appearance` and `RSSI` (all optional), and src/adapter.c
//! `merge_discovery_filters`, `btd_adapter_device_found`, `device_is_discoverable`,
//! `discovery_cleanup`, src/device.c `set_temporary_timer` and src/main.c
//! `DEFAULT_TEMPORARY_TIMEOUT`, https://github.com/bluez/bluez at commit 51e6460b, read
//! 2027-01-01. That a Class marks a BR/EDR inquiry answer is an inference from
//! `btd_adapter_device_found` (the Class is set only when a report carries one): unverified on
//! hardware. The Bluetooth Core Specification HCI Inquiry Result events are not yet read and
//! are not cited as a source.
//! ```
//! The adapter and error mapping is Task 9's "BlueZ scan rules" (spec §5.1).
//!
//! Rules:
//! - A device is listed only while BlueZ reports an RSSI for it: a remembered device that was not
//!   heard in this scan has none and stays unlisted. Discovery is classic and Bluetooth LE. A
//!   device heard over LE is reported only while it announces itself as discoverable, and has no
//!   Class of Device until it also answers a classic inquiry.
//! - How long a row stays: BlueZ keeps the RSSI for as long as discovery runs, so a row does not
//!   go between two inquiries. A device BlueZ does not store (never paired or connected) is
//!   removed by BlueZ 30 s after it was last heard (`TemporaryTimeout`, its default), and the
//!   row goes with it.
//! - When the event channel closes, every row ever listed is stale: the consumer clears its list
//!   and reopens the scan (the scan task ended, e.g. a consumer that did not read for too long;
//!   it never leaves rows standing).
//! - A scan never lists devices as nearby once the adapter is off or gone: the adapter state is
//!   emitted, then a `Gone` for every listed row.
//! - Discovery ending by itself is `Stopped`, never "no devices".
//! - While discovery is paused (the session's wish is off), a listed row is never unlisted
//!   because its RSSI went away, and after a resume [`RESUME_GRACE`] passes before RSSI loss
//!   counts again, counted from discovery's restart: BlueZ invalidates every RSSI when the last discovery client goes (src/adapter.c
//!   `discovery_cleanup`, commit 79162c10, read 2026-11-30), and a row that vanished behind the
//!   pairing screen would make a Retry fail (whole-branch review A, I2, and its ruling). A row
//!   whose BlueZ device object is removed, or that had a Class and loses it, is still `Gone` at once.
//! - Only named errors reach the screen as themselves: `org.bluez.Error.NotReady` is the adapter
//!   (BlueZ answers it when the adapter is not powered), the D-Bus and systemd errors of a missing,
//!   stopped or masked bluetooth.service are the mock's "the Bluetooth service did not answer",
//!   and anything else shows that same generic line, its text going only to the log (I3 ruling).
//!
//! Privacy (rule D7): the one log line is an unnamed BlueZ error, with addresses masked
//! ([`sanitize`]), once per distinct text. No address or name reaches an error string.

use std::collections::BTreeMap;
use std::time::Duration;

use tokio::time::Instant;

use crate::radio::{AdapterState, Nearby, ScanEvent};
use crate::{ADAPTER_POLL, BtAddr};

/// How long after a resume a listed row's missing RSSI is not yet held against it: the 10 s
/// dc-api's `LISTED_WITHIN` gives (whole-branch review A, I2 ruling). dc-transport cannot name
/// dc-api's constant, so the value is repeated here.
pub(crate) const RESUME_GRACE: Duration = Duration::from_secs(10);

/// Whether a listed row that has no RSSI is unlisted for it. Pure; the time is passed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RssiHold {
    /// Discovery is wanted and past the grace: RSSI loss unlists.
    Counts,
    /// Discovery is paused: BlueZ invalidated every RSSI, which says nothing about range.
    Paused,
    /// Resumed: RSSI loss counts again from `until`.
    Grace {
        /// The end of the grace.
        until: Instant,
    },
}

impl RssiHold {
    /// The rule after the session's wish turns `on` (or off) at `now`.
    pub(crate) fn wish(self, on: bool, now: Instant) -> Self {
        if !on {
            return Self::Paused;
        }
        match self {
            Self::Paused => match now.checked_add(RESUME_GRACE) {
                Some(until) => Self::Grace { until },
                // Past the clock's range: there is no grace to give.
                None => Self::Counts,
            },
            Self::Counts | Self::Grace { .. } => self,
        }
    }

    /// Whether a missing RSSI is held (not unlisted) at `now`.
    pub(crate) fn held(self, now: Instant) -> bool {
        match self {
            Self::Counts => false,
            Self::Paused => true,
            Self::Grace { until } => now < until,
        }
    }
}

/// What BlueZ says about one device, as the filter needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Facts {
    /// The device, with its address, name, class, UUIDs, modalias and paired state.
    pub(crate) nearby: Nearby,
    /// The RSSI BlueZ reports; `None` when the device is not in range (or the property is gone).
    pub(crate) rssi: Option<i16>,
}

/// Decides which devices are listed. Pure.
#[derive(Debug, Default)]
pub(crate) struct SeenFilter {
    listed: BTreeMap<[u8; 6], Nearby>,
}

impl SeenFilter {
    /// A device was added or one of its properties changed. With `rssi_held` (paused, or in the
    /// grace after a resume) a listed row with no RSSI stays listed with the facts it had, except
    /// its paired flag, which follows BlueZ (the pairing that caused the pause bonds it): with no
    /// RSSI only the RSSI, Class and Paired are read, so the rest is kept, not overwritten.
    pub(crate) fn update(&mut self, facts: Facts, rssi_held: bool) -> Option<ScanEvent> {
        let Facts { nearby, rssi } = facts;
        let key = nearby.addr.0;
        let lost_class = nearby.class.is_none()
            && self
                .listed
                .get(&key)
                .is_some_and(|kept| kept.class.is_some());
        if rssi.is_none()
            && !lost_class
            && rssi_held
            && let Some(kept) = self.listed.get_mut(&key)
        {
            if kept.paired == nearby.paired {
                return None;
            }
            kept.paired = nearby.paired;
            return Some(ScanEvent::Changed(kept.clone()));
        }
        // Heard in this scan (RSSI). A Class that was there and is gone unlists too.
        if rssi.is_none() || lost_class {
            return self
                .listed
                .remove(&key)
                .map(|_| ScanEvent::Gone(nearby.addr));
        }
        match self.listed.get(&key) {
            None => {
                self.listed.insert(key, nearby.clone());
                Some(ScanEvent::Found(nearby))
            }
            Some(known) if *known == nearby => None,
            Some(_) => {
                self.listed.insert(key, nearby.clone());
                Some(ScanEvent::Changed(nearby))
            }
        }
    }

    /// BlueZ removed the device.
    pub(crate) fn removed(&mut self, addr: BtAddr) -> Option<ScanEvent> {
        self.listed.remove(&addr.0).map(|_| ScanEvent::Gone(addr))
    }

    /// Unlists every row, as `Gone` events: used when the adapter stops being ready.
    pub(crate) fn drain_gone(&mut self) -> Vec<ScanEvent> {
        std::mem::take(&mut self.listed)
            .into_keys()
            .map(|a| ScanEvent::Gone(BtAddr(a)))
            .collect()
    }

    /// The listed addresses.
    pub(crate) fn listed(&self) -> Vec<BtAddr> {
        self.listed.keys().map(|a| BtAddr(*a)).collect()
    }
}

/// Why asking BlueZ about the adapter failed, with no address in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LookupFailure {
    /// `org.bluez` is not owned or did not answer.
    ServiceUnknown,
    /// There is no adapter.
    NoAdapter,
    /// BlueZ answered `org.bluez.Error.NotReady`: the adapter is not powered.
    NotReady,
    /// Anything else; the text has its addresses masked. It is logged, never shown.
    Other(String),
}

/// The mock's copy for a Bluetooth service that is not there or did not answer, and for any
/// error without a named arm: "Bluetooth error: the Bluetooth service did not answer."
/// (design/mock/index.html:1159, commit ad7aa27).
const SERVICE_DID_NOT_ANSWER: &str = "the Bluetooth service did not answer";

/// The adapter state for the result of "is the default adapter powered?".
pub(crate) fn adapter_from(lookup: &Result<bool, LookupFailure>) -> AdapterState {
    match lookup {
        Ok(true) => AdapterState::Ready,
        // BlueZ answers NotReady exactly when the adapter is not powered (src/adapter.c
        // `start_discovery` and `set_discovery_filter`, commit 79162c10, read 2026-11-30).
        Ok(false) | Err(LookupFailure::NotReady) => AdapterState::PoweredOff,
        Err(LookupFailure::NoAdapter) => AdapterState::NoAdapter,
        // An unnamed error's text is for the log (`Run::adapter_state`), never the screen.
        Err(LookupFailure::ServiceUnknown | LookupFailure::Other(_)) => {
            AdapterState::ServiceUnavailable {
                error: SERVICE_DID_NOT_ANSWER.to_owned(),
            }
        }
    }
}

/// Whether scanning can run in `state`.
fn is_ready(state: &AdapterState) -> bool {
    match state {
        AdapterState::Ready => true,
        AdapterState::PoweredOff
        | AdapterState::NoAdapter
        | AdapterState::ServiceUnavailable { .. }
        | AdapterState::NotOnThisPlatform => false,
    }
}

/// Tracks the one `StartDiscovery` that may be in flight. Pure.
#[derive(Debug, Default)]
pub(crate) struct StartTracker {
    pending: bool,
    wanted: bool,
}

impl StartTracker {
    /// A start is wanted. `true` when a new start must be spawned; `false` when the one in
    /// flight will serve this wish.
    pub(crate) fn begin(&mut self) -> bool {
        self.wanted = true;
        !std::mem::replace(&mut self.pending, true)
    }

    /// The start is no longer wanted (paused, closed, adapter left Ready). It still runs to its
    /// end, and its result is then dropped.
    pub(crate) fn abandon(&mut self) {
        self.wanted = false;
    }

    /// The spawned start returned. `true` when its result is still wanted; `false` means the
    /// caller drops the stream, which sends `StopDiscovery`.
    pub(crate) fn finished(&mut self) -> bool {
        self.pending = false;
        std::mem::take(&mut self.wanted)
    }

    /// Whether a start is in flight.
    pub(crate) fn pending(&self) -> bool {
        self.pending
    }
}

/// What the scan asks BlueZ to look for: classic and Bluetooth LE, with no other condition, which
/// BlueZ runs as a plain discovery (see the module doc).
fn discovery_filter() -> DiscoveryFilter {
    DiscoveryFilter {
        transport: DiscoveryTransport::Auto,
        duplicate_data: false,
        ..DiscoveryFilter::default()
    }
}

/// Whether a failed start means BlueZ is busy (our own or another discovery is still active).
pub(crate) fn is_busy(e: &bluer::Error) -> bool {
    e.kind == ErrorKind::InProgress || e.message.to_ascii_lowercase().contains("busy")
}

/// The state shown when BlueZ stays busy after one recovery attempt.
pub(crate) const STUCK: &str = "Bluetooth discovery is stuck; restart Device Center";

/// What the supervisor is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SupInput {
    /// The adapter was looked up.
    Lookup(AdapterState),
    /// The discovery stream ended.
    StreamEnded,
    /// A poll timer fired.
    Tick,
    /// The session's wish: discovery on or off.
    SetDiscovering(bool),
    /// The start succeeded: a discovery stream is installed.
    Started,
    /// BlueZ answered the start (or a read) with `NotReady`.
    NotReady,
    /// BlueZ answered the start with busy.
    StartBusy,
}

/// What the supervisor wants done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SupAction {
    /// Start discovery (classic and LE).
    StartDiscovery,
    /// Drop the discovery stream.
    StopDiscovery,
    /// Drop the scan's D-Bus connection, which holds the orphaned discovery client, with
    /// everything opened on it. The next lookup opens a fresh connection.
    ClearOrphan,
    /// Look the adapter up and feed `Lookup`.
    CheckAdapter,
    /// Send this event.
    Emit(ScanEvent),
    /// Feed `Tick` after this long.
    PollIn(Duration),
}

/// The adapter supervisor. Pure.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts of one small state machine, each tested"
)]
#[derive(Debug)]
pub(crate) struct ScanSupervisor {
    last: Option<AdapterState>,
    wish: bool,
    discovering: bool,
    /// Discovery ended by itself: no restart until the next poll tick (one per `ADAPTER_POLL`).
    hold: bool,
    /// One busy reply was answered by clearing the orphan and retrying: the adapter is looked up
    /// on the fresh connection, and its `Lookup(Ready)` starts the retry. Only a lookup that is
    /// not ready, or a change of wish, resets it.
    retried: bool,
    /// Busy twice: no automatic start until the wish changes or the adapter cycles.
    stuck: bool,
}

impl ScanSupervisor {
    /// A supervisor that wishes discovery on and knows nothing of the adapter.
    pub(crate) fn new() -> Self {
        Self {
            last: None,
            wish: true,
            discovering: false,
            hold: false,
            retried: false,
            stuck: false,
        }
    }

    /// Whether the supervisor believes discovery is running.
    pub(crate) fn is_discovering(&self) -> bool {
        self.discovering
    }

    /// Takes one input and says what to do.
    pub(crate) fn on(&mut self, input: SupInput) -> Vec<SupAction> {
        let mut out = Vec::new();
        match input {
            SupInput::Lookup(state) => {
                let ready = is_ready(&state);
                if self.stuck {
                    if ready {
                        // Still stuck: say nothing new, start nothing.
                        return out;
                    }
                    // The adapter cycled.
                    self.stuck = false;
                }
                if !ready {
                    self.retried = false;
                }
                if self.last.as_ref() != Some(&state) {
                    out.push(SupAction::Emit(ScanEvent::Adapter(state.clone())));
                }
                self.last = Some(state);
                if ready {
                    if self.wish && !self.discovering && !self.hold {
                        self.discovering = true;
                        out.push(SupAction::StartDiscovery);
                    }
                } else {
                    if self.discovering {
                        self.discovering = false;
                        out.push(SupAction::StopDiscovery);
                    }
                    out.push(SupAction::PollIn(ADAPTER_POLL));
                }
            }
            SupInput::StreamEnded => {
                self.discovering = false;
                self.hold = true;
                out.push(SupAction::Emit(ScanEvent::Stopped));
                out.push(SupAction::PollIn(ADAPTER_POLL));
            }
            SupInput::Tick => {
                let held = std::mem::take(&mut self.hold);
                if self.stuck {
                    return out;
                }
                if held || !self.last.as_ref().is_some_and(is_ready) {
                    out.push(SupAction::CheckAdapter);
                }
            }
            SupInput::Started => self.retried = false,
            SupInput::NotReady => {
                // Look at the adapter again, which tells powered off from anything else; a
                // restart waits for the next poll tick, so a NotReady that a Ready lookup follows
                // cannot spin.
                self.discovering = false;
                self.hold = true;
                out.push(SupAction::CheckAdapter);
                out.push(SupAction::PollIn(ADAPTER_POLL));
            }
            SupInput::StartBusy => self.busy(&mut out),
            SupInput::SetDiscovering(on) => {
                self.wish = on;
                self.stuck = false;
                self.retried = false;
                if !on && self.discovering {
                    self.discovering = false;
                    out.push(SupAction::StopDiscovery);
                } else if on
                    && !self.discovering
                    && !self.hold
                    && self.last.as_ref().is_some_and(is_ready)
                {
                    self.discovering = true;
                    out.push(SupAction::StartDiscovery);
                }
            }
        }
        out
    }

    /// BlueZ answered a start with busy.
    fn busy(&mut self, out: &mut Vec<SupAction>) {
        if self.retried {
            // Busy again: the orphan is not ours to clear. Say so; no more retries.
            self.retried = false;
            self.stuck = true;
            self.discovering = false;
            let state = AdapterState::ServiceUnavailable {
                error: STUCK.to_owned(),
            };
            self.last = Some(state.clone());
            out.push(SupAction::Emit(ScanEvent::Adapter(state)));
        } else {
            self.retried = true;
            self.discovering = false;
            out.push(SupAction::ClearOrphan);
            out.push(SupAction::CheckAdapter);
        }
    }
}

use std::collections::{HashSet, VecDeque};
use std::future::{Future, pending};
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};

use bluer::{
    Adapter, AdapterEvent, Address, DiscoveryFilter, DiscoveryTransport, ErrorKind,
    InternalErrorKind, Session,
};
use dc_protocol::model::Uuid128;
use futures_util::stream::{SelectAll, Stream, StreamExt};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::{MissedTickBehavior, Sleep, interval, sleep, timeout};

use crate::BoxFuture;
use crate::bluez::modalias_string;
use crate::radio::{SCAN_EVENTS, ScanSession};
use crate::redact::sanitize;

type Boxed<T> = Pin<Box<dyn Stream<Item = T> + Send>>;

/// The D-Bus errors that mean `org.bluez` is not there and cannot be started.
///
/// derived-upstream: libdbus `dbus/dbus-protocol.h` (vendored in libdbus-sys 0.2.7):
/// `DBUS_ERROR_SERVICE_UNKNOWN`, `DBUS_ERROR_NAME_HAS_NO_OWNER`, `DBUS_ERROR_NO_REPLY`; systemd
/// v259 src/libsystemd/sd-bus/bus-common-errors.h: `BUS_ERROR_NO_SUCH_UNIT`,
/// `BUS_ERROR_UNIT_MASKED`; read 2026-11-30. That D-Bus activation of a disabled or masked
/// bluetooth.service answers with the systemd names is pending owner check 13.
pub(crate) const NOT_RUNNING: [&str; 4] = [
    "org.freedesktop.DBus.Error.ServiceUnknown",
    "org.freedesktop.DBus.Error.NameHasNoOwner",
    "org.freedesktop.systemd1.NoSuchUnit",
    "org.freedesktop.systemd1.UnitMasked",
];

/// It did not answer. It may run all the same.
const NO_REPLY: &str = "org.freedesktop.DBus.Error.NoReply";

/// How long one D-Bus call may take before the scan counts the Bluetooth service as not
/// answering (bluer's own limit is 120 s, far too long for a screen that shows live rows).
pub(crate) const CALL_TIMEOUT: Duration = Duration::from_secs(5);

/// The most events held for a consumer that does not read. Past it the scan ends (its channel
/// closes, which tells the consumer every listed row is stale) rather than drop an event and
/// leave a stale list.
const OUTBOX_LIMIT: usize = 1024;

/// Sorts a bluer error into what the adapter lookup can say about it.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "bluer::ErrorKind is a foreign #[non_exhaustive] enum"
)]
fn classify(e: &bluer::Error) -> LookupFailure {
    match &e.kind {
        ErrorKind::NotFound | ErrorKind::DoesNotExist => LookupFailure::NoAdapter,
        // bluer 0.17.4 `lib.rs` maps `org.bluez.Error.NotReady` to this kind.
        ErrorKind::NotReady => LookupFailure::NotReady,
        ErrorKind::Internal(InternalErrorKind::DBus(name))
            if name == NO_REPLY || NOT_RUNNING.contains(&name.as_str()) =>
        {
            LookupFailure::ServiceUnknown
        }
        ErrorKind::Internal(InternalErrorKind::DBusConnectionLost) => LookupFailure::ServiceUnknown,
        // The last resort, over a foreign enum: logged, never shown (see `adapter_from`).
        _ => LookupFailure::Other(sanitize(&e.to_string())),
    }
}

/// Runs one D-Bus call with [`CALL_TIMEOUT`]: no answer in time is `ServiceUnknown`.
async fn call<T>(fut: impl Future<Output = bluer::Result<T>>) -> Result<T, LookupFailure> {
    match timeout(CALL_TIMEOUT, fut).await {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(e)) => Err(classify(&e)),
        Err(_elapsed) => Err(LookupFailure::ServiceUnknown),
    }
}

/// Whether a failed read of one device means the device is gone (not that BlueZ is).
fn device_is_gone(failure: &LookupFailure) -> bool {
    match failure {
        LookupFailure::NoAdapter | LookupFailure::Other(_) => true,
        // About the adapter or the service, not this device.
        LookupFailure::ServiceUnknown | LookupFailure::NotReady => false,
    }
}

/// What the spawned start returns.
pub(crate) enum StartResult {
    /// Discovery runs; dropping the stream stops it.
    Stream(Boxed<AdapterEvent>),
    /// BlueZ answered busy: a discovery client of ours exists that we hold no token for.
    Busy,
    /// Anything else.
    Failed(LookupFailure),
}

/// The calls the scan makes to BlueZ: the one seam between the scan task and bluer, so the task
/// can be tested with a scripted fake and an exact call sequence.
///
/// An exception to rule C3 (one trait per seam): this second trait has only the test fake as a
/// second implementation. It is what makes the scan task testable at all.
pub(crate) trait Backend: Send + Sync + 'static {
    /// Looks up the default adapter and whether it is powered, opening the scan's D-Bus
    /// connection first when there is none.
    fn lookup(&self) -> BoxFuture<'_, Result<bool, LookupFailure>>;
    /// `SetDiscoveryFilter` (classic and LE) and `StartDiscovery`, on the adapter of the last lookup
    /// (or, with none cached, one it looks up itself). The returned future is run in its own
    /// task and is never dropped half-way.
    fn start(&self) -> BoxFuture<'static, StartResult>;
    /// Drops the scan's D-Bus connection and the adapter looked up on it. The caller first drops
    /// every stream opened on it. The next `lookup` opens a fresh connection.
    fn clear_orphan(&self);
    /// Whether BlueZ says the adapter is discovering.
    fn is_discovering(&self) -> BoxFuture<'_, bool>;
    /// Reads one device. `Ok(None)`: it is gone. `Err`: BlueZ did not answer.
    fn facts(&self, address: Address) -> BoxFuture<'_, Result<Option<Facts>, LookupFailure>>;
    /// A stream that yields `address` whenever one of its properties changes.
    fn watch(&self, address: Address) -> BoxFuture<'_, Option<Boxed<Address>>>;
}

/// The scan's own D-Bus connection and the adapter last looked up on it.
#[derive(Default)]
struct Conn {
    session: Option<Session>,
    adapter: Option<Adapter>,
}

fn lock(conn: &Mutex<Conn>) -> std::sync::MutexGuard<'_, Conn> {
    conn.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Looks the default adapter up on the scan's connection, opening the connection first when
/// there is none, and caches what it found (a failed lookup caches no adapter).
async fn look_up(conn: &Mutex<Conn>) -> Result<Adapter, LookupFailure> {
    let open = lock(conn).session.clone();
    let session = if let Some(session) = open {
        session
    } else {
        let fresh = call(Session::new()).await?;
        // Another lookup may have opened one meanwhile: keep that one.
        lock(conn).session.get_or_insert(fresh).clone()
    };
    let found = call(crate::bluez::adapters::preferred(&session)).await;
    lock(conn).adapter = found.as_ref().ok().cloned();
    found
}

/// [`Backend`] over bluer, on a D-Bus connection of the scan's own (not the transport's).
///
/// Dropping the last clone of a bluer `Session` (and of every `Adapter` and stream opened on it)
/// closes the connection, but not at once. Measured on one machine (bluer 0.17.4, bluetoothd
/// 5.85, 2026-11-30; throwaway probe): with no call in flight the bus name went after about 30 s,
/// and when a discovery token was dropped with it, after about 120 s. The `StopDiscovery` that
/// token sends still went out at once (`Discovering: no` after about 50 ms, in either drop
/// order). The causes are read from bluer's source, not measured: its event task waits out three
/// 10 s `RemoveMatch` calls once the I/O task is aborted, and its stop task waits up to its 120 s
/// `TIMEOUT` for the `StopDiscovery` reply.
struct BluerBackend {
    conn: Arc<Mutex<Conn>>,
}

impl BluerBackend {
    fn adapter(&self) -> Option<Adapter> {
        lock(&self.conn).adapter.clone()
    }
}

impl Backend for BluerBackend {
    fn lookup(&self) -> BoxFuture<'_, Result<bool, LookupFailure>> {
        Box::pin(async move {
            let adapter = look_up(&self.conn).await?;
            let on = call(adapter.is_powered()).await;
            if on.is_err() {
                lock(&self.conn).adapter = None;
            }
            on
        })
    }

    fn start(&self) -> BoxFuture<'static, StartResult> {
        let cached = self.adapter();
        let conn = Arc::clone(&self.conn);
        Box::pin(async move {
            // No adapter cached (a wish change dropped the lookup after a cleared orphan): look
            // it up here rather than report a "No adapter" that is not so.
            let adapter = match cached {
                Some(adapter) => adapter,
                None => match look_up(&conn).await {
                    Ok(adapter) => adapter,
                    Err(failure) => return StartResult::Failed(failure),
                },
            };
            drop(conn);
            let started = async {
                adapter.set_discovery_filter(discovery_filter()).await?;
                adapter.discover_devices().await
            }
            .await;
            match started {
                Ok(stream) => StartResult::Stream(Box::pin(stream)),
                Err(e) if is_busy(&e) => StartResult::Busy,
                Err(e) => StartResult::Failed(classify(&e)),
            }
        })
    }

    /// bluer 0.17.4 cannot send a bare `StopDiscovery` (only the token of a discovery it started
    /// can), so the orphan cannot be stopped by name. Its client is this connection, though:
    /// once the connection closes, BlueZ's disconnect watch removes it (`discovery_disconnect`,
    /// src/adapter.c at 79162c10). This drops the scan's `Session` and `Adapter`; the scan task
    /// has already dropped its streams. The connection then closes, measured at about 30 s
    /// with no call in flight (see [`BluerBackend`]), and the orphan should go with it (inferred:
    /// no real orphan was reproduced on a bluer connection). Until then BlueZ may keep
    /// discovering after a pause. The next lookup opens a fresh connection, a new BlueZ client.
    fn clear_orphan(&self) {
        let old = std::mem::take(&mut *lock(&self.conn));
        drop(old);
    }

    fn is_discovering(&self) -> BoxFuture<'_, bool> {
        Box::pin(async move {
            match self.adapter() {
                Some(adapter) => call(adapter.is_discovering()).await.unwrap_or(false),
                None => false,
            }
        })
    }

    fn facts(&self, address: Address) -> BoxFuture<'_, Result<Option<Facts>, LookupFailure>> {
        Box::pin(async move {
            match self.adapter() {
                Some(adapter) => read_facts(&adapter, address).await,
                None => Ok(None),
            }
        })
    }

    fn watch(&self, address: Address) -> BoxFuture<'_, Option<Boxed<Address>>> {
        Box::pin(async move {
            let device = self.adapter()?.device(address).ok()?;
            let events = timeout(CALL_TIMEOUT, device.events()).await.ok()?.ok()?;
            let stream: Boxed<Address> = Box::pin(events.map(move |_| address));
            Some(stream)
        })
    }
}

/// Reads what the filter needs about one device. `Ok(None)` when the device is gone (the caller
/// unlists it, never keeps it as still nearby); `Err` when BlueZ did not answer.
async fn read_facts(adapter: &Adapter, address: Address) -> Result<Option<Facts>, LookupFailure> {
    let Ok(device) = adapter.device(address) else {
        return Ok(None);
    };
    macro_rules! read {
        ($e:expr) => {
            match call($e).await {
                Ok(v) => v,
                Err(f) if device_is_gone(&f) => return Ok(None),
                Err(f) => return Err(f),
            }
        };
    }
    let rssi = read!(device.rssi());
    let mut nearby = Nearby {
        addr: BtAddr(address.0),
        name: None,
        class: read!(device.class()),
        uuids: Vec::new(),
        modalias: None,
        appearance: None,
        paired: false,
    };
    // A row held through a pause (no RSSI) still follows its Paired property (wf2 review N1).
    nearby.paired = read!(device.is_paired());
    if rssi.is_some() {
        nearby.name = read!(device.name());
        let mut uuids: Vec<Uuid128> = read!(device.uuids())
            .unwrap_or_default()
            .iter()
            .map(|u| Uuid128(*u.as_bytes()))
            .collect();
        uuids.sort_by_key(|u| u.0);
        nearby.uuids = uuids;
        nearby.appearance = read!(device.appearance());
        // A malformed modalias is an unknown one.
        nearby.modalias = match call(device.modalias()).await {
            Ok(m) => m.map(|m| modalias_string(&m.source, m.vendor, m.product, m.device)),
            Err(f @ (LookupFailure::ServiceUnknown | LookupFailure::NotReady)) => return Err(f),
            Err(LookupFailure::NoAdapter | LookupFailure::Other(_)) => None,
        };
    }
    Ok(Some(Facts { nearby, rssi }))
}

/// Starts a scan, its tasks running on `runtime`, on a D-Bus connection of its own that its task
/// opens on the first lookup. Dropping the [`ScanSession`] (or its event receiver) ends the task,
/// which drops the discovery stream (so `StopDiscovery` goes out) and the connection (which
/// closes later, see [`BluerBackend`]).
///
/// The returned session's event channel closing means the scan has ended and **every row listed
/// so far is stale**: the consumer must clear its list (not keep it as current) and may open a
/// new scan. A channel that closes is never a quiet "nothing changed".
pub(crate) fn scan(runtime: &Handle) -> BoxFuture<'_, ScanSession> {
    Box::pin(async move {
        let backend = BluerBackend {
            conn: Arc::default(),
        };
        spawn_scan(Arc::new(backend), runtime)
    })
}

/// Runs the scan task over `backend`.
fn spawn_scan(backend: Arc<dyn Backend>, runtime: &Handle) -> ScanSession {
    let (tx, rx) = mpsc::channel(SCAN_EVENTS);
    let (wish_tx, wish_rx) = watch::channel(true);
    runtime.spawn(run(backend, tx, wish_rx));
    ScanSession::new(rx, wish_tx)
}

/// The scan task's state; the decisions are in [`ScanSupervisor`] and [`SeenFilter`].
struct Run {
    backend: Arc<dyn Backend>,
    tx: mpsc::Sender<ScanEvent>,
    /// Events not yet accepted by the channel. Queuing here, not awaiting the channel, keeps the
    /// task answering the wish watch while the consumer is not reading.
    outbox: VecDeque<ScanEvent>,
    /// Inputs for the supervisor that a dropped piece of work must not lose.
    inputs: VecDeque<SupInput>,
    supervisor: ScanSupervisor,
    filter: SeenFilter,
    /// The discovery stream; dropping it stops discovery.
    discovery: Option<Boxed<AdapterEvent>>,
    /// One stream of "this device's properties changed" per candidate device.
    devices: SelectAll<Boxed<Address>>,
    tracked: HashSet<Address>,
    timer: Option<Pin<Box<Sleep>>>,
    tracker: StartTracker,
    /// The result of the spawned start. Owned here, not by a select arm that can be dropped.
    starting: Option<oneshot::Receiver<StartResult>>,
    /// When the start in flight counts as "did not answer" (it is left to finish all the same).
    start_deadline: Option<Pin<Box<Sleep>>>,
    /// Whether a missing RSSI unlists a row now (paused, or the grace after a resume).
    rssi: RssiHold,
    /// The last unnamed error text logged, so a failure that persists is logged once.
    logged: Option<String>,
}

/// What the loop reacts to.
enum Ev {
    Wish(bool),
    Adapter(Option<AdapterEvent>),
    Device(Address),
    Timer,
    Sweep,
    Input(SupInput),
    StartReturned(Result<StartResult, oneshot::error::RecvError>),
}

impl Run {
    fn send(&mut self, event: ScanEvent) {
        self.outbox.push_back(event);
    }

    async fn lookup(&mut self) -> AdapterState {
        let lookup = self.backend.lookup().await;
        self.adapter_state(&lookup)
    }

    /// [`adapter_from`], logging an unnamed error's (masked) text once per distinct text: it is
    /// never shown, so the log is the only place it goes.
    fn adapter_state(&mut self, lookup: &Result<bool, LookupFailure>) -> AdapterState {
        match lookup {
            Err(LookupFailure::Other(text)) => {
                if self.logged.as_ref() != Some(text) {
                    tracing::warn!(
                        error = %text,
                        "BlueZ call failed with an unnamed error; shown as the service not answering"
                    );
                    self.logged = Some(text.clone());
                }
            }
            Ok(_) => self.logged = None,
            Err(
                LookupFailure::ServiceUnknown | LookupFailure::NoAdapter | LookupFailure::NotReady,
            ) => {}
        }
        adapter_from(lookup)
    }

    /// The supervisor input for a failed call: `NotReady` looks at the adapter again.
    fn failed(&mut self, failure: LookupFailure) -> SupInput {
        match failure {
            LookupFailure::NotReady => SupInput::NotReady,
            LookupFailure::ServiceUnknown | LookupFailure::NoAdapter | LookupFailure::Other(_) => {
                SupInput::Lookup(self.adapter_state(&Err(failure)))
            }
        }
    }

    /// Starts discovery in its own task, which is never cancelled: a start dropped after
    /// BlueZ got `StartDiscovery` would leave a discovery session that nothing stops. The result
    /// comes back through `starting`; one that nobody wants any more is dropped there.
    fn start(&mut self) {
        if !self.tracker.begin() {
            return;
        }
        let start = self.backend.start();
        let (done, rx) = oneshot::channel();
        tokio::spawn(async move {
            // A closed scan drops the result here, and with it the stream.
            let _ = done.send(start.await);
        });
        self.starting = Some(rx);
        self.start_deadline = Some(Box::pin(sleep(CALL_TIMEOUT)));
    }

    /// A spawned start returned. Runs synchronously, outside any race, so a result can never be
    /// dropped unhandled.
    fn start_returned(&mut self, result: Result<StartResult, oneshot::error::RecvError>) {
        self.starting = None;
        self.start_deadline = None;
        // A start nobody wants any more (paused or closed meanwhile) is dropped here, which
        // drops bluer's token and so sends StopDiscovery.
        if !self.tracker.finished() {
            return;
        }
        let input = match result {
            Ok(StartResult::Stream(stream)) => {
                self.discovery = Some(stream);
                // The grace after a pause runs from here, not from the wish (wf2 review m3).
                self.rssi = self.rssi.wish(true, Instant::now());
                SupInput::Started
            }
            Ok(StartResult::Busy) => SupInput::StartBusy,
            Ok(StartResult::Failed(failure)) => self.failed(failure),
            Err(_) => SupInput::Lookup(adapter_from(&Err(LookupFailure::ServiceUnknown))),
        };
        self.inputs.push_back(input);
    }

    /// Feeds `input` to the supervisor and runs what it asks, and what that leads to.
    async fn feed(&mut self, input: SupInput) {
        self.inputs.push_back(input);
        while let Some(input) = self.inputs.pop_front() {
            for action in self.supervisor.on(input) {
                match action {
                    SupAction::Emit(event) => {
                        let left_ready = match &event {
                            ScanEvent::Adapter(state) => !is_ready(state),
                            ScanEvent::Found(_)
                            | ScanEvent::Changed(_)
                            | ScanEvent::Gone(_)
                            | ScanEvent::Stopped => false,
                        };
                        self.send(event);
                        if left_ready {
                            // Nothing is nearby while the adapter is off or gone.
                            self.devices = SelectAll::new();
                            self.tracked.clear();
                            for gone in self.filter.drain_gone() {
                                self.send(gone);
                            }
                        }
                    }
                    SupAction::StartDiscovery => self.start(),
                    SupAction::StopDiscovery => {
                        self.discovery = None;
                        self.tracker.abandon();
                    }
                    SupAction::ClearOrphan => {
                        // Everything that holds the old connection goes before it, so that it
                        // can close. Listed rows stay listed; the sweep re-reads and re-watches
                        // them on the fresh connection.
                        self.discovery = None;
                        self.devices = SelectAll::new();
                        self.tracked.clear();
                        self.backend.clear_orphan();
                    }
                    SupAction::CheckAdapter => {
                        let state = self.lookup().await;
                        self.inputs.push_back(SupInput::Lookup(state));
                    }
                    SupAction::PollIn(after) => self.timer = Some(Box::pin(sleep(after))),
                }
            }
        }
    }

    /// Re-reads one device and sends what the filter makes of it.
    async fn refresh(&mut self, address: Address) {
        let facts = match self.backend.facts(address).await {
            Ok(facts) => facts,
            Err(failure) => {
                // BlueZ did not answer (which also unlists every row), or the adapter is not
                // ready (which looks at it again).
                let input = self.failed(failure);
                self.feed(input).await;
                return;
            }
        };
        let event = if let Some(facts) = facts {
            // Every device is watched: one BlueZ knows with no RSSI yet is listed once it is heard.
            if self.tracked.insert(address) {
                // A device that cannot be watched is not watched; the sweep still re-reads it.
                if let Some(stream) = self.backend.watch(address).await {
                    self.devices.push(stream);
                }
            }
            self.filter.update(facts, self.rssi.held(Instant::now()))
        } else {
            self.tracked.remove(&address);
            self.filter.removed(BtAddr(address.0))
        };
        if let Some(event) = event {
            self.send(event);
        }
    }

    async fn handle(&mut self, ev: Ev) {
        match ev {
            Ev::Wish(on) => {
                // Before the stream is dropped: the pause invalidates every RSSI. A resume is
                // held until discovery has actually restarted (`start_returned`).
                if !on {
                    self.rssi = self.rssi.wish(false, Instant::now());
                }
                self.feed(SupInput::SetDiscovering(on)).await;
            }
            Ev::Adapter(Some(AdapterEvent::DeviceAdded(address))) | Ev::Device(address) => {
                self.refresh(address).await;
            }
            Ev::Adapter(Some(AdapterEvent::DeviceRemoved(address))) => {
                self.tracked.remove(&address);
                if let Some(event) = self.filter.removed(BtAddr(address.0)) {
                    self.send(event);
                }
            }
            // The stream ends by itself on `Discovering(false)`; nothing else matters here.
            Ev::Adapter(Some(AdapterEvent::PropertyChanged(_))) => {}
            Ev::Adapter(None) => {
                self.discovery = None;
                self.feed(SupInput::StreamEnded).await;
            }
            Ev::Timer => self.feed(SupInput::Tick).await,
            Ev::Sweep => self.sweep().await,
            Ev::Input(input) => self.feed(input).await,
            // Taken in `run`, before the race; never reaches `handle`.
            Ev::StartReturned(result) => self.start_returned(result),
        }
    }

    /// Confirms the adapter is still there and ready (the discovery stream can end silently when
    /// bluetoothd restarts), that BlueZ still says it is discovering when we think it is, and that
    /// each listed device still has an RSSI (bluer does not report a property BlueZ invalidates).
    /// None of these may leave a stale row or a dead scan.
    async fn sweep(&mut self) {
        let state = self.lookup().await;
        let ready = is_ready(&state);
        self.feed(SupInput::Lookup(state)).await;
        if !ready {
            return;
        }
        if self.supervisor.is_discovering() && !self.tracker.pending() {
            let discovering = self.backend.is_discovering().await;
            if self.discovery.is_none() || !discovering {
                self.discovery = None;
                self.feed(SupInput::StreamEnded).await;
            }
        }
        for addr in self.filter.listed() {
            // An earlier refresh may have unlisted everything (BlueZ did not answer).
            if self.filter.listed().contains(&addr) {
                self.refresh(Address::new(addr.0)).await;
            }
        }
    }
}

/// The next event of the discovery stream; waits forever while there is none.
async fn next_adapter_event(stream: &mut Option<Boxed<AdapterEvent>>) -> Option<AdapterEvent> {
    match stream {
        Some(stream) => stream.next().await,
        None => pending().await,
    }
}

/// Waits for the poll timer; forever while none is set.
async fn timer_fired(timer: &mut Option<Pin<Box<Sleep>>>) {
    match timer {
        Some(sleep) => {
            sleep.as_mut().await;
            *timer = None;
        }
        None => pending().await,
    }
}

/// The result of the spawned start; waits forever while none is in flight. The receiver stays in
/// `starting` until the result is ready, and a select arm that wins takes it in one synchronous
/// step (`start_returned`), so a result is never consumed and then lost.
async fn next_start(
    starting: &mut Option<oneshot::Receiver<StartResult>>,
) -> Result<StartResult, oneshot::error::RecvError> {
    match starting {
        Some(rx) => rx.await,
        None => pending().await,
    }
}

/// Handles `ev` unless the wish changes first. `None`: handled. `Some(None)`: the session was
/// closed. `Some(Some(on))`: the wish changed to `on` (the work is dropped).
async fn work_or_wish(
    run: &mut Run,
    ev: Ev,
    wish: &mut watch::Receiver<bool>,
    acted: &mut bool,
) -> Option<Option<bool>> {
    let work = run.handle(ev);
    tokio::pin!(work);
    loop {
        tokio::select! {
            () = &mut work => return None,
            changed = wish.changed() => {
                if changed.is_err() {
                    return Some(None);
                }
                let on = *wish.borrow_and_update();
                if on != *acted {
                    *acted = on;
                    return Some(Some(on));
                }
            }
        }
    }
}

/// The scan task. It ends when the receiver or the [`ScanSession`] is dropped.
async fn run(
    backend: Arc<dyn Backend>,
    tx: mpsc::Sender<ScanEvent>,
    mut wish: watch::Receiver<bool>,
) {
    let mut run = Run {
        backend,
        tx,
        outbox: VecDeque::new(),
        inputs: VecDeque::new(),
        supervisor: ScanSupervisor::new(),
        filter: SeenFilter::default(),
        discovery: None,
        devices: SelectAll::new(),
        tracked: HashSet::new(),
        timer: None,
        tracker: StartTracker::default(),
        starting: None,
        start_deadline: None,
        rssi: RssiHold::Counts,
        logged: None,
    };
    let mut sweep = interval(ADAPTER_POLL);
    sweep.set_missed_tick_behavior(MissedTickBehavior::Delay);
    sweep.reset();
    let mut next = Some(Ev::Timer);
    // The wish last acted on: a change to the same value is not a change (M12).
    let mut acted = true;
    loop {
        if run.outbox.len() > OUTBOX_LIMIT {
            return;
        }
        if next.is_none() {
            next = run.inputs.pop_front().map(Ev::Input);
        }
        let ev = if let Some(ev) = next.take() {
            ev
        } else {
            tokio::select! {
                changed = wish.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    let on = *wish.borrow_and_update();
                    if on == acted {
                        continue;
                    }
                    acted = on;
                    Ev::Wish(on)
                }
                () = run.tx.closed() => return,
                Ok(permit) = run.tx.reserve(), if !run.outbox.is_empty() => {
                    if let Some(event) = run.outbox.pop_front() {
                        permit.send(event);
                    }
                    continue;
                }
                event = next_adapter_event(&mut run.discovery) => Ev::Adapter(event),
                Some(address) = run.devices.next(), if !run.devices.is_empty() => {
                    Ev::Device(address)
                }
                () = timer_fired(&mut run.timer) => Ev::Timer,
                () = timer_fired(&mut run.start_deadline) => {
                    run.start_deadline = None;
                    run.inputs.push_back(SupInput::Lookup(adapter_from(&Err(
                        LookupFailure::ServiceUnknown,
                    ))));
                    continue;
                }
                result = next_start(&mut run.starting) => Ev::StartReturned(result),
                _ = sweep.tick() => Ev::Sweep,
            }
        };
        // A returned start is taken here, synchronously and outside the race below: nothing can
        // drop its result unhandled, so the tracker never stays pending.
        if let Ev::StartReturned(result) = ev {
            run.start_returned(result);
            continue;
        }
        // A change of the wish (or the session closing) is acted on while a call is in flight:
        // the work is dropped and the newest wish handled at once. A start is not "work" here:
        // it runs in its own task and its result is taken outside this race.
        match work_or_wish(&mut run, ev, &mut wish, &mut acted).await {
            None => {}
            Some(None) => return,
            Some(Some(on)) => next = Some(Ev::Wish(on)),
        }
    }
}

#[cfg(test)]
mod tests {
    use bluer::{ErrorKind, InternalErrorKind};

    use futures_util::Stream;

    use super::*;

    const ADDR: BtAddr = BtAddr([0x10, 0x20, 0x30, 0x40, 0x50, 0x60]);

    /// A device seen with `rssi`, with a Class of Device. The filter does not look at the
    /// address type (bluer reads BlueZ "public" as `LePublic`, never `BrEdr`).
    fn facts(rssi: Option<i16>) -> Facts {
        Facts {
            nearby: Nearby {
                addr: ADDR,
                name: Some("Buds".to_owned()),
                class: Some(0x0024_0404),
                uuids: Vec::new(),
                modalias: None,
                appearance: None,
                paired: false,
            },
            rssi,
        }
    }

    // derived-doc: as the module doc (BlueZ doc/org.bluez.Device.rst `RSSI`, optional, "inquiry
    // or advertising", commit 79162c10, read 2026-11-30). That a remembered device comes with no
    // RSSI is pending the observed fixture (review check 2).
    #[test]
    fn remembered_devices_are_not_listed_until_seen() {
        let mut f = SeenFilter::default();
        assert_eq!(f.update(facts(None), false), None);
        let found = f.update(facts(Some(-60)), false);
        assert_eq!(found, Some(ScanEvent::Found(facts(None).nearby)));
        assert_eq!(f.listed(), vec![ADDR]);
    }

    #[test]
    fn gone_removes_the_row() {
        let mut f = SeenFilter::default();
        f.update(facts(Some(-60)), false);
        assert_eq!(f.removed(ADDR), Some(ScanEvent::Gone(ADDR)));
        assert_eq!(f.removed(ADDR), None);

        f.update(facts(Some(-60)), false);
        assert_eq!(f.update(facts(None), false), Some(ScanEvent::Gone(ADDR)));
        assert_eq!(f.listed(), Vec::new());
    }

    // derived-doc: BlueZ doc/org.bluez.Device.rst `AddressType` ("public" for BR/EDR and
    // dual-mode devices; bluer parses "public" as `LePublic`, "random" as `LeRandom`) and
    // doc/org.bluez.Adapter.rst `SetDiscoveryFilter`, commit 79162c10, read 2026-11-30. That a
    // Class marks a BR/EDR inquiry result is unverified, pending the observed fixture. This
    // replaces `le_only_entries_are_ignored`, whose `LePublic` assertion encoded a misreading
    // (review C1): a real BR/EDR headphone reports AddressType "public".
    #[test]
    fn a_public_address_device_with_a_class_and_rssi_is_listed() {
        let mut f = SeenFilter::default();
        let found = f.update(facts(Some(-45)), false);
        assert_eq!(found, Some(ScanEvent::Found(facts(None).nearby)));
        assert_eq!(f.listed(), vec![ADDR]);
    }

    /// A device with no Class of Device, as one heard over Bluetooth LE only has.
    fn le_facts(rssi: Option<i16>) -> Facts {
        let mut le = facts(rssi);
        le.nearby.class = None;
        le
    }

    // derived-doc: BlueZ doc/org.bluez.Device.rst `Class` and `RSSI`, both optional, and src/adapter.c
    // `btd_adapter_device_found`, which sets the Class only when the report carries one, so a device that
    // announces itself over Bluetooth LE has an RSSI and no Class (commit 51e6460b, read 2027-01-01). The
    // owner asked for such devices to be listed (2027-01-01); this replaces
    // `le_devices_without_a_class_are_not_listed`, which held the rule that hid them.
    #[test]
    fn a_device_without_a_class_is_listed_while_it_has_an_rssi() {
        let mut f = SeenFilter::default();
        assert_eq!(
            f.update(le_facts(Some(-40)), false),
            Some(ScanEvent::Found(le_facts(None).nearby))
        );
        assert_eq!(f.listed(), vec![ADDR]);
        assert_eq!(f.update(le_facts(None), false), Some(ScanEvent::Gone(ADDR)));
        // Known to BlueZ and not heard in this scan: not listed.
        assert_eq!(f.update(le_facts(None), false), None);
    }

    // As the module doc's pause rule: BlueZ invalidates every RSSI when discovery stops, for a
    // device heard over Bluetooth LE as for any other (src/adapter.c `discovery_cleanup`).
    #[test]
    fn a_held_row_without_a_class_stays_through_a_pause() {
        let mut f = SeenFilter::default();
        f.update(le_facts(Some(-40)), false);
        assert_eq!(f.update(le_facts(None), true), None);
        assert_eq!(f.listed(), vec![ADDR]);
    }

    // derived-doc: BlueZ doc/org.bluez.Adapter.rst `SetDiscoveryFilter` Transport "auto" ("use LE,
    // BREDR, or both") and src/adapter.c `merge_discovery_filters`, which treats a filter with no
    // UUIDs, RSSI, pathloss or pattern, with the adapter's own scan type and no duplicate data, as a
    // plain discovery: LE devices are then reported only while they announce that they are
    // discoverable (`device_is_discoverable`), so beacons stay out (commit 51e6460b, read
    // 2027-01-01).
    #[test]
    fn discovery_asks_for_classic_and_low_energy_and_nothing_else() {
        let filter = discovery_filter();
        assert_eq!(filter.transport, DiscoveryTransport::Auto);
        assert!(!filter.duplicate_data);
        assert!(!filter.discoverable);
        assert!(filter.uuids.is_empty());
        assert_eq!(filter.rssi, None);
        assert_eq!(filter.pathloss, None);
        assert_eq!(filter.pattern, None);
    }

    #[test]
    fn a_listed_device_that_loses_its_class_is_gone() {
        let mut f = SeenFilter::default();
        f.update(facts(Some(-45)), false);
        let mut lost = facts(Some(-45));
        lost.nearby.class = None;
        assert_eq!(f.update(lost, false), Some(ScanEvent::Gone(ADDR)));
    }

    #[test]
    fn a_changed_listed_device_is_changed_once() {
        let mut f = SeenFilter::default();
        f.update(facts(Some(-60)), false);
        // an RSSI-only change is not a change of the row
        assert_eq!(f.update(facts(Some(-50)), false), None);
        let mut renamed = facts(Some(-50));
        renamed.nearby.name = Some("Buds Pro".to_owned());
        assert_eq!(
            f.update(renamed.clone(), false),
            Some(ScanEvent::Changed(renamed.nearby))
        );
    }

    #[test]
    fn leaving_ready_unlists_every_row() {
        let mut f = SeenFilter::default();
        f.update(facts(Some(-60)), false);
        assert_eq!(f.drain_gone(), vec![ScanEvent::Gone(ADDR)]);
        assert_eq!(f.listed(), Vec::new());
        assert_eq!(f.drain_gone(), Vec::new());
    }

    // I2 ruling: a held missing RSSI keeps a listed row exactly as it was.
    #[test]
    fn a_held_row_without_rssi_stays_untouched() {
        let mut f = SeenFilter::default();
        f.update(facts(Some(-60)), false);
        let mut partial = facts(None);
        partial.nearby.name = None;
        assert_eq!(f.update(partial.clone(), true), None);
        assert_eq!(f.listed(), vec![ADDR]);
        // the paired flag still follows BlueZ while held (wf2 review N1), the rest is kept
        let mut bonded = partial.clone();
        bonded.nearby.paired = true;
        let mut kept = facts(Some(-60)).nearby;
        kept.paired = true;
        assert_eq!(f.update(bonded, true), Some(ScanEvent::Changed(kept)));
        partial.nearby.paired = true;
        let mut paired_back = facts(Some(-55));
        paired_back.nearby.paired = true;
        // the RSSI back with the same facts is no change
        assert_eq!(f.update(paired_back, true), None);
        // a row never listed is not listed for being held
        let mut g = SeenFilter::default();
        assert_eq!(g.update(facts(None), true), None);
        assert_eq!(g.listed(), Vec::new());
        // losing the Class, or the object, is still Gone while held
        let mut lost = facts(None);
        lost.nearby.class = None;
        assert_eq!(f.update(lost, true), Some(ScanEvent::Gone(ADDR)));
        f.update(facts(Some(-60)), false);
        assert_eq!(f.removed(ADDR), Some(ScanEvent::Gone(ADDR)));
        // not held: unlisted
        f.update(facts(Some(-60)), false);
        assert_eq!(f.update(partial, false), Some(ScanEvent::Gone(ADDR)));
    }

    // I2 ruling: paused holds; a resume holds for RESUME_GRACE (10 s, dc-api LISTED_WITHIN).
    #[test]
    fn rssi_hold_follows_the_wish_and_the_grace() {
        assert_eq!(RESUME_GRACE, Duration::from_secs(10));
        let t0 = Instant::now();
        let at = |s: u64| t0.checked_add(Duration::from_secs(s)).unwrap();
        let on = RssiHold::Counts;
        assert!(!on.held(t0));
        assert_eq!(
            on.wish(true, t0),
            RssiHold::Counts,
            "no grace without a pause"
        );
        let paused = on.wish(false, t0);
        assert!(paused.held(at(1000)));
        let resumed = paused.wish(true, at(30));
        assert!(resumed.held(at(39)));
        assert!(!resumed.held(at(40)));
        // a second resume signal does not extend the grace
        assert_eq!(resumed.wish(true, at(35)), resumed);
        assert_eq!(resumed.wish(false, at(35)), RssiHold::Paused);
    }

    #[test]
    fn not_ready_looks_again_and_waits_for_the_next_poll() {
        let mut s = ScanSupervisor::new();
        assert_eq!(
            s.on(SupInput::Lookup(AdapterState::Ready)),
            vec![adapter(AdapterState::Ready), SupAction::StartDiscovery]
        );
        assert_eq!(
            s.on(SupInput::NotReady),
            vec![SupAction::CheckAdapter, SupAction::PollIn(ADAPTER_POLL)]
        );
        // a Ready lookup right after does not start again at once
        assert_eq!(s.on(SupInput::Lookup(AdapterState::Ready)), Vec::new());
        assert_eq!(s.on(SupInput::Tick), vec![SupAction::CheckAdapter]);
        assert_eq!(
            s.on(SupInput::Lookup(AdapterState::Ready)),
            vec![SupAction::StartDiscovery]
        );
    }

    // derived-doc: Task 9 "BlueZ scan rules" (spec §5.1) and mock :1159, commit ad7aa27; the
    // `Other` case: the I3 ruling.
    #[test]
    fn adapter_lookups_map_to_states() {
        assert_eq!(adapter_from(&Ok(true)), AdapterState::Ready);
        assert_eq!(adapter_from(&Ok(false)), AdapterState::PoweredOff);
        assert_eq!(
            adapter_from(&Err(LookupFailure::NoAdapter)),
            AdapterState::NoAdapter
        );
        assert_eq!(
            adapter_from(&Err(LookupFailure::ServiceUnknown)),
            AdapterState::ServiceUnavailable {
                error: "the Bluetooth service did not answer".to_owned()
            }
        );
        // The I3 ruling (whole-branch review A) replaces the raw text this used to expect:
        // an unnamed error is logged, and the screen gets the mock's generic line.
        assert_eq!(
            adapter_from(&Err(LookupFailure::Other("boom".to_owned()))),
            AdapterState::ServiceUnavailable {
                error: "the Bluetooth service did not answer".to_owned()
            }
        );
    }

    fn err(kind: ErrorKind, message: &str) -> bluer::Error {
        bluer::Error {
            kind,
            message: message.to_owned(),
        }
    }

    // derived-upstream: bluer 0.17.4 `lib.rs` (`From<dbus::Error>`: the D-Bus error name is
    // kept as `InternalErrorKind::DBus(name)`), and the standard D-Bus error names
    // `org.freedesktop.DBus.Error.ServiceUnknown` and `NoReply`. The D-Bus specification page
    // itself was not read for this task.
    #[test]
    fn bluer_errors_are_sorted_for_the_adapter_lookup() {
        let dbus = |name: &str| ErrorKind::Internal(InternalErrorKind::DBus(name.to_owned()));
        assert_eq!(
            classify(&err(dbus("org.freedesktop.DBus.Error.ServiceUnknown"), "")),
            LookupFailure::ServiceUnknown
        );
        assert_eq!(
            classify(&err(dbus("org.freedesktop.DBus.Error.NoReply"), "")),
            LookupFailure::ServiceUnknown
        );
        assert_eq!(
            classify(&err(
                ErrorKind::Internal(InternalErrorKind::DBusConnectionLost),
                ""
            )),
            LookupFailure::ServiceUnknown
        );
        assert_eq!(
            classify(&err(ErrorKind::NotFound, "")),
            LookupFailure::NoAdapter
        );
        // an address in an unexpected error never reaches the state text
        let shown = format!(
            "{:?}",
            classify(&err(ErrorKind::Failed, "no 10:20:30:40:50:60 here"))
        );
        assert!(!shown.contains("10:20"), "{shown}");
    }

    fn adapter(s: AdapterState) -> SupAction {
        SupAction::Emit(ScanEvent::Adapter(s))
    }

    fn unavailable() -> AdapterState {
        AdapterState::ServiceUnavailable {
            error: "the Bluetooth service did not answer".to_owned(),
        }
    }

    #[test]
    fn supervisor_polls_until_the_adapter_returns() {
        let mut s = ScanSupervisor::new();
        assert_eq!(
            s.on(SupInput::Lookup(unavailable())),
            vec![adapter(unavailable()), SupAction::PollIn(ADAPTER_POLL)]
        );
        // still unavailable: no repeat of the state, keep polling
        assert_eq!(
            s.on(SupInput::Lookup(unavailable())),
            vec![SupAction::PollIn(ADAPTER_POLL)]
        );
        assert_eq!(s.on(SupInput::Tick), vec![SupAction::CheckAdapter]);
        assert_eq!(
            s.on(SupInput::Lookup(AdapterState::Ready)),
            vec![adapter(AdapterState::Ready), SupAction::StartDiscovery]
        );
        // ready: no polling, and a stray tick does nothing
        assert_eq!(s.on(SupInput::Tick), Vec::new());
    }

    #[test]
    fn stream_end_is_stopped_not_empty() {
        let mut s = ScanSupervisor::new();
        s.on(SupInput::Lookup(AdapterState::Ready));
        // I3: the re-check comes after ADAPTER_POLL, never at once
        assert_eq!(
            s.on(SupInput::StreamEnded),
            vec![
                SupAction::Emit(ScanEvent::Stopped),
                SupAction::PollIn(ADAPTER_POLL)
            ]
        );
        assert_eq!(s.on(SupInput::Tick), vec![SupAction::CheckAdapter]);
        // still ready after the re-check: discovery restarts, the state is not repeated
        assert_eq!(
            s.on(SupInput::Lookup(AdapterState::Ready)),
            vec![SupAction::StartDiscovery]
        );
        // the adapter went off with the stream: the state says so
        s.on(SupInput::StreamEnded);
        assert_eq!(
            s.on(SupInput::Lookup(AdapterState::PoweredOff)),
            vec![
                adapter(AdapterState::PoweredOff),
                SupAction::PollIn(ADAPTER_POLL)
            ]
        );
    }

    // I3 (review): a sweep lookup or a wish change between a stream end and the poll must not
    // restart discovery early, and two stream ends in a row restart once per poll.
    #[test]
    fn restarts_after_stopped_are_throttled_to_one_per_poll() {
        let mut s = ScanSupervisor::new();
        s.on(SupInput::Lookup(AdapterState::Ready));
        s.on(SupInput::StreamEnded);
        assert_eq!(s.on(SupInput::Lookup(AdapterState::Ready)), Vec::new());
        assert_eq!(s.on(SupInput::SetDiscovering(true)), Vec::new());
        assert_eq!(s.on(SupInput::Tick), vec![SupAction::CheckAdapter]);
        assert_eq!(
            s.on(SupInput::Lookup(AdapterState::Ready)),
            vec![SupAction::StartDiscovery]
        );
        // it ends at once again: held again until the next poll
        assert_eq!(
            s.on(SupInput::StreamEnded),
            vec![
                SupAction::Emit(ScanEvent::Stopped),
                SupAction::PollIn(ADAPTER_POLL)
            ]
        );
        assert_eq!(s.on(SupInput::Lookup(AdapterState::Ready)), Vec::new());
    }

    // I4 (review): the glue asks whether the supervisor believes discovery is on.
    #[test]
    fn the_supervisor_knows_whether_discovery_is_on() {
        let mut s = ScanSupervisor::new();
        assert!(!s.is_discovering());
        s.on(SupInput::Lookup(AdapterState::Ready));
        assert!(s.is_discovering());
        s.on(SupInput::StreamEnded);
        assert!(!s.is_discovering());
    }

    #[test]
    fn a_lookup_that_leaves_ready_stops_discovery() {
        let mut s = ScanSupervisor::new();
        s.on(SupInput::Lookup(AdapterState::Ready));
        assert_eq!(
            s.on(SupInput::Lookup(AdapterState::NoAdapter)),
            vec![
                adapter(AdapterState::NoAdapter),
                SupAction::StopDiscovery,
                SupAction::PollIn(ADAPTER_POLL)
            ]
        );
    }

    #[test]
    fn supervisor_set_discovering() {
        let mut s = ScanSupervisor::new();
        // not ready yet: a wish alone starts nothing
        assert_eq!(s.on(SupInput::SetDiscovering(true)), Vec::new());
        s.on(SupInput::Lookup(AdapterState::Ready));
        assert_eq!(
            s.on(SupInput::SetDiscovering(false)),
            vec![SupAction::StopDiscovery]
        );
        assert_eq!(s.on(SupInput::SetDiscovering(false)), Vec::new());
        // paused: a re-check that finds the adapter ready does not restart it
        assert_eq!(s.on(SupInput::Lookup(AdapterState::Ready)), Vec::new());
        assert_eq!(
            s.on(SupInput::SetDiscovering(true)),
            vec![SupAction::StartDiscovery]
        );
        assert_eq!(s.on(SupInput::SetDiscovering(true)), Vec::new());
    }

    #[test]
    fn set_discovering_true_is_ignored_while_not_ready() {
        let mut s = ScanSupervisor::new();
        s.on(SupInput::Lookup(AdapterState::PoweredOff));
        assert_eq!(s.on(SupInput::SetDiscovering(false)), Vec::new());
        assert_eq!(s.on(SupInput::SetDiscovering(true)), Vec::new());
    }

    // I5: a start is never cancelled; its late result after a pause is dropped, not delivered.
    #[test]
    fn a_late_start_result_after_a_pause_is_dropped() {
        let mut t = StartTracker::default();
        assert!(t.begin());
        assert!(t.pending());
        t.abandon();
        assert!(t.pending(), "the start is still in flight");
        assert!(
            !t.finished(),
            "its stream must be dropped, which stops discovery"
        );
        assert!(!t.pending());
    }

    #[test]
    fn a_start_wanted_again_while_in_flight_is_not_spawned_twice() {
        let mut t = StartTracker::default();
        assert!(t.begin());
        t.abandon();
        assert!(!t.begin(), "the in-flight start serves the new wish");
        assert!(t.finished());
    }

    #[test]
    fn a_finished_wanted_start_is_used() {
        let mut t = StartTracker::default();
        assert!(t.begin());
        assert!(t.finished());
        assert!(t.begin(), "a new start may follow a finished one");
    }

    // derived-doc: BlueZ `src/adapter.c` (commit 79162c10) answers a second StartDiscovery from
    // one client with `btd_error_busy` (org.bluez.Error.InProgress): as read by the round-1
    // reviewer on 2026-11-30 (task-17-fix1-review.md, I5); not re-read here.
    #[test]
    fn a_busy_reply_to_start_is_recoverable() {
        assert!(is_busy(&err(ErrorKind::InProgress, "")));
        assert!(!is_busy(&err(ErrorKind::NotFound, "")));
    }

    // ---- the scan task over a scripted backend (I6, I7) ----

    use std::pin::Pin;
    use std::sync::{Arc, Mutex};
    use std::task::{Context, Poll};

    use tokio::runtime::Handle;

    /// What the fake's next `start` does.
    enum Step {
        /// Opens a discovery stream at once.
        Stream,
        /// Waits for the gate, then opens a discovery stream.
        Gated(tokio::sync::oneshot::Receiver<()>),
        /// BlueZ answers busy.
        Busy,
        /// Opens a discovery stream that yields these events and then ends.
        Ends(Vec<AdapterEvent>),
        /// Opens a discovery stream that yields these events and stays open.
        Yields(Vec<AdapterEvent>),
        /// BlueZ answers the start with this error.
        Error(bluer::Error),
    }

    /// A discovery stream that yields its events, then ends (`ends`) or stays open, and logs
    /// when it is dropped (which is what sends `StopDiscovery`).
    struct Live {
        fake: Arc<Fake>,
        events: std::collections::VecDeque<AdapterEvent>,
        ends: bool,
    }

    impl Live {
        fn open(fake: Arc<Fake>) -> Self {
            Self {
                fake,
                events: std::collections::VecDeque::new(),
                ends: false,
            }
        }
    }

    impl Stream for Live {
        type Item = AdapterEvent;
        fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<AdapterEvent>> {
            match self.events.pop_front() {
                Some(event) => Poll::Ready(Some(event)),
                None if self.ends => Poll::Ready(None),
                None => Poll::Pending,
            }
        }
    }

    impl Drop for Live {
        fn drop(&mut self) {
            self.fake.log("stream_dropped");
        }
    }

    /// A device watch that never yields and logs when it is dropped (it holds the connection it
    /// was opened on).
    struct Watched(Arc<Fake>);

    impl Stream for Watched {
        type Item = Address;
        fn poll_next(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Address>> {
            Poll::Pending
        }
    }

    impl Drop for Watched {
        fn drop(&mut self) {
            self.0.log("watch_dropped");
        }
    }

    /// The call sequence of the scripted backend: the seam of the scan task. It can start, read
    /// and watch only on an adapter that a lookup found, and `clear_orphan` drops that adapter
    /// with its connection. That is stricter than the bluer backend, whose `start` looks an
    /// adapter up itself when none is cached: the scan task must not rely on it. Lookups are not
    /// logged.
    struct Fake {
        calls: Mutex<Vec<&'static str>>,
        script: Mutex<std::collections::VecDeque<Step>>,
        /// An adapter was looked up on the current connection.
        adapter: Mutex<bool>,
        /// What reading any device gives.
        device: Mutex<Option<Facts>>,
        /// What a lookup says the adapter's `Powered` is.
        powered: Mutex<bool>,
    }

    impl Fake {
        fn new(script: Vec<Step>) -> Arc<Self> {
            Arc::new(Self {
                calls: Mutex::new(Vec::new()),
                script: Mutex::new(script.into()),
                adapter: Mutex::new(false),
                device: Mutex::new(None),
                powered: Mutex::new(true),
            })
        }

        fn with_device(script: Vec<Step>, device: Facts) -> Arc<Self> {
            let fake = Self::new(script);
            fake.device.lock().map(|mut d| *d = Some(device)).ok();
            fake
        }

        fn log(&self, call: &'static str) {
            self.calls.lock().map(|mut c| c.push(call)).ok();
        }

        fn calls(&self) -> Vec<&'static str> {
            self.calls.lock().map_or_else(|_| Vec::new(), |c| c.clone())
        }

        fn count(&self, call: &str) -> usize {
            self.calls().iter().filter(|c| **c == call).count()
        }

        fn has_adapter(&self) -> bool {
            self.adapter.lock().is_ok_and(|a| *a)
        }

        fn set_adapter(&self, on: bool) {
            self.adapter.lock().map(|mut a| *a = on).ok();
        }

        /// What reading the device gives from now on (`None`: BlueZ removed its object).
        fn set_device(&self, device: Option<Facts>) {
            self.device.lock().map(|mut d| *d = device).ok();
        }

        fn set_powered(&self, on: bool) {
            self.powered.lock().map(|mut p| *p = on).ok();
        }
    }

    impl Backend for Arc<Fake> {
        fn lookup(&self) -> BoxFuture<'_, Result<bool, LookupFailure>> {
            self.set_adapter(true);
            let powered = self.powered.lock().is_ok_and(|p| *p);
            Box::pin(async move { Ok(powered) })
        }

        fn start(&self) -> BoxFuture<'static, StartResult> {
            if !self.has_adapter() {
                // The call never reaches BlueZ.
                self.log("start_no_adapter");
                return Box::pin(async { StartResult::Failed(LookupFailure::NoAdapter) });
            }
            self.log("start");
            let me = Arc::clone(self);
            let step = self.script.lock().ok().and_then(|mut s| s.pop_front());
            Box::pin(async move {
                match step {
                    Some(Step::Stream) => StartResult::Stream(Box::pin(Live::open(me))),
                    Some(Step::Gated(gate)) => {
                        let _ = gate.await;
                        StartResult::Stream(Box::pin(Live::open(me)))
                    }
                    Some(Step::Busy) => StartResult::Busy,
                    Some(Step::Ends(events)) => StartResult::Stream(Box::pin(Live {
                        fake: me,
                        events: events.into(),
                        ends: true,
                    })),
                    Some(Step::Yields(events)) => StartResult::Stream(Box::pin(Live {
                        fake: me,
                        events: events.into(),
                        ends: false,
                    })),
                    // As the bluer backend sorts a failed start.
                    Some(Step::Error(e)) => StartResult::Failed(classify(&e)),
                    None => StartResult::Failed(LookupFailure::ServiceUnknown),
                }
            })
        }

        fn clear_orphan(&self) {
            self.log("clear_orphan");
            self.set_adapter(false);
        }

        fn is_discovering(&self) -> BoxFuture<'_, bool> {
            Box::pin(async { true })
        }

        fn facts(&self, _: Address) -> BoxFuture<'_, Result<Option<Facts>, LookupFailure>> {
            // Like the bluer backend: no adapter, no device.
            let facts = if self.has_adapter() {
                self.device.lock().ok().and_then(|d| d.clone())
            } else {
                None
            };
            Box::pin(async move { Ok(facts) })
        }

        fn watch(&self, _: Address) -> BoxFuture<'_, Option<Boxed<Address>>> {
            if !self.has_adapter() {
                return Box::pin(async { None });
            }
            self.log("watch");
            let stream: Boxed<Address> = Box::pin(Watched(Arc::clone(self)));
            Box::pin(async move { Some(stream) })
        }
    }

    async fn settle() {
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
    }

    fn drain(session: &mut ScanSession) -> Vec<ScanEvent> {
        let mut out = Vec::new();
        while let Ok(e) = session.events.try_recv() {
            out.push(e);
        }
        out
    }

    // I6 (review round 2): a start result that is ready in the same wake-up as a wish change is
    // never lost. The select picks branches at random, so the scenario runs many times; on the
    // round-2 wiring one in four runs strands the tracker (no later start is ever issued).
    #[tokio::test(start_paused = true)]
    async fn a_start_result_racing_a_wish_change_is_never_lost() {
        for round in 0..64 {
            let (gate, gated) = tokio::sync::oneshot::channel();
            let fake = Fake::new(vec![Step::Gated(gated), Step::Stream]);
            let session = spawn_scan(Arc::new(Arc::clone(&fake)), &Handle::current());
            settle().await;
            assert_eq!(fake.count("start"), 1, "round {round}");
            // The start task is woken first and the scan task second: the scan task runs once
            // with both the start result and the wish change ready.
            gate.send(()).ok();
            session.set_discovering(false);
            settle().await;
            assert_eq!(
                fake.count("stream_dropped"),
                1,
                "round {round}: unwanted stream"
            );
            session.set_discovering(true);
            tokio::time::advance(ADAPTER_POLL * 2).await;
            settle().await;
            assert_eq!(fake.count("start"), 2, "round {round}: discovery restarts");
        }
    }

    // I7 (ruling): busy -> clear our orphaned client once -> retry once -> it works.
    #[tokio::test(start_paused = true)]
    async fn busy_clears_the_orphan_and_retries_once() {
        let fake = Fake::new(vec![Step::Busy, Step::Stream]);
        let mut session = spawn_scan(Arc::new(Arc::clone(&fake)), &Handle::current());
        tokio::time::advance(ADAPTER_POLL * 30).await;
        settle().await;
        assert_eq!(fake.calls(), vec!["start", "clear_orphan", "start"]);
        assert_eq!(
            drain(&mut session),
            vec![ScanEvent::Adapter(AdapterState::Ready)]
        );
    }

    // I7 (ruling) and I9 (round 3 review): busy -> clear -> busy on the fresh connection reaches
    // the typed error state, and no further start or clear (lookups go on; the adapter may cycle).
    #[tokio::test(start_paused = true)]
    async fn busy_twice_gives_up_with_a_typed_state_and_no_more_starts() {
        let fake = Fake::new(vec![Step::Busy, Step::Busy, Step::Stream]);
        let mut session = spawn_scan(Arc::new(Arc::clone(&fake)), &Handle::current());
        tokio::time::advance(ADAPTER_POLL * 30).await;
        settle().await;
        assert_eq!(fake.calls(), vec!["start", "clear_orphan", "start"]);
        assert_eq!(
            drain(&mut session),
            vec![
                ScanEvent::Adapter(AdapterState::Ready),
                ScanEvent::Adapter(AdapterState::ServiceUnavailable {
                    error: STUCK.to_owned()
                })
            ]
        );
        // a pause and a resume is a change of wish: discovery is tried again
        session.set_discovering(false);
        settle().await;
        session.set_discovering(true);
        tokio::time::advance(ADAPTER_POLL * 3).await;
        settle().await;
        assert_eq!(fake.count("start"), 3);
    }

    #[test]
    fn busy_supervisor_recovers_once_then_gives_up() {
        let mut s = ScanSupervisor::new();
        s.on(SupInput::Lookup(AdapterState::Ready));
        // I9: the orphan's connection is dropped with its adapter, so the adapter is looked up
        // on the fresh connection before the retry; that lookup keeps the retry budget.
        assert_eq!(
            s.on(SupInput::StartBusy),
            vec![SupAction::ClearOrphan, SupAction::CheckAdapter]
        );
        assert_eq!(
            s.on(SupInput::Lookup(AdapterState::Ready)),
            vec![SupAction::StartDiscovery]
        );
        assert_eq!(
            s.on(SupInput::StartBusy),
            vec![adapter(AdapterState::ServiceUnavailable {
                error: STUCK.to_owned()
            })]
        );
        // stuck: a later Ready lookup neither starts nor claims Ready
        assert_eq!(s.on(SupInput::Lookup(AdapterState::Ready)), Vec::new());
        assert_eq!(s.on(SupInput::Tick), Vec::new());
    }

    /// The device the scan lists: seen, with a Class of Device.
    fn listed_device() -> Facts {
        facts(Some(-60))
    }

    // I8 and I9 (round 3 review): a busy reply drops everything holding the old connection
    // (device watches first, then the backend's own Session and Adapter), then the adapter is
    // looked up on the fresh connection and the retry reaches BlueZ. A listed row stays listed:
    // no "No adapter", no Gone, in between.
    #[tokio::test(start_paused = true)]
    async fn busy_retries_on_the_fresh_connection_without_a_false_no_adapter_or_gone() {
        let fake = Fake::with_device(
            vec![
                Step::Ends(vec![AdapterEvent::DeviceAdded(Address::new(ADDR.0))]),
                Step::Busy,
                Step::Stream,
            ],
            listed_device(),
        );
        let mut session = spawn_scan(Arc::new(Arc::clone(&fake)), &Handle::current());
        // step the clock, so the restart after the stream ends comes one poll later
        for _ in 0..30 {
            settle().await;
            tokio::time::advance(ADAPTER_POLL).await;
        }
        settle().await;
        let calls = fake.calls();
        assert_eq!(fake.count("start_no_adapter"), 0, "{calls:?}");
        assert_eq!(fake.count("start"), 3, "{calls:?}");
        assert_eq!(fake.count("clear_orphan"), 1, "{calls:?}");
        let cleared = calls.iter().position(|c| *c == "clear_orphan");
        let dropped = calls.iter().position(|c| *c == "watch_dropped");
        assert!(
            dropped.is_some() && dropped < cleared,
            "the watch on the old connection is dropped before it is cleared: {calls:?}"
        );
        // the device is watched again, on the fresh connection
        assert!(
            calls
                .iter()
                .skip_while(|c| **c != "clear_orphan")
                .any(|c| *c == "watch"),
            "{calls:?}"
        );
        assert_eq!(
            drain(&mut session),
            vec![
                ScanEvent::Adapter(AdapterState::Ready),
                ScanEvent::Found(listed_device().nearby),
                ScanEvent::Stopped,
            ]
        );
    }

    // I8 (round 3 review): ending a scan drops its backend, and with it the scan's connection.
    #[tokio::test(start_paused = true)]
    async fn ending_a_scan_drops_its_connection() {
        let fake = Fake::new(vec![Step::Stream]);
        let session = spawn_scan(Arc::new(Arc::clone(&fake)), &Handle::current());
        settle().await;
        assert_eq!(fake.count("start"), 1);
        drop(session);
        settle().await;
        assert_eq!(fake.count("stream_dropped"), 1);
        assert_eq!(
            Arc::strong_count(&fake),
            1,
            "nothing of the scan holds the backend"
        );
    }

    // ---- I2 (whole-branch review A): RSSI loss while discovery is paused -------------------
    //
    // derived-upstream: BlueZ src/adapter.c at 79162c1089110c896cb48118c3f7eb0db1fa0f2b, read
    // 2026-11-30: when the last discovery client goes (`discovery_remove`), `discovery_cleanup`
    // runs `invalidate_rssi_and_tx_power` (`device_set_rssi(dev, 0)`) over every device found,
    // so a pause invalidates the RSSI of every listed row. The expected behaviour is the
    // controller's I2 ruling: while paused, RSSI loss never unlists; after resume a grace of
    // 10 s (`LISTED_WITHIN`) passes before it counts; a removed device object is still Gone.

    fn device_added() -> AdapterEvent {
        AdapterEvent::DeviceAdded(Address::new(ADDR.0))
    }

    /// A scan with the device listed, on a stream that stays open, and the clock stepped so the
    /// sweep runs. Returns the session with its events drained.
    async fn listed_scan(fake: &Arc<Fake>) -> ScanSession {
        let mut session = spawn_scan(Arc::new(Arc::clone(fake)), &Handle::current());
        settle().await;
        assert_eq!(
            drain(&mut session),
            vec![
                ScanEvent::Adapter(AdapterState::Ready),
                ScanEvent::Found(listed_device().nearby),
            ]
        );
        session
    }

    /// Steps the paused clock by `polls` sweeps, letting the scan task run after each one.
    async fn polls(polls: u32) {
        for _ in 0..polls {
            tokio::time::advance(ADAPTER_POLL).await;
            settle().await;
        }
    }

    /// The device as BlueZ reads it after a pause: in its object still, with no RSSI. The other
    /// facts are not read without an RSSI (see `read_facts`).
    fn rssi_lost() -> Facts {
        let mut f = facts(None);
        f.nearby.name = None;
        f
    }

    #[tokio::test(start_paused = true)]
    async fn a_pause_never_unlists_a_row_whose_rssi_went_away() {
        let fake = Fake::with_device(
            vec![Step::Yields(vec![device_added()]), Step::Stream],
            listed_device(),
        );
        let mut session = listed_scan(&fake).await;
        session.set_discovering(false);
        settle().await;
        fake.set_device(Some(rssi_lost()));
        polls(15).await;
        assert_eq!(drain(&mut session), Vec::new(), "30 s paused");
    }

    #[tokio::test(start_paused = true)]
    async fn after_resume_rssi_loss_counts_only_after_the_grace() {
        let fake = Fake::with_device(
            vec![Step::Yields(vec![device_added()]), Step::Stream],
            listed_device(),
        );
        let mut session = listed_scan(&fake).await;
        session.set_discovering(false);
        settle().await;
        fake.set_device(Some(rssi_lost()));
        polls(3).await;
        session.set_discovering(true);
        settle().await;
        // 8 s after the resume: still within the 10 s grace
        polls(4).await;
        assert_eq!(drain(&mut session), Vec::new(), "within the grace");
        // past it, at the next sweep
        polls(2).await;
        assert_eq!(drain(&mut session), vec![ScanEvent::Gone(ADDR)]);
    }

    #[tokio::test(start_paused = true)]
    async fn rssi_back_within_the_grace_changes_nothing() {
        let fake = Fake::with_device(
            vec![Step::Yields(vec![device_added()]), Step::Stream],
            listed_device(),
        );
        let mut session = listed_scan(&fake).await;
        session.set_discovering(false);
        settle().await;
        fake.set_device(Some(rssi_lost()));
        polls(3).await;
        session.set_discovering(true);
        settle().await;
        polls(1).await;
        fake.set_device(Some(listed_device()));
        polls(10).await;
        assert_eq!(drain(&mut session), Vec::new());
    }

    #[tokio::test(start_paused = true)]
    async fn a_removed_device_object_is_gone_while_paused() {
        let fake = Fake::with_device(
            vec![Step::Yields(vec![device_added()]), Step::Stream],
            listed_device(),
        );
        let mut session = listed_scan(&fake).await;
        session.set_discovering(false);
        settle().await;
        fake.set_device(None);
        polls(1).await;
        assert_eq!(drain(&mut session), vec![ScanEvent::Gone(ADDR)]);
    }

    #[tokio::test(start_paused = true)]
    async fn the_adapter_leaving_ready_while_paused_unlists_every_row() {
        let fake = Fake::with_device(
            vec![Step::Yields(vec![device_added()]), Step::Stream],
            listed_device(),
        );
        let mut session = listed_scan(&fake).await;
        session.set_discovering(false);
        settle().await;
        fake.set_device(Some(rssi_lost()));
        fake.set_powered(false);
        polls(1).await;
        assert_eq!(
            drain(&mut session),
            vec![
                ScanEvent::Adapter(AdapterState::PoweredOff),
                ScanEvent::Gone(ADDR)
            ]
        );
    }

    // wf2 review N1: a row held through the pause still follows its Paired property (the
    // pairing that caused the pause bonds it), so it never shows `paired: false` as current.
    #[tokio::test(start_paused = true)]
    async fn a_held_row_follows_its_paired_flag() {
        let fake = Fake::with_device(
            vec![Step::Yields(vec![device_added()]), Step::Stream],
            listed_device(),
        );
        let mut session = listed_scan(&fake).await;
        session.set_discovering(false);
        settle().await;
        let mut bonded = rssi_lost();
        bonded.nearby.paired = true;
        fake.set_device(Some(bonded));
        polls(1).await;
        let mut kept = listed_device().nearby;
        kept.paired = true;
        assert_eq!(drain(&mut session), vec![ScanEvent::Changed(kept)]);
        polls(3).await;
        assert_eq!(drain(&mut session), Vec::new(), "changed once");
    }

    // wf2 review m3: the grace runs from discovery actually restarting, not from the wish.
    #[tokio::test(start_paused = true)]
    async fn the_grace_starts_when_discovery_restarts() {
        let (gate, gated) = tokio::sync::oneshot::channel();
        let fake = Fake::with_device(
            vec![Step::Yields(vec![device_added()]), Step::Gated(gated)],
            listed_device(),
        );
        let mut session = listed_scan(&fake).await;
        session.set_discovering(false);
        settle().await;
        fake.set_device(Some(rssi_lost()));
        polls(1).await;
        session.set_discovering(true);
        settle().await;
        // the restart takes 4 s (within CALL_TIMEOUT)
        polls(2).await;
        gate.send(()).ok();
        settle().await;
        // 12 s after the wish, 8 s after the restart: still within the grace
        polls(4).await;
        assert_eq!(drain(&mut session), Vec::new(), "8 s into the grace");
        polls(2).await;
        assert_eq!(drain(&mut session), vec![ScanEvent::Gone(ADDR)]);
    }

    // ---- I3 (whole-branch review A): error names and the copy they give --------------------

    /// A bluer error as bluer builds it from a D-Bus error reply.
    fn dbus_error(name: &str, message: &str) -> bluer::Error {
        bluer::Error::from(dbus::Error::new_custom(name, message))
    }

    /// The service-unavailable state with the mock's copy: "Bluetooth error: the Bluetooth
    /// service did not answer." (design/mock/index.html:1159, commit ad7aa27).
    fn the_service_did_not_answer() -> AdapterState {
        AdapterState::ServiceUnavailable {
            error: "the Bluetooth service did not answer".to_owned(),
        }
    }

    // derived-upstream: the D-Bus names from libdbus `dbus/dbus-protocol.h` (vendored in
    // libdbus-sys 0.2.7: `DBUS_ERROR_SERVICE_UNKNOWN`, `DBUS_ERROR_NAME_HAS_NO_OWNER`,
    // `DBUS_ERROR_NO_REPLY`), and the systemd names from systemd v259
    // src/libsystemd/sd-bus/bus-common-errors.h (`BUS_ERROR_NO_SUCH_UNIT`,
    // `BUS_ERROR_UNIT_MASKED`), read 2026-11-30. That D-Bus activation of a disabled or masked
    // bluetooth.service answers with the systemd names is the review's scenario (I3), pending
    // owner check 13. The copy each gives is the I3 ruling.
    #[test]
    fn a_stopped_or_masked_service_gives_the_mock_copy() {
        for name in [
            "org.freedesktop.systemd1.NoSuchUnit",
            "org.freedesktop.systemd1.UnitMasked",
            "org.freedesktop.DBus.Error.ServiceUnknown",
            "org.freedesktop.DBus.Error.NameHasNoOwner",
            "org.freedesktop.DBus.Error.NoReply",
        ] {
            let e = dbus_error(name, "Unit dbus-org.bluez.service not found.");
            assert_eq!(
                adapter_from(&Err(classify(&e))),
                the_service_did_not_answer(),
                "{name}"
            );
        }
    }

    // The I3 ruling: an error with no named arm is logged, never shown; the screen gets the
    // mock's generic line (design/mock/index.html:1159, commit ad7aa27).
    #[test]
    fn an_unnamed_error_shows_the_generic_line_not_its_text() {
        for e in [
            dbus_error(
                "org.bluez.Error.Failed",
                "Operation failed with 02:00:00:00:00:01",
            ),
            dbus_error("org.example.Strange", "boom"),
            err(ErrorKind::Failed, "boom"),
        ] {
            assert_eq!(
                adapter_from(&Err(classify(&e))),
                the_service_did_not_answer()
            );
        }
    }

    // derived-upstream: BlueZ src/error.c (`btd_error_not_ready`: "org.bluez.Error.NotReady",
    // "Resource Not Ready") and src/adapter.c (`start_discovery` and `set_discovery_filter`
    // return it when `!btd_adapter_get_powered(adapter)`), commit 79162c10, read 2026-11-30.
    // bluer 0.17.4 `lib.rs` maps the org.bluez.Error. prefix to `ErrorKind::NotReady`.
    #[test]
    fn not_ready_is_the_adapter_not_a_service_error() {
        let e = dbus_error("org.bluez.Error.NotReady", "Resource Not Ready");
        assert_eq!(e.kind, ErrorKind::NotReady);
        assert_eq!(adapter_from(&Err(classify(&e))), AdapterState::PoweredOff);
    }

    // The I3 ruling: NotReady at start means look at the adapter again, which tells powered off
    // from a service error (src/adapter.c, as above).
    #[tokio::test(start_paused = true)]
    async fn a_start_answered_not_ready_checks_the_adapter() {
        let fake = Fake::new(vec![
            Step::Error(dbus_error("org.bluez.Error.NotReady", "Resource Not Ready")),
            Step::Stream,
        ]);
        let mut session = spawn_scan(Arc::new(Arc::clone(&fake)), &Handle::current());
        settle().await;
        // the adapter was powered off as the start went out
        fake.set_powered(false);
        polls(1).await;
        let events = drain(&mut session);
        assert_eq!(
            events.first(),
            Some(&ScanEvent::Adapter(AdapterState::Ready)),
            "{events:?}"
        );
        assert!(
            events.iter().all(|e| !matches!(
                e,
                ScanEvent::Adapter(AdapterState::ServiceUnavailable { .. })
            )),
            "{events:?}"
        );
        assert!(
            events.contains(&ScanEvent::Adapter(AdapterState::PoweredOff)),
            "{events:?}"
        );
    }

    // A start answered NotReady while the lookup says powered (BlueZ not yet up) is retried at
    // most once per ADAPTER_POLL, never in a tight loop.
    #[tokio::test(start_paused = true)]
    async fn not_ready_starts_are_throttled_to_one_per_poll() {
        let not_ready =
            || Step::Error(dbus_error("org.bluez.Error.NotReady", "Resource Not Ready"));
        let fake = Fake::new((0..40).map(|_| not_ready()).collect());
        let _session = spawn_scan(Arc::new(Arc::clone(&fake)), &Handle::current());
        settle().await;
        polls(10).await;
        let starts = fake.count("start");
        assert!((1..=12).contains(&starts), "{starts} starts in 10 polls");
    }
}
