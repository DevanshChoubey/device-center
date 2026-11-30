//! BlueZ scanning: bluer's discovery stream turned into [`ScanEvent`]s.
//!
//! The decisions are pure and unit-tested ([`SeenFilter`], [`ScanSupervisor`], [`adapter_from`]);
//! the bluer glue below them only reads properties, feeds the pure parts and runs their actions.
//!
//! Rules (derived-doc: BlueZ `org.bluez.Adapter1` and `Device1` docs, spec §5.1 and §5.6, read
//! 2026-11-30; the adapter and error mapping is Task 9's "BlueZ scan rules"):
//! - A device is listed only while BlueZ reports an RSSI for it: remembered devices that are not in
//!   range come with no RSSI and stay unlisted. Only BR/EDR entries are listed.
//! - A scan never lists devices as nearby once the adapter is off or gone: the adapter state is
//!   emitted, then a `Gone` for every listed row.
//! - Discovery ending by itself is `Stopped`, never "no devices".
//!
//! Privacy (rule D7): nothing here logs. No address or name reaches an error string.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::radio::{AdapterState, Nearby, ScanEvent};
use crate::{ADAPTER_POLL, BtAddr};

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
    /// A device was added or one of its properties changed.
    pub(crate) fn update(&mut self, facts: Facts) -> Option<ScanEvent> {
        let Facts { nearby, rssi } = facts;
        let key = nearby.addr.0;
        // In range (RSSI) and a Class of Device: BR/EDR inquiry reports Class, LE-only devices
        // never have one (derived-doc: BlueZ doc/org.bluez.Device.rst `Class`, see the tests).
        if rssi.is_none() || nearby.class.is_none() {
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
    /// Anything else; the text has its addresses masked.
    Other(String),
}

/// The adapter state for the result of "is the default adapter powered?".
pub(crate) fn adapter_from(lookup: Result<bool, LookupFailure>) -> AdapterState {
    match lookup {
        Ok(true) => AdapterState::Ready,
        Ok(false) => AdapterState::PoweredOff,
        Err(LookupFailure::NoAdapter) => AdapterState::NoAdapter,
        Err(LookupFailure::ServiceUnknown) => AdapterState::ServiceUnavailable {
            error: "the Bluetooth service did not answer".to_owned(),
        },
        Err(LookupFailure::Other(error)) => AdapterState::ServiceUnavailable { error },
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
}

/// What the supervisor wants done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SupAction {
    /// Start discovery (BR/EDR filter).
    StartDiscovery,
    /// Drop the discovery stream.
    StopDiscovery,
    /// Look the adapter up and feed `Lookup`.
    CheckAdapter,
    /// Send this event.
    Emit(ScanEvent),
    /// Feed `Tick` after this long.
    PollIn(Duration),
}

/// The adapter supervisor. Pure.
#[derive(Debug)]
pub(crate) struct ScanSupervisor {
    last: Option<AdapterState>,
    wish: bool,
    discovering: bool,
    /// Discovery ended by itself: no restart until the next poll tick (one per `ADAPTER_POLL`).
    hold: bool,
}

impl ScanSupervisor {
    /// A supervisor that wishes discovery on and knows nothing of the adapter.
    pub(crate) fn new() -> Self {
        Self {
            last: None,
            wish: true,
            discovering: false,
            hold: false,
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
                if held || !self.last.as_ref().is_some_and(is_ready) {
                    out.push(SupAction::CheckAdapter);
                }
            }
            SupInput::SetDiscovering(on) => {
                self.wish = on;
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
}

use std::collections::{HashSet, VecDeque};
use std::future::{Future, pending};
use std::pin::Pin;

use bluer::{
    Adapter, AdapterEvent, Address, DiscoveryFilter, DiscoveryTransport, ErrorKind,
    InternalErrorKind, Session,
};
use dc_protocol::model::Uuid128;
use futures_util::stream::{SelectAll, Stream, StreamExt};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, watch};
use tokio::time::{MissedTickBehavior, Sleep, interval, sleep, timeout};

use crate::BoxFuture;
use crate::bluez::{modalias_string, sanitize};
use crate::radio::{SCAN_EVENTS, ScanSession};

type Boxed<T> = Pin<Box<dyn Stream<Item = T> + Send>>;

/// The D-Bus errors that mean `org.bluez` is not there or did not answer.
const SERVICE_UNKNOWN: &str = "org.freedesktop.DBus.Error.ServiceUnknown";
const NO_REPLY: &str = "org.freedesktop.DBus.Error.NoReply";

/// How long one D-Bus call may take before the scan counts the Bluetooth service as not
/// answering (bluer's own limit is 120 s, far too long for a screen that shows live rows).
pub(crate) const CALL_TIMEOUT: Duration = Duration::from_secs(5);

/// The most events held for a consumer that does not read. Past it the scan ends (its channel
/// closes) rather than drop an event and leave a stale list.
const OUTBOX_LIMIT: usize = 1024;

/// Sorts a bluer error into what the adapter lookup can say about it.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "bluer::ErrorKind is a foreign #[non_exhaustive] enum"
)]
fn classify(e: &bluer::Error) -> LookupFailure {
    match &e.kind {
        ErrorKind::NotFound | ErrorKind::DoesNotExist => LookupFailure::NoAdapter,
        ErrorKind::Internal(InternalErrorKind::DBus(name))
            if name == SERVICE_UNKNOWN || name == NO_REPLY =>
        {
            LookupFailure::ServiceUnknown
        }
        ErrorKind::Internal(InternalErrorKind::DBusConnectionLost) => LookupFailure::ServiceUnknown,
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
        LookupFailure::ServiceUnknown => false,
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
    let class = read!(device.class());
    let mut nearby = Nearby {
        addr: BtAddr(address.0),
        name: None,
        class,
        uuids: Vec::new(),
        modalias: None,
        paired: false,
    };
    // A row the filter will not list needs no more than these two reads.
    if rssi.is_some() && class.is_some() {
        nearby.name = read!(device.name());
        let mut uuids: Vec<Uuid128> = read!(device.uuids())
            .unwrap_or_default()
            .iter()
            .map(|u| Uuid128(*u.as_bytes()))
            .collect();
        uuids.sort_by_key(|u| u.0);
        nearby.uuids = uuids;
        // A malformed modalias is an unknown one.
        nearby.modalias = match call(device.modalias()).await {
            Ok(m) => m.map(|m| modalias_string(&m.source, m.vendor, m.product, m.device)),
            Err(LookupFailure::ServiceUnknown) => return Err(LookupFailure::ServiceUnknown),
            Err(LookupFailure::NoAdapter | LookupFailure::Other(_)) => None,
        };
        nearby.paired = read!(device.is_paired());
    }
    Ok(Some(Facts { nearby, rssi }))
}

/// Starts a scan on `session`, its tasks running on `runtime`. Dropping the [`ScanSession`] (or
/// its event receiver) ends the task, which drops the discovery stream and so stops discovery.
pub(crate) fn scan<'a>(session: &'a Session, runtime: &'a Handle) -> BoxFuture<'a, ScanSession> {
    Box::pin(async move {
        let (tx, rx) = mpsc::channel(SCAN_EVENTS);
        let (wish_tx, wish_rx) = watch::channel(true);
        runtime.spawn(run(session.clone(), tx, wish_rx));
        ScanSession::new(rx, wish_tx)
    })
}

/// The scan task's state; the decisions are in [`ScanSupervisor`] and [`SeenFilter`].
struct Run {
    session: Session,
    tx: mpsc::Sender<ScanEvent>,
    /// Events not yet accepted by the channel. Queuing here, not awaiting the channel, keeps the
    /// task answering the wish watch while the consumer is not reading.
    outbox: VecDeque<ScanEvent>,
    adapter: Option<Adapter>,
    supervisor: ScanSupervisor,
    filter: SeenFilter,
    /// The discovery stream; dropping it stops discovery.
    discovery: Option<Boxed<AdapterEvent>>,
    /// One stream of "this device's properties changed" per candidate device.
    devices: SelectAll<Boxed<Address>>,
    tracked: HashSet<Address>,
    timer: Option<Pin<Box<Sleep>>>,
}

/// What the loop reacts to.
enum Ev {
    Wish(bool),
    Adapter(Option<AdapterEvent>),
    Device(Address),
    Timer,
    Sweep,
}

impl Run {
    fn send(&mut self, event: ScanEvent) {
        self.outbox.push_back(event);
    }

    async fn lookup(&mut self) -> AdapterState {
        let found = async {
            let adapter = call(self.session.default_adapter()).await?;
            let on = call(adapter.is_powered()).await?;
            Ok::<_, LookupFailure>((adapter, on))
        }
        .await;
        match found {
            Ok((adapter, on)) => {
                self.adapter = Some(adapter);
                adapter_from(Ok(on))
            }
            Err(failure) => {
                self.adapter = None;
                adapter_from(Err(failure))
            }
        }
    }

    /// Starts BR/EDR discovery: inquiry results only (BlueZ `SetDiscoveryFilter`, Transport
    /// "bredr"). `Err` carries the state to report instead.
    async fn start(&mut self) -> Result<(), AdapterState> {
        let adapter = self.adapter.clone().ok_or(AdapterState::NoAdapter)?;
        let failed = |f: LookupFailure| adapter_from(Err(f));
        let filter = DiscoveryFilter {
            transport: DiscoveryTransport::BrEdr,
            ..DiscoveryFilter::default()
        };
        call(adapter.set_discovery_filter(filter))
            .await
            .map_err(failed)?;
        let stream = call(adapter.discover_devices()).await.map_err(failed)?;
        self.discovery = Some(Box::pin(stream));
        Ok(())
    }

    /// Feeds `input` to the supervisor and runs what it asks, and what that leads to.
    async fn feed(&mut self, input: SupInput) {
        let mut queue = VecDeque::from([input]);
        while let Some(input) = queue.pop_front() {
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
                    SupAction::StartDiscovery => {
                        if let Err(state) = self.start().await {
                            queue.push_back(SupInput::Lookup(state));
                        }
                    }
                    SupAction::StopDiscovery => self.discovery = None,
                    SupAction::CheckAdapter => {
                        let state = self.lookup().await;
                        queue.push_back(SupInput::Lookup(state));
                    }
                    SupAction::PollIn(after) => self.timer = Some(Box::pin(sleep(after))),
                }
            }
        }
    }

    /// Re-reads one device and sends what the filter makes of it.
    async fn refresh(&mut self, address: Address) {
        let Some(adapter) = self.adapter.clone() else {
            return;
        };
        let facts = match read_facts(&adapter, address).await {
            Ok(facts) => facts,
            Err(failure) => {
                // BlueZ did not answer: say so, which also unlists every row.
                self.feed(SupInput::Lookup(adapter_from(Err(failure))))
                    .await;
                return;
            }
        };
        let event = if let Some(facts) = facts {
            if facts.nearby.class.is_some() && self.tracked.insert(address) {
                self.follow(&adapter, address).await;
            }
            self.filter.update(facts)
        } else {
            self.tracked.remove(&address);
            self.filter.removed(BtAddr(address.0))
        };
        if let Some(event) = event {
            self.send(event);
        }
    }

    /// Starts watching one device's properties. A device that cannot be watched is not watched;
    /// the sweep still re-reads it.
    async fn follow(&mut self, adapter: &Adapter, address: Address) {
        let Ok(device) = adapter.device(address) else {
            return;
        };
        let Ok(Ok(events)) = timeout(CALL_TIMEOUT, device.events()).await else {
            return;
        };
        self.devices.push(Box::pin(events.map(move |_| address)));
    }

    async fn handle(&mut self, ev: Ev) {
        match ev {
            Ev::Wish(on) => self.feed(SupInput::SetDiscovering(on)).await,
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
        if self.supervisor.is_discovering() {
            let discovering = match &self.adapter {
                Some(adapter) => call(adapter.is_discovering()).await.unwrap_or(false),
                None => false,
            };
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

/// The scan task. It ends when the receiver or the [`ScanSession`] is dropped.
async fn run(session: Session, tx: mpsc::Sender<ScanEvent>, mut wish: watch::Receiver<bool>) {
    let mut run = Run {
        session,
        tx,
        outbox: VecDeque::new(),
        adapter: None,
        supervisor: ScanSupervisor::new(),
        filter: SeenFilter::default(),
        discovery: None,
        devices: SelectAll::new(),
        tracked: HashSet::new(),
        timer: None,
    };
    let mut sweep = interval(ADAPTER_POLL);
    sweep.set_missed_tick_behavior(MissedTickBehavior::Delay);
    sweep.reset();
    let mut next = Some(Ev::Timer);
    loop {
        if run.outbox.len() > OUTBOX_LIMIT {
            return;
        }
        let ev = if let Some(ev) = next.take() {
            ev
        } else {
            tokio::select! {
                changed = wish.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    Ev::Wish(*wish.borrow_and_update())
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
                _ = sweep.tick() => Ev::Sweep,
            }
        };
        // A change of the wish (or the session closing) is acted on while a call is in flight:
        // the work is dropped and the newest wish handled at once.
        let wish_seen = {
            let work = run.handle(ev);
            tokio::select! {
                () = work => None,
                changed = wish.changed() => Some(changed.is_ok()),
            }
        };
        match wish_seen {
            None => {}
            Some(false) => return,
            Some(true) => next = Some(Ev::Wish(*wish.borrow_and_update())),
        }
    }
}

#[cfg(test)]
mod tests {
    use bluer::{AddressType, ErrorKind, InternalErrorKind};

    use super::*;

    const ADDR: BtAddr = BtAddr([0x10, 0x20, 0x30, 0x40, 0x50, 0x60]);

    /// `_address_type` is what bluer reads from BlueZ ("public" is `LePublic`, "random" is
    /// `LeRandom`; `BrEdr` is never produced for a `Device1`): the filter must not depend on it.
    fn facts(_address_type: AddressType, rssi: Option<i16>) -> Facts {
        Facts {
            nearby: Nearby {
                addr: ADDR,
                name: Some("Buds".to_owned()),
                class: Some(0x0024_0404),
                uuids: Vec::new(),
                modalias: None,
                paired: false,
            },
            rssi,
        }
    }

    // derived-doc: BlueZ device-api `Device1` (RSSI is present only while the device is in
    // range; `Adapter1.StartDiscovery` also reports remembered devices), read 2026-11-30.
    #[test]
    fn remembered_devices_are_not_listed_until_seen() {
        let mut f = SeenFilter::default();
        assert_eq!(f.update(facts(AddressType::LePublic, None)), None);
        let found = f.update(facts(AddressType::LePublic, Some(-60)));
        assert_eq!(
            found,
            Some(ScanEvent::Found(facts(AddressType::LePublic, None).nearby))
        );
        assert_eq!(f.listed(), vec![ADDR]);
    }

    #[test]
    fn gone_removes_the_row() {
        let mut f = SeenFilter::default();
        f.update(facts(AddressType::LePublic, Some(-60)));
        assert_eq!(f.removed(ADDR), Some(ScanEvent::Gone(ADDR)));
        assert_eq!(f.removed(ADDR), None);

        f.update(facts(AddressType::LePublic, Some(-60)));
        assert_eq!(
            f.update(facts(AddressType::LePublic, None)),
            Some(ScanEvent::Gone(ADDR))
        );
        assert_eq!(f.listed(), Vec::new());
    }

    // derived-doc: BlueZ doc/org.bluez.Device.rst, `AddressType` ("public" for BR/EDR and
    // dual-mode devices; bluer parses "public" as `LePublic`, "random" as `LeRandom`) and
    // `Class` ("only present for BR/EDR devices"); doc/org.bluez.Adapter.rst `SetDiscoveryFilter`
    // `Transport` "bredr". https://git.kernel.org/pub/scm/bluetooth/bluez.git/tree/doc, read
    // 2026-12-01. This replaces `le_only_entries_are_ignored`, whose `LePublic` assertion
    // encoded a misreading (review C1): a real BR/EDR headphone reports AddressType "public".
    #[test]
    fn a_public_address_device_with_a_class_and_rssi_is_listed() {
        let mut f = SeenFilter::default();
        let found = f.update(facts(AddressType::LePublic, Some(-45)));
        assert_eq!(
            found,
            Some(ScanEvent::Found(facts(AddressType::LePublic, None).nearby))
        );
        assert_eq!(f.listed(), vec![ADDR]);
    }

    #[test]
    fn le_devices_without_a_class_are_not_listed() {
        let mut f = SeenFilter::default();
        for ty in [AddressType::LeRandom, AddressType::LePublic] {
            let mut le = facts(ty, Some(-40));
            le.nearby.class = None;
            assert_eq!(f.update(le), None);
        }
        assert_eq!(f.listed(), Vec::new());
    }

    #[test]
    fn a_listed_device_that_loses_its_class_is_gone() {
        let mut f = SeenFilter::default();
        f.update(facts(AddressType::LePublic, Some(-45)));
        let mut lost = facts(AddressType::LePublic, Some(-45));
        lost.nearby.class = None;
        assert_eq!(f.update(lost), Some(ScanEvent::Gone(ADDR)));
    }

    #[test]
    fn a_changed_listed_device_is_changed_once() {
        let mut f = SeenFilter::default();
        f.update(facts(AddressType::LePublic, Some(-60)));
        // an RSSI-only change is not a change of the row
        assert_eq!(f.update(facts(AddressType::LePublic, Some(-50))), None);
        let mut renamed = facts(AddressType::LePublic, Some(-50));
        renamed.nearby.name = Some("Buds Pro".to_owned());
        assert_eq!(
            f.update(renamed.clone()),
            Some(ScanEvent::Changed(renamed.nearby))
        );
    }

    #[test]
    fn leaving_ready_unlists_every_row() {
        let mut f = SeenFilter::default();
        f.update(facts(AddressType::LePublic, Some(-60)));
        assert_eq!(f.drain_gone(), vec![ScanEvent::Gone(ADDR)]);
        assert_eq!(f.listed(), Vec::new());
        assert_eq!(f.drain_gone(), Vec::new());
    }

    // derived-doc: Task 9 "BlueZ scan rules" (spec §5.1) and mock :1159, commit ad7aa27.
    #[test]
    fn adapter_lookups_map_to_states() {
        assert_eq!(adapter_from(Ok(true)), AdapterState::Ready);
        assert_eq!(adapter_from(Ok(false)), AdapterState::PoweredOff);
        assert_eq!(
            adapter_from(Err(LookupFailure::NoAdapter)),
            AdapterState::NoAdapter
        );
        assert_eq!(
            adapter_from(Err(LookupFailure::ServiceUnknown)),
            AdapterState::ServiceUnavailable {
                error: "the Bluetooth service did not answer".to_owned()
            }
        );
        assert_eq!(
            adapter_from(Err(LookupFailure::Other("boom".to_owned()))),
            AdapterState::ServiceUnavailable {
                error: "boom".to_owned()
            }
        );
    }

    fn err(kind: ErrorKind, message: &str) -> bluer::Error {
        bluer::Error {
            kind,
            message: message.to_owned(),
        }
    }

    // derived-doc: D-Bus specification, standard error names `ServiceUnknown` and `NoReply`
    // (https://dbus.freedesktop.org/doc/dbus-specification.html), read 2026-11-30.
    #[test]
    fn bluer_errors_are_sorted_for_the_adapter_lookup() {
        let dbus = |name: &str| ErrorKind::Internal(InternalErrorKind::DBus(name.to_owned()));
        assert_eq!(
            classify(&err(dbus(SERVICE_UNKNOWN), "")),
            LookupFailure::ServiceUnknown
        );
        assert_eq!(
            classify(&err(dbus(NO_REPLY), "")),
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
}
