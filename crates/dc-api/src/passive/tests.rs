#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test helpers outside #[test] functions: an app that cannot start must stop the test"
)]

use std::path::Path;
use std::sync::atomic::AtomicUsize;
use std::time::Instant;

use dc_core::{Clock, LinkState, Reading, Timestamp};
use dc_transport::{
    BoxFuture, BtAddr, Link, LinkProfile, PairedDevice, Transport, TransportError, TransportEvent,
};
use tokio::sync::mpsc;

use super::*;
use crate::control::{Claim, claim_in};
use crate::testing::{self, ReplayOptions};

// derived-upstream: BudsLink sonySocketV1.js, commit c7d169b (header of the fixture): 72%.
const INIT: &str = include_str!("../../tests/fixtures/xm4_init_derived.txt");
const KEY: [u8; 32] = [0; 32];

/// The recorded headphones, counting every open of their control channel.
struct Counted {
    inner: Arc<dyn Transport>,
    opens: Arc<AtomicUsize>,
}

impl Transport for Counted {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        self.inner.paired_devices()
    }
    fn open(&self, a: BtAddr, p: LinkProfile) -> BoxFuture<'_, Result<Link, TransportError>> {
        self.opens.fetch_add(1, Ordering::SeqCst);
        self.inner.open(a, p)
    }
    fn forget(&self, a: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        self.inner.forget(a)
    }
    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        self.inner.events()
    }
}

fn manager(config: ManagerConfig, opens: &Arc<AtomicUsize>, repaint: Repaint) -> DeviceManager {
    let transport = Arc::new(Counted {
        inner: testing::recorded(INIT, ReplayOptions::default()).unwrap(),
        opens: Arc::clone(opens),
    });
    let clock = Clock::fixed(Timestamp::from_millis(1_000));
    DeviceManager::start(transport, clock, repaint, config).unwrap()
}

fn quiet() -> Repaint {
    Arc::new(|| {})
}

/// The app on the recorded headphones, found in `base`.
fn app(base: &Path) -> DeviceManager {
    let app = manager(ManagerConfig::new(KEY), &Arc::default(), quiet());
    match claim_in(base) {
        Claim::Only(listener) => app.serve(listener, Arc::new(drop)),
        other @ (Claim::AnotherRuns | Claim::NoPlace(_)) => panic!("{other:?}"),
    }
    app
}

fn passive(base: &Path, opens: &Arc<AtomicUsize>, repaint: Repaint) -> Passive {
    let opens = Arc::clone(opens);
    let start: Starter = Box::new(move |config, repaint| Ok(manager(config, &opens, repaint)));
    let place = base.to_owned();
    let find: Finder = Box::new(move |wake| Client::find_in(&place, wake));
    Passive::follow(KEY, start, find, Some(base.to_owned()), repaint).unwrap()
}

