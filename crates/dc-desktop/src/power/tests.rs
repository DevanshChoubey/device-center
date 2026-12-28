#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test helpers outside #[test] functions: a wrong recording or script must stop the test"
)]

use std::collections::HashMap;
use std::path::Path;

use dc_core::peripheral::{Charge, Level};
use dc_core::{Freshness, Percent, ReadError};
use zbus::{OwnedVariant, Variant};

use super::upower::{Device, percent, supplies, with_kinds};
use super::*;

/// The moment the recording was made, in milliseconds.
const READ: i64 = 1_797_900_000_000;

fn ms(ms: i64) -> Timestamp {
    Timestamp::from_millis(ms)
}

/// The devices `UPower` listed; how they were recorded is in the file.
fn recorded() -> Vec<Device> {
    let text = include_str!("../../tests/fixtures/upower_1_90_3_simulated.json");
    let file: serde_json::Value = serde_json::from_str(text).unwrap();
    file["devices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            let properties: HashMap<String, OwnedVariant> = d
                .as_object()
                .unwrap()
                .iter()
                .map(|(name, v)| {
                    // The D-Bus types of org.freedesktop.UPower.Device.xml: UpdateTime is `t`,
                    // the other whole numbers are `u`, Percentage is `d`.
                    let value = match v {
                        serde_json::Value::Bool(b) => Variant::from(*b),
                        serde_json::Value::String(s) => Variant::from(s.clone()),
                        serde_json::Value::Number(n) if name == "UpdateTime" => {
                            Variant::from(n.as_u64().unwrap())
                        }
                        serde_json::Value::Number(n) if name == "Percentage" => {
                            Variant::from(n.as_f64().unwrap())
                        }
                        serde_json::Value::Number(n) => {
                            Variant::from(u32::try_from(n.as_u64().unwrap()).unwrap())
                        }
                        serde_json::Value::Null
                        | serde_json::Value::Array(_)
                        | serde_json::Value::Object(_) => panic!("{name}: {v}"),
                    };
                    (name.clone(), OwnedVariant::try_from(value).unwrap())
                })
                .collect();
            Device::of(&properties)
        })
        .collect()
}

fn value(charge: Charge, charging: Option<bool>) -> Reading<PeripheralBattery> {
    Reading::Value {
        value: PeripheralBattery { charge, charging },
        freshness: Freshness::Snapshot { read_at: ms(READ) },
    }
}

fn pct(n: u8) -> Charge {
    Charge::Percent(Percent::new(n).unwrap())
}

const NOT_REPORTED: Reading<PeripheralBattery> = Reading::Error(ReadError::NotReported);

fn by_name<'a>(supplies: &'a [Supply], name: &str) -> &'a Supply {
    supplies
        .iter()
        .find(|s| s.name.as_deref() == Some(name))
        .unwrap()
}

// observed (tests/fixtures/upower_1_90_3_simulated.json); the expected values are what the
// simulated devices were given: the keyboard "Low", the spare one "Unknown" (UPower makes them 10%
// and 50%), the quiet controller 0 with an unknown status, the absent mouse no battery.
#[test]
fn what_upower_lists_is_read_as_the_devices_are() {
    let found = supplies(recorded(), ms(READ + 1_000));
    let read: Vec<_> = [
        "Desk Mouse",
        "Desk Keyboard",
        "Spare Keyboard",
        "Sofa Controller",
        "Quiet Controller",
        "Absent Mouse",
        "Shelf Speaker",
        "Studio Buds",
    ]
    .map(|n| (by_name(&found, n).kind, by_name(&found, n).battery.clone()))
    .into();
    assert_eq!(
        read,
        [
            (Kind::Mouse, value(pct(62), Some(false))),
            (
                Kind::Keyboard,
                value(Charge::Level(Level::Low), Some(false))
            ),
            (Kind::Keyboard, NOT_REPORTED),
            (Kind::GameController, value(pct(35), Some(true))),
            (Kind::GameController, NOT_REPORTED),
            (Kind::Mouse, NOT_REPORTED),
            (Kind::Speaker, value(pct(55), None)),
            (Kind::Headset, value(pct(80), None)),
        ]
    );
    // Nothing else: neither the mains supply nor the computer's own battery.
    assert_eq!(found.len(), 8);
    assert_eq!(
        by_name(&found, "Studio Buds").identity.address(),
        Some([2, 0, 0, 0, 0, 1])
    );
    assert_eq!(by_name(&found, "Desk Mouse").identity.address(), None);
}

