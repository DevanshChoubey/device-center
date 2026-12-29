//! Every tree here is synthetic: written by hand after the layout that the kernel documents and its HID drivers
//! make. No device was read, and the serial numbers and addresses are made up.

use std::os::unix::fs::symlink;

use dc_protocol::input::via;

use super::*;

/// `ev`, `key`, `rel` and `led` of an input device (64-bit words).
type Caps = [&'static str; 4];
const POINTS: Caps = ["17", "1f0000 0 0 0 0", "903", ""];
const TYPES: Caps = [
    "120013",
    "1000000000007 ff9f207ac14057ff febeffdfffefffff fffffffffffffffe",
    "0",
    "7",
];
/// All keys and no light, as for the macros of a mouse.
const MACROS: Caps = ["100013", TYPES[1], "0", "0"];
/// Volume and playback only.
const MEDIA_KEYS: Caps = ["1b", "3800000000 e000000000000 0", "0", "0"];
const PEN: Caps = ["b", "1c03 0 0 0 0 0", "0", "0"];

/// `Usage Page (1), Usage (2), Collection, Usage Page (FF00), Usage (2), 8 bits, 90 times, Feature, End`.
const RAZER: &[u8] = &[
    0x05, 0x01, 0x09, 0x02, 0xA1, 0x01, 0x06, 0x00, 0xFF, 0x09, 0x02, 0x15, 0x00, 0x25, 0x01, 0x75,
    0x08, 0x95, 0x5A, 0xB1, 0x01, 0xC0,
];
/// The collection of VIA: 32 bytes in, 32 bytes out, no numbers.
const RAW: &[u8] = &[
    0x06, 0x60, 0xFF, 0x09, 0x61, 0xA1, 0x01, 0x09, 0x62, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x95, 0x20,
    0x75, 0x08, 0x81, 0x02, 0x09, 0x63, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x95, 0x20, 0x75, 0x08, 0x91,
    0x02, 0xC0,
];

struct Tree {
    dir: tempfile::TempDir,
    /// The numbers the kernel gives.
    numbers: std::ops::RangeFrom<u32>,
}

impl Tree {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        for class in ["input", "hidraw"] {
            fs::create_dir_all(dir.path().join("class").join(class)).unwrap();
        }
        Self { dir, numbers: 1.. }
    }

    fn next(&mut self) -> u32 {
        self.numbers.next().unwrap()
    }

    fn write(&self, file: &str, text: impl AsRef<[u8]>) {
        let path = self.dir.path().join("devices").join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// A USB device at `usb`, such as `usb1/1-4`.
    fn usb(&self, usb: &str, removable: &str, serial: &str) {
        self.write(&format!("{usb}/removable"), format!("{removable}\n"));
        self.write(&format!("{usb}/serial"), format!("{serial}\n"));
    }

    /// An interface of the device at `usb`; the path to it.
    fn interface(&self, usb: &str, number: u8, class: &str, boot: bool) -> String {
        let port = usb.rsplit('/').next().unwrap();
        let path = format!("{usb}/{port}:1.{number}");
        self.write(
            &format!("{path}/bInterfaceNumber"),
            format!("{number:02x}\n"),
        );
        self.write(&format!("{path}/bInterfaceClass"), format!("{class}\n"));
        let boot = if boot { "01\n" } else { "00\n" };
        self.write(&format!("{path}/bInterfaceSubClass"), boot);
        path
    }

    /// A HID device below `parent`, with a node; the path to it.
    fn hid(&mut self, parent: &str, id: &str, more: &str, descriptor: &[u8]) -> String {
        let made = self.next();
        let path = format!("{parent}/{id}.{made:04X}");
        let mut numbers = id.split(':');
        let mut next = || numbers.next().unwrap();
        let (bus, vendor, product) = (next(), next(), next());
        let uevent = format!("DRIVER=x\nHID_ID={bus}:0000{vendor}:0000{product}\n{more}\n");
        self.write(&format!("{path}/uevent"), uevent);
        self.write(&format!("{path}/report_descriptor"), descriptor);
        let class = format!("class/hidraw/hidraw{made}");
        let class = self.dir.path().join(class);
        fs::create_dir_all(&class).unwrap();
        symlink(
            self.dir.path().join("devices").join(&path),
            class.join("device"),
        )
        .unwrap();
        path
    }

    /// An input device below `parent`.
    fn input(&mut self, parent: &str, caps: Caps) {
        let name = format!("input{}", self.next());
        let path = format!("{parent}/input/{name}");
        for (file, value) in ["ev", "key", "rel", "led"].iter().zip(caps) {
            self.write(&format!("{path}/capabilities/{file}"), format!("{value}\n"));
        }
        self.write(&format!("{path}/properties"), "0\n");
        let link = self.dir.path().join("class/input").join(&name);
        symlink(self.dir.path().join("devices").join(&path), link).unwrap();
    }

    /// A HID device with one input device on an interface of its own.
    fn part(&mut self, usb: &str, number: u8, id: &str, name: &str, caps: Caps) {
        let interface = self.interface(usb, number, "03", true);
        let hid = self.hid(&interface, id, &format!("HID_NAME={name}"), &[]);
        self.input(&hid, caps);
    }

    fn found(&self) -> Vec<Listed> {
        connected_at(self.dir.path()).unwrap()
    }

    fn only(&self) -> Listed {
        let mut all = self.found();
        assert_eq!(all.len(), 1, "{all:?}");
        all.remove(0)
    }
}

#[test]
fn a_receiver_with_several_interfaces_is_one_device_and_ours_when_its_interface_is() {
    let mut tree = Tree::new();
    tree.usb("usb1/1-4", "removable", "made-up-1");
    let interface = tree.interface("usb1/1-4", 0, "03", true);
    let name = "HID_NAME=Razer Razer Basilisk V3 Pro";
    let hid = tree.hid(&interface, "0003:1532:00AB", name, RAZER);
    tree.input(&hid, POINTS);
    // More keys than a mouse needs, with the light of a keyboard.
    for number in [1, 2] {
        let name = "Razer Razer Basilisk V3 Pro";
        tree.part("usb1/1-4", number, "0003:1532:00AB", name, TYPES);
    }
    let mouse = tree.only();
    assert_eq!(mouse.name.as_deref(), Some("Razer Basilisk V3 Pro"));
    assert_eq!((mouse.kind, mouse.way), (Kind::Mouse, Way::Usb));
    assert_eq!(mouse.ids, (0x1532, 0x00AB));
    assert_eq!(mouse.model.unwrap().name, "Basilisk V3 Pro");
    // The one key both lists join on.
    let known = HidrawInput::at(tree.dir.path(), "").interfaces().unwrap();
    assert_eq!(mouse.identity, known[0].identity);
}

#[test]
fn a_listed_id_without_the_listed_interface_is_not_ours() {
    let mut tree = Tree::new();
    tree.part("usb1/1-4", 0, "0003:1532:00AB", "Razer Mouse", POINTS);
    assert_eq!(tree.only().model, None);
}

#[test]
fn an_unknown_keyboard_that_moves_the_pointer_is_a_keyboard() {
    let mut tree = Tree::new();
    tree.usb("usb1/1-2", "unknown", "");
    tree.part("usb1/1-2", 0, "0003:FEED:0001", "Hobby Board", TYPES);
    tree.part("usb1/1-2", 2, "0003:FEED:0001", "Hobby Board", POINTS);
    let keyboard = tree.only();
    assert_eq!((keyboard.kind, keyboard.model), (Kind::Keyboard, None));
    assert_eq!(keyboard.name.as_deref(), Some("Hobby Board"));
}

#[test]
fn a_keyboard_with_the_collection_of_via_is_recognised() {
    let mut tree = Tree::new();
    tree.part("usb1/1-2", 0, "0003:FEED:0001", "Hobby Board", TYPES);
    let interface = tree.interface("usb1/1-2", 1, "03", false);
    tree.hid(&interface, "0003:FEED:0001", "HID_NAME=Hobby Board", RAW);
    assert_eq!(tree.only().model, Some(&via::MODEL));
    let known = HidrawInput::at(tree.dir.path(), "").interfaces().unwrap();
    assert_eq!(known.len(), 1);
    assert_eq!(known[0].ids, (0xFEED, 1));
    assert_eq!(known[0].name.as_deref(), Some("Hobby Board"));
    assert!(!format!("{known:?}{:?}", tree.found()).contains("Hobby"));
}

// It has the same descriptor and answers the question for the version, but speaks something else: `OpenMouse-Project/keyboard-protocol`
// `dc94eed9`, `docs/atk-support.md`, a MADLIONS MAD68 HE.
#[test]
fn a_keyboard_that_only_looks_like_via_is_listed_and_never_opened() {
    let mut tree = Tree::new();
    tree.part("usb1/1-2", 0, "0003:373B:105C", "Yizhita MAD68", TYPES);
    let interface = tree.interface("usb1/1-2", 1, "03", false);
    tree.hid(&interface, "0003:373B:105C", "HID_NAME=Yizhita MAD68", RAW);
    let keyboard = tree.only();
    assert_eq!((keyboard.kind, keyboard.model), (Kind::Keyboard, None));
    assert_eq!(keyboard.name.as_deref(), Some("Yizhita MAD68"));
    // What is not an interface here is asked nothing, and nothing is offered for it.
    assert_eq!(
        HidrawInput::at(tree.dir.path(), "").interfaces(),
        Ok(vec![])
    );
}

// The driver of a receiver makes a HID device for each device behind it, and may keep inputs of its own.
#[test]
fn the_devices_behind_a_receiver_are_listed_and_the_receiver_is_not() {
    let mut tree = Tree::new();
    tree.usb("usb1/1-3", "removable", "");
    let receiver = "HID_NAME=Logitech USB Receiver";
    let interface = tree.interface("usb1/1-3", 2, "03", false);
    let above = tree.hid(&interface, "0003:046D:C52B", receiver, &[]);
    tree.input(&above, TYPES);
    let mut behind = |product: &str, name: &str, place: u8, caps| {
        let more = format!("HID_NAME={name}\nHID_PHYS=usb-0000:00:14.0-3/input2:{place}");
        let hid = tree.hid(&above, &format!("0003:046D:{product}"), &more, &[]);
        tree.input(&hid, caps);
    };
    behind("4082", "Logitech Desk Mouse", 1, POINTS);
    behind("4082", "Logitech Desk Mouse", 2, POINTS);
    behind("4024", "Logitech Desk Keys", 3, TYPES);
    let found = tree.found();
    let shown: Vec<_> = found.iter().map(|d| (d.name.as_deref(), d.kind)).collect();
    let mouse = (Some("Logitech Desk Mouse"), Kind::Mouse);
    let keys = (Some("Logitech Desk Keys"), Kind::Keyboard);
    assert_eq!(shown, [keys, mouse, mouse]);
    assert!(found.iter().all(|d| d.way == Way::Receiver));
    assert_ne!(found[1].identity, found[2].identity);
    assert_eq!(found[0].receiver, found[1].receiver);
}

#[test]
fn bluetooth_devices_are_told_by_their_address_and_not_by_the_adapter() {
    let mut tree = Tree::new();
    tree.usb("usb1/1-9", "fixed", "");
    let adapter = tree.interface("usb1/1-9", 0, "e0", false);
    let classic = format!("{adapter}/bluetooth/hci0/hci0:256");
    let more = "HID_NAME=Desk Keys\nHID_PHYS=02:00:00:00:00:01\nHID_UNIQ=02:00:00:00:00:02";
    let hid = tree.hid(&classic, "0005:046D:B342", more, &[]);
    tree.input(&hid, TYPES);
    tree.write(&format!("{hid}/power_supply/hid-battery/capacity"), "50\n");
    // Low energy: the Bluetooth service makes the HID device. This mouse has all keys, too.
    let more = "HID_NAME=Desk Mouse\nHID_PHYS=02:00:00:00:00:01\nHID_UNIQ=02:00:00:00:00:03";
    let hid = tree.hid("virtual/misc/uhid", "0005:046D:B034", more, &[]);
    tree.input(&hid, MACROS);
    tree.input(&hid, POINTS);
    let found = tree.found();
    let shown: Vec<_> = found
        .iter()
        .map(|d| (d.name.as_deref().unwrap(), d.kind, d.way))
        .collect();
    assert_eq!(
        shown,
        [
            ("Desk Keys", Kind::Keyboard, Way::Bluetooth),
            ("Desk Mouse", Kind::Mouse, Way::Bluetooth)
        ]
    );
    let entries: Vec<_> = found.iter().map(|d| &d.batteries[0]).collect();
    assert_eq!(entries[0].name, "hid-battery");
    assert_eq!(entries[0].serials, ["02:00:00:00:00:02", ""]);
    assert_eq!(entries[1].serials, ["02:00:00:00:00:03"]);
    let printed = format!("{found:?}");
    assert!(!printed.contains("Desk") && !printed.contains("02:00"));
}

#[test]
fn what_is_not_a_mouse_or_keyboard_or_is_a_part_of_the_computer_is_not_listed() {
    let mut tree = Tree::new();
    // The keyboard of a laptop, its power button and its touchpad.
    tree.input("platform/i8042/serio0", TYPES);
    tree.input(
        "LNXSYSTM:00/LNXPWRBN:00",
        ["3", "10000000000000 0", "0", "0"],
    );
    let more = "HID_NAME=Touchpad";
    let pad = tree.hid("i2c-1/i2c-SYNA", "0018:06CB:7A13", more, &[]);
    tree.input(&pad, POINTS);
    // The keyboard of another one, on USB inside.
    tree.usb("usb1/1-5", "fixed", "");
    tree.part("usb1/1-5", 0, "0003:05AC:0001", "Internal Keyboard", TYPES);
    // Made by programs, one of them as if it were on USB.
    tree.input("virtual", TYPES);
    let made = tree.hid("virtual/misc/uhid", "0003:1234:5678", "HID_NAME=Made", &[]);
    tree.input(&made, TYPES);
    // A webcam with a button, a headset that says it has all keys, and one with media keys.
    tree.interface("usb1/1-6", 0, "0e", false);
    tree.part("usb1/1-6", 3, "0003:0001:0001", "Webcam", MEDIA_KEYS);
    tree.interface("usb1/1-7", 0, "01", false);
    let keys = tree.interface("usb1/1-7", 3, "03", false);
    let headset = tree.hid(&keys, "0003:0001:0002", "HID_NAME=Headset", &[]);
    tree.input(&headset, TYPES);
    tree.part("usb1/1-8", 3, "0003:0001:0003", "Dongle", MEDIA_KEYS);
    // A tablet that also is a mouse.
    tree.part("usb1/1-9", 0, "0003:0001:0004", "Tablet", PEN);
    tree.part("usb1/1-9", 1, "0003:0001:0004", "Tablet", POINTS);
    assert_eq!(tree.found(), Vec::new());
}

#[test]
fn a_keyboard_that_is_fixed_to_its_own_hub_or_has_sound_is_listed() {
    let mut tree = Tree::new();
    tree.usb("usb1/1-1", "removable", "");
    tree.usb("usb1/1-1/1-1.3", "fixed", "");
    tree.part("usb1/1-1/1-1.3", 0, "0003:0001:0001", "Hub Board", TYPES);
    tree.interface("usb1/1-2", 1, "01", false);
    tree.part("usb1/1-2", 0, "0003:0001:0002", "Sound Board", TYPES);
    let found = tree.found();
    let names: Vec<_> = found.iter().map(|d| d.name.as_deref().unwrap()).collect();
    assert_eq!(names, ["Hub Board", "Sound Board"]);
}

#[test]
fn a_computer_without_input_devices_has_none() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(connected_at(dir.path()), Ok(Vec::new()));
}

