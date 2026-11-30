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
use std::sync::atomic::{AtomicUsize, Ordering};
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

const XM5_INIT: &str = include_str!("fixtures/xm5_init_derived.txt");

/// Wraps a recorded transport and logs the profile of every open.
struct Profiled {
    inner: RecordedTransport,
    profiles: Mutex<Vec<LinkProfile>>,
}

impl Transport for Profiled {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        self.inner.paired_devices()
    }

    fn open(
        &self,
        addr: BtAddr,
        profile: LinkProfile,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        self.profiles.lock().unwrap().push(profile);
        self.inner.open(addr, profile)
    }

    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        self.inner.events()
    }
}

fn is_not_ported<T>(r: &Reading<T>, not_ported: &str) -> bool {
    matches!(r, Reading::Unsupported { reason } if reason == not_ported)
}

#[tokio::test(start_paused = true)]
async fn sony_v2_device_runs_a_v2_session() {
    let device = PairedDevice {
        addr: ADDR,
        name: Some("Studio Cans".to_owned()),
        // derived-upstream: deviceConfigs/WH-1000XM5.js modaliasPrefix 'v054Cp0DF0', c7d169b
        modalias: Some("bluetooth:v054Cp0DF0".to_owned()),
        uuids: vec![SONY_V1_UUID, SONY_V2_UUID],
        connected: true,
    };
    let transport = Arc::new(Profiled {
        inner: RecordedTransport::new(device, parse(XM5_INIT).unwrap()),
        profiles: Mutex::new(Vec::new()),
    });
    let mut h = start(Arc::clone(&transport) as Arc<dyn Transport>);
    let s = h
        .first(
            "v2 init",
            |s| matches!(s.battery.first(), Some(p) if matches!(p.reading, Reading::Value { .. })),
        )
        .await;
    // derived-upstream: sonyDevice.js _initialize picks v2 when the v2 UUID is advertised
    assert_eq!(
        *transport.profiles.lock().unwrap(),
        vec![LinkProfile::Rfcomm {
            service: SONY_V2_UUID
        }]
    );
    // derived-upstream: sonySocketV2.js _parseDeviceInfoFirmware :128 (05 02 05 "1.2.3"); the
    // fixture's synthetic firmware, read 40 ms after the open
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "1.2.3".to_owned(),
            freshness: Freshness::Snapshot { read_at: ms(40) },
        }
    );
    // derived-upstream: sonySocketV2.js _parseBatteryStatus (23 08 50 00: single, 80%, not
    // charging), read at 100
    assert_eq!(s.parts, &[Part::Single]);
    assert_eq!(
        s.battery,
        vec![PartReading {
            part: Part::Single,
            reading: Reading::Value {
                value: Battery {
                    percent: Percent::new(80).unwrap(),
                    charging: Some(false),
                },
                freshness: Freshness::Snapshot { read_at: ms(100) },
            },
        }]
    );
    let not_ported = "Sony protocol v2 is not ported yet";
    // No reading anywhere in the snapshot is "not ported yet".
    assert!(!is_not_ported(&s.listening, not_ported));
    assert!(!is_not_ported(&s.equalizer, not_ported));
    assert!(!is_not_ported(&s.firmware, not_ported));
    assert!(!is_not_ported(&s.speak_to_chat, not_ported));
    assert!(!is_not_ported(&s.speak_to_chat_config, not_ported));
    assert!(!is_not_ported(&s.dsee, not_ported));
    assert!(!is_not_ported(&s.pause_when_taken_off, not_ported));
    assert!(!is_not_ported(&s.auto_power_off, not_ported));
    assert!(!is_not_ported(&s.voice_notifications, not_ported));
    assert!(!is_not_ported(&s.paired_hosts, not_ported));
    assert!(
        !s.battery
            .iter()
            .any(|p| is_not_ported(&p.reading, not_ported))
    );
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
/// are logged, the modalias can be withheld, and events can be injected.
struct Scripted {
    inner: RecordedTransport,
    start: Instant,
    busy_opens: AtomicUsize,
    opens: Mutex<Vec<u128>>,
    modalias: Mutex<Option<String>>,
    /// When set, every open fails with this error (after the busy ones).
    open_error: Mutex<Option<TransportError>>,
    injected: Mutex<Vec<mpsc::Sender<TransportEvent>>>,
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

#[path = "manager/galaxy.rs"]
mod galaxy;
