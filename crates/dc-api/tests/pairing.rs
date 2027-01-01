//! Scanning and pairing through the device manager, on `FakeRadio` and tokio's paused clock.
//!
//! Provenance: scripts are ours (a scripted radio is not a device); expected values come from the
//! task brief's rulings and the mock (`design/mock/index.html:<line>, commit ad7aa27`), and the model
//! names from the model tables (derived-upstream BudsLink c7d169b). No expected value is copied
//! from our own output.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::arithmetic_side_effects,
    clippy::many_single_char_names,
    clippy::assert_is_empty,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use dc_api::testing::{self, Expect, FakeRadio, PairScript, PairStep, RadioScript, ReplayOptions};
use dc_api::{
    AdapterView, Answer, ApiError, CancelReason, DeviceManager, Hint, LISTED_WITHIN, ManagerConfig,
    NearbyRow, PAIR_EFFECT, PAIR_TIMEOUT, PairConfirmation, PairDone, PairFailure, PairView,
    Pairing, Prompt, Recognition, Repaint, Scan, ScanView, SettingsSupport, Support,
    likely_model_by_name,
};
use dc_core::{Brand, Clock, Timestamp};
use dc_protocol::galaxy::models::{GALAXY_MODELS, GalaxyModelId};
use dc_protocol::model::{GALAXY_MEP_UUID, SONY_V2_UUID, SPP_UUID, Uuid128};
use dc_protocol::sony::models::SONY_MODELS;
use dc_transport::{
    AdapterState, BoxFuture, BtAddr, Link, LinkProfile, Nearby, PairError, PairSession,
    PairedDevice, ScanEvent, ScanSession, Transport, TransportError, TransportEvent,
};
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::time::{Instant, timeout};

/// A scan step far in the future, so a script's scan channel stays open for the whole test.
const HOLD: u64 = 3_000_000_000;

fn addr(n: u8) -> BtAddr {
    BtAddr([2, 0, 0, 0, 0, n])
}

fn nearby(n: u8, name: &str, class: Option<u32>) -> Nearby {
    Nearby {
        addr: addr(n),
        name: Some(name.to_owned()),
        class,
        uuids: Vec::new(),
        modalias: None,
        appearance: None,
        paired: false,
    }
}

fn found(n: u8, name: &str, class: Option<u32>) -> (u64, ScanEvent) {
    (0, ScanEvent::Found(nearby(n, name, class)))
}

/// The scan list with the trailing hold step.
fn scan_of(mut events: Vec<(u64, ScanEvent)>) -> Vec<(u64, ScanEvent)> {
    events.push((HOLD, ScanEvent::Stopped));
    events
}

const BUDS: &str = "Galaxy Buds Pro (A1B2)";
const AUDIO_VIDEO: Option<u32> = Some(0x0024_0404);

fn script(scan: Vec<(u64, ScanEvent)>, pairs: Vec<(BtAddr, PairScript)>) -> RadioScript {
    RadioScript {
        adapter: Vec::new(),
        scan: scan_of(scan),
        pairs,
        paired: Vec::new(),
    }
}

fn steps(steps: Vec<(u64, PairStep)>) -> PairScript {
    PairScript { steps }
}

struct Harness {
    manager: DeviceManager,
    repaints: Arc<AtomicUsize>,
}

fn start(transport: Arc<dyn Transport>) -> Harness {
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let repaints = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&repaints);
    let repaint: Repaint = Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    let manager = testing::start_on(
        &Handle::current(),
        transport,
        clock,
        repaint,
        ManagerConfig::new([7; 32]),
    );
    Harness { manager, repaints }
}

/// Lets every ready task run, and moves the paused clock on by `d`.
async fn run_for(d: Duration) {
    tokio::time::advance(d).await;
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
}

async fn scan_until(scan: &mut Scan, what: &str, mut f: impl FnMut(&ScanView) -> bool) -> ScanView {
    let wait = async {
        loop {
            let view = scan.view();
            if f(&view) {
                return view;
            }
            scan.changed().await;
        }
    };
    timeout(Duration::from_secs(600), wait)
        .await
        .unwrap_or_else(|_| panic!("timed out waiting for {what}: {:?}", scan.view()))
}

async fn pair_until(p: &mut Pairing, what: &str, mut f: impl FnMut(&PairView) -> bool) -> PairView {
    let wait = async {
        loop {
            let view = p.view();
            if f(&view) {
                return view;
            }
            p.changed().await;
        }
    };
    timeout(Duration::from_secs(600), wait)
        .await
        .unwrap_or_else(|_| panic!("timed out waiting for {what}: {:?}", p.view()))
}

fn is_done(v: &PairView) -> bool {
    match v {
        PairView::Done(_) => true,
        PairView::Starting | PairView::Pairing | PairView::Prompt(_) | PairView::Bonded => false,
    }
}

fn is_prompt(v: &PairView) -> bool {
    match v {
        PairView::Prompt(_) => true,
        PairView::Starting | PairView::Pairing | PairView::Bonded | PairView::Done(_) => false,
    }
}

fn named<'a>(view: &'a ScanView, name: &str) -> &'a NearbyRow {
    view.rows
        .iter()
        .find(|r| r.name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("no row named {name}: {view:?}"))
}

/// Starts a scan on a radio and waits for the row named `name`.
async fn row(h: &Harness, name: &str) -> (Scan, NearbyRow) {
    let mut scan = h.manager.scan();
    let view = scan_until(&mut scan, name, |v| {
        v.rows.iter().any(|r| r.name.as_deref() == Some(name))
    })
    .await;
    let row = named(&view, name).clone();
    (scan, row)
}

fn confirm(row: &NearbyRow) -> PairConfirmation {
    PairConfirmation::shown(row, PAIR_EFFECT)
}

fn confirm_prompt() -> PairStep {
    PairStep::Prompt {
        prompt: Prompt::ConfirmNumber { passkey: 482_915 },
        expect: Expect::Yes,
    }
}

fn done_ok(v: &PairView) -> Option<PairDone> {
    match v {
        PairView::Done(Ok(d)) => Some(d.clone()),
        PairView::Done(Err(_))
        | PairView::Starting
        | PairView::Pairing
        | PairView::Prompt(_)
        | PairView::Bonded => None,
    }
}

// ---- hints and rows -------------------------------------------------------------------------

// The adapter's words reach the view; the mock draws the service error as
// "Bluetooth error: the Bluetooth service did not answer." (design/mock/index.html:1159, commit ad7aa27).
#[tokio::test(start_paused = true)]
async fn adapter_states_reach_the_view() {
    let radio = testing::radio(RadioScript {
        adapter: vec![
            (0, AdapterState::PoweredOff),
            (1000, AdapterState::NoAdapter),
            (
                1000,
                AdapterState::ServiceUnavailable {
                    error: "the Bluetooth service did not answer".to_owned(),
                },
            ),
            (1000, AdapterState::Ready),
        ],
        scan: scan_of(vec![(3500, ScanEvent::Found(nearby(1, BUDS, AUDIO_VIDEO)))]),
        pairs: Vec::new(),
        paired: Vec::new(),
    });
    let h = start(radio.clone());
    let mut scan = h.manager.scan();
    for want in [
        AdapterView::PoweredOff,
        AdapterView::NoAdapter,
        AdapterView::ServiceUnavailable {
            error: "the Bluetooth service did not answer".to_owned(),
        },
    ] {
        scan_until(&mut scan, "adapter state", |v| v.adapter == want).await;
        assert!(scan.view().rows.is_empty());
    }
    // Ready starts the scan with no new call: the row appears.
    let view = scan_until(&mut scan, "a row", |v| !v.rows.is_empty()).await;
    assert_eq!(view.adapter, AdapterView::Ready);
    assert!(radio.scanning());
}