#[test]
fn a_name_is_one_short_line() {
    let name = |raw: &str| clean(raw);
    assert_eq!(name("Desk\u{202e} \x1b[31mMouse\n"), name("Desk [31mMouse"));
    assert_eq!(
        name("Big Maker Big Maker Mouse").unwrap(),
        "Big Maker Mouse"
    );
    assert_eq!(name("Mouse Mouse").unwrap(), "Mouse");
    assert_eq!(name("Desk Mouse Mouse").unwrap(), "Desk Mouse Mouse");
    assert_eq!(name("\u{200b} \t"), None);
    assert_eq!(
        name(&"é".repeat(500)).unwrap().chars().count(),
        LONGEST_NAME
    );
}

#[test]
fn a_file_that_is_no_set_of_numbers_has_none() {
    let mut tree = Tree::new();
    tree.part(
        "usb1/1-2",
        0,
        "0003:0001:0001",
        "x",
        ["zz", "-1", "", "99999999999999999999"],
    );
    assert_eq!(tree.found(), Vec::new());
}

const PATH: &str = "HID_PHYS=usb-0000:00:14.0-3/input2";
/// `Usage Page (FF00), Usage (1), Collection, Report ID (10), 6 bytes out, Report ID (11), 19 bytes out, End`.
const HIDPP: &[u8] = &[
    0x06, 0x00, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x75, 0x08, 0x85, 0x10, 0x95, 0x06, 0x09, 0x01, 0x91,
    0x00, 0x85, 0x11, 0x95, 0x13, 0x09, 0x02, 0x91, 0x00, 0xC0,
];

