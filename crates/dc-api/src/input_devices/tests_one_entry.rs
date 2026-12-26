//! One device, one entry: a device of ours and the system's entry of its battery are joined by where the kernel has
//! it, whatever the system calls it. The reports are synthetic, as in `tests.rs`; the serial numbers are made up.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions: a wrong recording must stop the test"
)]

use std::fmt::Write as _;

use dc_core::{LinkState, Part, PartReading, Timestamp};
use dc_transport::input::RecordedInput;

use super::tests::{devices, empty_from, only, refused, settle, system};
use super::*;
use crate::peripherals::{Kind, Source, peripheral_id};

const MOUSE: u8 = 3;
const KEYBOARD: u8 = 0;

/// A device in `slot` that says its name and kind; nothing is asked of its battery.
fn device_in(slot: u8, name: &str, kind: u8) -> String {
    let mark = 0x50_u8.wrapping_add(slot);
    let mut all = format!(
        "out 10 {slot:02x} 00 1c 00 00 {mark:02x}\nin 11 {slot:02x} 00 1c 04 05 {mark:02x} 00*13\n\
         out 10 {slot:02x} 00 0c 00 05 00\nin 11 {slot:02x} 00 0c 03 00*15\n\
         out 10 {slot:02x} 03 0c 00 00 00\nin 11 {slot:02x} 03 0c {:02x} 00*15\n",
        name.len()
    );
    for (at, part) in (0_u8..).step_by(16).zip(name.as_bytes().chunks(16)) {
        let mut part = part.to_vec();
        part.resize(16, 0);
        let part: Vec<String> = part.iter().map(|b| format!("{b:02x}")).collect();
        let ask = format!("out 10 {slot:02x} 03 1c {at:02x} 00 00\n");
        all.push_str(&ask);
        let _ = writeln!(all, "in 11 {slot:02x} 03 1c {}", part.join(" "));
    }
    let ask = format!("out 10 {slot:02x} 03 2c 00 00 00\n");
    all.push_str(&ask);
    let _ = writeln!(all, "in 11 {slot:02x} 03 2c {kind:02x} 00*15");
    all
}

/// The entry the system has for the battery of the device with this serial number.
fn entry(serial: &str, name: &str, kind: Kind, percent: u8) -> Peripheral {
    let key = format!("serial {serial}");
    Peripheral {
        presence: crate::peripherals::Presence::Told,
        id: peripheral_id(&[7; 32], Source::System, key.as_bytes()),
        ..system(0, name, kind, Some(percent))
    }
}

fn percent_of(p: &Peripheral) -> Option<u8> {
    match p.batteries.first()?.reading.value()?.charge {
        crate::peripherals::Charge::Percent(p) => Some(p.get()),
        crate::peripherals::Charge::Level(_) => None,
    }
}

fn shown(list: &[Peripheral]) -> Vec<(Option<&str>, Kind, Option<u8>)> {
    list.iter()
        .map(|p| (p.name.as_deref(), p.kind, percent_of(p)))
        .collect()
}

/// A Lightspeed receiver that the kernel runs, once it was asked.
fn receiver(recording: &str) -> (RecordedInput, InputDevices) {
    let bus = RecordedInput::parse(&format!("device 046d c547\nsystem\n{recording}")).unwrap();
    let service = devices(&bus, true);
    settle(&service);
    (bus, service)
}

const LONG: &str = "G502 X LIGHTSPEED";
const FULL: &str = "Logitech G502 X LIGHTSPEED";
const SHORT: &str = "Logitech G502 X LS";

// What a user of 0.1.22 saw (2026-12-24): the kernel has another name for the mouse, and a keyboard beside it.
#[test]
fn a_mouse_the_system_calls_a_keyboard_by_another_name_is_one_mouse_with_its_battery() {
    let mouse = device_in(1, LONG, MOUSE);
    let (bus, service) = receiver(&format!(
        "behind 1 aa-01 hidpp_battery_0\n{mouse}{}",
        empty_from(2)
    ));
    assert!(bus.finished());
    let others = vec![entry("aa-01", SHORT, Kind::Keyboard, 74)];
    let list = beside(&service.snapshots(), others);
    assert_eq!(shown(&list), [(Some(FULL), Kind::Mouse, Some(74))]);
    assert_eq!(list[0].id, only(&service).peripheral.id);
}