#[tokio::test(start_paused = true)]
async fn rows_have_hints_and_paired_flag() {
    let mut already = nearby(6, "Old Buds", None);
    already.paired = true;
    let radio = testing::radio(script(
        vec![
            found(1, BUDS, AUDIO_VIDEO),
            found(2, "Galaxy Buds2", AUDIO_VIDEO),
            found(3, "WH-1000XM5", AUDIO_VIDEO),
            found(4, "WH-1000XM4", AUDIO_VIDEO),
            found(5, "Speaker 3C", AUDIO_VIDEO),
            (0, ScanEvent::Found(already)),
        ],
        Vec::new(),
    ));
    let h = start(radio);
    let mut scan = h.manager.scan();
    let view = scan_until(&mut scan, "six rows", |v| v.rows.len() == 6).await;
    let hint = |n: &str| named(&view, n).hint;
    let samsung = |model, support| {
        Some(Hint {
            model,
            brand: Brand::Samsung,
            support,
        })
    };
    let sony = |model, support| {
        Some(Hint {
            model,
            brand: Brand::Sony,
            support,
        })
    };
    // ruling 16 (support by family); every Galaxy model has a session now, so the Buds2 is read
    // and set like the Pro (it was `NotPorted` while only the Pro layout was decoded)
    assert_eq!(hint(BUDS), samsung("Galaxy Buds Pro", Support::InApp));
    assert_eq!(
        hint("Galaxy Buds2"),
        samsung("Galaxy Buds2", Support::InApp)
    );
    assert_eq!(hint("WH-1000XM5"), sony("WH-1000XM5", Support::CliOnly));
    assert_eq!(hint("WH-1000XM4"), sony("WH-1000XM4", Support::InApp));
    assert_eq!(hint("Speaker 3C"), None);
    // first-seen order, and the paired flag from the transport
    let names: Vec<_> = view.rows.iter().map(|r| r.name.clone().unwrap()).collect();
    assert_eq!(
        names,
        [
            BUDS,
            "Galaxy Buds2",
            "WH-1000XM5",
            "WH-1000XM4",
            "Speaker 3C",
            "Old Buds"
        ]
    );
    assert!(named(&view, "Old Buds").paired);
    assert!(!named(&view, BUDS).paired);
    assert!(
        h.repaints.load(Ordering::SeqCst) > 0,
        "a view change repaints"
    );
}

// The "advertises v2 upstream" comments in dc-protocol's sony/models.rs (upstream not re-read);
// ruling 16.
const SONY_V2: [&str; 13] = [
    // observed: mos9527 tests/WF-LC900-2.0.3, 6d6296ad
    "LinkBuds Clip",
    "LinkBuds Fit",
    "LinkBuds S",
    "WF-1000XM3",
    "WF-1000XM4",
    "WF-1000XM5",
    "WF-1000XM6",
    "WF-C700N",
    // observed: BudsLink issue 158 and duckysilicon/BudsLink 61fb995
    "WH-1000XM4C",
    "WH-1000XM5",
    "WH-1000XM6",
    // two owners' programs speak v2 to a real one: docs/sony-id-audit.md
    "WH-CH520",
    "WH-CH720N",
];

#[tokio::test(start_paused = true)]
async fn hint_support_by_family() {
    for m in &GALAXY_MODELS {
        // derived-upstream: galaxyBudsDetector.js:82-112 has no name rule for the original
        // Galaxy Buds, which is found by its legacy UUID only (c7d169b). A name gives no hint.
        if m.id == GalaxyModelId::Buds {
            assert_eq!(likely_model_by_name(m.name), None);
        } else {
            let hint =
                likely_model_by_name(m.name).unwrap_or_else(|| panic!("no hint for {}", m.name));
            assert_eq!(hint.model, m.name);
            assert_eq!(hint.brand, Brand::Samsung);
            // ruling 16, changed when every layout was decoded: every Galaxy model has a session,
            // so none is `NotPorted` (only the Buds Pro had one before).
            assert_eq!(hint.support, Support::InApp, "{}", m.name);
        }
        // ... and every Galaxy model's snapshot says its settings are read and set by the CLI.
        let text = format!(
            "# address: 02:00:00:00:00:01\n# name: {0}\n# model: {0}\n",
            m.name
        );
        let transport = testing::recorded(&text, ReplayOptions::default()).unwrap();
        let mut h = start(transport);
        let listed = h.manager.listed();
        while listed.poll().is_none() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        let devices = h.manager.devices();
        let snapshot = devices.first().unwrap();
        assert_eq!(snapshot.settings, SettingsSupport::CliOnly, "{}", m.name);
        drop(std::mem::replace(&mut h.manager, dead_manager()));
    }
    for m in &SONY_MODELS {
        let hint = likely_model_by_name(m.name).unwrap_or_else(|| panic!("no hint for {}", m.name));
        assert_eq!(hint.brand, Brand::Sony);
        assert_eq!(hint.model, m.name);
        let want = if SONY_V2.contains(&m.name) {
            Support::CliOnly
        } else {
            Support::InApp
        };
        assert_eq!(hint.support, want, "{}", m.name);
    }
}

/// A manager over a radio that does nothing, to replace one that is dropped.
fn dead_manager() -> DeviceManager {
    start(testing::radio(RadioScript::default())).manager
}

#[tokio::test(start_paused = true)]
async fn audio_looking_by_class_or_hint() {
    let radio = testing::radio(script(
        vec![
            found(1, "Speaker 3C", AUDIO_VIDEO),
            // design/mock/index.html:1112, commit ad7aa27 (Living room TV: a peripheral class, listed but not audio looking)
            found(2, "Living room TV", Some(0x0000_0540)),
            found(3, BUDS, None),
            found(4, "Mystery", None),
        ],
        Vec::new(),
    ));
    let h = start(radio);
    let mut scan = h.manager.scan();
    let view = scan_until(&mut scan, "four rows", |v| v.rows.len() == 4).await;
    assert!(named(&view, "Speaker 3C").audio_looking);
    assert!(!named(&view, "Living room TV").audio_looking);
    assert!(named(&view, BUDS).audio_looking);
    assert!(!named(&view, "Mystery").audio_looking);
}

#[tokio::test(start_paused = true)]
// The mock's dialog also names a part ("Part: Whole device", :1200); `PairConfirmation` carries
// none, as the existing `Confirmation` carries none either (parked: needs an interface change).
async fn confirmation_names_device_model_and_effect() {
    let h = start(testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        Vec::new(),
    )));
    let (_scan, row) = row(&h, BUDS).await;
    let c = PairConfirmation::shown(&row, PAIR_EFFECT);
    assert_eq!(c.device(), row.id);
    assert_eq!(c.model(), Some("Galaxy Buds Pro"));
    assert_eq!(c.effect(), PAIR_EFFECT);
    // design/mock/index.html:1200, commit ad7aa27
    assert_eq!(
        PAIR_EFFECT,
        "Pairs it with this computer, marks it trusted and connects it. You can unpair it later."
    );
}

#[tokio::test(start_paused = true)]
async fn debug_redacts_rows_confirmations_and_views() {
    let h = start(testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        Vec::new(),
    )));
    let (_scan, row) = row(&h, BUDS).await;
    let c = confirm(&row);
    for text in [format!("{row:?}"), format!("{c:?}")] {
        assert!(!text.contains("Galaxy"), "{text}");
        assert!(!text.contains("Buds"), "{text}");
        assert!(!text.contains("A1B2"), "{text}");
        assert!(!text.contains("02:00"), "{text}");
    }
    let view = PairView::Prompt(Prompt::ConfirmNumber { passkey: 482_915 });
    assert!(!format!("{view:?}").contains("482915"));
    let done = PairView::Done(Ok(PairDone {
        device: row.id,
        listed: true,
        connected: true,
        recognised: Recognition::Checking,
    }));
    assert!(!format!("{done:?}").contains(&row.id.to_string()));
}