/// A Logitech receiver that the kernel's driver splits; the path to its HID device.
fn split(tree: &mut Tree, product: &str) -> String {
    tree.usb("usb1/1-3", "removable", "");
    let interface = tree.interface("usb1/1-3", 2, "03", false);
    let id = format!("0003:046D:{product}");
    let hid = tree.hid(&interface, &id, PATH, HIDPP);
    let driver = "../../bus/hid/drivers/logitech-djreceiver";
    let devices = tree.dir.path().join("devices");
    symlink(driver, devices.join(&hid).join("driver")).unwrap();
    hid
}

/// A device behind it: `end` is the end of its path, `serial` what tells it, with an entry for its battery if any.
fn behind(
    tree: &mut Tree,
    above: &str,
    product: &str,
    end: &str,
    serial: &str,
    entry: &str,
) -> String {
    let more = format!("HID_NAME=Logitech Desk LS\n{PATH}{end}\nHID_UNIQ={serial}");
    let hid = tree.hid(above, &format!("0003:046D:{product}"), &more, &[]);
    if !entry.is_empty() {
        let file = format!("{hid}/power_supply/{entry}/serial_number");
        tree.write(&file, format!("{serial}\n"));
    }
    hid
}

/// The name and the serial numbers of each battery entry.
type Entries = Vec<(String, Vec<String>)>;

