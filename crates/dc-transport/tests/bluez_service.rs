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
use std::sync::atomic::{AtomicBool, Ordering};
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
    thread: Option<JoinHandle<()>>,
}

impl Service {
    fn start(connected: bool) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stops = Arc::clone(&stop);
        let bus = Connection::new_system().unwrap();
        let named = bus.request_name("org.bluez", false, true, true).unwrap();
        assert_eq!(named, RequestNameReply::PrimaryOwner);
        let thread = std::thread::spawn(move || {
            while !stops.load(Ordering::Relaxed) {
                let wait = Duration::from_millis(10);
                let Ok(Some(call)) = bus.channel().blocking_pop_message(wait) else {
                    continue;
                };
                if let Some(answer) = answer(&call, connected) {
                    bus.channel().send(answer).unwrap();
                }
            }
        });
        Self {
            stop,
            thread: Some(thread),
        }
    }

    /// It is gone at once, and says nothing of its objects: as after a crash.
    fn crash(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.take().unwrap().join().unwrap();
    }
}

fn properties(path: &str, connected: bool) -> Option<(&'static str, PropMap)> {
    fn of<T: RefArg + 'static>(value: T) -> Variant<Box<dyn RefArg>> {
        Variant(Box::new(value))
    }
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

/// No device is said to be connected: there is no adapter.
fn gone(listed: &Result<Vec<bool>, TransportError>) -> bool {
    matches!(listed, Err(TransportError::AdapterMissing))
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
