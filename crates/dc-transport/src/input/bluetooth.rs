//! Linux: Logitech mice and keyboards on Bluetooth Low Energy, through the maker's own GATT characteristic.
//!
//! `hidraw` has one node for such a device, with everything it sends: for a keyboard also what is typed
//! (derived-upstream: hex-dump/perihub b1e940cd, `crates/perihub-core/src/hidpp/direct.rs` L38-L55). So it is
//! never opened. The device has a characteristic of its own for HID++, apart from the HID service, and only that one
//! is read and written here:
//!
//! - `BlueZ` hands out a socket for it (`AcquireNotify`), which carries the notifications of this one characteristic.
//!   No signal of the bus is subscribed to, and no other service is looked into.
//! - A report goes without its first two bytes, its number (0x11) and the device index (0xFF): 18 bytes are left.
//!   They are put back in front of what comes. Sources: `docs/input-id-audit.md`, "On Bluetooth".
//!
//! Which devices there are is read from `sysfs`, which asks no device anything. A device is not connected or
//! disconnected here: it belongs to the person.

use std::collections::HashMap;
use std::fs::{self, File};
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::time::Duration;

use dc_protocol::headsets::descriptor;
use dc_protocol::input::{Channel, Frame, Plug, find};
use zbus::{Connection, DBusError as _, DynamicType, OwnedVariant, Type, Variant, block_on};

use super::listed::has_the_makers_collection;
use super::listing::{batteries, ids_on, own_identity, uevent, unique};
use super::{HidError, InputLink, Interface, SystemDevice};
use crate::hid::hidraw::{names, next_report};

/// The maker's service, and the characteristic in it.
const SERVICE: &str = "00010000-0000-1000-8000-011f2000046d";
const CHARACTERISTIC: &str = "00010001-0000-1000-8000-011f2000046d";
/// What a report on `hidraw` has in front of what the characteristic carries.
const IN_FRONT: [u8; 2] = [0x11, 0xFF];
/// How long `BlueZ` may take for one answer, of the device too.
const PATIENCE: Duration = Duration::from_secs(5);
/// The most notifications that are dropped before a question.
const DROPPED: usize = 64;
/// The kernel's number of the Bluetooth bus.
const BLUETOOTH: &str = "0005";

const BLUEZ: &str = "org.bluez";
const ADAPTERS: &str = "/org/bluez";
const GATT_CHARACTERISTIC: &str = "org.bluez.GattCharacteristic1";

/// The devices on Bluetooth of the `sysfs` at `sys`.
#[derive(Debug)]
pub(super) struct BluetoothInput {
    sys: PathBuf,
}

impl BluetoothInput {
    pub(super) fn at(sys: &Path) -> Self {
        Self {
            sys: sys.to_owned(),
        }
    }

    fn hid(&self, node: &str) -> Option<PathBuf> {
        fs::canonicalize(self.sys.join("bus/hid/devices").join(node)).ok()
    }

    /// The device `node`, if it is a listed one with the maker's collection.
    fn inspect(&self, node: &str) -> Option<Interface> {
        let hid = self.hid(node)?;
        let uevent = uevent(&hid)?;
        let ids = ids_on(&uevent, BLUETOOTH)?;
        let model = find(ids.0, ids.1).filter(|m| m.plug == Plug::Bluetooth)?;
        let descriptor = descriptor::parse(&fs::read(hid.join("report_descriptor")).ok()?)?;
        // It is looked at, not opened: that other collections are beside it does not matter.
        if !has_the_makers_collection(model, &descriptor) {
            return None;
        }
        address(&uevent)?;
        Some(Interface {
            model,
            ids,
            name: None,
            identity: own_identity(ids, &uevent),
            node: node.to_owned(),
            layout: None,
        })
    }