/// What the kernel has behind the one listed interface: slot, and the entry and number of its battery.
fn seen(tree: &Tree) -> Option<Vec<(Option<u8>, Entries)>> {
    let bus = HidrawInput::at(tree.dir.path(), "");
    let known = bus.interfaces().unwrap();
    assert_eq!(known.len(), 1);
    let all = bus.system_devices(&known[0])?;
    assert!(!format!("{all:?}").contains("aa-"), "a serial number");
    let entries = |d: crate::input::SystemDevice| {
        let of = |b: SystemEntry| (b.name, b.serials);
        (d.slot, d.batteries.into_iter().map(of).collect())
    };
    Some(all.into_iter().map(entries).collect())
}

fn battery(name: &str, serial: &str) -> Entries {
    vec![(name.to_owned(), vec![serial.to_owned()])]
}

// The layout is derived-upstream: torvalds/linux 204d9a62, `drivers/hid/hid-logitech-dj.c`
// `logi_dj_recv_add_djhid_device` (parent, path and product id of the child) and
// `drivers/hid/hid-logitech-hidpp.c` `hidpp_initialize_battery` (the battery is the child's).
#[test]
fn each_slot_of_a_receiver_has_its_own_battery_entry() {
    let mut tree = Tree::new();
    let above = split(&mut tree, "C547");
    // Found in this order, with the numbers of the entries the other way round.
    behind(&mut tree, &above, "4099", ":2", "aa-02", "hidpp_battery_0");
    let first = behind(&mut tree, &above, "4099", ":1", "aa-01", "hidpp_battery_1");
    behind(&mut tree, &above, "407C", ":3", "aa-03", "");
    let mut all = seen(&tree).unwrap();
    all.sort();
    assert_eq!(
        all,
        [
            (Some(1), battery("hidpp_battery_1", "aa-01")),
            (Some(2), battery("hidpp_battery_0", "aa-02")),
            (Some(3), Vec::new()),
        ]
    );
    // The other list has the same slot.
    tree.input(&first, POINTS);
    assert_eq!(tree.only().slot, Some(1));
}

