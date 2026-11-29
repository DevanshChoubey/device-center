//! Device manager tests over recorded transports, on tokio's paused clock.
//!
//! The manager runs on the test's runtime (`dc_api::testing::start_on`); the clock follows
//! tokio's paused time from the moment the manager starts, so fixture times (milliseconds after
//! each `open`) are reading times for the first link.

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

use dc_api::testing::{self, ReplayError, ReplayOptions};
use dc_api::{
    ApiError, DeviceEvent, DeviceManager, DeviceSnapshot, ListeningMode, ManagerConfig,
    NcAsmSetting, Repaint, Setting, WriteOutcome,
};
use dc_core::{
    Battery, Clock, Freshness, LinkState, Part, PartReading, Percent, ReadError, Reading,
    Timestamp, WriteState,
};
use dc_protocol::model::{SONY_V1_UUID, SONY_V2_UUID};
use dc_transport::{
    BoxFuture, BtAddr, Link, LinkProfile, PairedDevice, RecordedTransport, Transport,
    TransportError, TransportEvent, parse,
};
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::time::{Instant, sleep_until, timeout};

const INIT: &str = include_str!("fixtures/xm4_init_derived.txt");
const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);
// derived-upstream: cfg/WH-1000XM4.js modaliasPrefix 'v054Cp0D58', c7d169b
const XM4_MODALIAS: &str = "bluetooth:v054Cp0D58d0C00";

// derived-upstream: sonySocketV1.js:setAmbientSoundControl + our read-back GET, and
// _parseAmbientSoundControl for the reply; c7d169b, computed by hand (the same frames as the
// session test `write_confirmed_by_read_back`).
const SET_AMBIENT_12: &str = "1000 out 3e 0c 01 00 00 00 08 68 02 11 02 00 01 00 0c 9f 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 66 02 76 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 08 67 02 01 02 00 01 00 0c 8e 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

fn xm4_device() -> PairedDevice {
    PairedDevice {
        addr: ADDR,
        name: Some("Studio Cans".to_owned()),
        modalias: Some(XM4_MODALIAS.to_owned()),
        uuids: vec![SONY_V1_UUID],
        connected: true,
    }
}

fn xm4(text: &str) -> RecordedTransport {
    RecordedTransport::new(xm4_device(), parse(text).unwrap())
}

fn ms(t: i64) -> Timestamp {
    Timestamp::from_millis(t)
}