#[tokio::test(start_paused = true)]
async fn not_on_this_platform() {
    let transport =
        testing::recorded("# address: 02:00:00:00:00:01\n", ReplayOptions::default()).unwrap();
    let h = start(transport);
    let mut scan = h.manager.scan();
    let view = scan_until(&mut scan, "the adapter", |v| {
        v.adapter == AdapterView::NotOnThisPlatform
    })
    .await;
    assert!(view.rows.is_empty());
}

// Task 17: when the scan's event channel closes, every row is stale and the list is cleared.
#[tokio::test(start_paused = true)]
async fn a_closed_scan_clears_its_rows() {
    let radio = testing::radio(RadioScript {
        adapter: Vec::new(),
        scan: vec![found(1, BUDS, AUDIO_VIDEO), (1000, ScanEvent::Stopped)],
        pairs: Vec::new(),
        paired: Vec::new(),
    });
    let h = start(radio);
    let mut scan = h.manager.scan();
    scan_until(&mut scan, "a row", |v| !v.rows.is_empty()).await;
    scan_until(&mut scan, "no rows", |v| v.rows.is_empty()).await;
}

// ---- pairing --------------------------------------------------------------------------------

#[tokio::test(start_paused = true)]
async fn checking_until_services_resolved() {
    // A script that pairs with no UUIDs and resolves the services 3 s later.
    let pair = steps(vec![
        (0, PairStep::Bond),
        (0, PairStep::Trust(true)),
        (0, PairStep::Connect(Some(0))),
        (3000, PairStep::ServicesResolved),
    ]);
    let h = start(testing::radio(script(
        vec![found(1, "Speaker 3C", AUDIO_VIDEO)],
        vec![(addr(1), pair)],
    )));
    let (_scan, r) = row(&h, "Speaker 3C").await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    let v = pair_until(&mut p, "done", |v| done_ok(v).is_some()).await;
    let d = done_ok(&v).unwrap();
    assert_eq!(
        d.recognised,
        Recognition::Checking,
        "Kind::of says NotRecognised, but not yet"
    );
    assert!(d.connected && d.listed);
    run_for(Duration::from_millis(2900)).await;
    assert_eq!(
        done_ok(&p.view()).unwrap().recognised,
        Recognition::Checking
    );
    let v = pair_until(&mut p, "no match", |v| {
        done_ok(v).is_some_and(|d| d.recognised == Recognition::NoMatch)
    })
    .await;
    assert!(done_ok(&v).is_some());
}

fn galaxy_uuids() -> Vec<Uuid128> {
    vec![GALAXY_MEP_UUID, SPP_UUID]
}

fn bond_connect_resolve(uuids: Vec<Uuid128>) -> PairScript {
    steps(vec![
        (0, PairStep::Uuids(uuids)),
        (0, PairStep::Bond),
        (0, PairStep::Trust(true)),
        (0, PairStep::Connect(Some(0))),
        (0, PairStep::ServicesResolved),
    ])
}

#[tokio::test(start_paused = true)]
async fn success_recognises_by_kind() {
    // derived-upstream: galaxyBudsDetector.js (MEP and SPP UUIDs with the name), c7d169b.
    let h = start(testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(addr(1), bond_connect_resolve(galaxy_uuids()))],
    )));
    let (_scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    let v = pair_until(&mut p, "a model", |v| {
        done_ok(v).is_some_and(|d| d.recognised != Recognition::Checking)
    })
    .await;
    assert_eq!(
        done_ok(&v).unwrap().recognised,
        Recognition::Model {
            name: "Galaxy Buds Pro",
            brand: Brand::Samsung,
            support: Support::InApp
        }
    );
    // A speaker advertises A2DP only: audio sink 0x110B on the Bluetooth base UUID.
    // derived-doc: https://bitbucket.org/bluetooth-SIG/public/raw/main/assigned_numbers/uuids/service_class.yaml
    // (entry 0x110B "Audio Sink", read 2026-11-30); the base UUID is the SIG's published one.
    let a2dp = Uuid128::parse("0000110b-0000-1000-8000-00805f9b34fb").unwrap();
    let h = start(testing::radio(script(
        vec![found(2, "Speaker 3C", AUDIO_VIDEO)],
        vec![(addr(2), bond_connect_resolve(vec![a2dp]))],
    )));
    let (_scan, r) = row(&h, "Speaker 3C").await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    let v = pair_until(&mut p, "no match", |v| {
        done_ok(v).is_some_and(|d| d.recognised != Recognition::Checking)
    })
    .await;
    assert_eq!(done_ok(&v).unwrap().recognised, Recognition::NoMatch);
}

fn sony_script(modalias_after: Option<u64>) -> PairScript {
    let mut s = vec![
        (0, PairStep::Uuids(vec![SONY_V2_UUID])),
        (0, PairStep::Bond),
        (0, PairStep::Trust(true)),
        (0, PairStep::Connect(Some(0))),
        (0, PairStep::ServicesResolved),
    ];
    if let Some(ms) = modalias_after {
        // derived-upstream: deviceConfigs/WH-1000XM5.js modaliasPrefix 'v054Cp0DF0', c7d169b.
        s.push((
            ms,
            PairStep::Modalias("bluetooth:v054Cp0DF0d0C00".to_owned()),
        ));
    }
    steps(s)
}

#[tokio::test(start_paused = true)]
async fn sony_waits_for_the_modalias() {
    let h = start(testing::radio(script(
        vec![found(1, "WH-1000XM5", AUDIO_VIDEO)],
        vec![(addr(1), sony_script(Some(2000)))],
    )));
    let (_scan, r) = row(&h, "WH-1000XM5").await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    let v = pair_until(&mut p, "done", |v| done_ok(v).is_some()).await;
    assert_eq!(done_ok(&v).unwrap().recognised, Recognition::Checking);
    let v = pair_until(&mut p, "a model", |v| {
        done_ok(v).is_some_and(|d| d.recognised != Recognition::Checking)
    })
    .await;
    assert_eq!(
        done_ok(&v).unwrap().recognised,
        Recognition::Model {
            name: "WH-1000XM5",
            brand: Brand::Sony,
            support: Support::CliOnly
        }
    );
}

#[tokio::test(start_paused = true)]
async fn no_timer_in_dc_api() {
    let h = start(testing::radio(script(
        vec![found(1, "WH-1000XM5", AUDIO_VIDEO)],
        vec![(addr(1), sony_script(None))],
    )));
    let (_scan, r) = row(&h, "WH-1000XM5").await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    pair_until(&mut p, "done", |v| done_ok(v).is_some()).await;
    run_for(Duration::from_secs(120)).await;
    assert_eq!(
        done_ok(&p.view()).unwrap().recognised,
        Recognition::Checking
    );
}

#[tokio::test(start_paused = true)]
async fn compare_no_is_codes_did_not_match() {
    let h = start(testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(addr(1), steps(vec![(0, confirm_prompt())]))],
    )));
    let (_scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    let v = pair_until(&mut p, "a prompt", is_prompt).await;
    assert_eq!(
        v,
        PairView::Prompt(Prompt::ConfirmNumber { passkey: 482_915 })
    );
    p.answer(Answer::No);
    let v = pair_until(&mut p, "done", is_done).await;
    assert_eq!(
        v,
        PairView::Done(Err(PairFailure::Cancelled {
            reason: CancelReason::CodesDidNotMatch
        }))
    );
}

#[tokio::test(start_paused = true)]
async fn times_out_after_60_s() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(addr(1), steps(vec![(0, confirm_prompt())]))],
    ));
    let h = start(radio.clone());
    let (_scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    pair_until(&mut p, "a prompt", is_prompt).await;
    assert_eq!(PAIR_TIMEOUT, Duration::from_secs(60));
    run_for(Duration::from_millis(59_900)).await;
    assert!(is_prompt(&p.view()), "{:?}", p.view());
    run_for(Duration::from_millis(100)).await;
    assert_eq!(p.view(), PairView::Done(Err(PairFailure::TimedOut)));
    assert_eq!(radio.cancels(), 1, "the transport session saw cancel");
}

