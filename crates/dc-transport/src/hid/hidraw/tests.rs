use std::os::unix::fs::symlink;

use dc_protocol::headsets::guard::{Request, encode};
use dc_protocol::headsets::{Charge, ChargeWord};
use rustix::net::{AddressFamily, SocketFlags, SocketType, socketpair};
use tempfile::TempDir;

use super::*;

/// The descriptor of one vendor collection (`page`, usage 1) with input and output report `id` (none
/// for 0) of 63 bytes. derived-doc: USB HID 1.11, section 6.2.2.
fn descriptor_of(page: u16, id: u8) -> Vec<u8> {
    let [low, high] = page.to_le_bytes();
    let mut d = vec![0x06, low, high, 0x09, 0x01, 0xA1, 0x01];
    if id != 0 {
        d.extend([0x85, id]);
    }
    d.extend([
        0x75, 0x08, 0x95, 0x3F, 0x09, 0x01, 0x81, 0x02, 0x09, 0x01, 0x91, 0x02, 0xC0,
    ]);
    d
}

/// A made-up `sysfs` and `/dev`, laid out as Linux does.
struct Tree {
    dir: TempDir,
}

impl Tree {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        fs::create_dir_all(dir.path().join("sys/class/hidraw")).unwrap();
        fs::create_dir_all(dir.path().join("dev")).unwrap();
        Self { dir }
    }

    fn bus(&self) -> Hidraw {
        Hidraw::at(self.dir.path().join("sys"), self.dir.path().join("dev"))
    }

    fn usb(&self, port: &str) -> PathBuf {
        self.dir.path().join("sys/devices/usb1").join(port)
    }

    /// The HID device directory of an interface.
    fn hid(&self, port: &str, ids: (u16, u16), interface: u8) -> PathBuf {
        self.usb(port)
            .join(format!("{port}:1.{interface}"))
            .join(format!("0003:{:04X}:{:04X}.0001", ids.0, ids.1))
    }

    /// Plugs in an interface as `node`.
    fn plug(&self, node: &str, port: &str, ids: (u16, u16), interface: u8, descriptor: &[u8]) {
        let hid = self.hid(port, ids, interface);
        fs::create_dir_all(hid.join("hidraw").join(node)).unwrap();
        fs::write(
            hid.join("uevent"),
            format!(
                "DRIVER=hid-generic\nHID_ID=0003:{:08X}:{:08X}\nHID_NAME=Made up\n",
                ids.0, ids.1
            ),
        )
        .unwrap();
        fs::write(hid.join("report_descriptor"), descriptor).unwrap();
        fs::write(
            hid.parent().unwrap().join("bInterfaceNumber"),
            format!("{interface:02x}\n"),
        )
        .unwrap();
        let class = hid.join("hidraw").join(node);
        symlink(&hid, class.join("device")).unwrap();
        // A plain file has device number 0:0.
        fs::write(class.join("dev"), "0:0\n").unwrap();
        fs::write(self.node(node), "").unwrap();
        symlink(&class, self.dir.path().join("sys/class/hidraw").join(node)).unwrap();
    }

    fn node(&self, node: &str) -> PathBuf {
        self.dir.path().join("dev").join(node)
    }
}

const NOVA: (u16, u16) = (0x1038, 0x227E);

/// A Nova 7 Gen 2 as `hidraw3`.
fn nova() -> Tree {
    let tree = Tree::new();
    tree.plug("hidraw3", "1-4", NOVA, 3, &descriptor_of(0xFFC0, 0));
    tree
}