    /// Every device once.
    pub(super) fn interfaces(&self) -> Vec<Interface> {
        let mut found: Vec<Interface> = names(&self.sys.join("bus/hid/devices"))
            .iter()
            .filter_map(|node| self.inspect(node))
            .collect();
        found.sort_by(|a, b| (&a.identity, &a.node).cmp(&(&b.identity, &b.node)));
        found.dedup_by(|a, b| a.identity == b.identity);
        found
    }

    /// The device itself, with its entries in the system's list of batteries.
    pub(super) fn system_device(&self, interface: &Interface) -> Option<SystemDevice> {
        let hid = self.hid(&interface.node)?;
        let number = unique(&uevent(&hid)?);
        Some(SystemDevice {
            slot: None,
            identity: interface.identity.clone(),
            batteries: batteries(&hid, number.as_ref()),
        })
    }

    pub(super) fn open(&self, interface: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        let Channel::Interrupt { limit, .. } = interface.model.channel else {
            return Err(HidError::NotTheListedInterface);
        };
        match self.inspect(&interface.node) {
            Some(now) if now == *interface => {}
            Some(_) => return Err(HidError::NotTheListedInterface),
            None => return Err(HidError::Unplugged),
        }
        let hid = self.hid(&interface.node).ok_or(HidError::Unplugged)?;
        let uevent = uevent(&hid).ok_or(HidError::Unplugged)?;
        let address = address(&uevent).ok_or(HidError::Unplugged)?;
        let bus = zbus::connection::Builder::system().method_timeout(PATIENCE);
        let bus = block_on(bus.build()).map_err(|e| failure(&e))?;
        let link = Link::open(bus, &address, interface.model.channel, limit)?;
        Ok(Box::new(link))
    }
}

/// The Bluetooth address the kernel has for a device, as `BlueZ` names it in a path. Personal data (rule D7).
fn address(uevent: &str) -> Option<String> {
    let number = unique(uevent)?;
    let parts: Vec<&str> = number.split(':').collect();
    let hex = |p: &&str| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit());
    (parts.len() == 6 && parts.iter().all(hex)).then(|| parts.join("_").to_ascii_uppercase())
}

/// Our word for a failure. Without its text, which can have the address in it (rule D7).
fn failure(error: &zbus::Error) -> HidError {
    // The well-known errors have a type of their own in `zbus`, and every other its name.
    if let zbus::Error::FDO(known) = error {
        named(known.name().as_str())
    } else if let zbus::Error::MethodError(name, ..) = error {
        named(name.as_str())
    } else {
        HidError::Os("the Bluetooth service could not be asked".to_owned())
    }
}

/// What the name of an error says.
fn named(name: &str) -> HidError {
    match name {
        "org.freedesktop.DBus.Error.AccessDenied" | "org.bluez.Error.NotAuthorized" => {
            // Not a node whose rule is missing, so not `PermissionDenied`, whose words speak of that.
            HidError::Os(
                "the system does not let this app use the device over Bluetooth".to_owned(),
            )
        }
        "org.bluez.Error.NotConnected"
        | "org.freedesktop.DBus.Error.UnknownObject"
        | "org.freedesktop.DBus.Error.UnknownMethod" => HidError::Unplugged,
        "org.bluez.Error.InProgress" | "org.bluez.Error.NotPermitted" => {
            HidError::Os("another program is talking with the device".to_owned())
        }
        "org.freedesktop.DBus.Error.ServiceUnknown" => {
            HidError::Os("the Bluetooth service is not running".to_owned())
        }
        _ => HidError::Os("the Bluetooth service refused".to_owned()),
    }
}

/// Calls a method of `BlueZ`. No signal is asked for, so none comes.
fn call<A, T>(bus: &Connection, path: &str, method: (&str, &str), arguments: &A) -> zbus::Result<T>
where
    A: serde::Serialize + DynamicType,
    T: serde::de::DeserializeOwned + Type,
{
    let (interface, name) = method;
    let answer = bus.call_method(Some(BLUEZ), path, Some(interface), name, arguments);
    let answer = block_on(answer)?;
    answer.body().deserialize()
}