// A front end calls `pair` from its own thread, outside the runtime, and real time passes before
// it does. The 60 s deadline is measured on the runtime's clock all the same, so on a paused clock
// it falls exactly 60 s of that clock after the call (not 60 s of the wall clock, which a loaded
// machine stretches by seconds). Provenance: the 60 s is the task brief's ruling, mock :1183.
#[tokio::test(start_paused = true)]
async fn the_deadline_is_on_the_runtime_clock_when_pair_is_called_off_the_runtime() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(addr(1), steps(vec![(0, confirm_prompt())]))],
    ));
    let h = start(radio.clone());
    let (_scan, r) = row(&h, BUDS).await;
    let mut p = std::thread::scope(|s| {
        s.spawn(|| {
            // Real time only: the paused clock does not see it.
            std::thread::sleep(Duration::from_millis(300));
            h.manager.pair(confirm(&r))
        })
        .join()
        .unwrap()
    })
    .unwrap();
    pair_until(&mut p, "a prompt", is_prompt).await;
    run_for(Duration::from_millis(59_900)).await;
    assert!(is_prompt(&p.view()), "{:?}", p.view());
    run_for(Duration::from_millis(100)).await;
    assert_eq!(p.view(), PairView::Done(Err(PairFailure::TimedOut)));
}

// Review Focus 5: a timeout during a prompt ends it and leaves no bond.
#[tokio::test(start_paused = true)]
async fn timeout_during_a_prompt_ends_it_and_leaves_no_bond() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(
            addr(1),
            steps(vec![(
                0,
                PairStep::Prompt {
                    prompt: Prompt::EnterCode {
                        kind: dc_api::CodeKind::Passkey,
                    },
                    expect: Expect::Code("123456".to_owned()),
                },
            )]),
        )],
    ));
    let h = start(radio.clone());
    let (_scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    pair_until(&mut p, "a prompt", is_prompt).await;
    run_for(PAIR_TIMEOUT).await;
    assert_eq!(p.view(), PairView::Done(Err(PairFailure::TimedOut)));
    assert_eq!(radio.forget_calls(), 0);
    assert!(radio.paired_devices().await.unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn cancel_before_bonded_is_cancelled() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(addr(1), steps(vec![(0, confirm_prompt())]))],
    ));
    let h = start(radio.clone());
    let (_scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    pair_until(&mut p, "a prompt", is_prompt).await;
    p.cancel();
    let v = pair_until(&mut p, "done", is_done).await;
    assert_eq!(
        v,
        PairView::Done(Err(PairFailure::Cancelled {
            reason: CancelReason::ByUser
        }))
    );
    // The backend ended with no Done and closed its channel: that is Cancelled, not a failure.
    assert_eq!((radio.cancels(), radio.forget_calls()), (1, 0));
}

// Review Focus 2: a bond that lands after the cancel is removed, and the result is Cancelled.
#[tokio::test(start_paused = true)]
async fn cancel_after_bond_removes_the_half_made_bond() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(
            addr(1),
            steps(vec![
                (0, confirm_prompt()),
                (500, PairStep::BondOnCancel),
                (0, PairStep::Bond),
            ]),
        )],
    ));
    let h = start(radio.clone());
    let (_scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    pair_until(&mut p, "a prompt", is_prompt).await;
    p.cancel();
    let v = pair_until(&mut p, "done", is_done).await;
    assert_eq!(
        v,
        PairView::Done(Err(PairFailure::Cancelled {
            reason: CancelReason::ByUser
        }))
    );
    assert_eq!(radio.forget_calls(), 1);
    assert!(radio.paired_devices().await.unwrap().is_empty());
}

// Decision 2: the transport itself reports the device already paired (it was bonded elsewhere
// after our own listing): the view says so, and nothing is forgotten.
#[tokio::test(start_paused = true)]
async fn transport_already_paired_is_done_already_paired() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(
            addr(1),
            steps(vec![(0, PairStep::Fail(PairError::AlreadyPaired))]),
        )],
    ));
    let h = start(radio.clone());
    let (_scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    let v = pair_until(&mut p, "done", is_done).await;
    assert_eq!(v, PairView::Done(Err(PairFailure::AlreadyPaired)));
    p.cancel();
    run_for(Duration::from_secs(10)).await;
    assert_eq!(radio.forget_calls(), 0);
}

// Review Focus 2: the user cancels, the device is bonded in the meantime (BondOnCancel lists it),
// and the backend ends with `Done(Err(AlreadyPaired))` instead of `BondedAfterCancel`. The
// attempt settles as Cancelled, and neither the settle path nor the settle-bound re-read forgets
// a bond the transport said was somebody else's.
#[tokio::test(start_paused = true)]
async fn already_paired_while_settling_never_forgets() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        half_bond_script(),
    ));
    let h = start(relay(
        &radio,
        RelayOpts {
            already_paired_instead_of_late_bond: true,
            ..RelayOpts::default()
        },
    ));
    let (_scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    pair_until(&mut p, "a prompt", is_prompt).await;
    p.cancel();
    for _ in 0..12 {
        run_for(Duration::from_secs(1)).await;
    }
    assert_eq!(
        p.view(),
        PairView::Done(Err(PairFailure::Cancelled {
            reason: CancelReason::ByUser
        }))
    );
    assert_eq!(radio.forget_calls(), 0);
    assert_eq!(radio.paired_devices().await.unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn bond_made_elsewhere_before_pair() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(addr(1), steps(vec![(0, PairStep::PairedElsewhere)]))],
    ));
    let h = start(radio.clone());
    let (_scan, r) = row(&h, BUDS).await;
    assert!(
        !r.paired,
        "the scan row was made before the other app bonded it"
    );
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    let v = pair_until(&mut p, "done", is_done).await;
    assert_eq!(v, PairView::Done(Err(PairFailure::AlreadyPaired)));
    assert_eq!((radio.pair_calls(), radio.forget_calls()), (0, 0));
}

#[tokio::test(start_paused = true)]
async fn a_paired_row_ends_at_once_without_the_transport() {
    let mut paired = nearby(1, BUDS, AUDIO_VIDEO);
    paired.paired = true;
    let radio = testing::radio(script(vec![(0, ScanEvent::Found(paired))], Vec::new()));
    let h = start(radio.clone());
    let (_scan, r) = row(&h, BUDS).await;
    let p = h.manager.pair(confirm(&r)).unwrap();
    assert_eq!(p.view(), PairView::Done(Err(PairFailure::AlreadyPaired)));
    assert_eq!(radio.pair_calls(), 0);
}

// Review Focus 2: a connect that stalls never costs the bond, and never times out.
#[tokio::test(start_paused = true)]
async fn connect_stalling_past_60_s_keeps_the_bond() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(
            addr(1),
            steps(vec![(5000, PairStep::Bond), (0, PairStep::Connect(None))]),
        )],
    ));
    let h = start(radio.clone());
    let (_scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    pair_until(&mut p, "bonded", |v| *v == PairView::Bonded).await;
    run_for(Duration::from_secs(120)).await;
    let v = p.view();
    assert!(
        v == PairView::Bonded || done_ok(&v).is_some(),
        "never TimedOut: {v:?}"
    );
    assert_eq!(radio.forget_calls(), 0);
    assert_eq!(radio.paired_devices().await.unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn discovery_pauses_during_pairing() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(
            addr(1),
            steps(vec![(5000, PairStep::Fail(PairError::Rejected))]),
        )],
    ));
    let h = start(radio.clone());
    let (scan, r) = row(&h, BUDS).await;
    assert!(radio.scanning());
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    run_for(Duration::from_millis(100)).await;
    assert!(!radio.scanning(), "paused while pairing");
    pair_until(&mut p, "done", is_done).await;
    run_for(Duration::from_millis(100)).await;
    assert!(radio.scanning(), "resumed when it ended");
    drop(scan);
}