fn mouse() -> Device {
    Device {
        native_path: "hidpp_battery_3".to_owned(),
        model: "Desk Mouse".to_owned(),
        serial: "aa-01".to_owned(),
        kind: 5,
        power_supply: false,
        present: true,
        percentage: Percent::new(62),
        state: 2,
        level: 1,
        update_time: u64::try_from(READ / 1000).unwrap(),
        made_from_flags: false,
    }
}

fn read(d: Device, now: i64) -> Reading<PeripheralBattery> {
    supplies(vec![d], ms(now)).remove(0).battery
}

// derived-doc: org.freedesktop.UPower.Device.xml, "Type" and "PowerSupply" (UPower v1.91.6, read
// 2026-12-22).
#[test]
fn what_powers_the_computer_is_never_listed() {
    let excluded = [(2, true), (3, true), (3, false), (1, false), (4, false)];
    for (kind, power_supply) in excluded {
        let d = Device {
            kind,
            power_supply,
            ..mouse()
        };
        assert_eq!(
            supplies(vec![d], ms(READ)).len(),
            0,
            "{kind} {power_supply}"
        );
    }
    // "Otherwise it will likely be the battery for a device of an unknown type."
    let d = Device { kind: 2, ..mouse() };
    assert_eq!(supplies(vec![d], ms(READ)).remove(0).kind, Kind::Other);
}

// derived-doc: org.freedesktop.UPower.Device.xml, "BatteryLevel" (UPower v1.91.6, read 2026-12-22).
#[test]
fn a_coarse_level_is_the_word_and_never_the_percentage_beside_it() {
    let words = [
        (3, Level::Low),
        (4, Level::Critical),
        (6, Level::Normal),
        (7, Level::High),
        (8, Level::Full),
    ];
    for (level, word) in words {
        let d = Device { level, ..mouse() };
        assert_eq!(read(d, READ), value(Charge::Level(word), Some(false)));
    }
    // Unknown, "discharging" (a UPS word) and a value of a later version.
    for level in [0, 2, 9] {
        assert_eq!(read(Device { level, ..mouse() }, READ), NOT_REPORTED);
    }
}

// Rule A1. derived-doc: "UpdateTime" is 0 when never read; the kernel's starting value has an
// unknown state (hid-playstation.c, v6.18).
#[test]
fn an_unknown_level_is_never_a_number() {
    let never = Device {
        update_time: 0,
        ..mouse()
    };
    assert_eq!(read(never, READ), Reading::Error(ReadError::NotReadYet));
    let starting = Device {
        state: 0,
        ..mouse()
    };
    assert_eq!(read(starting, READ), NOT_REPORTED);
    let missing = Device {
        percentage: None,
        ..mouse()
    };
    assert_eq!(read(missing, READ), NOT_REPORTED);
    // A fault: 0 while neither charged nor used.
    let fault = Device {
        percentage: Percent::new(0),
        state: 5,
        ..mouse()
    };
    assert_eq!(read(fault, READ), NOT_REPORTED);
    let empty = Device {
        percentage: Percent::new(0),
        ..mouse()
    };
    assert_eq!(read(empty, READ), value(pct(0), Some(false)));
}

#[test]
fn a_percentage_outside_0_to_100_is_none() {
    for wrong in [-1.0, 100.5, f64::NAN, f64::INFINITY] {
        assert_eq!(percent(wrong), None, "{wrong}");
    }
    assert_eq!(percent(97.7), Percent::new(98));
}

