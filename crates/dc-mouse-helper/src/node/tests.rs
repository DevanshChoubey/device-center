//! Which interface is opened, on a pretend `sysfs`. The layouts are those of `OpenMouse` `captures/vxe-r1-nk` and
//! `docs/atk-testing.md` 117-128, see `docs/input-id-audit.md`, "ATK, VXE and VGN".

use std::os::unix::fs::symlink;

use super::*;

const RECEIVER: (u16, u16) = (0x373B, 0x101B);
const SECOND: (u16, u16) = (0x373B, 0x1216);
const KEYBOARD: (u16, u16) = (1, 6);
const MEDIA: (u16, u16) = (0x0C, 1);
const FIRST_SETTINGS: ((u16, u16), Option<u8>) = ((0xFF02, 2), Some(16));

/// `Usage Page, Usage, Collection, 8 bits, Report ID (8), n bytes out, End` for each.
fn descriptor(all: &[((u16, u16), Option<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    for ((page, usage), report) in all {
        let [low, high] = page.to_le_bytes();
        let usage = u8::try_from(*usage).unwrap();
        out.extend([0x06, low, high, 0x09, usage, 0xA1, 0x01, 0x75, 0x08]);
        if let Some(length) = report {
            out.extend([0x85, 0x08, 0x95, *length, 0x09, usage, 0x91, 0x02]);
        }
        out.push(0xC0);
    }
    out
}

struct Pretend(tempfile::TempDir);

impl Pretend {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("class/hidraw")).unwrap();
        Self(dir)
    }

    fn plug(self, node: u8, port: &str, ids: (u16, u16), interface: u8, bytes: &[u8]) -> Self {
        let root = self.0.path();
        let (vendor, product) = ids;
        let usb = root.join("devices/usb1").join(port);
        let interface_dir = usb.join(format!("{port}:1.{interface}"));
        let hid = interface_dir.join(format!("0003:{vendor:04X}:{product:04X}.{node}"));
        fs::create_dir_all(&hid).unwrap();
        let id = format!("HID_ID=0003:{vendor:08X}:{product:08X}\n");
        fs::write(hid.join("uevent"), id).unwrap();
        fs::write(hid.join("report_descriptor"), bytes).unwrap();
        fs::write(
            interface_dir.join("bInterfaceNumber"),
            format!("{interface:02x}\n"),
        )
        .unwrap();
        let class = root.join(format!("class/hidraw/hidraw{node}"));
        fs::create_dir_all(&class).unwrap();
        symlink(&hid, class.join("device")).unwrap();
        fs::write(class.join("dev"), "240:0\n").unwrap();
        fs::write(root.join(format!("hidraw{node}")), "a plain file").unwrap();
        self
    }

    fn door(&self) -> Usb {
        Usb::at(self.0.path(), self.0.path())
    }

    fn check(&self, ids: (u16, u16), port: &str) -> Result<(), Refusal> {
        self.door().check(&Hello::new(ids, port).unwrap())
    }
}

#[test]
fn a_mouse_of_the_lists_is_found_by_its_ids_and_port() {
    let shared = descriptor(&[(KEYBOARD, None), (MEDIA, None), FIRST_SETTINGS]);
    let one = Pretend::new().plug(3, "1-4.2", RECEIVER, 1, &shared);
    assert_eq!(one.check(RECEIVER, "1-4.2"), Ok(()));
    assert_eq!(one.check(RECEIVER, "1-4"), Err(Refusal::Unplugged));
    assert_eq!(
        one.check((0x373B, 0x1017), "1-4.2"),
        Err(Refusal::Unplugged)
    );
    let settings = ((0xFF05, 1), Some(63));
    let second = descriptor(&[
        (KEYBOARD, None),
        (MEDIA, None),
        ((0xFFB1, 2), None),
        settings,
    ]);
    let two = Pretend::new().plug(0, "3-1", SECOND, 2, &second);
    assert_eq!(two.check(SECOND, "3-1"), Ok(()));
}

/// `Usage Page, Usage, Collection, Report ID (4D), 63 bytes in and out, End` on FF01:0001: a V3 mouse of MCHOSE.
const V3: [u8; 22] = [
    0x06, 0x01, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x85, 0x4D, 0x75, 0x08, 0x95, 0x3F, 0x09, 0x02, 0x81,
    0x02, 0x09, 0x03, 0x91, 0x02, 0xC0,
];

