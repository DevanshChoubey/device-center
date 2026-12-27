//! What the listing and the events say when the Bluetooth service or the message bus goes away and comes back, with a made-up
//! service on a bus of the test's own. No real adapter and no real bus is touched.
//!
//! `bluer` looks for the bus in an environment variable, which one test cannot change for itself. So each test runs itself once
//! more, as a program of its own with that variable set.
#![cfg(target_os = "linux")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test"
)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use dbus::Message;
use dbus::arg::{PropMap, RefArg, Variant};
use dbus::blocking::Connection;
use dbus::blocking::stdintf::org_freedesktop_dbus::RequestNameReply;

use dc_transport::{BluezTransport, Transport, TransportError, TransportEvent};
use tokio::sync::mpsc::Receiver;

const FOLDER: &str = "DC_TEST_BUS_FOLDER";
const ADAPTER: &str = "/org/bluez/hci0";
const DEVICE: &str = "/org/bluez/hci0/dev_02_00_00_00_00_0A";
/// Nothing here takes a second; a computer under load gets much more.
const LONG: Duration = Duration::from_secs(20);

/// A message bus, ended when it is dropped.
struct Bus(Child);

impl Bus {
    fn start(folder: &Path) -> Self {
        let socket = folder.join("bus");
        let _none = std::fs::remove_file(&socket);
        let child = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--nopidfile"])
            .arg(format!("--address=unix:path={}", socket.display()))
            .spawn()
            .expect("the program dbus-daemon is needed for this test");
        let began = Instant::now();
        while std::os::unix::net::UnixStream::connect(&socket).is_err() {
            assert!(began.elapsed() < LONG, "the bus does not start");
            std::thread::sleep(Duration::from_millis(10));
        }
        Self(child)
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _gone = self.0.kill();
        let _gone = self.0.wait();
    }
}

/// Runs `test` in a program of its own, on a bus of its own.
fn on_a_bus_of_its_own(name: &str, test: impl AsyncFnOnce(PathBuf, Bus)) {
    if let Some(folder) = std::env::var_os(FOLDER) {
        let folder = PathBuf::from(folder);
        let bus = Bus::start(&folder);
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(test(folder, bus));
        return;
    }
    let folder = tempfile::tempdir().unwrap();
    let address = format!("unix:path={}", folder.path().join("bus").display());
    let ended = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture"])
        .env(FOLDER, folder.path())
        .env("DBUS_SYSTEM_BUS_ADDRESS", address)
        .status()
        .unwrap();
    assert!(ended.success());
}

/// A Bluetooth service with one adapter, and one device that is paired and connected as long as `connected`.
struct Service {
    stop: Arc<AtomicBool>,
    /// It takes its objects back first.
    orderly: Arc<AtomicBool>,
    /// How many calls came in.
    calls: Arc<AtomicUsize>,
    thread: Option<JoinHandle<()>>,
}

impl Service {
    fn start(connected: bool) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stops = Arc::clone(&stop);
        let (orderly, calls) = (Arc::<AtomicBool>::default(), Arc::<AtomicUsize>::default());
        let (goes_orderly, counts) = (Arc::clone(&orderly), Arc::clone(&calls));
        let bus = Connection::new_system().unwrap();
        let named = bus.request_name("org.bluez", false, true, true).unwrap();
        assert_eq!(named, RequestNameReply::PrimaryOwner);
        let thread = std::thread::spawn(move || {
            while !stops.load(Ordering::Relaxed) {
                let wait = Duration::from_millis(10);
                let Ok(Some(call)) = bus.channel().blocking_pop_message(wait) else {
                    continue;
                };
                counts.fetch_add(1, Ordering::Relaxed);
                if let Some(answer) = answer(&call, connected) {
                    bus.channel().send(answer).unwrap();
                }
            }
            if goes_orderly.load(Ordering::Relaxed) {
                for message in farewell(connected) {
                    bus.channel().send(message).unwrap();
                }
                bus.channel().flush();
            }
        });
        Self {
            stop,
            orderly,
            calls,
            thread: Some(thread),
        }
    }

    /// It is stopped by the system: the devices go, then the adapter, then the service itself.
    fn stop(self) {
        self.orderly.store(true, Ordering::Relaxed);
        self.crash();
    }

    /// It is gone at once, and says nothing of its objects: as after a crash.
    fn crash(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.take().unwrap().join().unwrap();
    }
}