// UPower reads a kernel battery every 30 s and dates it only when that worked; one from the
// Bluetooth service is dated when it changes (sources in upower.rs).
#[test]
fn a_kernel_battery_upower_can_no_longer_read_is_stale() {
    let later = READ + 11 * 60 * 1000;
    assert_eq!(
        read(mouse(), later),
        Reading::Value {
            value: PeripheralBattery {
                charge: pct(62),
                charging: Some(false)
            },
            freshness: Freshness::Stale { since: ms(READ) },
        }
    );
    let bluetooth = Device {
        native_path: "/org/bluez/hci0/dev_02_00_00_00_00_01".to_owned(),
        serial: "02:00:00:00:00:01".to_owned(),
        state: 0,
        ..mouse()
    };
    assert_eq!(read(bluetooth, later), value(pct(62), None));
}

// derived-upstream: UPower v1.91.6 src/linux/integration-test.py, test_dup_bluetooth_mouse and
// test_several_batteries_one_device (the entries' names and shared serial number).
#[test]
fn a_device_listed_twice_is_one_and_two_batteries_stay_two() {
    let kernel = Device {
        native_path: "hid-02:00:00:00:00:09-battery".to_owned(),
        serial: String::new(),
        ..mouse()
    };
    let service = Device {
        native_path: "/org/bluez/hci0/dev_02_00_00_00_00_09".to_owned(),
        serial: "02:00:00:00:00:09".to_owned(),
        state: 0,
        ..mouse()
    };
    let one = supplies(vec![service, kernel], ms(READ));
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].battery, value(pct(62), Some(false)));

    let half = |n: u8| Device {
        native_path: format!("hid-07981C2CF14C4119-battery-{n}"),
        serial: "07981C2CF14C4119".to_owned(),
        ..mouse()
    };
    let two = supplies(vec![half(5), half(6)], ms(READ));
    assert_eq!(two.len(), 2);
    assert_ne!(two[0].identity, two[1].identity);
    // The same identity when only one half is there.
    assert_eq!(
        supplies(vec![half(6)], ms(READ))[0].identity,
        two[1].identity
    );
    // Two devices whose maker gave them one serial number.
    let same = |path: &str| Device {
        native_path: path.to_owned(),
        ..mouse()
    };
    let two = supplies(vec![same("a"), same("b")], ms(READ));
    assert_ne!(two[0].identity, two[1].identity);
}

#[test]
fn an_identity_finds_the_address_and_prints_nothing() {
    let address = Some([2, 0, 0, 0, 0, 0xab]);
    for (serial, entry) in [
        ("02:00:00:00:00:AB", "x"),
        ("", "ps-controller-battery-02:00:00:00:00:ab"),
        ("", "hid-02:00:00:00:00:ab-battery"),
        ("", "dev_02_00_00_00_00_AB"),
    ] {
        let identity = Identity::new(serial, entry);
        assert_eq!(identity.address(), address, "{serial} {entry}");
        assert_eq!(identity, Identity::new("02:00:00:00:00:ab", "dev"));
        assert_eq!(format!("{identity:?}"), "Identity");
    }
    for no in ["", "123456", "102:00:00:00:00:00:01", "é2:00:00:00:00:01"] {
        assert_eq!(Identity::new(no, "BAT0").address(), None, "{no}");
    }
}

/// A made-up `/sys/class/power_supply`: a file for each `(path, text)`.
fn kernel(files: &[(&str, &str)]) -> (tempfile::TempDir, Linux<Missing, sysfs::Kernel>) {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, format!("{text}\n")).unwrap();
    }
    let linux = linux(dir.path());
    (dir, linux)
}

fn linux(dir: &Path) -> Linux<Missing, sysfs::Kernel> {
    Linux {
        service: Missing(DesktopError::NoService),
        kernel: sysfs::Kernel::new(dir.to_owned()),
        via: Via::Service,
    }
}

/// A battery service that answers with an error.
struct Missing(DesktopError);

impl Supplies for Missing {
    fn read(&mut self, _now: Timestamp) -> Result<Listed, DesktopError> {
        Err(self.0.clone())
    }
    fn watch(&mut self, _changed: Changed) {}
    fn look_again(&self) -> Duration {
        Duration::from_secs(1)
    }
}

