//! Shared helpers for the manager tests.

// clippy's test allowances cover `#[test]` functions only; the helpers here are test code too.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::arithmetic_side_effects,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dc_api::testing::{self};
use dc_api::{ApiError, DeviceEvent, DeviceManager, DeviceSnapshot, ManagerConfig, Repaint};
use dc_core::{Battery, Clock, Freshness, Part, PartReading, Percent, Reading, Timestamp};
use dc_protocol::model::SONY_V1_UUID;
use dc_transport::{
    BoxFuture, BtAddr, Link, LinkProfile, PairedDevice, RecordedTransport, Transport,
    TransportError, TransportEvent, parse,
};
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::time::{Instant, sleep_until, timeout};

pub(crate) const INIT: &str = include_str!("../fixtures/xm4_init_derived.txt");
pub(crate) const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);
// derived-upstream: cfg/WH-1000XM4.js modaliasPrefix 'v054Cp0D58', c7d169b
pub(crate) const XM4_MODALIAS: &str = "bluetooth:v054Cp0D58d0C00";

// derived-upstream: sonySocketV1.js:setAmbientSoundControl + our read-back GET, and
// _parseAmbientSoundControl for the reply; c7d169b, computed by hand (the same frames as the
// session test `write_confirmed_by_read_back`).
pub(crate) const SET_AMBIENT_12: &str = "1000 out 3e 0c 01 00 00 00 08 68 02 11 02 00 01 00 0c 9f 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 66 02 76 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 08 67 02 01 02 00 01 00 0c 8e 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

pub(crate) fn xm4_device() -> PairedDevice {
    PairedDevice {
        addr: ADDR,
        name: Some("Studio Cans".to_owned()),
        modalias: Some(XM4_MODALIAS.to_owned()),
        uuids: vec![SONY_V1_UUID],
        connected: true,
        identity_known: true,
    }
}

pub(crate) fn xm4(text: &str) -> RecordedTransport {
    RecordedTransport::new(xm4_device(), parse(text).unwrap())
}

pub(crate) fn ms(t: i64) -> Timestamp {
    Timestamp::from_millis(t)
}

pub(crate) fn battery_72(freshness: Freshness) -> Vec<PartReading<Battery>> {
    // derived-upstream: sonySocketV1.js:_parseBatteryStatus (11 00 48 00: 72%, not charging)
    vec![PartReading {
        part: Part::Single,
        reading: Reading::Value {
            value: Battery {
                percent: Percent::new(72).unwrap(),
                charging: Some(false),
            },
            freshness,
        },
    }]
}

pub(crate) struct Harness {
    pub manager: Option<DeviceManager>,
    pub events: mpsc::Receiver<DeviceEvent>,
    pub start: Instant,
    pub repaints: Arc<AtomicUsize>,
}

pub(crate) fn start(transport: Arc<dyn Transport>) -> Harness {
    start_with(transport, ManagerConfig::new([7; 32]))
}

pub(crate) fn start_with(transport: Arc<dyn Transport>, config: ManagerConfig) -> Harness {
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let repaints = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&repaints);
    let repaint: Repaint = Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    let manager = testing::start_on(&Handle::current(), transport, clock, repaint, config);
    let events = manager.subscribe();
    Harness {
        manager: Some(manager),
        events,
        start,
        repaints,
    }
}

impl Harness {
    pub(crate) fn manager(&self) -> &DeviceManager {
        self.manager.as_ref().unwrap()
    }

    pub(crate) fn devices(&self) -> Vec<DeviceSnapshot> {
        self.manager().devices()
    }

    /// Waits (on change events) until `condition` holds for the device list.
    pub(crate) async fn until(
        &mut self,
        what: &str,
        mut condition: impl FnMut(&[DeviceSnapshot]) -> bool,
    ) -> Vec<DeviceSnapshot> {
        let deadline = Instant::now() + Duration::from_secs(600);
        loop {
            let devices = self.devices();
            if condition(&devices) {
                return devices;
            }
            match timeout(deadline - Instant::now(), self.events.recv()).await {
                Ok(Some(DeviceEvent::Changed(_))) => {}
                Ok(None) => panic!("event stream ended before {what}: {devices:?}"),
                Err(elapsed) => panic!("{elapsed} waiting for {what}: {devices:?}"),
            }
        }
    }

    pub(crate) async fn first(
        &mut self,
        what: &str,
        mut condition: impl FnMut(&DeviceSnapshot) -> bool,
    ) -> DeviceSnapshot {
        self.until(what, |d| d.first().is_some_and(&mut condition))
            .await
            .remove(0)
    }

    pub(crate) async fn at(&self, t: u64) {
        sleep_until(self.start + Duration::from_millis(t)).await;
    }

    pub(crate) fn now_ms(&self) -> u128 {
        self.start.elapsed().as_millis()
    }
}