#[test]
fn a_v3_mouse_of_mchose_is_found_alone_and_with_keys_but_not_with_keys_in_its_report() {
    let v3 = &V3[..];
    let keys = descriptor(&[(KEYBOARD, None), (MEDIA, None)]);
    let check = |ids, interface, bytes: &[u8]| {
        let there = Pretend::new().plug(0, "1-4", ids, interface, bytes);
        there.check(ids, "1-4")
    };
    for ids in [
        (0x3837, 0x1014),
        (0x3837, 0x1016),
        (0x3837, 0x1018),
        (0x3837, 0x4033),
    ] {
        assert_eq!(check(ids, 2, v3), Ok(()));
        assert_eq!(check(ids, 2, &[&keys[..], v3].concat()), Ok(()));
        assert_eq!(check(ids, 1, v3), Err(Refusal::NotListed));
        // A digitizer beside it, and the settings of an ATK mouse in its place.
        let odd = [v3, &descriptor(&[((0x0D, 5), None)])].concat();
        assert_eq!(check(ids, 2, &odd), Err(Refusal::NotListed));
        let atk = descriptor(&[FIRST_SETTINGS]);
        assert_eq!(check(ids, 2, &atk), Err(Refusal::NotListed));
        // Eight keys in report 4D.
        let shared = [
            0x05, 1, 0x09, 6, 0xA1, 1, 0x85, 0x4D, 0x05, 7, 0x75, 8, 0x95, 1, 0x81, 0, 0xC0,
        ];
        let shared = [v3, &shared].concat();
        assert_eq!(check(ids, 2, &shared), Err(Refusal::NotListed));
    }
    // Receivers with no reason, one and a mouse that speak in feature reports, and mice whose reports have no number. A
    // receiver that the app opens itself is not for this program either.
    for product in [0x101C, 0x101D, 0x100B, 0x4019, 0x4012, 0x418C, 0x1001] {
        let ids = (0x3837, product);
        assert_eq!(check(ids, 2, v3), Err(Refusal::NotListed), "{product:04x}");
    }
}

/// FF01:0001 with the feature reports 11 (20 bytes) and 12 (64), each with a page and a kind of its own to change.
fn hub((page, kind): (u16, u8), (short, long): (u8, u8)) -> Vec<u8> {
    let [low, high] = page.to_le_bytes();
    let head = [0x06, 0x01, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x75, 0x08];
    let one = [0x85, 0x11, 0x95, short, 0x09, 0x02, 0xB1, 0x02];
    let two = [
        0x85, 0x12, 0x06, low, high, 0x95, long, 0x09, 0x03, kind, 0x02, 0xC0,
    ];
    [&head[..], &one, &two].concat()
}

/// FFFF:0000 with a feature report without a number: `Wangpinglan/mchose-linux` `5f5ad5fa`, `PROTOCOL.md` 224.
const FIRST_A5: [u8; 20] = [
    0x06, 0xFF, 0xFF, 0x09, 0x00, 0xA1, 0x01, 0x09, 0x00, 0x15, 0x00, 0x25, 0x01, 0x75, 0x08, 0x95,
    0x40, 0xB1, 0x02, 0xC0,
];