#[test]
fn a_slot_that_is_not_certain_makes_none_certain() {
    for end in [":1", "", ":x", ":9", ":0", "0:2"] {
        let mut tree = Tree::new();
        let above = split(&mut tree, "C547");
        behind(&mut tree, &above, "4099", ":1", "aa-01", "hidpp_battery_0");
        let other = behind(&mut tree, &above, "407C", end, "aa-02", "hidpp_battery_1");
        assert_eq!(seen(&tree), None, "{end}");
        if end != ":1" {
            tree.input(&other, POINTS);
            assert_eq!(tree.only().slot, None, "{end}");
        }
    }
}

#[test]
fn a_receiver_the_kernel_does_not_split_says_nothing_of_its_slots() {
    let mut tree = Tree::new();
    let interface = tree.interface("usb1/1-3", 2, "03", false);
    tree.hid(&interface, "0003:046D:C548", PATH, HIDPP);
    assert_eq!(seen(&tree), None);
}

#[test]
fn a_cabled_device_has_the_battery_entries_of_its_own_interfaces() {
    let mut tree = Tree::new();
    let interface = tree.interface("usb1/1-3", 2, "03", false);
    tree.hid(&interface, "0003:046D:C08D", PATH, HIDPP);
    assert_eq!(seen(&tree), None);
    let other = tree.interface("usb1/1-3", 1, "03", false);
    let hid = tree.hid(&other, "0003:046D:C08D", "", &[]);
    let file = format!("{hid}/power_supply/hidpp_battery_4/serial_number");
    tree.write(&file, "aa-04\n");
    assert_eq!(
        seen(&tree),
        Some(vec![(None, battery("hidpp_battery_4", "aa-04"))])
    );
}

// Every device of a Lightspeed receiver has a keyboard with its lights, for the macros of a mouse; a keyboard has no
// pointer there but for two models. derived-upstream: torvalds/linux 204d9a62, `drivers/hid/hid-logitech-dj.c`,
// `logi_hidpp_dev_conn_notif_equad`, `logi_hidpp_recv_queue_notif`, `kbd_builtin_touchpad_ids`.
#[test]
fn a_mouse_with_macro_keys_behind_a_receiver_is_a_mouse() {
    for (receiver, product, pointer, kind) in [
        ("C547", "4099", true, Kind::Mouse),
        ("C547", "407C", false, Kind::Keyboard),
        ("C547", "B309", true, Kind::Keyboard),
        // There the device says itself what it can do: a keyboard with a touchpad looks the same.
        ("C52B", "4099", true, Kind::Keyboard),
    ] {
        let mut tree = Tree::new();
        let above = split(&mut tree, receiver);
        let hid = behind(&mut tree, &above, product, ":1", "aa-01", "");
        tree.input(&hid, TYPES);
        if pointer {
            tree.input(&hid, POINTS);
        }
        assert_eq!(tree.only().kind, kind, "{receiver} {product}");
    }
}