#[test]
fn only_the_listed_interface_of_a_listed_dongle_is_found() {
    let tree = nova();
    let good = descriptor_of(0xFFC0, 0);
    // The same dongle's other interfaces, and one with the right number and another usage page.
    tree.plug("hidraw4", "1-4", NOVA, 5, &descriptor_of(0xFF00, 0));
    tree.plug("hidraw5", "1-5", NOVA, 3, &descriptor_of(0xFF00, 0));
    // The right page with a numbered report, a product that is not listed, a broken descriptor.
    tree.plug("hidraw6", "1-6", NOVA, 3, &descriptor_of(0xFFC0, 6));
    tree.plug("hidraw7", "1-7", (0x1038, 0x1234), 3, &good);
    tree.plug("hidraw8", "1-8", NOVA, 3, &good[..9]);
    let found = tree.bus().dongles().unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(
        (
            found[0].node.as_str(),
            found[0].product,
            found[0].report_len
        ),
        ("hidraw3", 0x227E, 63)
    );
    assert_eq!(found[0].model.name, "Arctis Nova 7 Gen 2");
}

// A shared or wrong id: the product alone does not make a Maxwell. The number of its interface changes
// (audezeforlinux e158a4e `docs/PROTOCOL.md` L13), so that does not tell it either.
#[test]
fn a_maxwell_is_found_by_page_and_report_and_not_by_its_id() {
    const MAXWELL: (u16, u16) = (0x3329, 0x4B28);
    let tree = Tree::new();
    let good = descriptor_of(0xFF13, 6);
    tree.plug("hidraw2", "1-2", MAXWELL, 0, &descriptor_of(0x000C, 6));
    tree.plug("hidraw3", "1-3", MAXWELL, 0, &descriptor_of(0xFF13, 7));
    tree.plug("hidraw4", "1-4", (0x3329, 0x4B1A), 0, &good);
    assert_eq!(tree.bus().dongles(), Ok(vec![]));
    tree.plug("hidraw5", "1-5", MAXWELL, 5, &good);
    let found = tree.bus().dongles().unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].node.as_str(), found[0].model.name),
        ("hidraw5", "Maxwell 2")
    );
    // The same dongle with the headset off, before its other interface is gone: still one.
    tree.plug("hidraw6", "1-5", MAXWELL, 0, &good);
    assert_eq!(tree.bus().dongles().unwrap().len(), 1);
}

// A `BlackShark` V3 X takes its questions in feature report 7 (`evyrx/blackshark-linux` a5bb564, `PROTOCOL.md` L6-L18).
#[test]
fn a_v3_x_is_found_by_its_feature_report() {
    const V3_X: (u16, u16) = (0x1532, 0x057D);
    let tree = Tree::new();
    let output = descriptor_of(0xFF82, 7);
    // The same collection with a feature (B1) in place of the output (91) report: USB HID 1.11, section 6.2.2.4.
    let mut feature = output.clone();
    let at = feature.iter().rposition(|b| *b == 0x91).unwrap();
    feature[at] = 0xB1;
    tree.plug("hidraw1", "1-1", V3_X, 0, &output);
    tree.plug("hidraw2", "1-2", V3_X, 3, &feature);
    assert_eq!(tree.bus().dongles(), Ok(vec![]));
    tree.plug("hidraw3", "1-3", V3_X, 0, &feature);
    let found = tree.bus().dongles().unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].node.as_str(), found[0].report_len),
        ("hidraw3", 63)
    );
}

#[test]
fn a_bluetooth_device_with_a_listed_id_is_not_a_dongle() {
    let tree = nova();
    let hid = tree.hid("1-4", NOVA, 3);
    fs::write(hid.join("uevent"), "HID_ID=0005:00001038:0000227E\n").unwrap();
    assert_eq!(tree.bus().dongles(), Ok(vec![]));
}

#[test]
fn no_hidraw_at_all_is_no_dongle() {
    let empty = TempDir::new().unwrap();
    assert_eq!(Hidraw::at(empty.path(), empty.path()).dongles(), Ok(vec![]));
}