#[test]
fn a_mouse_with_feature_reports_is_found_only_with_those_and_with_no_key_in_them() {
    let check = |ids, interface, bytes: &[u8]| {
        let there = Pretend::new().plug(0, "1-4", ids, interface, bytes);
        there.check(ids, "1-4")
    };
    let no = Err(Refusal::NotListed);
    let keys = descriptor(&[(KEYBOARD, None), (MEDIA, None)]);
    let good = hub((0xFF01, 0xB1), (20, 64));
    for product in [0x4019, 0x4150, 0x1009, 0x100A, 0x100B, 0x100C] {
        let ids = (0x3837, product);
        assert_eq!(check(ids, 2, &good), Ok(()), "{product:04x}");
        assert_eq!(check(ids, 2, &[&keys[..], &good].concat()), Ok(()));
        assert_eq!(check(ids, 1, &good), no);
        // Other lengths, output reports in their place, and keys in the long one.
        for wrong in [
            hub((0xFF01, 0xB1), (19, 64)),
            hub((0xFF01, 0xB1), (20, 63)),
            hub((0xFF01, 0x91), (20, 64)),
            hub((7, 0xB1), (20, 64)),
        ] {
            assert_eq!(check(ids, 2, &wrong), no);
        }
        // Keys that come in, media keys that go out and a light that is set under the number of the short one.
        for (page, kind) in [(7, 0x81), (0x0C, 0x91), (8, 0xB1)] {
            let more = [
                0x05, 1, 0x09, 6, 0xA1, 1, 0x85, 0x11, 0x05, page, 0x75, 8, 0x95, 0, kind, 0, 0xC0,
            ];
            assert_eq!(check(ids, 2, &[&good[..], &more].concat()), no, "{page}");
        }
        assert_eq!(check(ids, 2, &V3), no);
        assert_eq!(check(ids, 2, &FIRST_A5), no);
    }
    for product in [0xF017, 0xF019, 0xF022, 0xF026, 0xF013, 0xF024] {
        let ids = (0x2023, product);
        assert_eq!(check(ids, 2, &FIRST_A5), Ok(()), "{product:04x}");
        // Without numbers every report of the interface has the number 0, so that no key can be beside it.
        let typed = [
            0x05, 1, 0x09, 6, 0xA1, 1, 0x05, 7, 0x75, 8, 0x95, 1, 0x81, 0, 0xC0,
        ];
        assert_eq!(check(ids, 2, &[&typed[..], &FIRST_A5].concat()), no);
        let mut short = FIRST_A5;
        short[16] = 0x3F;
        assert_eq!(check(ids, 2, &short), no);
        assert_eq!(check(ids, 2, &good), no);
    }
    // While its firmware is replaced, and the receiver that the app opens itself.
    for product in [0xF012, 0xF016, 0xF015] {
        assert_eq!(check((0x2023, product), 2, &FIRST_A5), no);
    }
}

/// FF00:000E with a report `number` of so many bytes in and out, and the rest of a VT7 MAX beside it: `matheusgomes062/rvt` `e0454e07`,
/// `docs/PROTOCOL.md` 29-41.
fn rapoo(number: u8, (into, out): (u8, u8)) -> Vec<u8> {
    let settings = [
        0x06, 0x00, 0xFF, 0x09, 0x0E, 0xA1, 0x01, 0x85, number, 0x75, 0x08, 0x95, into, 0x09, 0x0E,
        0x81, 0x02, 0x95, out, 0x09, 0x0E, 0x91, 0x02, 0xC0,
    ];
    let beside = [
        (KEYBOARD, None),
        (MEDIA, None),
        ((1, 0x80), None),
        ((0xFF00, 0x0F), None),
        ((0xFF00, 2), None),
    ];
    [&descriptor(&beside)[..], &settings].concat()
}

#[test]
fn a_rapoo_mouse_is_found_with_its_report_in_and_out_and_no_key_in_it() {
    let check = |product, interface, bytes: &[u8]| {
        let ids = (0x24AE, product);
        let there = Pretend::new().plug(0, "1-4", ids, interface, bytes);
        there.check(ids, "1-4")
    };
    let no = Err(Refusal::NotListed);
    let (first, second) = (rapoo(6, (32, 32)), rapoo(0xBA, (31, 31)));
    for product in [0x1416, 0x4616, 0x1422, 0x14A1] {
        assert_eq!(check(product, 1, &first), Ok(()), "{product:04x}");
        assert_eq!(check(product, 2, &first), no);
        for wrong in [&second, &rapoo(6, (31, 32)), &rapoo(6, (32, 31))] {
            assert_eq!(check(product, 1, wrong), no);
        }
        // A key under the number of the settings.
        let key = [
            0x05, 1, 0x09, 6, 0xA1, 1, 0x85, 6, 0x05, 7, 0x75, 8, 0x95, 1, 0x81, 0, 0xC0,
        ];
        assert_eq!(check(product, 1, &[&first[..], &key].concat()), no);
    }
    for product in [0x1205, 0x4411, 0x1870, 0x185A] {
        assert_eq!(check(product, 1, &second), Ok(()), "{product:04x}");
        assert_eq!(check(product, 1, &first), no);
    }
    // A keyboard of the same maker.
    assert_eq!(check(0x4814, 1, &first), no);
}