// derived-doc: Documentation/ABI/testing/sysfs-class-power (Linux v6.18, read 2026-12-22) for the
// files and words; the layout beside the battery as in UPower v1.91.6
// src/linux/integration-test.py, test_hidpp_mouse.
const KERNEL: &[(&str, &str)] = &[
    ("AC/type", "Mains"),
    ("AC/online", "1"),
    ("BAT0/type", "Battery"),
    ("BAT0/capacity", "80"),
    ("BAT0/status", "Discharging"),
    ("BAT1/type", "Battery"),
    ("BAT1/scope", "System"),
    ("BAT1/capacity", "80"),
    ("ups/type", "UPS"),
    ("ups/scope", "Device"),
    ("ups/capacity", "90"),
    ("hidpp_battery_3/type", "Battery"),
    ("hidpp_battery_3/scope", "Device"),
    ("hidpp_battery_3/online", "1"),
    ("hidpp_battery_3/status", "Discharging"),
    ("hidpp_battery_3/capacity", "62"),
    ("hidpp_battery_3/model_name", "Desk Mouse"),
    ("hidpp_battery_3/serial_number", "aa-01"),
    ("hidpp_battery_3/manufacturer", "Logitech"),
    ("hidpp_battery_3/device/input/input22/mouse3/dev", "13:35"),
    ("hidpp_battery_3/device/input/input22/capabilities/led", "0"),
    ("hidpp_battery_4/type", "Battery"),
    ("hidpp_battery_4/scope", "Device"),
    ("hidpp_battery_4/status", "Discharging"),
    ("hidpp_battery_4/capacity", "0"),
    ("hidpp_battery_4/capacity_level", "Low"),
    ("hidpp_battery_4/model_name", "Desk Keyboard"),
    (
        "hidpp_battery_4/device/input/input23/capabilities/led",
        "1f",
    ),
    ("hidpp_battery_4/device/input/input23/mouse4/dev", "13:36"),
    ("hidpp_battery_5/type", "Battery"),
    ("hidpp_battery_5/scope", "Device"),
    ("hidpp_battery_5/status", "Discharging"),
    ("hidpp_battery_5/capacity_level", "Unknown"),
    ("hidpp_battery_5/model_name", "Spare Keyboard"),
    ("ps-controller-battery-02:00:00:00:00:31/type", "Battery"),
    ("ps-controller-battery-02:00:00:00:00:31/scope", "Device"),
    ("ps-controller-battery-02:00:00:00:00:31/status", "Charging"),
    ("ps-controller-battery-02:00:00:00:00:31/capacity", "35"),
    (
        "ps-controller-battery-02:00:00:00:00:31/device/input/input9/name",
        "Sofa Controller",
    ),
    (
        "ps-controller-battery-02:00:00:00:00:31/device/input/input9/js0/dev",
        "13:0",
    ),
    (
        "ps-controller-battery-02:00:00:00:00:31/device/input/input9/mouse0/dev",
        "13:32",
    ),
    ("ps-controller-battery-02:00:00:00:00:32/type", "Battery"),
    ("ps-controller-battery-02:00:00:00:00:32/scope", "Device"),
    ("ps-controller-battery-02:00:00:00:00:32/status", "Unknown"),
    ("ps-controller-battery-02:00:00:00:00:32/capacity", "100"),
    (
        "ps-controller-battery-02:00:00:00:00:32/model_name",
        "Quiet Controller",
    ),
];

#[test]
fn without_the_service_the_kernels_list_is_read() {
    let (_dir, mut linux) = kernel(KERNEL);
    let listed = linux.read(ms(READ)).unwrap();
    assert_eq!(listed.via, Via::Kernel);
    let found = listed.supplies;
    let read: Vec<_> = [
        "Desk Mouse",
        "Desk Keyboard",
        "Spare Keyboard",
        "Sofa Controller",
        "Quiet Controller",
    ]
    .map(|n| (by_name(&found, n).kind, by_name(&found, n).battery.clone()))
    .into();
    assert_eq!(
        read,
        [
            (Kind::Mouse, value(pct(62), Some(false))),
            (
                Kind::Keyboard,
                value(Charge::Level(Level::Low), Some(false))
            ),
            (Kind::Other, NOT_REPORTED),
            (Kind::GameController, value(pct(35), Some(true))),
            // hid-playstation.c: 100 is the "initial value until parse_report".
            (Kind::Other, NOT_REPORTED),
        ]
    );
    assert_eq!(found.len(), 5);
    assert_eq!(linux.look_again(), Duration::from_mins(2));
    // The same mouse, whoever lists it.
    assert_eq!(
        by_name(&found, "Desk Mouse").identity,
        supplies(vec![mouse()], ms(READ))[0].identity
    );
}