/// What a service says that ends in good order: its objects leave one by one (derived-doc: the D-Bus specification,
/// `org.freedesktop.DBus.ObjectManager`). Made up: that BlueZ says it in this order was not captured from a real one.
fn farewell(connected: bool) -> Vec<Message> {
    let mut all = Vec::new();
    if connected {
        let changed = PropMap::from([("Connected".to_owned(), of(false))]);
        let interface = "org.freedesktop.DBus.Properties";
        let signal = Message::new_signal(DEVICE, interface, "PropertiesChanged").unwrap();
        all.push(signal.append3("org.bluez.Device1", changed, Vec::<String>::new()));
    }
    for (path, interface) in [
        (DEVICE, "org.bluez.Device1"),
        (ADAPTER, "org.bluez.Adapter1"),
    ] {
        let manager = "org.freedesktop.DBus.ObjectManager";
        let signal = Message::new_signal("/", manager, "InterfacesRemoved").unwrap();
        all.push(signal.append2(dbus::Path::from(path), vec![interface]));
    }
    all
}

fn of<T: RefArg + 'static>(value: T) -> Variant<Box<dyn RefArg>> {
    Variant(Box::new(value))
}

fn properties(path: &str, connected: bool) -> Option<(&'static str, PropMap)> {
    let (interface, all) = match path {
        ADAPTER => (
            "org.bluez.Adapter1",
            vec![
                ("Powered", of(true)),
                ("Address", of("02:00:00:00:00:01".to_owned())),
            ],
        ),
        DEVICE => (
            "org.bluez.Device1",
            vec![
                ("Address", of("02:00:00:00:00:0A".to_owned())),
                ("Name", of("Studio Cans".to_owned())),
                ("Paired", of(true)),
                ("Connected", of(connected)),
                ("ServicesResolved", of(true)),
                ("UUIDs", of(Vec::<String>::new())),
            ],
        ),
        _ => return None,
    };
    let all = all
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value));
    Some((interface, all.collect()))
}

fn answer(call: &Message, connected: bool) -> Option<Message> {
    let member = call.member()?;
    let path = call.path()?.to_string();
    if call.msg_type() != dbus::message::MessageType::MethodCall {
        return None;
    }
    let refused = || {
        let name = "org.freedesktop.DBus.Error.InvalidArgs".into();
        call.error(&name, c"no such property")
    };
    Some(match &*member {
        "GetManagedObjects" => {
            let all = [ADAPTER, DEVICE].into_iter().filter_map(|path| {
                let (interface, all) = properties(path, connected)?;
                Some((dbus::Path::from(path), HashMap::from([(interface, all)])))
            });
            call.method_return()
                .append1(all.collect::<HashMap<_, HashMap<_, _>>>())
        }
        "Get" => {
            let (_, name) = call.read2::<&str, &str>().unwrap();
            match properties(&path, connected).and_then(|(_, mut all)| all.remove(name)) {
                Some(value) => call.method_return().append1(value),
                None => refused(),
            }
        }
        "GetAll" => call
            .method_return()
            .append1(properties(&path, connected)?.1),
        _ => refused(),
    })
}

/// Waits for an event after which the listing is `wanted`. The app lists again at each event, and at nothing else.
async fn listed_after_an_event(
    transport: &BluezTransport,
    events: &mut Receiver<TransportEvent>,
    wanted: impl Fn(&Result<Vec<bool>, TransportError>) -> bool,
    when: &str,
) {
    let mut last = None;
    let waits = async {
        while events.recv().await.is_some() {
            let listed = transport.paired_devices().await;
            let listed = listed.map(|all| all.iter().map(|d| d.connected).collect());
            if wanted(&listed) {
                return;
            }
            last = Some(listed);
        }
        panic!("the events ended");
    };
    let in_time = tokio::time::timeout(LONG, waits).await.is_ok();
    assert!(
        in_time,
        "{when}: no event told of it; the last listing: {last:?}"
    );
}