/// FF01:0001 with report 1 and FF01:0003 with 3, of 63 bytes in and out, and between them that of a keyboard with 2: `phifogg/squire-gear`
/// `b1062ce2`, `CLAUDE.md` 321. Which usage has which number is made up.
fn omni(length: u8) -> Vec<u8> {
    let part = |number: u8| {
        [
            0x06, 0x01, 0xFF, 0x09, number, 0xA1, 0x01, 0x85, number, 0x75, 0x08, 0x95, length,
            0x09, 0x02, 0x81, 0x02, 0x09, 0x03, 0x91, 0x02, 0xC0,
        ]
    };
    [part(1), part(2), part(3)].concat()
}

#[test]
fn the_omni_receiver_is_found_only_where_nothing_is_typed_or_moved() {
    let check = |ids, interface, bytes: &[u8]| {
        let there = Pretend::new().plug(0, "1-4", ids, interface, bytes);
        there.check(ids, "1-4")
    };
    let (receiver, right) = ((0x0B05, 0x1ACE), omni(63));
    let no = Err(Refusal::NotListed);
    assert_eq!(check(receiver, 2, &right), Ok(()));
    assert_eq!(check(receiver, 0, &right), no);
    assert_eq!(check(receiver, 2, &omni(62)), no);
    for beside in [KEYBOARD, MEDIA] {
        let more = [&right[..], &descriptor(&[(beside, None)])].concat();
        assert_eq!(check(receiver, 2, &more), no);
    }
    // The app itself opens these.
    for product in [0x1AD0, 0x1C0C] {
        assert_eq!(check((0x0B05, product), 2, &right), no);
    }
}

#[test]
fn what_is_not_such_a_mouse_is_refused_here_whoever_asks() {
    let shared = descriptor(&[(KEYBOARD, None), FIRST_SETTINGS]);
    // Ids of no list, of a keyboard, of a mouse the app opens itself, and of the one that has its settings alone.
    for ids in [
        (0x3554, 1),
        (0x3151, 0x5054),
        (0x1532, 0x00AB),
        (0x373B, 0x124C),
    ] {
        let there = Pretend::new().plug(0, "1-4", ids, 1, &shared);
        assert_eq!(
            there.check(ids, "1-4"),
            Err(Refusal::NotListed),
            "{ids:04x?}"
        );
    }
    for (interface, layout) in [
        // The interface of the keyboard, other usages and lengths, and one with something nobody can name.
        (0, vec![(KEYBOARD, None), FIRST_SETTINGS]),
        (1, vec![(KEYBOARD, None)]),
        (1, vec![((0xFF02, 1), Some(16))]),
        (1, vec![((0xFF02, 2), Some(15))]),
        (1, vec![FIRST_SETTINGS, ((0x0D, 5), None)]),
        (1, vec![FIRST_SETTINGS, ((1, 7), None)]),
    ] {
        let there = Pretend::new().plug(0, "1-4", RECEIVER, interface, &descriptor(&layout));
        assert_eq!(
            there.check(RECEIVER, "1-4"),
            Err(Refusal::NotListed),
            "{layout:x?}"
        );
    }
    let broken = Pretend::new().plug(0, "1-4", RECEIVER, 1, &[0xFF; 9]);
    assert_eq!(broken.check(RECEIVER, "1-4"), Err(Refusal::NotListed));
    let empty = Pretend::new();
    assert_eq!(empty.check(RECEIVER, "1-4"), Err(Refusal::Unplugged));
}