/// The names below an object, from its introspection: no property of any of them is read.
fn below(bus: &Connection, path: &str) -> zbus::Result<Vec<String>> {
    let introspect = ("org.freedesktop.DBus.Introspectable", "Introspect");
    let xml: String = call(bus, path, introspect, &())?;
    Ok(children(&xml))
}

/// The nodes named in the answer of `Introspect`, one below another by a single name each.
fn children(xml: &str) -> Vec<String> {
    let names = xml.split("<node name=\"").skip(1);
    let plain = |name: &&str| {
        !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    };
    names
        .filter_map(|rest| rest.split('"').next())
        .filter(plain)
        .map(str::to_owned)
        .collect()
}

/// One property of an object, and no other.
fn property<T>(bus: &Connection, path: &str, interface: &str, name: &str) -> zbus::Result<T>
where
    T: TryFrom<OwnedVariant>,
    T::Error: Into<zbus::Error>,
{
    let get = ("org.freedesktop.DBus.Properties", "Get");
    let value: OwnedVariant = call(bus, path, get, &(interface, name))?;
    T::try_from(value).map_err(Into::into)
}

/// The one below `path` whose name starts with `kind` and that has `uuid`.
fn with_uuid(
    bus: &Connection,
    path: &str,
    (kind, interface): (&str, &str),
    uuid: &str,
) -> zbus::Result<Option<String>> {
    for name in below(bus, path)?.iter().filter(|n| n.starts_with(kind)) {
        let path = format!("{path}/{name}");
        let theirs: String = property(bus, &path, interface, "UUID")?;
        if theirs.eq_ignore_ascii_case(uuid) {
            return Ok(Some(path));
        }
    }
    Ok(None)
}