fn battery_72(freshness: Freshness) -> Vec<PartReading<Battery>> {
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

struct Harness {
    manager: Option<DeviceManager>,
    events: mpsc::Receiver<DeviceEvent>,
    start: Instant,
    repaints: Arc<AtomicUsize>,
}

fn start(transport: Arc<dyn Transport>) -> Harness {
    start_with(transport, ManagerConfig::new([7; 32]))
}

fn start_with(transport: Arc<dyn Transport>, config: ManagerConfig) -> Harness {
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
    fn manager(&self) -> &DeviceManager {
        self.manager.as_ref().unwrap()
    }

    fn devices(&self) -> Vec<DeviceSnapshot> {
        self.manager().devices()
    }

    /// Waits (on change events) until `condition` holds for the device list.
    async fn until(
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

    async fn first(
        &mut self,
        what: &str,
        mut condition: impl FnMut(&DeviceSnapshot) -> bool,
    ) -> DeviceSnapshot {
        self.until(what, |d| d.first().is_some_and(&mut condition))
            .await
            .remove(0)
    }

    async fn at(&self, t: u64) {
        sleep_until(self.start + Duration::from_millis(t)).await;
    }

    fn now_ms(&self) -> u128 {
        self.start.elapsed().as_millis()
    }
}

/// Polls a ticket on the paused clock until it is answered (`wait` would block the test's only
/// thread).
async fn answer<T: Clone>(ticket: &dc_api::Ticket<T>) -> Result<T, ApiError> {
    for _ in 0..100_000 {
        if let Some(answer) = ticket.poll() {
            return answer;
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    panic!("ticket not answered");
}

fn init_done(s: &DeviceSnapshot) -> bool {
    matches!(s.listening, Reading::Value { .. })
}

#[tokio::test(start_paused = true)]
async fn lists_and_runs_xm4() {
    let transport = xm4(INIT);
    let mut h = start(Arc::new(transport.clone()));
    let s = h.first("init", init_done).await;
    // derived-upstream: cfg/WH-1000XM4.js (modalias prefix v054Cp0D58 → WH-1000XM4), c7d169b
    assert_eq!(s.model, Some("WH-1000XM4"));
    // derived-upstream: cfg/WH-1000XM4.js batterySingle, c7d169b
    assert_eq!(s.parts, &[Part::Single]);
    assert_eq!(s.name.as_deref(), Some("Studio Cans"));
    // derived-upstream: the init reply at fixture time 80 (xm4_init_derived.txt)
    assert_eq!(
        s.battery,
        battery_72(Freshness::Snapshot { read_at: ms(80) })
    );
    assert_eq!(s.link, LinkState::Connected { since: ms(0) });
    assert_eq!(transport.mismatches(), Vec::<String>::new());
    assert_eq!(answer(&h.manager().listed()).await, Ok(()));
}

#[tokio::test(start_paused = true)]
async fn unknown_device_is_listed_not_recognised() {
    let device = PairedDevice {
        uuids: Vec::new(),
        modalias: None,
        ..xm4_device()
    };
    let transport = RecordedTransport::new(device, parse("").unwrap());
    let mut h = start(Arc::new(transport));
    let s = h.first("listing", |_| true).await;
    // our rule A1: a device without a Sony UUID is listed, its readings say why they are empty
    assert_eq!(s.model, None);
    assert_eq!(s.parts, &[] as &[Part]);
    assert_eq!(s.listening, Reading::Error(ReadError::ModelNotRecognised));
    assert_eq!(s.equalizer, Reading::Error(ReadError::ModelNotRecognised));
    assert_eq!(s.firmware, Reading::Error(ReadError::ModelNotRecognised));
    assert_eq!(s.battery, Vec::new());
    assert_eq!(s.link, LinkState::Connected { since: ms(0) });
    let ticket = h.manager().set(&s.id, Setting::EqBands([0; 6]));
    assert_eq!(
        ticket.poll(),
        Some(Err(ApiError::NotSupported {
            reason: "this device's model is not recognised"
        }))
    );
}

#[tokio::test(start_paused = true)]
async fn sony_v2_is_unsupported_and_never_opened() {
    let device = PairedDevice {
        uuids: vec![SONY_V1_UUID, SONY_V2_UUID],
        ..xm4_device()
    };
    // An open would write nothing but still show as a Connected event; the empty fixture means
    // any write would be a mismatch.
    let transport = RecordedTransport::new(device, parse("").unwrap());
    let mut opened = transport.events();
    let mut h = start(Arc::new(transport));
    let s = h.first("listing", |_| true).await;
    let unsupported = |(): ()| Reading::<String>::Unsupported {
        reason: "Sony protocol v2 is not ported yet".to_owned(),
    };
    // derived-upstream: sonyDevice.js _initialize picks v2 when the v2 UUID is advertised
    assert_eq!(s.firmware, unsupported(()));
    // derived-upstream: cfg/WH-1000XM4.js batterySingle, c7d169b
    assert_eq!(s.parts, &[Part::Single]);
    assert!(
        matches!(&s.listening, Reading::Unsupported { reason } if reason == "Sony protocol v2 is not ported yet")
    );
    assert!(matches!(
        &s.battery[..],
        [PartReading {
            part: Part::Single,
            reading: Reading::Unsupported { .. }
        }]
    ));
    h.at(10_000).await;
    assert!(opened.try_recv().is_err(), "a v2 device must not be opened");
}

#[tokio::test(start_paused = true)]
async fn open_busy_reports_error_reading() {
    let mut h = start(Arc::new(xm4(INIT).busy()));
    let s = h
        .first("busy", |s| {
            s.firmware == Reading::Error(ReadError::ControlChannelBusy)
        })
        .await;
    // our rule A1/D3: audio is connected, the control channel is not ours
    assert_eq!(s.link, LinkState::Connected { since: ms(0) });
    assert_eq!(
        s.battery,
        vec![PartReading {
            part: Part::Single,
            reading: Reading::Error(ReadError::ControlChannelBusy),
        }]
    );
    assert_eq!(s.listening, Reading::Error(ReadError::ControlChannelBusy));
    assert_eq!(s.equalizer, Reading::Error(ReadError::ControlChannelBusy));
    let ticket = h.manager().set(&s.id, Setting::EqBands([0; 6]));
    assert_eq!(ticket.poll(), Some(Err(ApiError::ControlChannelBusy)));
    assert_eq!(
        h.manager().refresh(&s.id).poll(),
        Some(Err(ApiError::ControlChannelBusy))
    );
}

/// Wraps a recorded transport: the first `busy_opens` opens fail with `ProfileBusy`, open times
/// are logged, the modalias can be withheld, events can be injected, the device can be taken out
/// of the listing, a listing can be made to never answer, and opens can be made slow.
struct Scripted {
    inner: RecordedTransport,
    start: Instant,
    busy_opens: AtomicUsize,
    opens: Mutex<Vec<u128>>,
    modalias: Mutex<Option<String>>,
    /// When set, every open fails with this error (after the busy ones).
    open_error: Mutex<Option<TransportError>>,
    injected: Mutex<Vec<mpsc::Sender<TransportEvent>>>,
    /// Whether the device is in the paired-device listing (it is by default).
    listed: AtomicBool,
    /// When set, every listing from then on never answers.
    listing_hangs: AtomicBool,
    /// How long each open takes before it answers, in milliseconds.
    open_delay_ms: AtomicU64,
}

impl Scripted {
    fn new(inner: RecordedTransport, busy_opens: usize) -> Self {
        Self {
            inner,
            start: Instant::now(),
            busy_opens: AtomicUsize::new(busy_opens),
            opens: Mutex::new(Vec::new()),
            modalias: Mutex::new(Some(XM4_MODALIAS.to_owned())),
            open_error: Mutex::new(None),
            injected: Mutex::new(Vec::new()),
            listed: AtomicBool::new(true),
            listing_hangs: AtomicBool::new(false),
            open_delay_ms: AtomicU64::new(0),
        }
    }

    fn opens(&self) -> Vec<u128> {
        self.opens.lock().unwrap().clone()
    }

    async fn inject(&self, event: TransportEvent) {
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
            if !self.listed.load(Ordering::SeqCst) {
                return Ok(Vec::new());
            }
            let mut list = self.inner.paired_devices().await?;
            for d in &mut list {
                d.modalias.clone_from(&self.modalias.lock().unwrap());
            }
            Ok(list)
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
            self.inner.open(addr, profile).await
        })
    }

    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        let (tx, rx) = mpsc::channel(16);
        self.injected.lock().unwrap().push(tx);
        rx
    }
}

#[tokio::test(start_paused = true)]
async fn busy_channel_is_retried_on_the_backoff_schedule() {
    let scripted = Arc::new(Scripted::new(xm4(INIT), 2));
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    let s = h.first("init after busy", init_done).await;
    // The plan's default backoff: 1000 ms, then 2000 ms.
    assert_eq!(scripted.opens(), vec![0, 1000, 3000]);
    assert_eq!(s.link, LinkState::Connected { since: ms(3000) });
    assert_eq!(
        s.battery,
        battery_72(Freshness::Snapshot { read_at: ms(3080) })
    );
}

#[tokio::test(start_paused = true)]
async fn busy_clears_when_the_open_succeeds() {
    let scripted = Arc::new(Scripted::new(xm4(INIT), 1));
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.first("busy", |s| {
        s.firmware == Reading::Error(ReadError::ControlChannelBusy)
    })
    .await;
    // The second open (at 1000, after the first backoff delay) succeeds. Before the device's
    // first reply (fixture time 20 after the open) no reading may still say another app holds
    // the channel: this session holds it (our rule A1).
    let s = h
        .first("session start", |s| {
            s.link == LinkState::Connected { since: ms(1000) }
        })
        .await;
    assert!(h.now_ms() < 1020, "observed at {} ms", h.now_ms());
    let busy = Reading::<String>::Error(ReadError::ControlChannelBusy);
    assert_ne!(s.firmware, busy);
    assert!(
        s.battery
            .iter()
            .all(|p| p.reading != Reading::Error(ReadError::ControlChannelBusy)),
        "{:?}",
        s.battery
    );
    assert_ne!(s.listening, Reading::Error(ReadError::ControlChannelBusy));
    assert_ne!(s.equalizer, Reading::Error(ReadError::ControlChannelBusy));
    h.first("init after busy", init_done).await;
}

#[tokio::test(start_paused = true)]
async fn backoff_repeats_its_last_delay() {
    let scripted = Arc::new(Scripted::new(xm4(INIT), 4));
    let config = ManagerConfig {
        reconnect_backoff_ms: vec![100, 500],
        ..ManagerConfig::new([7; 32])
    };
    let mut h = start_with(Arc::clone(&scripted) as Arc<dyn Transport>, config);
    h.first("init after busy", init_done).await;
    assert_eq!(scripted.opens(), vec![0, 100, 600, 1100, 1600]);
}

#[tokio::test(start_paused = true)]
async fn needs_modalias_is_rechecked_on_changed() {
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    *scripted.modalias.lock().unwrap() = None;
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    let s = h.first("listing", |_| true).await;
    // derived-upstream: model.rs match_device: a Sony UUID without modalias is NeedsModalias
    assert_eq!(s.model, None);
    assert_eq!(s.firmware, Reading::Error(ReadError::ModelNotRecognised));
    h.at(500).await;
    assert_eq!(scripted.opens(), Vec::<u128>::new());
    *scripted.modalias.lock().unwrap() = Some(XM4_MODALIAS.to_owned());
    scripted.inject(TransportEvent::Changed(ADDR)).await;
    let s = h.first("init", init_done).await;
    assert_eq!(s.model, Some("WH-1000XM4"));
    assert_eq!(scripted.opens(), vec![500]);
    assert_eq!(
        s.battery,
        battery_72(Freshness::Snapshot { read_at: ms(580) })
    );
}

#[tokio::test(start_paused = true)]
async fn reconnect_after_disconnect() {
    // `disconnect_at` drops only the control link; the device stays connected per the OS.
    let transport = xm4(INIT).disconnect_at(3000);
    let mut h = start(Arc::new(transport.clone()));
    h.first("init", init_done).await;
    // The session sets Lost { at: 3000 } and the supervisor replaces it in the same step with
    // Reconnecting { lost_at: 3000 }; the drop time is kept in `lost_at`.
    let s = h
        .first("reconnecting", |s| {
            matches!(s.link, LinkState::Reconnecting { .. })
        })
        .await;
    assert_eq!(s.link, LinkState::Reconnecting { lost_at: ms(3000) });
    let stale = Freshness::Stale { since: ms(3000) };
    // our rule A2: the values of a dropped link are stale, never current
    assert_eq!(s.battery, battery_72(stale));
    assert!(matches!(s.listening, Reading::Value { freshness, .. } if freshness == stale));
    assert!(matches!(s.firmware, Reading::Value { freshness, .. } if freshness == stale));
    // After the first backoff delay (1000 ms) the link is reopened and the init replayed.
    let s = h
        .first("reconnected", |s| {
            s.battery == battery_72(Freshness::Snapshot { read_at: ms(4080) })
        })
        .await;
    assert_eq!(s.link, LinkState::Connected { since: ms(4000) });
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn backoff_starts_over_after_a_successful_init() {
    let transport = xm4(INIT).disconnect_at(3000);
    let mut h = start(Arc::new(transport.clone()));
    // Each link: up at T, init done by T+120, dropped at T+3000, reopened 1000 ms later.
    for since in [4000, 8000] {
        let s = h
            .first("reconnected", |s| {
                s.link == LinkState::Connected { since: ms(since) }
            })
            .await;
        assert_eq!(s.link, LinkState::Connected { since: ms(since) });
    }
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn device_gone_after_drop_stays_lost() {
    let transport = xm4(INIT);
    let mut h = start(Arc::new(transport.clone()));
    h.first("init", init_done).await;
    h.at(3000).await;
    transport.set_connected(false);
    let s = h
        .first("lost", |s| matches!(s.link, LinkState::Lost { .. }))
        .await;
    assert_eq!(s.link, LinkState::Lost { at: ms(3000) });
    assert_eq!(s.battery, battery_72(Freshness::Stale { since: ms(3000) }));
    // No reconnect runs while the OS reports the device gone.
    h.at(60_000).await;
    let s = h.devices().remove(0);
    assert_eq!(s.link, LinkState::Lost { at: ms(3000) });
    assert_eq!(
        h.manager().set(&s.id, Setting::EqBands([0; 6])).poll(),
        Some(Err(ApiError::NotConnected))
    );
}

#[tokio::test(start_paused = true)]
async fn write_through_the_manager_is_confirmed() {
    let transport = xm4(&format!("{INIT}{SET_AMBIENT_12}"));
    let mut h = start(Arc::new(transport.clone()));
    let s = h.first("init", init_done).await;
    h.at(1000).await;
    let ambient_12 = NcAsmSetting {
        mode: ListeningMode::Ambient,
        focus_on_voice: false,
        ambient_level: 12,
    };
    let ticket = h.manager().set(&s.id, Setting::Listening(ambient_12));
    assert_eq!(ticket.poll(), None);
    assert_eq!(answer(&ticket).await, Ok(WriteOutcome::Confirmed));
    let s = h.devices().remove(0);
    // derived-upstream: sonySocketV1.js:_parseAmbientSoundControl of the read-back at 1030
    assert_eq!(
        s.listening,
        Reading::Value {
            value: WriteState::Confirmed(ambient_12),
            freshness: Freshness::Snapshot { read_at: ms(1030) },
        }
    );
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn unknown_id_is_device_unknown() {
    let h = start(Arc::new(xm4(INIT)));
    let id = dc_core::DeviceId::from_bytes([0; 16]);
    assert_eq!(
        h.manager().set(&id, Setting::EqBands([0; 6])).poll(),
        Some(Err(ApiError::DeviceUnknown))
    );
    assert_eq!(
        h.manager().refresh(&id).poll(),
        Some(Err(ApiError::DeviceUnknown))
    );
}

#[tokio::test(start_paused = true)]
async fn repaint_called_on_change() {
    let mut h = start(Arc::new(xm4(INIT)));
    h.first("listing", |_| true).await;
    let before = h.repaints.load(Ordering::SeqCst);
    h.first("init", init_done).await;
    assert!(h.repaints.load(Ordering::SeqCst) > before);
}

#[tokio::test(start_paused = true)]
async fn shutdown_closes_links() {
    let transport = xm4(INIT);
    let mut link_events = transport.events();
    let mut h = start(Arc::new(transport.clone()));
    h.first("init", init_done).await;
    assert_eq!(
        link_events.recv().await,
        Some(TransportEvent::Connected(ADDR))
    );
    h.at(500).await;
    let manager = h.manager.take().unwrap();
    let ticket = manager.shutdown();
    let answer = tokio::task::spawn_blocking(move || ticket.wait())
        .await
        .unwrap();
    assert_eq!(answer, Ok(()));
    // The session dropped its link; the replay sees the host side close.
    assert_eq!(
        timeout(Duration::from_secs(1), link_events.recv()).await,
        Ok(Some(TransportEvent::Disconnected(ADDR)))
    );
    assert_eq!(h.now_ms(), 500);
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn shutdown_during_backoff_ends_promptly() {
    let scripted = Arc::new(Scripted::new(xm4(INIT), usize::MAX));
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.first("busy", |s| {
        s.firmware == Reading::Error(ReadError::ControlChannelBusy)
    })
    .await;
    h.at(100).await;
    let ticket = h.manager.take().unwrap().shutdown();
    let answer = tokio::task::spawn_blocking(move || ticket.wait())
        .await
        .unwrap();
    assert_eq!(answer, Ok(()));
    assert_eq!(scripted.opens(), vec![0]);
}

fn header_only(address: &str, name: Option<&str>) -> String {
    let mut text = format!("# provenance: derived-upstream\n# address: {address}\n");
    if let Some(name) = name {
        writeln!(text, "# name: {name}").unwrap();
    }
    text
}

#[tokio::test(start_paused = true)]
async fn devices_sorted_by_name_then_id_unnamed_last() {
    let fixtures = [
        header_only("02:00:00:00:00:01", Some("Studio Cans")),
        header_only("02:00:00:00:00:02", None),
        header_only("02:00:00:00:00:03", Some("Attic Buds")),
        header_only("02:00:00:00:00:04", Some("Studio Cans")),
    ];
    let devices: Vec<(&str, ReplayOptions)> = fixtures
        .iter()
        .map(|t| (t.as_str(), ReplayOptions::default()))
        .collect();
    let transport = testing::recorded_many(&devices).unwrap();
    let mut h = start(transport);
    let list = h.until("listing", |d| d.len() == 4).await;
    let names: Vec<Option<&str>> = list.iter().map(|s| s.name.as_deref()).collect();
    assert_eq!(
        names,
        vec![
            Some("Attic Buds"),
            Some("Studio Cans"),
            Some("Studio Cans"),
            None
        ]
    );
    assert!(list[1].id < list[2].id);
}

#[tokio::test(start_paused = true)]
async fn testing_recorded_reads_the_fixture_header() {
    let transport = testing::recorded(INIT, ReplayOptions::default()).unwrap();
    let mut h = start(transport);
    let s = h.first("init", init_done).await;
    assert_eq!(s.model, Some("WH-1000XM4"));
    assert_eq!(s.name.as_deref(), Some("Studio Cans"));
    assert_eq!(
        s.battery,
        battery_72(Freshness::Snapshot { read_at: ms(80) })
    );

    let busy = testing::recorded(
        INIT,
        ReplayOptions {
            busy: true,
            ..ReplayOptions::default()
        },
    )
    .unwrap();
    let mut h = start(busy);
    h.first("busy", |s| {
        s.firmware == Reading::Error(ReadError::ControlChannelBusy)
    })
    .await;

    let no_address = INIT.replace("# address: 02:00:00:00:00:01\n", "");
    assert_eq!(
        testing::recorded(&no_address, ReplayOptions::default()).err(),
        Some(ReplayError::MissingHeader("address"))
    );
    let other_model = INIT.replace("# model: WH-1000XM4", "# model: Not A Model");
    assert_eq!(
        testing::recorded(&other_model, ReplayOptions::default()).err(),
        Some(ReplayError::UnknownModel("Not A Model".to_owned()))
    );
}

/// The public entry: its own runtime and thread, real time, `Ticket::wait`.
#[test]
fn public_start_runs_and_shuts_down() {
    let transport = testing::recorded(INIT, ReplayOptions::default()).unwrap();
    let manager = DeviceManager::start(
        transport,
        Clock::system(),
        Arc::new(|| {}),
        ManagerConfig::new([7; 32]),
    )
    .unwrap();
    assert_eq!(manager.listed().wait(), Ok(()));
    let started = std::time::Instant::now();
    loop {
        let devices = manager.devices();
        if devices.first().is_some_and(init_done) {
            assert_eq!(devices[0].model, Some("WH-1000XM4"));
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "{devices:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(manager.shutdown().wait(), Ok(()));
}

#[tokio::test(start_paused = true)]
async fn open_not_connected_while_listed_connected_backs_off() {
    // The listing and the open are separate OS reads and can disagree for a moment.
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    *scripted.open_error.lock().unwrap() = Some(TransportError::NotConnected);
    let h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    timeout(Duration::from_secs(60), h.at(3500))
        .await
        .expect("the manager spun without yielding");
    assert_eq!(scripted.opens(), vec![0, 1000, 3000]);
}

#[tokio::test(start_paused = true)]
async fn shutdown_with_a_full_command_queue_still_ends() {
    let transport = xm4(INIT);
    let mut h = start(Arc::new(transport.clone()));
    let s = h.first("init", init_done).await;
    h.at(500).await;
    // Fill the session's command channel without letting the session run.
    let tickets: Vec<_> = (0..8)
        .map(|_| h.manager().set(&s.id, Setting::EqBands([0; 6])))
        .collect();
    let ticket = h.manager.take().unwrap().shutdown();
    let answer = timeout(
        Duration::from_secs(60),
        tokio::task::spawn_blocking(move || ticket.wait()),
    )
    .await
    .expect("shutdown did not finish")
    .unwrap();
    assert_eq!(answer, Ok(()));
    for ticket in &tickets {
        assert!(ticket.poll().is_some(), "every write is answered");
    }
}

#[tokio::test(start_paused = true)]
async fn drop_without_shutdown_closes_links() {
    let transport = xm4(INIT);
    let mut link_events = transport.events();
    let mut h = start(Arc::new(transport.clone()));
    h.first("init", init_done).await;
    assert_eq!(
        link_events.recv().await,
        Some(TransportEvent::Connected(ADDR))
    );
    h.at(500).await;
    // A front end that exits without calling shutdown still releases the control channel
    // (rule D4).
    drop(h.manager.take());
    assert_eq!(
        timeout(Duration::from_millis(100), link_events.recv()).await,
        Ok(Some(TransportEvent::Disconnected(ADDR)))
    );
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn busy_then_device_gone_is_removed() {
    let scripted = Arc::new(Scripted::new(xm4(INIT), usize::MAX));
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    let s = h
        .first("busy", |s| {
            s.firmware == Reading::Error(ReadError::ControlChannelBusy)
        })
        .await;
    h.at(500).await;
    // The device is unpaired while another app holds its channel.
    scripted.listed.store(false, Ordering::SeqCst);
    scripted.inject(TransportEvent::Changed(ADDR)).await;
    h.until("removed", <[DeviceSnapshot]>::is_empty).await;
    h.at(60_000).await;
    assert!(h.devices().is_empty(), "{:?}", h.devices());
    assert_eq!(scripted.opens(), vec![0]);
    assert_eq!(
        h.manager().set(&s.id, Setting::EqBands([0; 6])).poll(),
        Some(Err(ApiError::DeviceUnknown))
    );
}

#[tokio::test(start_paused = true)]
async fn shutdown_cancels_listing_in_flight() {
    // The first listing never answers.
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    scripted.listing_hangs.store(true, Ordering::SeqCst);
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.at(100).await;
    let listed = h.manager().listed();
    let ticket = h.manager.take().unwrap().shutdown();
    assert_eq!(
        timeout(Duration::from_secs(1), answer(&ticket)).await,
        Ok(Ok(()))
    );
    assert_eq!(
        timeout(Duration::from_secs(1), answer(&listed)).await,
        Ok(Err(ApiError::Shutdown))
    );
    assert_eq!(scripted.opens(), Vec::<u128>::new());

    // A supervisor's listing (after the first backoff delay, at 1000) never answers.
    let scripted = Arc::new(Scripted::new(xm4(INIT), usize::MAX));
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.first("busy", |s| {
        s.firmware == Reading::Error(ReadError::ControlChannelBusy)
    })
    .await;
    scripted.listing_hangs.store(true, Ordering::SeqCst);
    h.at(1500).await;
    let ticket = h.manager.take().unwrap().shutdown();
    assert_eq!(
        timeout(Duration::from_secs(1), answer(&ticket)).await,
        Ok(Ok(()))
    );
    assert_eq!(scripted.opens(), vec![0]);
}

#[tokio::test(start_paused = true)]
async fn relisted_device_gets_one_supervisor() {
    let scripted = Arc::new(Scripted::new(xm4(INIT), usize::MAX));
    // Each open takes 300 ms, so the first supervisor is still opening when the device is
    // removed (at 100) and listed again (at 200).
    scripted.open_delay_ms.store(300, Ordering::SeqCst);
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.at(100).await;
    scripted.listed.store(false, Ordering::SeqCst);
    scripted.inject(TransportEvent::Changed(ADDR)).await;
    h.until("removed", <[DeviceSnapshot]>::is_empty).await;
    h.at(200).await;
    scripted.listed.store(true, Ordering::SeqCst);
    scripted.inject(TransportEvent::Changed(ADDR)).await;
    h.until("listed again", |d| d.len() == 1).await;
    h.at(10_000).await;
    // The first supervisor ends when its open answers (at 300). The second opens at 200 and then
    // once per backoff step after each 300 ms open: 500 + 1000, 1800 + 2000, 4100 + 5000.
    assert_eq!(scripted.opens(), vec![0, 200, 1500, 3800, 9100]);
    let s = h.devices().remove(0);
    assert_eq!(s.firmware, Reading::Error(ReadError::ControlChannelBusy));
    assert_eq!(
        h.manager().set(&s.id, Setting::EqBands([0; 6])).poll(),
        Some(Err(ApiError::ControlChannelBusy))
    );
}

#[tokio::test(start_paused = true)]
async fn old_supervisor_never_overwrites_the_new_ones_control() {
    let scripted = Arc::new(Scripted::new(xm4(INIT), usize::MAX));
    // The first supervisor's open answers (busy) only at 1000.
    scripted.open_delay_ms.store(1000, Ordering::SeqCst);
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.at(100).await;
    scripted.listed.store(false, Ordering::SeqCst);
    scripted.inject(TransportEvent::Changed(ADDR)).await;
    h.until("removed", <[DeviceSnapshot]>::is_empty).await;
    // Listed again with a faster open: the new supervisor is busy by 300 and holds
    // `Control::Busy`; its next open is at 1300.
    scripted.open_delay_ms.store(100, Ordering::SeqCst);
    h.at(200).await;
    scripted.listed.store(true, Ordering::SeqCst);
    scripted.inject(TransportEvent::Changed(ADDR)).await;
    let s = h.until("listed again", |d| d.len() == 1).await.remove(0);
    h.at(500).await;
    assert_eq!(
        h.manager().set(&s.id, Setting::EqBands([0; 6])).poll(),
        Some(Err(ApiError::ControlChannelBusy))
    );
    // The old supervisor ends at 1000 (its device is gone) and resets its own control to idle;
    // that must not reach the new entry.
    h.at(1100).await;
    assert_eq!(scripted.opens(), vec![0, 200]);
    assert_eq!(
        h.manager().set(&s.id, Setting::EqBands([0; 6])).poll(),
        Some(Err(ApiError::ControlChannelBusy))
    );
}

#[tokio::test(start_paused = true)]
async fn device_removed_while_opening_drops_the_link_it_gets() {
    let transport = xm4(INIT);
    let mut link_events = transport.events();
    let scripted = Arc::new(Scripted::new(transport.clone(), 0));
    // The open succeeds at 300, after the device left the listing (at 100).
    scripted.open_delay_ms.store(300, Ordering::SeqCst);
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.at(100).await;
    scripted.listed.store(false, Ordering::SeqCst);
    scripted.inject(TransportEvent::Changed(ADDR)).await;
    h.until("removed", <[DeviceSnapshot]>::is_empty).await;
    assert_eq!(
        link_events.recv().await,
        Some(TransportEvent::Connected(ADDR))
    );
    // No session may run on a link nobody lists: it is dropped at once, freeing the channel
    // for other apps (rule D4), not at shutdown.
    assert_eq!(
        timeout(Duration::from_millis(100), link_events.recv()).await,
        Ok(Some(TransportEvent::Disconnected(ADDR)))
    );
    assert!(h.devices().is_empty(), "{:?}", h.devices());
}

/// Reads `events` until it ends, failing if it does not end within a minute of tokio time.
async fn until_ended(events: &mut mpsc::Receiver<DeviceEvent>) {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        match timeout(deadline - Instant::now(), events.recv()).await {
            Ok(Some(DeviceEvent::Changed(_))) => {}
            Ok(None) => return,
            Err(elapsed) => panic!("{elapsed}: the event stream did not end"),
        }
    }
}

#[tokio::test(start_paused = true)]
async fn event_stream_ends_after_shutdown_start_on() {
    let mut h = start(Arc::new(xm4(INIT)));
    h.first("init", init_done).await;
    let mut second = h.manager().subscribe();
    let ticket = h.manager.take().unwrap().shutdown();
    assert_eq!(
        timeout(Duration::from_secs(1), answer(&ticket)).await,
        Ok(Ok(()))
    );
    until_ended(&mut h.events).await;
    until_ended(&mut second).await;
}

/// The public entry, on its own runtime and real time.
#[test]
fn event_stream_ends_after_shutdown_start() {
    let transport = testing::recorded(INIT, ReplayOptions::default()).unwrap();
    let manager = DeviceManager::start(
        transport,
        Clock::system(),
        Arc::new(|| {}),
        ManagerConfig::new([7; 32]),
    )
    .unwrap();
    let mut events = manager.subscribe();
    assert_eq!(manager.listed().wait(), Ok(()));
    assert_eq!(manager.shutdown().wait(), Ok(()));
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        while events.blocking_recv().is_some() {}
        let _ = done_tx.send(());
    });
    // A bound only for a failing run; a passing run ends as soon as the stream does.
    assert_eq!(done_rx.recv_timeout(Duration::from_secs(30)), Ok(()));
}