#[test]
fn two_dongles_with_the_same_serial_are_two_and_it_is_not_printed() {
    let tree = nova();
    tree.plug("hidraw9", "1-9", NOVA, 3, &descriptor_of(0xFFC0, 0));
    fs::write(tree.usb("1-9").join("serial"), "MADEUP123\n").unwrap();
    let without = tree.bus().dongles().unwrap();
    assert_eq!(without[0].identity, b"1038:227e port 1-4 serial ");
    fs::write(tree.usb("1-4").join("serial"), "MADEUP123\n").unwrap();
    let found = tree.bus().dongles().unwrap();
    assert_eq!(found[0].identity, b"1038:227e port 1-4 serial MADEUP123");
    assert_eq!(found[1].identity, b"1038:227e port 1-9 serial MADEUP123");
    let printed = format!("{found:?}");
    assert!(!printed.contains("MADEUP") && !printed.contains("identity"));
}

fn open_error(tree: &Tree, dongle: &Dongle) -> HidError {
    match tree.bus().open(dongle) {
        Ok(_) => panic!("it opened"),
        Err(e) => e,
    }
}

#[test]
fn a_node_that_changed_hands_is_not_used() {
    let tree = nova();
    let dongle = tree.bus().dongles().unwrap().remove(0);
    assert!(tree.bus().open(&dongle).is_ok());

    // The number of another device than the one sysfs describes.
    let dev = tree.hid("1-4", NOVA, 3).join("hidraw/hidraw3/dev");
    fs::write(&dev, "240:3\n").unwrap();
    assert_eq!(open_error(&tree, &dongle), HidError::NotTheListedInterface);
    fs::write(&dev, "0:0\n").unwrap();

    // A link in place of the node is not followed.
    fs::rename(tree.node("hidraw3"), tree.node("other")).unwrap();
    symlink(tree.node("other"), tree.node("hidraw3")).unwrap();
    assert!(matches!(open_error(&tree, &dongle), HidError::Os(_)));
    fs::remove_file(tree.node("hidraw3")).unwrap();
    assert_eq!(open_error(&tree, &dongle), HidError::Unplugged);

    // Another dongle of the same model in its place.
    fs::rename(tree.node("other"), tree.node("hidraw3")).unwrap();
    fs::write(tree.usb("1-4").join("serial"), "ANOTHER").unwrap();
    assert_eq!(open_error(&tree, &dongle), HidError::NotTheListedInterface);

    fs::remove_file(tree.dir.path().join("sys/class/hidraw/hidraw3")).unwrap();
    assert_eq!(open_error(&tree, &dongle), HidError::Unplugged);
}

#[test]
fn errors_say_what_happened() {
    let of = |e: Errno| failure(&e.into());
    assert_eq!(of(Errno::ACCESS), HidError::PermissionDenied);
    assert_eq!(of(Errno::PERM), HidError::PermissionDenied);
    for gone in [Errno::NODEV, Errno::NXIO, Errno::NOENT, Errno::IO] {
        assert_eq!(of(gone), HidError::Unplugged);
    }
    assert!(matches!(of(Errno::BUSY), HidError::Os(_)));
}

/// A link to the other end of a socket that keeps reports apart, as hidraw does.
fn link(report_len: usize) -> (RawLink, File) {
    let (ours, theirs) = socketpair(
        AddressFamily::UNIX,
        SocketType::SEQPACKET,
        SocketFlags::NONBLOCK,
        None,
    )
    .unwrap();
    (
        RawLink {
            file: File::from(ours),
            report_len,
        },
        File::from(theirs),
    )
}

#[test]
fn a_report_is_written_whole_with_its_id_and_padding() {
    let (mut link, mut dongle) = link(63);
    let model = find(NOVA.0, NOVA.1).unwrap();
    let frame = encode(model, Request::SetSidetone(2), None).unwrap();
    link.write(&frame).unwrap();
    let mut got = vec![0u8; 100];
    let n = dongle.read(&mut got).unwrap();
    assert_eq!((n, &got[..4]), (64, &[0, 0x39, 2, 0][..]));
    // An interface whose report is too short for the frame.
    link.report_len = 1;
    assert_eq!(link.write(&frame), Err(HidError::NotTheListedInterface));
}