#[tokio::test(start_paused = true)]
async fn discovery_stays_off_when_the_scan_is_gone() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(
            addr(1),
            steps(vec![(5000, PairStep::Fail(PairError::Rejected))]),
        )],
    ));
    let h = start(radio.clone());
    let (scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    // The pairing holds the address, so the scan can go without touching it.
    drop(scan);
    let v = pair_until(&mut p, "done", is_done).await;
    assert_eq!(v, PairView::Done(Err(PairFailure::Rejected)));
    run_for(Duration::from_millis(100)).await;
    assert!(!radio.scanning());
}

#[tokio::test(start_paused = true)]
async fn bad_confirmation_refused() {
    let h = start(testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        Vec::new(),
    )));
    let (scan, r) = row(&h, BUDS).await;
    let old = confirm(&r);
    drop(scan);
    assert_eq!(
        h.manager.pair(old).err(),
        Some(ApiError::InvalidValue {
            what: "confirmation"
        })
    );
    // another effect than pairing's
    let (_scan, r) = row(&h, BUDS).await;
    let wrong = PairConfirmation::shown(&r, "Unpaired from this computer only");
    assert_eq!(
        h.manager.pair(wrong).err(),
        Some(ApiError::InvalidValue {
            what: "confirmation"
        })
    );
}

#[tokio::test(start_paused = true)]
async fn missing_row_is_device_unknown() {
    let h = start(testing::radio(script(
        vec![
            found(1, BUDS, AUDIO_VIDEO),
            (1000, ScanEvent::Gone(addr(1))),
        ],
        Vec::new(),
    )));
    let (mut scan, r) = row(&h, BUDS).await;
    scan_until(&mut scan, "the row gone", |v| v.rows.is_empty()).await;
    assert_eq!(
        h.manager.pair(confirm(&r)).err(),
        Some(ApiError::DeviceUnknown)
    );
}

#[tokio::test(start_paused = true)]
async fn second_pair_is_busy() {
    let radio = testing::radio(script(
        vec![
            found(1, BUDS, AUDIO_VIDEO),
            found(2, "WH-1000XM4", AUDIO_VIDEO),
        ],
        vec![
            (addr(1), steps(vec![(0, confirm_prompt())])),
            (addr(2), steps(vec![(0, confirm_prompt())])),
        ],
    ));
    let h = start(radio.clone());
    let mut scan = h.manager.scan();
    let view = scan_until(&mut scan, "two rows", |v| v.rows.len() == 2).await;
    let mut first = h.manager.pair(confirm(named(&view, BUDS))).unwrap();
    pair_until(&mut first, "a prompt", is_prompt).await;
    let second = h.manager.pair(confirm(named(&view, "WH-1000XM4"))).unwrap();
    assert_eq!(second.view(), PairView::Done(Err(PairFailure::Busy)));
    assert_eq!(radio.pair_calls(), 1);
    // the first is untouched
    assert!(is_prompt(&first.view()));
}

/// A radio whose paired-device list never shows `hidden`, as if the manager could not list it.
struct Hidden {
    inner: Arc<FakeRadio>,
    hidden: BtAddr,
}

impl Transport for Hidden {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        Box::pin(async move {
            let mut list = self.inner.paired_devices().await?;
            list.retain(|d| d.addr != self.hidden);
            Ok(list)
        })
    }
    fn open(&self, a: BtAddr, p: LinkProfile) -> BoxFuture<'_, Result<Link, TransportError>> {
        self.inner.open(a, p)
    }
    fn forget(&self, a: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        self.inner.forget(a)
    }
    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        self.inner.events()
    }
    fn scan(&self) -> BoxFuture<'_, ScanSession> {
        self.inner.scan()
    }
    fn pair(&self, a: BtAddr) -> BoxFuture<'_, Result<PairSession, PairError>> {
        self.inner.pair(a)
    }
}

#[tokio::test(start_paused = true)]
async fn not_listed_within_bound() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(
            addr(1),
            steps(vec![
                (0, PairStep::Bond),
                (0, PairStep::Trust(true)),
                (0, PairStep::Connect(Some(0))),
            ]),
        )],
    ));
    let h = start(Arc::new(Hidden {
        inner: radio.clone(),
        hidden: addr(1),
    }));
    let (_scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    pair_until(&mut p, "bonded", |v| *v == PairView::Bonded).await;
    run_for(LISTED_WITHIN.saturating_sub(Duration::from_millis(100))).await;
    assert_eq!(
        p.view(),
        PairView::Bonded,
        "the manager is given the whole bound"
    );
    run_for(Duration::from_millis(100)).await;
    let d = done_ok(&p.view()).unwrap();
    assert!(!d.listed && d.connected);
    assert_eq!(radio.forget_calls(), 0);
}

#[tokio::test(start_paused = true)]
async fn dropping_pairing_cancels() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(addr(1), steps(vec![(0, confirm_prompt())]))],
    ));
    let h = start(radio.clone());
    let (_scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    pair_until(&mut p, "a prompt", is_prompt).await;
    drop(p);
    run_for(Duration::from_secs(1)).await;
    assert_eq!((radio.cancels(), radio.forget_calls()), (1, 0));
    // the slot is free again
    let p = h.manager.pair(confirm(&r)).unwrap();
    assert_ne!(p.view(), PairView::Done(Err(PairFailure::Busy)));
}

#[tokio::test(start_paused = true)]
async fn dropping_after_success_keeps_the_bond() {
    for explicit_cancel in [false, true] {
        let radio = testing::radio(script(
            vec![found(1, BUDS, AUDIO_VIDEO)],
            vec![(
                addr(1),
                steps(vec![
                    (0, PairStep::Bond),
                    (0, PairStep::Trust(true)),
                    (2000, PairStep::Connect(Some(0))),
                ]),
            )],
        ));
        let h = start(radio.clone());
        let (_scan, r) = row(&h, BUDS).await;
        let mut p = h.manager.pair(confirm(&r)).unwrap();
        pair_until(&mut p, "bonded", |v| *v == PairView::Bonded).await;
        if explicit_cancel {
            // After Bonded the backend ignores it, and so does the pairing: it ends with Done.
            p.cancel();
            let v = pair_until(&mut p, "done", is_done).await;
            assert!(done_ok(&v).is_some(), "never Cancelled after Bonded: {v:?}");
        } else {
            drop(p);
            run_for(Duration::from_secs(30)).await;
        }
        assert_eq!(radio.forget_calls(), 0);
        assert_eq!(h.manager.devices().len(), 1, "the device stays listed");
    }
}

// The backend sends no PromptEnded for an answered prompt, so the question leaves the screen when
// the answer is sent; and every view change repaints.
#[tokio::test(start_paused = true)]
async fn an_answered_prompt_leaves_the_screen() {
    let h = start(testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(
            addr(1),
            steps(vec![
                (0, confirm_prompt()),
                (5000, PairStep::Bond),
                (0, PairStep::Trust(true)),
                (0, PairStep::Connect(None)),
            ]),
        )],
    )));
    let (_scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    pair_until(&mut p, "a prompt", is_prompt).await;
    let before = h.repaints.load(Ordering::SeqCst);
    p.answer(Answer::Yes);
    run_for(Duration::from_millis(100)).await;
    assert_eq!(p.view(), PairView::Pairing);
    assert!(
        h.repaints.load(Ordering::SeqCst) > before,
        "the change repaints"
    );
    pair_until(&mut p, "bonded", |v| *v == PairView::Bonded).await;
}