/// Polls a ticket on the paused clock until it is answered (`wait` would block the test's only
/// thread).
pub(crate) async fn answer<T: Clone>(ticket: &dc_api::Ticket<T>) -> Result<T, ApiError> {
    for _ in 0..100_000 {
        if let Some(answer) = ticket.poll() {
            return answer;
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    panic!("ticket not answered");
}

pub(crate) fn init_done(s: &DeviceSnapshot) -> bool {
    matches!(s.listening, Reading::Value { .. })
}

/// Wraps a recorded transport: the first `busy_opens` opens fail with `ProfileBusy`, open times
/// are logged, the modalias can be withheld, events can be injected, the device can be taken out
/// of the listing, a listing can be made to never answer, and opens can be made slow.
pub(crate) struct Scripted {
    pub inner: RecordedTransport,
    pub start: Instant,
    pub busy_opens: AtomicUsize,
    pub opens: Mutex<Vec<u128>>,
    /// The profile of every open, in order.
    pub profiles: Mutex<Vec<LinkProfile>>,
    pub modalias: Mutex<Option<String>>,
    /// Whether the OS has read the device's identity facts (true by default).
    pub identity_known: AtomicBool,
    /// When set, every open fails with this error (after the busy ones).
    pub open_error: Mutex<Option<TransportError>>,
    /// A service that does not open, while the others do.
    pub refused_service: Mutex<Option<dc_protocol::model::Uuid128>>,
    /// When set, every forget fails with this error and unpairs nothing.
    pub forget_error: Mutex<Option<TransportError>>,
    /// How many times the manager asked the transport to forget, whatever the answer.
    pub forget_calls: AtomicUsize,
    pub injected: Mutex<Vec<mpsc::Sender<TransportEvent>>>,
    /// Whether the device is in the paired-device listing (it is by default).
    pub listed: AtomicBool,
    /// When set, every listing fails with this error (as BlueZ does while the adapter is off, or
    /// macOS while Bluetooth access is denied).
    pub listing_error: Mutex<Option<TransportError>>,
    /// When set, every listing from then on never answers.
    pub listing_hangs: AtomicBool,
    /// Devices listed as not read, in place of the facts of any with the same address.
    pub unread: Mutex<Vec<dc_transport::Unread>>,
    /// How long each listing takes to arrive after it was read, in milliseconds.
    pub listing_delay_ms: AtomicU64,
    /// How long each open takes before it answers, in milliseconds.
    pub open_delay_ms: AtomicU64,
    /// How many opens are waiting for their answer now.
    pub opening: AtomicUsize,
    /// Every connect (`true`) and disconnect (`false`) asked for, with how many opens were
    /// waiting at that moment. The call itself changes nothing: a test says what the OS reports.
    pub link_calls: Mutex<Vec<(bool, usize)>>,
    /// When set, every connect and disconnect fails with this error.
    pub link_error: Mutex<Option<TransportError>>,
    /// When set, every connect and disconnect call never returns (a blocking OS call still
    /// running, as macOS `openConnection`).
    pub link_hangs: AtomicBool,
    /// How many of the next opens give a link that is up and delivers nothing.
    pub silent_opens: AtomicUsize,
    /// The device's ends of those links, kept so that they stay up.
    pub silent_links: Mutex<Vec<Link>>,
}

/// Counts an open as waiting until it is answered or dropped.
struct Opening<'a>(&'a AtomicUsize);

impl Drop for Opening<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Scripted {
    pub(crate) fn new(inner: RecordedTransport, busy_opens: usize) -> Self {
        Self {
            inner,
            start: Instant::now(),
            busy_opens: AtomicUsize::new(busy_opens),
            opens: Mutex::new(Vec::new()),
            profiles: Mutex::new(Vec::new()),
            modalias: Mutex::new(Some(XM4_MODALIAS.to_owned())),
            identity_known: AtomicBool::new(true),
            open_error: Mutex::new(None),
            refused_service: Mutex::new(None),
            forget_error: Mutex::new(None),
            forget_calls: AtomicUsize::new(0),
            injected: Mutex::new(Vec::new()),
            listed: AtomicBool::new(true),
            listing_error: Mutex::new(None),
            listing_hangs: AtomicBool::new(false),
            unread: Mutex::new(Vec::new()),
            listing_delay_ms: AtomicU64::new(0),
            open_delay_ms: AtomicU64::new(0),
            opening: AtomicUsize::new(0),
            link_calls: Mutex::new(Vec::new()),
            link_error: Mutex::new(None),
            link_hangs: AtomicBool::new(false),
            silent_opens: AtomicUsize::new(0),
            silent_links: Mutex::new(Vec::new()),
        }
    }

    fn link_call(&self, connect: bool) -> Result<(), TransportError> {
        let opening = self.opening.load(Ordering::SeqCst);
        self.link_calls.lock().unwrap().push((connect, opening));
        match self.link_error.lock().unwrap().clone() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    pub(crate) fn link_calls(&self) -> Vec<(bool, usize)> {
        self.link_calls.lock().unwrap().clone()
    }

    pub(crate) fn profiles(&self) -> Vec<LinkProfile> {
        self.profiles.lock().unwrap().clone()
    }

    pub(crate) fn opens(&self) -> Vec<u128> {
        self.opens.lock().unwrap().clone()
    }

    /// Drops every injected sender, so the manager's event stream ends.
    pub(crate) fn close_events(&self) {
        self.injected.lock().unwrap().clear();
    }

    pub(crate) async fn inject(&self, event: TransportEvent) {
        let senders = self.injected.lock().unwrap().clone();
        for tx in senders {
            tx.send(event).await.unwrap();
        }
    }
}

impl Transport for Scripted {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        Box::pin(async move {
            if self.listing_hangs.load(Ordering::SeqCst) {
                std::future::pending::<()>().await;
            }
            let failure = self.listing_error.lock().unwrap().clone();
            if let Some(error) = failure {
                return Err(error);
            }
            if !self.listed.load(Ordering::SeqCst) {
                return Ok(Vec::new());
            }
            let mut list = self.inner.paired_devices().await?;
            for d in &mut list {
                d.modalias.clone_from(&self.modalias.lock().unwrap());
                d.identity_known = self.identity_known.load(Ordering::SeqCst);
            }
            let delay = self.listing_delay_ms.load(Ordering::SeqCst);
            if delay > 0 {
                tokio::time::sleep(Duration::from_millis(delay)).await;
            }
            Ok(list)
        })
    }

    fn list(&self) -> BoxFuture<'_, Result<dc_transport::Listing, TransportError>> {
        Box::pin(async move {
            let mut devices = self.paired_devices().await?;
            let unread = self.unread.lock().unwrap().clone();
            devices.retain(|d| unread.iter().all(|u| u.addr != d.addr));
            Ok(dc_transport::Listing { devices, unread })
        })
    }

    fn open(
        &self,
        addr: BtAddr,
        profile: LinkProfile,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        Box::pin(async move {
            self.opens
                .lock()
                .unwrap()
                .push(self.start.elapsed().as_millis());
            self.profiles.lock().unwrap().push(profile);
            self.opening.fetch_add(1, Ordering::SeqCst);
            let _opening = Opening(&self.opening);
            let delay = self.open_delay_ms.load(Ordering::SeqCst);
            if delay > 0 {
                tokio::time::sleep(Duration::from_millis(delay)).await;
            }
            let busy = self
                .busy_opens
                .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
                .is_ok();
            if busy {
                return Err(TransportError::ProfileBusy);
            }
            let failure = self.open_error.lock().unwrap().clone();
            if let Some(error) = failure {
                return Err(error);
            }
            let refused = *self.refused_service.lock().unwrap();
            if refused.is_some_and(|service| profile == LinkProfile::Rfcomm { service }) {
                return Err(TransportError::ServiceNotFound);
            }
            let silent = self
                .silent_opens
                .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
                .is_ok();
            if silent {
                let (to_host, rx) = mpsc::channel(64);
                let (tx, from_host) = mpsc::channel(64);
                self.silent_links.lock().unwrap().push(Link {
                    rx: from_host,
                    tx: to_host,
                });
                return Ok(Link { rx, tx });
            }
            self.inner.open(addr, profile).await
        })
    }

    fn forget(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move {
            self.forget_calls.fetch_add(1, Ordering::SeqCst);
            let failure = self.forget_error.lock().unwrap().clone();
            if let Some(error) = failure {
                return Err(error);
            }
            self.inner.forget(addr).await
        })
    }

    fn connect(&self, _addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move {
            let answer = self.link_call(true);
            if self.link_hangs.load(Ordering::SeqCst) {
                std::future::pending::<()>().await;
            }
            answer
        })
    }

    fn disconnect(&self, _addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move {
            let answer = self.link_call(false);
            if self.link_hangs.load(Ordering::SeqCst) {
                std::future::pending::<()>().await;
            }
            answer
        })
    }

    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        let (tx, rx) = mpsc::channel(16);
        self.injected.lock().unwrap().push(tx);
        rx
    }
}

pub(crate) fn header_only(address: &str, name: Option<&str>) -> String {
    let mut text = format!("# provenance: derived-upstream\n# address: {address}\n");
    if let Some(name) = name {
        writeln!(text, "# name: {name}").unwrap();
    }
    text
}

/// Reads `events` until it ends, failing if it does not end within a minute of tokio time.
pub(crate) async fn until_ended(events: &mut mpsc::Receiver<DeviceEvent>) {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        match timeout(deadline - Instant::now(), events.recv()).await {
            Ok(Some(DeviceEvent::Changed(_))) => {}
            Ok(None) => return,
            Err(elapsed) => panic!("{elapsed}: the event stream did not end"),
        }
    }
}