#[test]
fn two_devices_of_one_receiver_each_have_their_own_battery() {
    // The kernel found the second slot first.
    let behind = "behind 2 aa-02 hidpp_battery_0\nbehind 1 aa-01 hidpp_battery_1\n";
    let (_, service) = receiver(&format!(
        "{behind}{}{}{}",
        device_in(1, LONG, MOUSE),
        device_in(2, "G915 KEYBOARD", KEYBOARD),
        empty_from(3)
    ));
    let others = vec![
        entry("aa-02", "Logitech G915", Kind::Keyboard, 20),
        entry("aa-01", SHORT, Kind::Keyboard, 74),
    ];
    assert_eq!(
        shown(&beside(&service.snapshots(), others)),
        [
            (Some(FULL), Kind::Mouse, Some(74)),
            (Some("Logitech G915 KEYBOARD"), Kind::Keyboard, Some(20)),
        ]
    );
}

#[test]
fn two_mice_of_one_model_are_told_apart_by_their_slot_and_without_it_not_at_all() {
    let mice = format!(
        "{}{}{}",
        device_in(1, LONG, MOUSE),
        device_in(2, LONG, MOUSE),
        empty_from(3)
    );
    let others = || {
        vec![
            entry("aa-01", FULL, Kind::Mouse, 74),
            entry("aa-02", FULL, Kind::Mouse, 20),
        ]
    };
    let behind = "behind 1 aa-01 hidpp_battery_0\nbehind 2 aa-02 hidpp_battery_1\n";
    let (_, service) = receiver(&format!("{behind}{mice}"));
    let snapshots = service.snapshots();
    let list = beside(&snapshots, others());
    assert_eq!(list.len(), 2);
    for (slot, percent) in [(1, 74), (2, 20)] {
        let ours = snapshots.iter().find(|s| s.slot == slot).unwrap();
        let shown = list.iter().find(|p| p.id == ours.peripheral.id).unwrap();
        assert_eq!(percent_of(shown), Some(percent));
    }
    let (_, service) = receiver(&mice);
    assert_eq!(beside(&service.snapshots(), others()).len(), 4);
}

#[test]
fn without_a_slot_another_name_is_another_device() {
    let mouse = device_in(1, LONG, MOUSE);
    let (_, service) = receiver(&format!("{mouse}{}", empty_from(2)));
    let others = vec![entry("aa-01", SHORT, Kind::Keyboard, 74)];
    assert_eq!(beside(&service.snapshots(), others).len(), 2);
}

// The kernel's entry of this slot is known and is not in the list: one of the same name is another device, such as
// one on Bluetooth.
#[test]
fn an_entry_of_the_same_name_that_is_not_of_this_slot_stays() {
    for behind in ["behind 1 aa-01 hidpp_battery_0", "behind 1 aa-01"] {
        let mouse = device_in(1, LONG, MOUSE);
        let (_, service) = receiver(&format!("{behind}\n{mouse}{}", empty_from(2)));
        let others = vec![entry("bb-09", FULL, Kind::Mouse, 40)];
        let list = beside(&service.snapshots(), others);
        assert_eq!(list.len(), 2, "{behind}");
        let ours = only(&service).peripheral.id;
        assert!(list.iter().all(|p| p.has_current_value() == (p.id != ours)));
    }
}

#[test]
fn one_that_sleeps_is_one_entry_without_a_current_level() {
    let mouse = device_in(1, LONG, MOUSE);
    let asleep = format!("{}{}", refused(1, 9), empty_from(2));
    let (_, service) = receiver(&format!(
        "behind 1 aa-01 hidpp_battery_0\n{mouse}{}{asleep}",
        empty_from(2)
    ));
    let now = entry("aa-01", SHORT, Kind::Keyboard, 74);
    // The system noticed first: its last level is old, and so is what is shown.
    let gone = now.clone().gone(Timestamp::from_millis(5));
    let list = beside(&service.snapshots(), vec![gone.clone()]);
    assert_eq!(shown(&list), [(Some(FULL), Kind::Mouse, Some(74))]);
    assert!(!list[0].has_current_value());
    // Now the device itself was asked.
    service.refresh();
    settle(&service);
    assert_eq!(only(&service).state, InputState::Off);
    for system in [now, gone] {
        let list = beside(&service.snapshots(), vec![system]);
        assert_eq!(shown(&list), [(Some(FULL), Kind::Mouse, None)]);
    }
}