/// Waits until `done`, and checks at every look that there is exactly one device, the same one.
fn until(what: &str, passive: &Passive, done: impl Fn(&Beside) -> bool) -> Beside {
    let started = Instant::now();
    let id = crate::device_id::device_id(&KEY, BtAddr([2, 0, 0, 0, 0, 1]));
    loop {
        let seen = passive.devices();
        if passive.ready() {
            let ids: Vec<_> = seen.devices.iter().map(|d| d.id).collect();
            assert_eq!(ids, [id], "{what}: {seen:?}");
            if done(&seen) {
                return seen;
            }
        }
        // On Linux nothing polls, so this also shows that the start and end of the app wake it.
        // Elsewhere it looks every 30 s.
        assert!(started.elapsed() < Duration::from_secs(80), "{what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn base() -> tempfile::TempDir {
    // Short: macOS allows 104 bytes for a socket path.
    tempfile::Builder::new().prefix("dc").tempdir().unwrap()
}

fn has_battery(seen: &Beside) -> bool {
    seen.from_app
        && seen.devices[0]
            .battery
            .iter()
            .any(|b| b.reading.value().is_some())
}

/// Without the app, the device is only what the system says: connected, and nothing read.
fn unread(seen: &Beside) {
    let d = &seen.devices[0];
    assert!(
        matches!(d.link, LinkState::Connected { .. }),
        "{:?}",
        d.link
    );
    assert!(d.battery.iter().all(|b| b.reading.value().is_none()));
    assert!(!matches!(d.listening, Reading::Value { .. }));
}

#[test]
fn without_the_app_no_control_link_is_ever_opened() {
    let base = base();
    let opens = Arc::default();
    let passive = passive(base.path(), &opens, quiet());
    unread(&until("listed", &passive, |_| true));
    // Longer than an active manager takes to open one.
    let control = Arc::default();
    let _active = manager(ManagerConfig::new(KEY), &control, quiet());
    let started = Instant::now();
    while control.load(Ordering::SeqCst) == 0 {
        assert!(started.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(opens.load(Ordering::SeqCst), 0);
    unread(&passive.devices());
}

#[test]
fn it_goes_over_to_the_app_and_back_and_never_loses_or_doubles_a_device() {
    let base = base();
    let opens = Arc::default();
    let passive = passive(base.path(), &opens, quiet());
    for round in 0..3 {
        unread(&until("without the app", &passive, |s| !s.from_app));
        let app = app(base.path());
        until("the app started", &passive, has_battery);
        app.shutdown().wait().unwrap();
        let after = until("the app closed", &passive, |s| !s.from_app);
        // Nothing the app read is left (rule A2).
        unread(&after);
        assert_eq!(opens.load(Ordering::SeqCst), 0, "round {round}");
    }
}

#[test]
fn it_starts_beside_a_running_app() {
    let base = base();
    let app = app(base.path());
    let opens = Arc::default();
    let passive = passive(base.path(), &opens, quiet());
    until("the app's devices", &passive, has_battery);
    app.shutdown().wait().unwrap();
    until("the app closed", &passive, |s| !s.from_app);
    assert_eq!(opens.load(Ordering::SeqCst), 0);
}

#[test]
fn bluetooth_that_cannot_be_used_is_told_and_the_app_is_still_found() {
    let base = base();
    let place = base.path().to_owned();
    let passive = Passive::follow(
        KEY,
        Box::new(|_, _| Err(ApiError::Transport("no Bluetooth".to_owned()))),
        Box::new(move |wake| Client::find_in(&place, wake)),
        Some(base.path().to_owned()),
        quiet(),
    )
    .unwrap();
    // There is no device before the app starts, so `until` does not fit.
    let wait = |what: &str, done: &dyn Fn() -> bool| {
        let started = Instant::now();
        while !done() {
            assert!(started.elapsed() < Duration::from_secs(80), "{what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    wait("ready", &|| passive.ready());
    let seen = passive.devices();
    assert_eq!(seen.devices, []);
    assert!(seen.problem.is_some_and(|p| p.contains("no Bluetooth")));
    let _app = app(base.path());
    wait("the app started", &|| passive.devices().from_app);
    until("the app's devices", &passive, has_battery);
    assert_eq!(passive.devices().problem, None);
}

// It sleeps until something happens: no repaint, which every look ends with.
#[cfg(target_os = "linux")]
#[test]
fn nothing_wakes_it_while_nothing_happens_and_dropping_ends_it() {
    let base = base();
    let looks = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&looks);
    let passive = passive(
        base.path(),
        &Arc::default(),
        Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }),
    );
    until("listed", &passive, |_| true);
    std::thread::sleep(Duration::from_millis(300));
    let before = looks.load(Ordering::SeqCst);
    // Another program's socket is not the app's.
    std::fs::write(base.path().join("other"), "").unwrap();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(looks.load(Ordering::SeqCst), before);
    let shared = Arc::downgrade(&passive.shared);
    drop(passive);
    let started = Instant::now();
    while shared.upgrade().is_some() {
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "its thread ends"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}