// With a frame sink the manager's transport is the tap; it must pass scan and pair through.
#[tokio::test(start_paused = true)]
async fn the_frame_tap_forwards_scan_and_pair() {
    let mut config = ManagerConfig::new([7; 32]);
    config.frames = Some(dc_api::frames::FrameSink::new(|_| {}));
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(
            addr(1),
            steps(vec![(0, PairStep::Fail(PairError::Rejected))]),
        )],
    ));
    let manager = testing::start_on(
        &Handle::current(),
        radio,
        Clock::from_source(Arc::new(|| Timestamp::from_millis(0))),
        Arc::new(|| {}),
        config,
    );
    let mut scan = manager.scan();
    let view = scan_until(&mut scan, "a row", |v| !v.rows.is_empty()).await;
    // The script reports no adapter state, so none is claimed.
    assert_eq!(view.adapter, AdapterView::Unknown);
    let mut p = manager.pair(confirm(&view.rows[0])).unwrap();
    let v = pair_until(&mut p, "done", is_done).await;
    assert_eq!(v, PairView::Done(Err(PairFailure::Rejected)));
}

/// A radio whose paired-device list never answers once `hang` is set.
struct Hangs {
    inner: Arc<FakeRadio>,
    hang: Arc<std::sync::atomic::AtomicBool>,
}

impl Transport for Hangs {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        Box::pin(async move {
            if self.hang.load(Ordering::SeqCst) {
                std::future::pending::<()>().await;
            }
            self.inner.paired_devices().await
        })
    }
    fn open(&self, a: BtAddr, p: LinkProfile) -> BoxFuture<'_, Result<Link, TransportError>> {
        self.inner.open(a, p)
    }
    fn forget(&self, a: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        self.inner.forget(a)
    }
    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        self.inner.events()
    }
    fn scan(&self) -> BoxFuture<'_, ScanSession> {
        self.inner.scan()
    }
    fn pair(&self, a: BtAddr) -> BoxFuture<'_, Result<PairSession, PairError>> {
        self.inner.pair(a)
    }
}

// The re-check before the transport call is under the 60 s deadline too.
#[tokio::test(start_paused = true)]
async fn a_hung_listing_before_pairing_times_out() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(addr(1), steps(vec![(0, confirm_prompt())]))],
    ));
    let hang = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let h = start(Arc::new(Hangs {
        inner: radio.clone(),
        hang: Arc::clone(&hang),
    }));
    let (_scan, r) = row(&h, BUDS).await;
    hang.store(true, Ordering::SeqCst);
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    run_for(Duration::from_millis(59_900)).await;
    assert_eq!(p.view(), PairView::Starting);
    run_for(Duration::from_millis(100)).await;
    let v = pair_until(&mut p, "done", is_done).await;
    assert_eq!(v, PairView::Done(Err(PairFailure::TimedOut)));
    assert_eq!(radio.pair_calls(), 0);
}

fn half_bond_script() -> Vec<(BtAddr, PairScript)> {
    vec![(
        addr(1),
        steps(vec![
            (0, confirm_prompt()),
            (500, PairStep::BondOnCancel),
            (0, PairStep::Bond),
        ]),
    )]
}

// Review Focus 2 for the other two ways to leave before Bonded: the half-made bond is removed,
// and a timeout still says TimedOut.
#[tokio::test(start_paused = true)]
async fn dropping_with_a_late_bond_removes_it() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        half_bond_script(),
    ));
    let h = start(radio.clone());
    let (_scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    pair_until(&mut p, "a prompt", is_prompt).await;
    drop(p);
    // In steps: a timer the radio sets after it sees the drop starts from the clock at that point.
    for _ in 0..10 {
        run_for(Duration::from_secs(1)).await;
    }
    assert_eq!(radio.forget_calls(), 1);
    assert!(radio.paired_devices().await.unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn timing_out_with_a_late_bond_removes_it() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        half_bond_script(),
    ));
    let h = start(radio.clone());
    let (_scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    pair_until(&mut p, "a prompt", is_prompt).await;
    run_for(PAIR_TIMEOUT).await;
    let v = pair_until(&mut p, "done", is_done).await;
    assert_eq!(v, PairView::Done(Err(PairFailure::TimedOut)));
    assert_eq!(radio.forget_calls(), 1);
    assert!(radio.paired_devices().await.unwrap().is_empty());
}

// Task 17 M7: pausing the scan can replay a `Gone` for the device being paired. It must not touch
// the attempt, which holds the address itself.
#[tokio::test(start_paused = true)]
async fn gone_for_the_picked_device_does_not_touch_the_pairing() {
    let pair = steps(vec![
        (0, PairStep::Uuids(galaxy_uuids())),
        (0, PairStep::Bond),
        (0, PairStep::Trust(true)),
        (5000, PairStep::Connect(Some(0))),
        (1000, PairStep::ServicesResolved),
    ]);
    let h = start(testing::radio(script(
        vec![
            found(1, BUDS, AUDIO_VIDEO),
            (3000, ScanEvent::Gone(addr(1))),
        ],
        vec![(addr(1), pair)],
    )));
    let (mut scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    pair_until(&mut p, "bonded", |v| *v == PairView::Bonded).await;
    // The Gone is held back while paused and replayed when discovery resumes after Done.
    let v = pair_until(&mut p, "a model", |v| {
        done_ok(v).is_some_and(|d| d.recognised != Recognition::Checking)
    })
    .await;
    assert_eq!(
        done_ok(&v).unwrap().recognised,
        Recognition::Model {
            name: "Galaxy Buds Pro",
            brand: Brand::Samsung,
            support: Support::InApp
        }
    );
    scan_until(&mut scan, "the row gone", |v| v.rows.is_empty()).await;
}

// ---- round 1 of the review --------------------------------------------------------------------

/// What a [`Relay`] does to the pairing's events and to the OS calls around it.
#[derive(Default)]
struct RelayOpts {
    /// Close the events right after `Bonded`, with no `Done`.
    close_after_bonded: bool,
    /// Hold a `BondedAfterCancel`, or the close if none comes, back by this long.
    delay_tail: Duration,
    /// `forget` never answers.
    hang_forget: bool,
    /// Swallow `BondedAfterCancel` and end with `Done(Err(AlreadyPaired))`.
    already_paired_instead_of_late_bond: bool,
}

/// A radio whose pairing events pass through a relay that can hold the tail back, close early or
/// hang `forget`. The relay swaps the session's event receiver, the one public seam a wrapper has.
struct Relay {
    inner: Arc<FakeRadio>,
    opts: RelayOpts,
}

impl Transport for Relay {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        self.inner.paired_devices()
    }
    fn open(&self, a: BtAddr, p: LinkProfile) -> BoxFuture<'_, Result<Link, TransportError>> {
        self.inner.open(a, p)
    }
    fn forget(&self, a: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        if self.opts.hang_forget {
            return Box::pin(std::future::pending());
        }
        self.inner.forget(a)
    }
    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        self.inner.events()
    }
    fn scan(&self) -> BoxFuture<'_, ScanSession> {
        self.inner.scan()
    }
    fn pair(&self, a: BtAddr) -> BoxFuture<'_, Result<PairSession, PairError>> {
        Box::pin(async move {
            let mut session = self.inner.pair(a).await?;
            let (tx, rx) = mpsc::channel(16);
            let mut source = std::mem::replace(&mut session.events, rx);
            let (close_after_bonded, delay_tail) =
                (self.opts.close_after_bonded, self.opts.delay_tail);
            let swap = self.opts.already_paired_instead_of_late_bond;
            tokio::spawn(async move {
                while let Some(event) = source.recv().await {
                    let tail = matches!(event, dc_transport::PairEvent::BondedAfterCancel);
                    let bonded = matches!(event, dc_transport::PairEvent::Bonded);
                    if tail && swap {
                        let done = dc_transport::PairEvent::Done(Err(PairError::AlreadyPaired));
                        if tx.send(done).await.is_err() {
                            return;
                        }
                        continue;
                    }
                    if tail {
                        tokio::time::sleep(delay_tail).await;
                    }
                    if tx.send(event).await.is_err() {
                        return;
                    }
                    if bonded && close_after_bonded {
                        return;
                    }
                }
                tokio::time::sleep(delay_tail).await;
            });
            Ok(session)
        })
    }
}