/// A battery of a device with a keyboard and maybe a pointer, below a receiver: `BATTERY` is a link, as in `/sys`.
#[cfg(unix)]
fn below_a_receiver(receiver: &str, product: &str, pointer: bool) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let above = format!("devices/0003:046D:{receiver}.0001");
    let hid = format!("{above}/0003:046D:{product}.0002");
    let id = |product: &str| format!("HID_ID=0003:0000046D:0000{product}\n");
    let mut files = vec![
        (format!("{above}/uevent"), id(receiver)),
        (format!("{hid}/uevent"), id(product)),
        (format!("{hid}/input/input22/capabilities/led"), "1f".into()),
    ];
    if pointer {
        let path = format!("{hid}/input/input22/capabilities/rel");
        files.push((path, "1943".into()));
    }
    for (file, text) in [
        ("type", "Battery"),
        ("scope", "Device"),
        ("online", "1"),
        ("status", "Discharging"),
        ("capacity", "74"),
        ("model_name", "Desk Mouse"),
        ("serial_number", "aa-01"),
    ] {
        files.push((format!("class/{BATTERY}/{file}"), text.into()));
    }
    for (path, text) in files {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let link = dir.path().join(format!("class/{BATTERY}/device"));
    std::os::unix::fs::symlink(dir.path().join(hid), link).unwrap();
    dir
}

const BATTERY: &str = "hidpp_battery_3";

/// A controller's battery in the kernel's list, on the bus and with the ids of `hid`.
fn controller(entry: &str, hid: &str) -> (tempfile::TempDir, Linux<Missing, sysfs::Kernel>) {
    let files = [
        ("type", "Battery"),
        ("scope", "Device"),
        ("online", "1"),
        ("status", "Discharging"),
        ("capacity", "52"),
        ("model_name", "Made-up Controller"),
        ("device/uevent", hid),
        ("device/input/input7/js0/dev", "13:0"),
    ]
    .map(|(file, text)| (format!("{entry}/{file}"), text));
    kernel(&files.each_ref().map(|(path, text)| (path.as_str(), *text)))
}

const XBOX: &str = "hid-02:00:00:00:00:0a-battery-4";

// derived-upstream: the sources at `dc_core::peripheral::is_battery_flags`. An Xbox One S controller with full batteries
// sends 87 (135 of 255: 52%), one with nearly empty batteries 84 (132: 51%).
#[test]
fn an_xbox_controllers_flags_are_not_a_percentage() {
    for product in ["02E0", "02FD", "0B05", "0B13", "0B20", "0B21", "0B22"] {
        let (dir, mut linux) = controller(XBOX, &format!("HID_ID=0005:0000045E:0000{product}"));
        let found = linux.read(ms(READ)).unwrap().supplies;
        assert_eq!(found[0].kind, Kind::GameController);
        assert_eq!(found[0].battery, NOT_REPORTED, "{product}");
        // The same entry as `UPower` gives it.
        let said = || Device {
            native_path: XBOX.to_owned(),
            serial: "02:00:00:00:00:0a".to_owned(),
            kind: 12,
            percentage: Percent::new(52),
            ..mouse()
        };
        let read = |list| supplies(with_kinds(list, dir.path()), ms(READ));
        assert_eq!(read(vec![said()])[0].battery, NOT_REPORTED, "{product}");
        // The Bluetooth service has read the real one: that counts, once.
        let service = Device {
            native_path: "/org/bluez/hci0/dev_02_00_00_00_00_0A".to_owned(),
            percentage: Percent::new(80),
            state: 0,
            ..said()
        };
        let both = read(vec![said(), service]);
        assert_eq!(both.len(), 1);
        assert_eq!(both[0].battery, value(pct(80), None));
    }
}

