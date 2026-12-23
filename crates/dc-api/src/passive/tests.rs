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
    radio: Arc<Radio>,
}

/// Whether Bluetooth is on, and how to say that it changed.
#[derive(Default)]
struct Radio {
    off: AtomicBool,
    changed: Mutex<Vec<mpsc::Sender<TransportEvent>>>,
}

impl Radio {
    fn switch(&self, on: bool) {
        self.off.store(!on, Ordering::SeqCst);
        for changed in &*self.changed.lock().unwrap() {
            // A closed one is a manager that is gone.
            let _ = changed.try_send(TransportEvent::Adapter);
        }
    }
}

impl Transport for Counted {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        if self.radio.off.load(Ordering::SeqCst) {
            return Box::pin(async { Err(TransportError::AdapterOff) });
        }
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
        let mut inner = self.inner.events();
        let (out, events) = mpsc::channel(8);
        self.radio.changed.lock().unwrap().push(out.clone());
        std::thread::spawn(move || {
            while let Some(event) = inner.blocking_recv() {
                if out.blocking_send(event).is_err() {
                    return;
                }
            }
        });
        events
    }
}

fn manager(config: ManagerConfig, opens: &Arc<AtomicUsize>, repaint: Repaint) -> DeviceManager {
    manager_on(config, opens, repaint, &Arc::default())
}

fn manager_on(
    config: ManagerConfig,
    opens: &Arc<AtomicUsize>,
    repaint: Repaint,
    radio: &Arc<Radio>,
) -> DeviceManager {
    let transport = Arc::new(Counted {
        inner: testing::recorded(INIT, ReplayOptions::default()).unwrap(),
        opens: Arc::clone(opens),
        radio: Arc::clone(radio),
    });
    let clock = Clock::fixed(Timestamp::from_millis(1_000));
    DeviceManager::start(transport, clock, repaint, config).unwrap()
}

fn quiet() -> Repaint {
    Arc::new(|| {})
}

/// The app on the recorded headphones, found in `base`.
fn app(base: &Path) -> DeviceManager {
    app_on(base, &Arc::default())
}

fn app_on(base: &Path, radio: &Arc<Radio>) -> DeviceManager {
    let app = manager_on(ManagerConfig::new(KEY), &Arc::default(), quiet(), radio);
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
    Passive::follow(KEY, start, find, Some(base.to_owned()), repaint, AGAIN).unwrap()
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
        AGAIN,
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

fn soon(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(20), "{what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// It on `radio`, looking for the app with `find`.
fn passive_on(base: &Path, radio: &Arc<Radio>, find: Finder, again: Duration) -> Passive {
    let radio = Arc::clone(radio);
    let start: Starter =
        Box::new(move |config, repaint| Ok(manager_on(config, &Arc::default(), repaint, &radio)));
    Passive::follow(KEY, start, find, Some(base.to_owned()), quiet(), again).unwrap()
}

// The app runs with Bluetooth off: one connection, not one after the other as fast as they go.
#[test]
fn an_app_with_bluetooth_off_is_asked_once_and_shown_when_it_is_on() {
    let base = base();
    let radio = Arc::new(Radio::default());
    radio.switch(false);
    let _app = app_on(base.path(), &radio);
    let looks = Arc::new(AtomicUsize::new(0));
    let (place, counter) = (base.path().to_owned(), Arc::clone(&looks));
    let find: Finder = Box::new(move |wake| {
        counter.fetch_add(1, Ordering::SeqCst);
        Client::find_in(&place, wake)
    });
    let passive = passive_on(base.path(), &radio, find, AGAIN);
    soon("ready", || passive.ready());
    std::thread::sleep(Duration::from_millis(500));
    let looked = looks.load(Ordering::SeqCst);
    assert!(looked <= 2, "looked {looked} times");
    let seen = passive.devices();
    assert!(
        seen.problem.is_some_and(|p| p.contains("switched off")),
        "it says why there is nothing"
    );
    radio.switch(true);
    soon("the app lists again", || {
        let seen = passive.devices();
        seen.from_app && seen.devices.len() == 1 && seen.problem.is_none()
    });
}

// It did not answer once (it was busy): nothing on the disk changes when it can again.
#[test]
fn an_app_that_did_not_answer_is_asked_again() {
    let base = base();
    let _app = app(base.path());
    let (place, asked) = (base.path().to_owned(), AtomicBool::new(false));
    let find: Finder = Box::new(move |wake| {
        if asked.swap(true, Ordering::SeqCst) {
            Client::find_in(&place, wake)
        } else {
            Err(ControlError::NotAnswering)
        }
    });
    let again = Duration::from_millis(50);
    let passive = passive_on(base.path(), &Arc::default(), find, again);
    soon("the app is found", || passive.devices().from_app);
}

// Without the app: what it says of Bluetooth is what is so now, not what was when it started.
#[test]
fn bluetooth_going_on_and_off_without_the_app_is_told() {
    let base = base();
    let radio = Arc::new(Radio::default());
    radio.switch(false);
    let none: Finder = Box::new(|_| Ok(None));
    let passive = passive_on(base.path(), &radio, none, AGAIN);
    soon("ready", || passive.ready());
    assert!(passive.devices().problem.is_some());
    radio.switch(true);
    soon("on", || {
        let seen = passive.devices();
        seen.devices.len() == 1 && seen.problem.is_none()
    });
    radio.switch(false);
    soon("off", || passive.devices().problem.is_some());
}