// Reports in as well as out, and all of them, also when another part of the interface uses the number once more.
#[test]
fn a_key_in_the_report_with_the_settings_keeps_the_interface_closed() {
    let check = |layout: &[u8]| {
        let there = Pretend::new().plug(0, "1-4", RECEIVER, 1, layout);
        there.check(RECEIVER, "1-4")
    };
    let good = descriptor(&[(KEYBOARD, None), FIRST_SETTINGS]);
    assert_eq!(check(&good), Ok(()));
    // `Usage Page, Usage, Collection, Report ID, Usage Page, 8 bits, once, Input, End`.
    let more = |(page, usage): (u16, u16), id: u8, inside: u8| {
        let (page, usage) = (page.to_le_bytes()[0], usage.to_le_bytes()[0]);
        let part = [
            0x05, page, 0x09, usage, 0xA1, 1, 0x85, id, 0x05, inside, 0x75, 8, 0x95, 1, 0x81, 0,
            0xC0,
        ];
        [&good[..], &part].concat()
    };
    for (what, inside) in [(KEYBOARD, 7), (MEDIA, 0x0C), ((1, 0x80), 1), ((1, 2), 9)] {
        assert_eq!(check(&more(what, 1, inside)), Ok(()), "{what:x?}");
        let shared = check(&more(what, 8, inside));
        assert_eq!(shared, Err(Refusal::NotListed), "{what:x?}");
    }
}

#[test]
fn a_descriptor_that_is_cut_off_or_changed_never_opens_more() {
    let good = descriptor(&[(KEYBOARD, None), (MEDIA, None), FIRST_SETTINGS]);
    let mouse = makers::mouse(RECEIVER).unwrap();
    let taken = |bytes: &[u8]| {
        descriptor::parse(bytes).is_some_and(|d| {
            let taken = is_the_listed_one(mouse, &d);
            assert!(!taken || d.collections.iter().any(|c| c.page == 0xFF02));
            taken
        })
    };
    assert!(taken(&good));
    for cut in 0..good.len() {
        assert!(!taken(&good[..cut]), "{cut}");
    }
    // Longer than the system takes.
    assert!(!taken(&good.repeat(200)));
    for at in 0..good.len() {
        for to in 0..=u8::MAX {
            let mut bytes = good.clone();
            bytes[at] = to;
            taken(&bytes);
        }
    }
}

proptest::proptest! {
    #[test]
    fn no_descriptor_makes_it_panic(bytes in proptest::collection::vec(proptest::num::u8::ANY, 0..5000)) {
        for ids in [RECEIVER, (0x3837, 0x4019), (0x2023, 0xF017), (0x3837, 0x1018)] {
            let mouse = makers::mouse(ids).unwrap();
            let taken = descriptor::parse(&bytes).is_some_and(|d| is_the_listed_one(mouse, &d));
            proptest::prop_assert!(!taken);
        }
    }
}

#[test]
fn the_other_interfaces_of_the_mouse_are_beside_it_and_two_that_look_alike_are_not_taken() {
    let shared = descriptor(&[(KEYBOARD, None), FIRST_SETTINGS]);
    let keys = descriptor(&[(KEYBOARD, None)]);
    let whole = Pretend::new()
        .plug(0, "1-4", RECEIVER, 0, &keys)
        .plug(1, "1-4", RECEIVER, 1, &shared);
    let hello = Hello::new(RECEIVER, "1-4").unwrap();
    assert_eq!(whole.door().find(&hello), Ok("hidraw1".to_owned()));
    let twice = whole.plug(2, "1-4", RECEIVER, 1, &shared);
    assert_eq!(twice.door().find(&hello), Err(Refusal::NotListed));
}

#[test]
fn a_file_or_link_in_the_place_of_the_node_is_not_used() {
    let shared = descriptor(&[(KEYBOARD, None), FIRST_SETTINGS]);
    let there = Pretend::new().plug(0, "1-4", RECEIVER, 1, &shared);
    let hello = Hello::new(RECEIVER, "1-4").unwrap();
    let open = |there: &Pretend| there.door().open(&hello).err();
    assert_eq!(open(&there), Some(Refusal::NotListed));
    let node = there.0.path().join("hidraw0");
    assert_eq!(fs::read_to_string(&node).unwrap(), "a plain file");
    fs::remove_file(&node).unwrap();
    // A device, but not the one that sysfs describes.
    symlink("/dev/null", &node).unwrap();
    assert_eq!(open(&there), Some(Refusal::Failed));
    fs::remove_file(&node).unwrap();
    assert_eq!(open(&there), Some(Refusal::Unplugged));
}