#[test]
fn a_receiver_that_was_pulled_out_hides_no_battery_that_is_read_elsewhere() {
    let mouse = device_in(1, LONG, MOUSE);
    let (bus, service) = receiver(&format!(
        "behind 1 aa-01 hidpp_battery_0\n{mouse}{}",
        empty_from(2)
    ));
    bus.unplug(0);
    service.refresh();
    settle(&service);
    let now = entry("aa-01", SHORT, Kind::Mouse, 74);
    let gone = now.clone().gone(Timestamp::from_millis(5));
    assert_eq!(beside(&service.snapshots(), vec![gone]).len(), 1);
    // Now at a receiver that is not asked here, for example.
    let list = beside(&service.snapshots(), vec![now]);
    assert_eq!(list.len(), 2);
    assert!(list.iter().any(Peripheral::has_current_value));
}

#[test]
fn another_device_paired_to_the_slot_is_asked_at_once_and_takes_no_old_name() {
    let mouse = device_in(1, LONG, MOUSE);
    let (bus, service) = receiver(&format!(
        "behind 1 aa-01 hidpp_battery_0\n{mouse}{}{}{}",
        empty_from(2),
        refused(1, 9),
        empty_from(2)
    ));
    assert_eq!(service.snapshots().len(), 1);
    // The same one with a new number of the entry is not asked again.
    assert!(bus.put_behind(0, "1 aa-01 hidpp_battery_1"));
    service.open_devices(true);
    settle(&service);
    assert!(!bus.finished());
    assert_eq!(service.snapshots().len(), 1);
    assert!(bus.put_behind(0, "1 aa-02 hidpp_battery_2"));
    service.open_devices(true);
    settle(&service);
    assert!(bus.finished());
    // It sleeps and has not said its name.
    assert_eq!(service.snapshots(), []);
}

#[test]
fn an_entry_two_devices_would_have_is_of_neither() {
    let behind = "behind 1 aa-01 hidpp_battery_0\nbehind 2 aa-01 hidpp_battery_0\n";
    let (_, service) = receiver(&format!(
        "{behind}{}{}{}",
        device_in(1, LONG, MOUSE),
        device_in(2, LONG, MOUSE),
        empty_from(3)
    ));
    let others = vec![entry("aa-01", SHORT, Kind::Keyboard, 74)];
    assert_eq!(beside(&service.snapshots(), others).len(), 3);
}

// On its cable the mouse is shown by that, and the receiver's entry of it is not a second mouse.
#[test]
fn the_receivers_battery_entry_goes_with_the_receivers_mouse_when_the_cable_is_in() {
    let mouse = device_in(1, LONG, MOUSE);
    let (_, service) = receiver(&format!(
        "behind 1 aa-01 hidpp_battery_0\n{mouse}{}{}{}",
        empty_from(2),
        refused(1, 9),
        empty_from(2)
    ));
    service.refresh();
    settle(&service);
    let away = only(&service);
    let mut cable = away.clone();
    cable.peripheral.id = DeviceId::from_bytes([9; 16]);
    cable.peripheral.link = LinkState::Connected {
        since: Timestamp::from_millis(1),
    };
    (cable.by_cable, cable.state) = (true, InputState::On);
    cable.system_entries = Some(vec![crate::headsets::SystemEntryIds(vec![
        DeviceId::from_bytes([8; 16]),
    ])]);
    let others = vec![
        entry("aa-01", SHORT, Kind::Keyboard, 74).gone(Timestamp::from_millis(5)),
        system(8, "G502 X", Kind::Keyboard, Some(75)),
    ];
    let list = beside(&[away, cable.clone()], others);
    assert_eq!(shown(&list), [(Some(FULL), Kind::Mouse, Some(75))]);
    assert_eq!(list[0].id, cable.peripheral.id);
}