#[test]
fn reads_reports_one_by_one_and_stops_waiting() {
    let (mut link, mut dongle) = link(64);
    let short = Duration::from_millis(5);
    assert_eq!(link.read(short), Ok(None));
    dongle.write_all(&[0xB0, 3, 80, 3]).unwrap();
    dongle.write_all(&[0xB7, 79]).unwrap();
    assert_eq!(link.read(short), Ok(Some(vec![0xB0, 3, 80, 3])));
    assert_eq!(link.read(short), Ok(Some(vec![0xB7, 79])));
    drop(dongle);
    assert_eq!(link.read(short), Err(HidError::Unplugged));
}

#[test]
fn the_kernels_level_is_found_on_any_interface_of_the_same_dongle() {
    let tree = nova();
    let bus = tree.bus();
    let dongle = bus.dongles().unwrap().remove(0);
    assert_eq!(bus.system_battery(&dongle), None);
    // derived-upstream: torvalds/linux c912c0c hid-steelseries-arctis.c: the name and the files.
    let supply = tree
        .hid("1-4", NOVA, 3)
        .join("power_supply/steelseries_headset_battery_x");
    fs::create_dir_all(&supply).unwrap();
    fs::write(supply.join("status"), "Unknown\n").unwrap();
    fs::write(supply.join("capacity"), "100\n").unwrap();
    assert_eq!(bus.system_battery(&dongle), None);
    fs::write(supply.join("status"), "Discharging\n").unwrap();
    fs::write(supply.join("capacity"), "64\n").unwrap();
    let level = |charge| {
        Some(BatteryReport::Level {
            charge,
            charging: Some(false),
        })
    };
    assert_eq!(bus.system_battery(&dongle), level(Charge::Percent(64)));

    let logitech = (0x046D, 0x0A87);
    let hidpp: Vec<u8> = {
        let mut d = descriptor_of(0xFF43, 0x11);
        // Usage 0x0202 in place of 1.
        d.splice(3..5, [0x0A, 0x02, 0x02]);
        d
    };
    tree.plug("hidraw9", "1-9", logitech, 3, &hidpp);
    tree.plug("hidraw2", "1-9", logitech, 2, &descriptor_of(0xFF00, 0));
    let supply = tree
        .hid("1-9", logitech, 2)
        .join("power_supply/hidpp_battery_0");
    fs::create_dir_all(&supply).unwrap();
    fs::write(supply.join("status"), "Discharging").unwrap();
    fs::write(supply.join("capacity"), "20").unwrap();
    fs::write(supply.join("online"), "1").unwrap();
    let g935 = bus.dongles().unwrap().remove(0);
    assert_eq!(g935.model.name, "G935");
    assert_eq!(
        bus.system_battery(&g935),
        level(Charge::Word(ChargeWord::Low))
    );
    fs::write(supply.join("online"), "0").unwrap();
    assert_eq!(bus.system_battery(&g935), None);

    // Its entry stays, whether or not it has a level. The serial number is the driver's, else the one of
    // the input device or none (`drivers/hid/hid-logitech-hidpp.c` has the property `SERIAL_NUMBER`;
    // read as `docs/headset-id-audit.md`, "When Linux already has the level").
    let entries = |serials: &[&str]| {
        vec![SystemEntry {
            name: "hidpp_battery_0".to_owned(),
            serials: serials.iter().map(|&s| s.to_owned()).collect(),
        }]
    };
    assert_eq!(bus.system_entries(&g935), entries(&[""]));
    let input = tree.hid("1-9", logitech, 2).join("input/input7");
    fs::create_dir_all(&input).unwrap();
    fs::write(input.join("uniq"), "0a-87\n").unwrap();
    assert_eq!(bus.system_entries(&g935), entries(&["0a-87", ""]));
    fs::write(supply.join("serial_number"), "4087-00\n").unwrap();
    assert_eq!(bus.system_entries(&g935), entries(&["4087-00"]));
}