#[test]
fn other_controllers_and_drivers_keep_their_level() {
    for (entry, hid) in [
        // xpadneo reads the flags itself.
        ("xpadneo_battery_0", "HID_ID=0005:0000045E:000002FD"),
        // Another maker, another Microsoft device, and a cable.
        (XBOX, "HID_ID=0005:0000054C:000005C4"),
        (XBOX, "HID_ID=0005:0000045E:0000091B"),
        (XBOX, "HID_ID=0003:0000045E:000002FD"),
    ] {
        let (_dir, mut linux) = controller(entry, hid);
        let found = linux.read(ms(READ)).unwrap().supplies;
        assert_eq!(found[0].battery, value(pct(52), Some(false)), "{hid}");
    }
}

// derived-upstream: torvalds/linux 204d9a62, `drivers/hid/hid-logitech-dj.c`: every device of a Lightspeed receiver
// gets a keyboard with lights, and no keyboard but the two of `kbd_builtin_touchpad_ids` a pointer. On a Unifying
// one the device says what it has, so it cannot be told.
#[cfg(unix)]
#[test]
fn a_mouse_with_macro_keys_is_a_mouse_whoever_lists_it() {
    for (receiver, product, pointer, kind) in [
        ("C547", "4099", true, Kind::Mouse),
        ("C547", "407C", false, Kind::Keyboard),
        ("C547", "B30C", true, Kind::Keyboard),
        ("C52B", "4099", true, Kind::Keyboard),
    ] {
        let dir = below_a_receiver(receiver, product, pointer);
        let class = dir.path().join("class");
        let found = linux(&class).read(ms(READ)).unwrap().supplies;
        assert_eq!(found[0].kind, kind, "{receiver} {product}");
        // What `UPower` says of it (type 6: keyboard).
        let said = |entry: &str| Device {
            native_path: entry.to_owned(),
            kind: 6,
            ..mouse()
        };
        let fixed = |entry| supplies(with_kinds(vec![said(entry)], &class), ms(READ))[0].kind;
        assert_eq!(fixed(BATTERY), kind, "{receiver} {product}");
        assert_eq!(fixed("hidpp_battery_9"), Kind::Keyboard);
    }
}

// derived-upstream: UPower v1.91.6 src/linux/integration-test.py,
// test_hidpp_mouse_logitech_online_quirk.
#[test]
fn a_device_whose_link_is_down_is_not_listed_but_a_charging_logitech_mouse_is() {
    let listed = |online: &str, status: &str, maker: &str| {
        let (_dir, mut linux) = kernel(&[
            ("m/type", "Battery"),
            ("m/scope", "Device"),
            ("m/online", online),
            ("m/status", status),
            ("m/manufacturer", maker),
            ("m/capacity", "30"),
        ]);
        linux.read(ms(READ)).unwrap().supplies.len()
    };
    assert_eq!(listed("1", "Discharging", "Logitech"), 1);
    assert_eq!(listed("0", "Charging", "Logitech"), 1);
    assert_eq!(listed("0", "Unknown", "Logitech"), 0);
    assert_eq!(listed("0", "Discharging", "Other"), 0);
}

#[test]
fn no_service_and_no_kernel_list_is_no_service() {
    let dir = tempfile::tempdir().unwrap();
    let error = linux(&dir.path().join("none")).read(ms(READ));
    assert_eq!(error, Err(DesktopError::NoService));
}

// A service that is there and does not answer is not replaced by a shorter list.
#[test]
fn a_service_that_does_not_answer_is_an_error() {
    let (dir, _) = kernel(KERNEL);
    let refused = DesktopError::Refused("no answer".to_owned());
    let mut linux = Linux {
        service: Missing(refused.clone()),
        ..linux(dir.path())
    };
    assert_eq!(linux.read(ms(READ)), Err(refused));
}

#[test]
fn any_number_of_changes_is_one_and_a_lost_listener_is_noticed() {
    let (changed, arrived) = changes();
    assert!(changed.notify() && changed.notify());
    assert!(arrived.wait(Duration::ZERO));
    let other = changed.clone();
    drop(changed);
    assert!(arrived.wait(Duration::ZERO));
    drop(arrived);
    assert!(!other.notify());
}