fn relay(radio: &Arc<FakeRadio>, opts: RelayOpts) -> Arc<Relay> {
    Arc::new(Relay {
        inner: Arc::clone(radio),
        opts,
    })
}

// I1: the backend's events close right after `Bonded`, with no `Done`. The device is bonded, so
// the view ends at Done(Ok), not connected, and the slot and discovery come back.
#[tokio::test(start_paused = true)]
async fn a_channel_closing_after_bonded_ends_not_connected() {
    let pair = steps(vec![
        (0, PairStep::Uuids(galaxy_uuids())),
        (0, PairStep::Bond),
        (0, PairStep::Trust(true)),
        (0, PairStep::Connect(None)),
    ]);
    let radio = testing::radio(script(
        vec![
            found(1, BUDS, AUDIO_VIDEO),
            found(2, "Galaxy Buds2", AUDIO_VIDEO),
        ],
        vec![(addr(1), pair)],
    ));
    let h = start(relay(
        &radio,
        RelayOpts {
            close_after_bonded: true,
            ..RelayOpts::default()
        },
    ));
    let (mut scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    let v = pair_until(&mut p, "done", is_done).await;
    assert!(
        done_ok(&v).is_some_and(|d| !d.connected),
        "not connected: {v:?}"
    );
    // The slot is free again and discovery is back.
    run_for(Duration::from_secs(1)).await;
    assert!(radio.scanning());
    let second = scan_until(&mut scan, "both rows", |v| v.rows.len() == 2).await;
    let other = named(&second, "Galaxy Buds2").clone();
    let again = h.manager.pair(confirm(&other)).unwrap();
    assert_ne!(again.view(), PairView::Done(Err(PairFailure::Busy)));
}

// I2: the backend reports the late bond after the settle bound. The attempt still looks at the
// OS and removes the bond it made.
#[tokio::test(start_paused = true)]
async fn a_late_bond_after_the_settle_bound_is_still_removed() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        half_bond_script(),
    ));
    let h = start(relay(
        &radio,
        RelayOpts {
            delay_tail: Duration::from_secs(30),
            ..RelayOpts::default()
        },
    ));
    let (_scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    pair_until(&mut p, "a prompt", is_prompt).await;
    p.cancel();
    for _ in 0..12 {
        run_for(Duration::from_secs(1)).await;
    }
    assert_eq!(radio.forget_calls(), 1);
    assert!(radio.paired_devices().await.unwrap().is_empty());
    assert_eq!(
        p.view(),
        PairView::Done(Err(PairFailure::Cancelled {
            reason: CancelReason::ByUser
        }))
    );
}

// I3: after the deadline the question is gone from the screen while the backend settles, and an
// answer is not taken.
#[tokio::test(start_paused = true)]
async fn the_prompt_leaves_the_screen_when_settling_starts() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(addr(1), steps(vec![(0, confirm_prompt())]))],
    ));
    let h = start(relay(
        &radio,
        RelayOpts {
            delay_tail: Duration::from_secs(4),
            ..RelayOpts::default()
        },
    ));
    let (_scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    pair_until(&mut p, "a prompt", is_prompt).await;
    run_for(PAIR_TIMEOUT).await;
    assert_eq!(p.view(), PairView::Pairing);
    p.answer(Answer::Yes);
    run_for(Duration::from_secs(1)).await;
    assert_eq!(p.view(), PairView::Pairing);
    run_for(Duration::from_secs(5)).await;
    assert_eq!(p.view(), PairView::Done(Err(PairFailure::TimedOut)));
}

// M1: shutting the manager down ends a running pairing's view and a scan's rows.
#[tokio::test(start_paused = true)]
async fn shutdown_ends_a_pairing_and_a_scan() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(addr(1), steps(vec![(0, confirm_prompt())]))],
    ));
    let h = start(radio.clone());
    let (mut scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    pair_until(&mut p, "a prompt", is_prompt).await;
    let ticket = h.manager.shutdown();
    run_for(Duration::from_secs(1)).await;
    let _ = ticket.poll();
    assert!(is_done(&p.view()), "{:?}", p.view());
    scan_until(&mut scan, "an ended scan", |v| {
        v.rows.is_empty() && v.adapter == AdapterView::Unknown
    })
    .await;
}

// M2: no adapter state is shown before the transport reports one, and a scan that ended is not
// "ready".
#[tokio::test(start_paused = true)]
async fn the_adapter_is_unknown_until_reported_and_after_the_end() {
    let radio = testing::radio(RadioScript {
        adapter: vec![(1000, AdapterState::Ready)],
        scan: vec![found(1, BUDS, AUDIO_VIDEO), (2000, ScanEvent::Stopped)],
        pairs: Vec::new(),
        paired: Vec::new(),
    });
    let h = start(radio);
    let mut scan = h.manager.scan();
    assert_eq!(scan.view().adapter, AdapterView::Unknown);
    scan_until(&mut scan, "ready", |v| v.adapter == AdapterView::Ready).await;
    scan_until(&mut scan, "ended", |v| {
        v.rows.is_empty() && v.adapter == AdapterView::Unknown
    })
    .await;
}

// M3: a scan replaced by a newer one shows no rows that can no longer be paired from.
#[tokio::test(start_paused = true)]
async fn a_replaced_scan_clears_its_rows() {
    let radio = testing::radio(script(vec![found(1, BUDS, AUDIO_VIDEO)], Vec::new()));
    let h = start(radio);
    let (mut old, _) = row(&h, BUDS).await;
    let _new = h.manager.scan();
    scan_until(&mut old, "cleared", |v| v.rows.is_empty()).await;
}

// M4: a scan started while a pairing runs does not discover, and discovery resumes when it ends.
#[tokio::test(start_paused = true)]
async fn a_scan_started_during_pairing_stays_paused() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(addr(1), steps(vec![(0, confirm_prompt())]))],
    ));
    let h = start(radio.clone());
    let (first, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    pair_until(&mut p, "a prompt", is_prompt).await;
    drop(first);
    let _second = h.manager.scan();
    run_for(Duration::from_secs(1)).await;
    assert!(!radio.scanning(), "discovery ran during a pairing");
    p.cancel();
    pair_until(&mut p, "done", is_done).await;
    run_for(Duration::from_secs(1)).await;
    assert!(radio.scanning());
}

// M5: a cancel while the first listing hangs ends the attempt at once, with no transport call.
#[tokio::test(start_paused = true)]
async fn cancel_while_starting_does_not_wait() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(addr(1), steps(vec![(0, confirm_prompt())]))],
    ));
    let hang = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let h = start(Arc::new(Hangs {
        inner: radio.clone(),
        hang: Arc::clone(&hang),
    }));
    let (_scan, r) = row(&h, BUDS).await;
    hang.store(true, Ordering::SeqCst);
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    run_for(Duration::from_secs(1)).await;
    p.cancel();
    run_for(Duration::from_secs(1)).await;
    let v = pair_until(&mut p, "done", is_done).await;
    assert_eq!(
        v,
        PairView::Done(Err(PairFailure::Cancelled {
            reason: CancelReason::ByUser
        }))
    );
    assert_eq!(radio.pair_calls(), 0);
}

// M5: a `forget` that never answers cannot stall the end of a cancelled attempt.
#[tokio::test(start_paused = true)]
async fn a_hung_forget_does_not_stall_the_cancel() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        half_bond_script(),
    ));
    let h = start(relay(
        &radio,
        RelayOpts {
            hang_forget: true,
            ..RelayOpts::default()
        },
    ));
    let (_scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    pair_until(&mut p, "a prompt", is_prompt).await;
    p.cancel();
    for _ in 0..30 {
        run_for(Duration::from_secs(1)).await;
    }
    assert_eq!(
        p.view(),
        PairView::Done(Err(PairFailure::Cancelled {
            reason: CancelReason::ByUser
        }))
    );
}