// The kernel's driver can take a receiver over after it was first asked.
#[test]
fn a_battery_the_system_begins_to_read_is_the_systems_from_then_on() {
    let with_battery = "out 10 01 00 0c 10 00 00\nin 11 01 00 0c 08 00*15\n\
                        out 10 01 08 0c 00 00 00\nin 11 01 08 0c 46 32 00 00*13\n";
    let mouse = device_in(1, LONG, MOUSE);
    let empty = empty_from(2);
    let bus = RecordedInput::parse(&format!(
        "device 046d c547\n{mouse}{with_battery}{empty}{mouse}{empty}"
    ))
    .unwrap();
    let service = devices(&bus, true);
    settle(&service);
    assert!(only(&service).only_ours);
    bus.system_reads(0);
    assert!(bus.put_behind(0, "1 aa-01 hidpp_battery_0"));
    service.refresh();
    settle(&service);
    assert!(bus.finished());
    let others = vec![entry("aa-01", SHORT, Kind::Keyboard, 74)];
    assert_eq!(
        shown(&beside(&service.snapshots(), others)),
        [(Some(FULL), Kind::Mouse, Some(74))]
    );
}

#[test]
fn beside_the_app_a_receiver_the_system_reads_is_left_to_its_entries() {
    let recording = "device 046d c547\nsystem\nbehind 1 aa-01 hidpp_battery_0\n";
    let bus = RecordedInput::parse(recording).unwrap();
    let service = devices(&bus, false);
    settle(&service);
    let list = beside(
        &service.snapshots(),
        vec![entry("aa-01", SHORT, Kind::Mouse, 74)],
    );
    assert_eq!(shown(&list), [(Some(SHORT), Kind::Mouse, Some(74))]);
}

#[test]
fn a_list_of_devices_gets_the_batteries_the_system_reads() {
    let mouse = device_in(1, LONG, MOUSE);
    let (_, service) = receiver(&format!(
        "behind 1 aa-01 hidpp_battery_0\n{mouse}{}",
        empty_from(2)
    ));
    let others = vec![entry("aa-01", SHORT, Kind::Keyboard, 74)];
    let list = with_system_batteries(&service.snapshots(), &others);
    assert_eq!(percent_of(&list[0].peripheral), Some(74));
    // Without the system's list the reason stays.
    let list = with_system_batteries(&service.snapshots(), &[]);
    assert_eq!(
        list[0].peripheral.batteries,
        [PartReading {
            part: Part::Single,
            reading: Reading::Unsupported {
                reason: SYSTEM_BATTERY.to_owned()
            },
        }]
    );
}

/// [`device_in`] for a device on Bluetooth: long reports, and no receiver. It has a battery at 60%.
fn on_bluetooth(name: &str, kind: u8) -> String {
    let long = |line: &str| match line.strip_prefix("out 10 ") {
        Some(rest) => format!("out 11 {rest} 00*13"),
        None => line.to_owned(),
    };
    let named: Vec<String> = device_in(0xFF, name, kind).lines().map(long).collect();
    // The index of its battery, then level, next level and status.
    format!(
        "{}\nout 11 ff 00 0c 10 00 00 00*13\nin 11 ff 00 0c 08 00*15\n\
         out 11 ff 08 0c 00*16\nin 11 ff 08 0c 3c 32 00 00*13\n",
        named.join("\n")
    )
}

/// The entry the system has for the battery of the device at this address. It writes the address in capitals.
fn entry_at(address: &str, name: &str, percent: u8) -> Peripheral {
    let identity = dc_desktop::power::Identity::new(&address.to_uppercase(), "");
    Peripheral {
        presence: crate::peripherals::Presence::Told,
        id: peripheral_id(&[7; 32], Source::System, identity.key()),
        ..system(0, name, Kind::Mouse, Some(percent))
    }
}

const MASTER: &str = "MX Master 3S";
const MASTER_FULL: &str = "Logitech MX Master 3S";

#[test]
fn a_mouse_on_bluetooth_is_one_entry_beside_the_systems() {
    let mouse = on_bluetooth(MASTER, MOUSE);
    // The system has another name and a level of its own for it, by its address.
    let recording = format!("device 046d b034\nbehind 0 02:00:00:00:00:0a hid-battery\n{mouse}");
    let bus = RecordedInput::parse(&recording).unwrap();
    let service = devices(&bus, true);
    settle(&service);
    assert!(bus.finished());
    let ours = only(&service);
    assert!(ours.by_bluetooth && !ours.by_cable);
    let others = vec![entry_at("02:00:00:00:00:0a", "MX Master", 55)];
    let list = beside(&service.snapshots(), others);
    assert_eq!(shown(&list), [(Some(MASTER_FULL), Kind::Mouse, Some(60))]);
    // Another mouse of the system stays.
    let other = vec![entry_at("02:00:00:00:00:0b", MASTER_FULL, 55)];
    assert_eq!(beside(&service.snapshots(), other).len(), 2);
}