/// The path of the characteristic of the device at `address`, which must be connected already.
fn characteristic(bus: &Connection, address: &str) -> Result<String, HidError> {
    let find = || -> zbus::Result<Option<String>> {
        let own = format!("dev_{address}");
        for adapter in below(bus, ADAPTERS)? {
            let adapter = format!("{ADAPTERS}/{adapter}");
            if !below(bus, &adapter)?.contains(&own) {
                continue;
            }
            let device = format!("{adapter}/{own}");
            if !property::<bool>(bus, &device, "org.bluez.Device1", "Connected")? {
                continue;
            }
            let service = ("service", "org.bluez.GattService1");
            let Some(service) = with_uuid(bus, &device, service, SERVICE)? else {
                continue;
            };
            let characteristic = ("char", GATT_CHARACTERISTIC);
            if let Some(found) = with_uuid(bus, &service, characteristic, CHARACTERISTIC)? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    };
    // Just connected, its services may not be known yet: the next look finds them.
    find().map_err(|e| failure(&e))?.ok_or_else(|| {
        HidError::Os("the Bluetooth service does not have the maker's own channel".to_owned())
    })
}

/// The socket with the notifications of the characteristic. `BlueZ` ends them when it is closed.
fn acquire(bus: &Connection, characteristic: &str) -> zbus::Result<OwnedFd> {
    let options: HashMap<&str, Variant<'_>> = HashMap::new();
    let method = (GATT_CHARACTERISTIC, "AcquireNotify");
    let options = (options,);
    let answer = bus.call_method(
        Some(BLUEZ),
        characteristic,
        Some(method.0),
        method.1,
        &options,
    );
    let answer = block_on(answer)?;
    let (socket, _longest): (zbus::OwnedFd, u16) = answer.body().deserialize()?;
    Ok(socket.into())
}

/// An open device.
struct Link {
    channel: Channel,
    limit: Duration,
    bus: Connection,
    characteristic: String,
    notifications: File,
}

/// What the characteristic takes for `report`; `None` when it is not one of its reports.
fn carried(channel: Channel, report: &[u8]) -> Option<&[u8]> {
    channel.kind_of(report)?;
    report.strip_prefix(&IN_FRONT)
}

/// The report that a notification stands for.
fn restored(notification: &[u8]) -> Vec<u8> {
    [&IN_FRONT[..], notification].concat()
}

impl Link {
    fn open(
        bus: Connection,
        address: &str,
        channel: Channel,
        limit: Duration,
    ) -> Result<Self, HidError> {
        let characteristic = characteristic(&bus, address)?;
        let notifications = acquire(&bus, &characteristic).map_err(|e| failure(&e))?;
        Ok(Self {
            channel,
            limit,
            bus,
            characteristic,
            notifications: File::from(notifications),
        })
    }
}

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        let bytes = carried(self.channel, frame.bytes()).ok_or(HidError::NotTheListedInterface)?;
        // What came before the question answers somebody else.
        for _ in 0..DROPPED {
            if next_report(&mut self.notifications, Duration::ZERO)?.is_none() {
                break;
            }
        }
        // With the device's word that it came: without it, one that does not fit in is lost without a sign.
        let options = HashMap::from([("type", Variant::from("request"))]);
        let method = (GATT_CHARACTERISTIC, "WriteValue");
        call(&self.bus, &self.characteristic, method, &(bytes, options)).map_err(|e| failure(&e))
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        self.listen(self.limit)
    }

    fn listen(&mut self, wait: Duration) -> Result<Vec<u8>, HidError> {
        let next = next_report(&mut self.notifications, wait)?;
        Ok(next.map_or_else(Vec::new, |n| restored(&n)))
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;
    use std::sync::mpsc::Receiver;

    use super::*;

    /// The report map of an MX Master 3S: mouse, then the maker's collection FF43:0202 with report 0x11 (derived-doc:
    /// hifihedgehog/HIDMaestro `profiles/logitech/mx-master-3s.json`, from a libinput recording; read 2026-12-24).
    const MOUSE: &str = "05010902a10185020901a1009510750115002501050919012910810205011601f826ff07750c9502093009\
                         3181061581257f75089501093881069501050c0a38028106c0c00643ff0a0202a10185117508951315002\
                         6ff000902810009029100c0";
    /// The keyboard that a report map of the same maker starts with (derived-doc: `darthcloud/bt_traces`
    /// `hid_descriptors/MXS2_mouse.txt`; read 2026-12-24).
    const KEYS: &str =
        "05010906a1018501050719e029e71500250175019508810295067508150026a400050719002aa4008100c0";

    fn bytes(hex: &str) -> Vec<u8> {
        let digits: Vec<u8> = hex.bytes().filter(u8::is_ascii_hexdigit).collect();
        let pair = |p: &[u8]| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap();
        digits.chunks(2).map(pair).collect()
    }

    /// Puts a HID device into the `sysfs` at `dir`.
    fn add(dir: &Path, node: &str, number: &str, map: &[u8]) {
        let hid = dir.join("devices/virtual/misc/uhid").join(node);
        fs::create_dir_all(&hid).unwrap();
        let (bus, vendor, product) = (&node[..4], &node[5..9], &node[10..14]);
        let id = format!("HID_ID={bus}:0000{vendor}:0000{product}\nHID_NAME=Desk\n");
        fs::write(hid.join("uevent"), id + &format!("HID_UNIQ={number}\n")).unwrap();
        fs::write(hid.join("report_descriptor"), map).unwrap();
        let class = dir.join("bus/hid/devices");
        fs::create_dir_all(&class).unwrap();
        symlink(&hid, class.join(node)).unwrap();
    }

    const NUMBER: &str = "02:00:00:00:00:0a";

    #[test]
    fn a_mouse_and_a_keyboard_are_found_without_opening_anything() {
        let dir = tempfile::tempdir().unwrap();
        let keyboard = [bytes(KEYS), bytes(MOUSE)].concat();
        add(dir.path(), "0005:046D:B034.0001", NUMBER, &bytes(MOUSE));
        add(
            dir.path(),
            "0005:046D:B378.0002",
            "02:00:00:00:00:0b",
            &keyboard,
        );
        let bus = BluetoothInput::at(dir.path());
        let found = bus.interfaces();
        let names: Vec<_> = found.iter().map(|i| i.model.name).collect();
        assert_eq!(names, ["MX Master 3S", "MX Keys S"]);
        // The system's list has them by this number.
        let system = bus.system_device(&found[0]).unwrap();
        assert_eq!((system.slot, &system.identity), (None, &found[0].identity));
        assert_eq!(system.batteries[0].serials, [NUMBER]);
        assert!(!format!("{found:?}").contains("02:00"));
    }

    #[test]
    fn what_is_not_a_listed_device_on_bluetooth_is_not_found() {
        let dir = tempfile::tempdir().unwrap();
        let map = bytes(MOUSE);
        // On USB, of another maker, one that no list has, and one on classic Bluetooth that ends its link when asked.
        for node in [
            "0003:046D:B034.0001",
            "0005:05AC:B034.0002",
            "0005:046D:B0FF.0003",
            "0005:046D:B362.0004",
        ] {
            add(dir.path(), node, NUMBER, &map);
        }
        // Without the maker's collection, and without an address.
        add(dir.path(), "0005:046D:B023.0005", NUMBER, &map[..67]);
        add(dir.path(), "0005:046D:B023.0006", "", &map);
        assert_eq!(BluetoothInput::at(dir.path()).interfaces(), Vec::new());
    }

    #[test]
    fn a_device_that_was_replaced_is_not_opened() {
        let dir = tempfile::tempdir().unwrap();
        add(dir.path(), "0005:046D:B034.0001", NUMBER, &bytes(MOUSE));
        let bus = BluetoothInput::at(dir.path());
        let mut old = bus.interfaces().remove(0);
        old.identity = b"another".to_vec();
        assert_eq!(bus.open(&old).err(), Some(HidError::NotTheListedInterface));
        fs::remove_dir_all(dir.path().join("bus")).unwrap();
        assert_eq!(bus.open(&old).err(), Some(HidError::Unplugged));
    }

    #[test]
    fn an_address_is_only_an_address() {
        let of = |number: &str| address(&format!("HID_UNIQ={number}\n"));
        assert_eq!(of(NUMBER).as_deref(), Some("02_00_00_00_00_0A"));
        for wrong in [
            "",
            "02:00:00:00:00",
            "02:00:00:00:00:0g",
            "../../00:00:00:00:00",
        ] {
            assert_eq!(of(wrong), None, "{wrong}");
        }
    }

    // derived-upstream: MikalaiBarysevich/CleverSwitch docs/architecture/macos-ble.md, "Inbound" and "Outbound" (read
    // 2026-12-24): 18 bytes, without 0x11 and 0xFF.
    #[test]
    fn a_report_goes_without_its_number_and_the_index() {
        let channel = find(0x046D, 0xB034).unwrap().channel;
        let mut report = vec![0x11, 0xFF, 0x00, 0x1C, 0, 0, 0x4F];
        report.resize(20, 0);
        let sent = carried(channel, &report).unwrap().to_vec();
        assert_eq!(
            (sent.len(), &sent[..5]),
            (18, &[0x00, 0x1C, 0, 0, 0x4F][..])
        );
        assert_eq!(restored(&sent), report);
        // Another index, another report, another length.
        report[1] = 1;
        assert_eq!(carried(channel, &report), None);
        assert_eq!(carried(channel, &[0x10, 0xFF, 0, 0x1C, 0, 0, 0x4F]), None);
        assert_eq!(carried(channel, &[0x11, 0xFF]), None);
    }

    // The nodes of an answer to `Introspect` (derived-doc: D-Bus specification, "Introspection Data Format").
    #[test]
    fn only_plain_names_are_followed() {
        let xml = r#"<node><interface name="org.bluez.Device1"/>
            <node name="service0028"/><node name="../x"/><node name="/org"/><node name=""/>
            <node name="dev_02_00_00_00_00_0A"/></node>"#;
        assert_eq!(children(xml), ["service0028", "dev_02_00_00_00_00_0A"]);
    }

    // derived-upstream: zbus 6.9.0 `src/connection/mod.rs` L540-L542: the errors of the D-Bus specification come as a type of
    // their own, all others by name.
    #[test]
    fn a_well_known_error_is_told_apart_like_every_other() {
        let of = |known| failure(&zbus::Error::FDO(Box::new(known)));
        let gone = zbus::fdo::Error::UnknownObject(String::new());
        assert_eq!(of(gone), HidError::Unplugged);
        let stopped = zbus::fdo::Error::ServiceUnknown(String::new());
        assert_eq!(
            of(stopped),
            named("org.freedesktop.DBus.Error.ServiceUnknown")
        );
    }

    #[test]
    fn a_failure_says_nothing_of_the_device() {
        assert_eq!(named("org.bluez.Error.NotConnected"), HidError::Unplugged);
        let denied = named("org.freedesktop.DBus.Error.AccessDenied");
        assert!(matches!(denied, HidError::Os(_)));
        assert!(matches!(
            named("org.bluez.Error.InProgress"),
            HidError::Os(_)
        ));
    }

    /// A `BlueZ` of one keyboard, spoken to without a bus. Every call it gets is noted. It says when it listens: a
    /// call that comes before that is lost.
    ///
    /// derived-doc: bluez `fc302ab` `doc/org.bluez.GattCharacteristic.rst` (`AcquireNotify`, `WriteValue`) and
    /// `src/gatt-client.c` (the names `service%04x` and `char%04x`).
    fn fake_bluez(
        end: std::os::unix::net::UnixStream,
        connected: bool,
    ) -> (std::thread::JoinHandle<Vec<String>>, Receiver<()>) {
        use rustix::net::{AddressFamily, SocketFlags, SocketType, socketpair};
        use std::io::Write as _;
        use zbus::export::futures_core::Stream as _;
        const DEVICE: &str = "/org/bluez/hci0/dev_02_00_00_00_00_0A";
        let (ready, listens) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            let bus = zbus::connection::Builder::unix_stream(end)
                .server(zbus::Guid::generate())
                .p2p();
            let bus = block_on(bus.build()).unwrap();
            let mut calls = Vec::new();
            let mut ours: Option<File> = None;
            let mut messages = std::pin::pin!(zbus::MessageStream::from(&bus));
            ready.send(()).unwrap();
            let next = |context: &mut std::task::Context<'_>| messages.as_mut().poll_next(context);
            let mut next = next;
            while let Some(Ok(message)) = block_on(std::future::poll_fn(&mut next)) {
                let header = message.header();
                let path = header.path().unwrap().as_str().to_owned();
                let member = header.member().unwrap().as_str().to_owned();
                let nodes = |names: &[&str]| -> String {
                    format!("<node name=\"{}\"/>", names.join("\"/><node name=\""))
                };
                match member.as_str() {
                    "Introspect" => {
                        calls.push(format!("Introspect {path}"));
                        let names: &[&str] = match path.as_str() {
                            "/org/bluez" => &["hci0", "hci1"],
                            "/org/bluez/hci0" => &["dev_02_00_00_00_00_0A"],
                            // The HID service, then the maker's.
                            DEVICE => &["service0010", "service0028"],
                            p if p.ends_with("service0028") => &["char0029"],
                            _ => &[],
                        };
                        block_on(bus.reply(&header, &nodes(names))).unwrap();
                    }
                    "Get" => {
                        let (_, name): (String, String) = message.body().deserialize().unwrap();
                        calls.push(format!("Get {name} {path}"));
                        let value = match (name.as_str(), path.rsplit('/').next().unwrap()) {
                            ("Connected", _) => Variant::from(connected),
                            ("UUID", "service0010") => {
                                Variant::from("00001812-0000-1000-8000-00805f9b34fb")
                            }
                            ("UUID", "service0028") => Variant::from(SERVICE),
                            ("UUID", "char0029") => Variant::from(CHARACTERISTIC),
                            other => panic!("{other:?} was asked for"),
                        };
                        block_on(bus.reply(&header, &value)).unwrap();
                    }
                    "AcquireNotify" => {
                        calls.push(format!("AcquireNotify {path}"));
                        let kind = SocketType::SEQPACKET;
                        let flags = SocketFlags::NONBLOCK;
                        let (a, b) = socketpair(AddressFamily::UNIX, kind, flags, None).unwrap();
                        ours = Some(File::from(a));
                        let theirs = zbus::OwnedFd::from(b);
                        block_on(bus.reply(&header, &(theirs, 23_u16))).unwrap();
                    }
                    "WriteValue" => {
                        let body = message.body();
                        let (value, options): (Vec<u8>, HashMap<String, Variant<'_>>) =
                            body.deserialize().unwrap();
                        assert_eq!(options.get("type"), Some(&Variant::from("request")));
                        calls.push(format!("WriteValue {path} {value:02x?}"));
                        // The answer comes as a notification: the same function, then what it says.
                        let mut answer = vec![value[0], value[1], 4, 5, value[4]];
                        answer.resize(18, 0);
                        ours.as_mut().unwrap().write_all(&answer).unwrap();
                        block_on(bus.reply(&header, &())).unwrap();
                    }
                    other => panic!("{other} was called"),
                }
            }
            calls
        });
        (thread, listens)
    }

    fn client(end: std::os::unix::net::UnixStream, listens: &Receiver<()>) -> Connection {
        let bus = zbus::connection::Builder::unix_stream(end)
            .p2p()
            .method_timeout(PATIENCE);
        let bus = block_on(bus.build()).unwrap();
        listens.recv().unwrap();
        bus
    }

    // What is typed on such a keyboard goes through the HID service. It is not looked into, nothing of it is
    // subscribed to, and no signal of the bus is asked for: the fake would stop the test.
    #[test]
    fn only_the_makers_characteristic_is_used() {
        let (a, b) = std::os::unix::net::UnixStream::pair().unwrap();
        let (bluez, listens) = fake_bluez(a, true);
        let channel = find(0x046D, 0xB378).unwrap().channel;
        let limit = Duration::from_secs(5);
        let mut link =
            Link::open(client(b, &listens), "02_00_00_00_00_0A", channel, limit).unwrap();
        let mut ping = vec![0x11, 0xFF, 0x00, 0x1C, 0, 0, 0x4F];
        ping.resize(20, 0);
        link.send(&Frame::logitech(0, ping).unwrap()).unwrap();
        let answer = link.fetch().unwrap();
        assert_eq!(&answer[..7], [0x11, 0xFF, 0x00, 0x1C, 4, 5, 0x4F]);
        assert_eq!(answer.len(), 20);
        drop(link);
        let calls = bluez.join().unwrap();
        let inside: Vec<_> = calls.iter().filter(|c| c.contains("service0010")).collect();
        assert_eq!(inside.len(), 1, "{inside:?}");
        assert!(inside[0].starts_with("Get UUID "), "{inside:?}");
        let used = |c: &&String| c.starts_with("Acquire") || c.starts_with("Write");
        let used: Vec<_> = calls.iter().filter(used).collect();
        assert_eq!(used.len(), 2);
        assert!(used.iter().all(|c| c.contains("/service0028/char0029")));
    }

    #[test]
    fn a_device_that_is_not_connected_is_not_woken() {
        let (a, b) = std::os::unix::net::UnixStream::pair().unwrap();
        let (bluez, listens) = fake_bluez(a, false);
        let channel = find(0x046D, 0xB378).unwrap().channel;
        let link = Link::open(
            client(b, &listens),
            "02_00_00_00_00_0A",
            channel,
            Duration::ZERO,
        );
        assert!(matches!(link.err(), Some(HidError::Os(_))));
        let calls = bluez.join().unwrap();
        assert!(calls.iter().all(|c| !c.contains("service")), "{calls:?}");
    }
}