/// No device is said to be connected, and the reason is the true one.
fn gone(listed: &Result<Vec<bool>, TransportError>) -> bool {
    matches!(listed, Err(TransportError::ServiceGone))
}

fn one(connected: bool) -> impl Fn(&Result<Vec<bool>, TransportError>) -> bool {
    move |listed| *listed == Ok(vec![connected])
}

#[test]
fn a_service_that_crashed_is_told_at_once_and_its_return_too() {
    let name = "a_service_that_crashed_is_told_at_once_and_its_return_too";
    on_a_bus_of_its_own(name, async |_, _bus| {
        let service = Service::start(true);
        let transport = BluezTransport::new().await.unwrap();
        let mut events = transport.events();
        listed_after_an_event(&transport, &mut events, one(true), "at the start").await;
        service.crash();
        listed_after_an_event(&transport, &mut events, gone, "after the crash").await;
        let _service = Service::start(false);
        listed_after_an_event(&transport, &mut events, one(false), "after its return").await;
    });
}

// `systemctl stop bluetooth`: the reason is the same as after a crash.
#[test]
fn a_service_that_is_stopped_is_told_and_is_not_asked_again() {
    let name = "a_service_that_is_stopped_is_told_and_is_not_asked_again";
    on_a_bus_of_its_own(name, async |_, _bus| {
        let service = Service::start(true);
        let transport = BluezTransport::new().await.unwrap();
        let mut events = transport.events();
        listed_after_an_event(&transport, &mut events, one(true), "at the start").await;
        service.stop();
        listed_after_an_event(&transport, &mut events, gone, "after the stop").await;
        // The bus hands a call to whoever has the name, or has the system start one. No call goes out while it is stopped.
        let device = dc_transport::BtAddr([2, 0, 0, 0, 0, 0x0A]);
        assert_eq!(
            transport.connect(device).await,
            Err(TransportError::ServiceGone)
        );
        assert_eq!(
            transport.disconnect(device).await,
            Err(TransportError::ServiceGone)
        );
        assert_eq!(
            transport.forget(device).await,
            Err(TransportError::ServiceGone)
        );
        assert_eq!(
            transport.health().await.radio,
            dc_core::steps::Radio::NoService
        );
    });
}

// `systemctl restart bluetooth`: another process has the name a moment later. What counts is what the new one says.
#[test]
fn a_service_that_is_restarted_is_asked_anew() {
    let name = "a_service_that_is_restarted_is_asked_anew";
    on_a_bus_of_its_own(name, async |_, _bus| {
        let mut service = Service::start(true);
        let transport = BluezTransport::new().await.unwrap();
        let mut events = transport.events();
        listed_after_an_event(&transport, &mut events, one(true), "at the start").await;
        for connected in [false, true, false] {
            service.stop();
            service = Service::start(connected);
            let when = "after the restart";
            listed_after_an_event(&transport, &mut events, one(connected), when).await;
            assert!(service.calls.load(Ordering::Relaxed) > 0);
        }
    });
}

#[test]
fn a_bus_that_ended_is_told_at_once_and_connected_to_again() {
    let name = "a_bus_that_ended_is_told_at_once_and_connected_to_again";
    on_a_bus_of_its_own(name, async |folder, bus| {
        let service = Service::start(true);
        let transport = BluezTransport::new().await.unwrap();
        let mut events = transport.events();
        listed_after_an_event(&transport, &mut events, one(true), "at the start").await;
        service.crash();
        drop(bus);
        listed_after_an_event(&transport, &mut events, gone, "without a bus").await;
        let _bus = Bus::start(&folder);
        let _service = Service::start(true);
        listed_after_an_event(&transport, &mut events, one(true), "on the new bus").await;
    });
}