/// A mouse of this name in `state`, by Bluetooth or by its receiver.
fn known(id: u8, by_bluetooth: bool, state: InputState) -> InputSnapshot {
    let bus = RecordedInput::parse(&format!(
        "device 046d b034\n{}",
        on_bluetooth(MASTER, MOUSE)
    ));
    let service = devices(&bus.unwrap(), true);
    settle(&service);
    let mut one = only(&service);
    one.peripheral.id = DeviceId::from_bytes([id; 16]);
    (one.by_bluetooth, one.state) = (by_bluetooth, state);
    one
}

#[test]
fn a_mouse_that_left_its_receiver_for_bluetooth_is_listed_once() {
    let by_receiver = known(1, false, InputState::Off);
    let by_bluetooth = known(2, true, InputState::On);
    let listed = |all: &[InputSnapshot]| -> Vec<DeviceId> {
        once_each(all).iter().map(|s| s.peripheral.id).collect()
    };
    let (receiver, bluetooth) = (by_receiver.peripheral.id, by_bluetooth.peripheral.id);
    assert_eq!(
        listed(&[by_receiver.clone(), by_bluetooth.clone()]),
        [bluetooth]
    );
    // Back at its receiver, the entry by Bluetooth goes.
    let back = known(1, false, InputState::On);
    let gone = known(2, true, InputState::Unplugged);
    assert_eq!(listed(&[back.clone(), gone]), [receiver]);
    // Two that are both on are two mice, and a second one at the receiver that is off stays.
    assert_eq!(listed(&[back, by_bluetooth.clone()]).len(), 2);
    let second = known(3, false, InputState::Off);
    assert_eq!(listed(&[by_receiver, second, by_bluetooth]).len(), 2);
}

#[test]
fn the_receiver_is_asked_at_once_when_a_mouse_connects_by_bluetooth() {
    let there = format!("{}{}", device_in(1, MASTER, MOUSE), empty_from(2));
    // Now the receiver says that the mouse is away.
    let away = "out 10 01 00 1c 00 00 51\nin 10 01 8f 00 1c 09 00\n";
    let recording = format!(
        "device 046d c548\nsystem\n{there}{away}{}device 046d b034\n{}",
        empty_from(2),
        on_bluetooth(MASTER, MOUSE)
    );
    let bus = RecordedInput::parse(&recording).unwrap();
    bus.unplug(1);
    let service = devices(&bus, true);
    settle(&service);
    assert_eq!(service.snapshots().len(), 1);
    bus.plug(1);
    for _ in 0..200 {
        std::thread::sleep(Duration::from_millis(50));
        if bus.finished() {
            break;
        }
    }
    settle(&service);
    let shown = once_each(&service.snapshots());
    let [one] = &shown[..] else {
        panic!("{shown:?}");
    };
    assert!(one.by_bluetooth && one.state == InputState::On);
}

// Linux from 6.15 on reads the battery of some VXE and VGN mice (`hid-kysona`), and we do not open them there.
#[test]
fn a_mouse_that_is_left_alone_is_one_entry_with_the_battery_the_kernel_reads() {
    let recording = "device 3554 f58a\ndenied\nbehind 0 aa-01 kysona-0003:3554:F58A.0001-battery\n";
    let bus = RecordedInput::parse(recording).unwrap();
    let service = devices(&bus, true);
    settle(&service);
    assert_eq!(only(&service).state, InputState::NoAccess);
    let name = "Compx VXE NordicMouse 1K Dongle";
    let others = vec![entry("aa-01", name, Kind::Mouse, 80)];
    let list = beside(&service.snapshots(), others);
    assert_eq!(shown(&list), [(Some(name), Kind::Mouse, Some(80))]);
    // Without that driver it is there too, and says why it has no level.
    let alone = beside(&service.snapshots(), Vec::new());
    assert_eq!(alone.len(), 1);
    assert_eq!(percent_of(&alone[0]), None);
}