// Decision 3: trust or connect failing after the bond is Done(Ok) not connected.
#[tokio::test(start_paused = true)]
async fn done_error_after_bonded_is_paired_not_connected() {
    let pair = steps(vec![
        (0, PairStep::Uuids(galaxy_uuids())),
        (0, PairStep::Bond),
        (100, PairStep::Fail(PairError::NotReached)),
    ]);
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(addr(1), pair)],
    ));
    let h = start(radio);
    let (_scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    let v = pair_until(&mut p, "done", is_done).await;
    assert!(
        done_ok(&v).is_some_and(|d| !d.connected),
        "paired, not connected: {v:?}"
    );
}

/// A radio whose scan lets the test push events of its own into the session.
struct Inject {
    inner: Arc<FakeRadio>,
    tx: std::sync::Mutex<Option<mpsc::Sender<ScanEvent>>>,
}

impl Transport for Inject {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        self.inner.paired_devices()
    }
    fn open(&self, a: BtAddr, p: LinkProfile) -> BoxFuture<'_, Result<Link, TransportError>> {
        self.inner.open(a, p)
    }
    fn forget(&self, a: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        self.inner.forget(a)
    }
    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        self.inner.events()
    }
    fn scan(&self) -> BoxFuture<'_, ScanSession> {
        Box::pin(async move {
            let mut session = self.inner.scan().await;
            let (tx, rx) = mpsc::channel(16);
            let mut source = std::mem::replace(&mut session.events, rx);
            *self.tx.lock().unwrap() = Some(tx.clone());
            tokio::spawn(async move {
                while let Some(e) = source.recv().await {
                    if tx.send(e).await.is_err() {
                        return;
                    }
                }
            });
            session
        })
    }
    fn pair(&self, a: BtAddr) -> BoxFuture<'_, Result<PairSession, PairError>> {
        self.inner.pair(a)
    }
}

// Task 17 M7, the case the held-back replay does not reach: a `Gone` for the picked device while
// the attempt is running leaves the prompt, and the pairing still completes when answered.
#[tokio::test(start_paused = true)]
async fn gone_while_running_does_not_touch_the_pairing() {
    let pair = steps(vec![
        (0, confirm_prompt()),
        (0, PairStep::Bond),
        (0, PairStep::Trust(true)),
        (0, PairStep::Connect(Some(0))),
    ]);
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(addr(1), pair)],
    ));
    let inject = Arc::new(Inject {
        inner: radio.clone(),
        tx: std::sync::Mutex::new(None),
    });
    let h = start(inject.clone());
    let (mut scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    pair_until(&mut p, "a prompt", is_prompt).await;
    let tx = inject.tx.lock().unwrap().clone().unwrap();
    tx.send(ScanEvent::Gone(addr(1))).await.unwrap();
    // The scan applied the Gone, and the attempt did not notice.
    scan_until(&mut scan, "the row gone", |v| v.rows.is_empty()).await;
    assert!(is_prompt(&p.view()), "{:?}", p.view());
    p.answer(Answer::Yes);
    let v = pair_until(&mut p, "done", is_done).await;
    assert!(done_ok(&v).is_some(), "{v:?}");
}

// Mi1: a shutdown while the first listing hangs ends a held handle's view.
#[tokio::test(start_paused = true)]
async fn shutdown_during_the_first_listing_ends_the_view() {
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(addr(1), steps(vec![(0, confirm_prompt())]))],
    ));
    let hang = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let h = start(Arc::new(Hangs {
        inner: radio.clone(),
        hang: Arc::clone(&hang),
    }));
    let (_scan, r) = row(&h, BUDS).await;
    hang.store(true, Ordering::SeqCst);
    let p = h.manager.pair(confirm(&r)).unwrap();
    run_for(Duration::from_secs(1)).await;
    assert_eq!(p.view(), PairView::Starting);
    let ticket = h.manager.shutdown();
    run_for(Duration::from_secs(1)).await;
    let _ = ticket.poll();
    assert_eq!(
        p.view(),
        PairView::Done(Err(PairFailure::Cancelled {
            reason: CancelReason::ByUser
        }))
    );
    assert_eq!(radio.pair_calls(), 0);
}

// L7: a scan that ended no longer claims the adapter's last report, whatever it was.
#[tokio::test(start_paused = true)]
async fn an_ended_scan_withdraws_every_adapter_report() {
    let radio = testing::radio(RadioScript {
        adapter: vec![(0, AdapterState::PoweredOff)],
        scan: vec![(2000, ScanEvent::Stopped)],
        pairs: Vec::new(),
        paired: Vec::new(),
    });
    let h = start(radio);
    let mut scan = h.manager.scan();
    scan_until(&mut scan, "powered off", |v| {
        v.adapter == AdapterView::PoweredOff
    })
    .await;
    // `Stopped` alone ends nothing; closing the scan does.
    drop(h.manager.scan());
    scan_until(&mut scan, "withdrawn", |v| {
        v.adapter == AdapterView::Unknown
    })
    .await;
}

// Whole-branch review A, I2: a pause for a pairing makes BlueZ invalidate every RSSI (FakeRadio
// models it: derived-upstream BlueZ src/adapter.c `discovery_cleanup`, commit 79162c10, read
// 2026-11-30). Under the controller's I2 ruling the row stays listed through the pause, so a
// Retry tapped as soon as the pairing fails reaches the device: it is never refused as unknown
// (the app's "Could not reach <name>", design/mock/index.html:1185, commit ad7aa27) and the
// transport is asked again.
#[tokio::test(start_paused = true)]
async fn retry_at_once_after_a_wrong_code_reaches_the_device() {
    let enter = PairStep::Prompt {
        prompt: Prompt::EnterCode {
            kind: dc_api::CodeKind::Passkey,
        },
        expect: Expect::Code("482915".to_owned()),
    };
    let radio = testing::radio(script(
        vec![found(1, BUDS, AUDIO_VIDEO)],
        vec![(addr(1), steps(vec![(0, enter)]))],
    ));
    let h = start(radio.clone());
    let (mut scan, r) = row(&h, BUDS).await;
    let mut p = h.manager.pair(confirm(&r)).unwrap();
    pair_until(&mut p, "a prompt", is_prompt).await;
    // several sweeps into the pause: the row is still listed
    run_for(ADAPTER_POLL_X3).await;
    assert!(!radio.scanning(), "paused while pairing");
    assert!(
        scan.view()
            .rows
            .iter()
            .any(|row| row.name.as_deref() == Some(BUDS)),
        "the row stays listed through the pause: {:?}",
        scan.view()
    );
    p.answer(Answer::Code("000000".to_owned()));
    let v = pair_until(&mut p, "done", is_done).await;
    assert_eq!(v, PairView::Done(Err(PairFailure::Rejected)));
    drop(p);
    // Retry at once, from the row as the screen shows it now.
    let view = scan_until(&mut scan, "the row", |v| {
        v.rows.iter().any(|row| row.name.as_deref() == Some(BUDS))
    })
    .await;
    let again = named(&view, BUDS).clone();
    let mut p = h
        .manager
        .pair(confirm(&again))
        .expect("Retry reaches the device, not DeviceUnknown");
    let v = pair_until(&mut p, "a prompt", |v| is_prompt(v) || is_done(v)).await;
    assert!(is_prompt(&v), "{v:?}");
    assert_eq!(radio.pair_calls(), 2, "the transport was asked again");
}

/// Three sweeps of the BlueZ scan (`ADAPTER_POLL`, 2 s).
const ADAPTER_POLL_X3: Duration = Duration::from_secs(6);
