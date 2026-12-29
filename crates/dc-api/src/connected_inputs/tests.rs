//! Made-up devices, addresses and serial numbers.

use std::sync::atomic::AtomicUsize;
use std::time::Instant;

use dc_core::{Clock, Timestamp};
use dc_protocol::input::{self, Model, find, via};

use super::*;
use crate::input_devices::InputDevices;
#[cfg(feature = "desktop")]
use crate::peripherals::peripheral_id;

const KEY: [u8; 32] = [7; 32];

fn listed(name: &str, identity: &str, model: Option<&'static Model>) -> Listed {
    Listed {
        name: Some(name.to_owned()),
        kind: input::Kind::Mouse,
        way: Way::Usb,
        ids: (0x0001, 0x0002),
        identity: identity.as_bytes().to_vec(),
        receiver: None,
        slot: None,
        model,
        batteries: Vec::new(),
    }
}

fn waited(what: impl Fn() -> bool) {
    let start = Instant::now();
    while !what() {
        assert!(start.elapsed() < Duration::from_secs(20), "it never came");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The devices of a recording, once each was asked.
fn inputs(recording: &str) -> Vec<InputSnapshot> {
    let clock = Clock::fixed(Timestamp::from_millis(1000));
    let service = InputDevices::replay(recording, KEY, clock, Arc::new(|| {})).unwrap();
    let ticket = service.listed();
    waited(|| ticket.poll().is_some());
    service.snapshots()
}

fn joined(device: Listed, inputs: &[InputSnapshot], system: &[Peripheral]) -> ConnectedInput {
    Device::new(&KEY, device).joined(inputs, system)
}

#[test]
fn a_mouse_no_family_knows_is_listed_by_its_name() {
    let mouse = joined(listed("Desk Mouse", "a", None), &[], &[]);
    assert_eq!(mouse.name.as_deref(), Some("Desk Mouse"));
    assert_eq!(mouse.control.message(), Some(NOT_YET));
    assert_eq!(mouse.shown_as, []);
    assert!(!format!("{mouse:?}").contains("Desk"));
}

#[test]
#[cfg(not(windows))]
fn a_mouse_that_is_left_alone_says_its_own_reason() {
    let inputs = inputs("device 3837 4012\ndenied");
    let mouse = listed("A mouse", "recorded0", find(0x3837, 0x4012));
    let why = Control::NoAccess(crate::input_devices::KEYS_NOT_KNOWN);
    assert_eq!(joined(mouse, &inputs, &[]).control, why);
}

#[test]
fn one_of_ours_is_the_one_that_input_devices_has() {
    let model = find(0x1532, 0x00AB);
    let inputs = inputs("device 1532 00ab\ndenied");
    // The recording names its devices `recorded0` and so on.
    let mouse = joined(listed("Razer Mouse", "recorded0", model), &inputs, &[]);
    assert_eq!(mouse.control, Control::NoAccess(NO_ACCESS));
    assert_eq!(mouse.shown_as, [inputs[0].peripheral.id]);
    // Another of the same model.
    let other = joined(listed("Razer Mouse", "other", model), &inputs, &[]);
    assert_eq!((other.control, other.shown_as), (Control::Ours, Vec::new()));
}

#[test]
fn a_keyboard_that_may_speak_via_is_ours_only_once_it_answered() {
    let keyboard = || listed("Hobby Board", "recorded0", Some(&via::MODEL));
    assert_eq!(joined(keyboard(), &[], &[]).control, Control::NotYet);
    let denied = inputs("via feed 0001 Hobby Board\ndenied");
    let shown = joined(keyboard(), &denied, &[]);
    assert_eq!(shown.control.message(), Some(VIA_NO_ACCESS));
    let on = inputs("via feed 0001 Hobby Board\nout 00 01 00*31\nin 00 01 00 0c 00*29");
    assert_eq!(on[0].peripheral.name.as_deref(), Some("Hobby Board"));
    assert_eq!(joined(keyboard(), &on, &[]).control, Control::Ours);
    let wrong = "out 00 01 00*31\nin 00 ff 00*31\n";
    let other = inputs(&format!("via feed 0001 Hobby Board\n{wrong}"));
    assert_eq!(joined(keyboard(), &other, &[]).control, Control::NotYet);
}

// An ATK, EDGE or MADLIONS keyboard: the system does not say that it speaks VIA, because it does not.
#[test]
fn a_keyboard_that_only_looks_like_via_is_one_we_do_not_know() {
    let shown = joined(listed("MAD68", "recorded0", None), &[], &[]);
    assert_eq!(
        (&shown.control, shown.shown_as.len()),
        (&Control::NotYet, 0)
    );
    let recording = dc_transport::input::RecordedInput::parse("via 373b 105c MAD68\ndenied");
    assert_eq!(
        recording.unwrap_err().problem,
        "a keyboard that does not speak VIA"
    );
}

#[test]
fn a_device_behind_a_receiver_is_found_by_its_name() {
    let mut inputs = inputs("device 1532 00ab\ndenied");
    inputs[0].state = InputState::On;
    let behind = |name: &str| {
        let mut device = listed(name, "recorded0 place 1", find(0x1532, 0x00AB));
        device.way = Way::Receiver;
        device.receiver = Some(b"recorded0".to_vec());
        joined(device, &inputs, &[])
    };
    let mouse = behind("Basilisk V3 Pro");
    assert_eq!(mouse.control, Control::Ours);
    assert_eq!(mouse.shown_as, [inputs[0].peripheral.id]);
    let other = behind("Desk Mouse");
    assert_eq!(
        (other.control, other.shown_as),
        (Control::NotYet, Vec::new())
    );
}

// The system has its own name for it, and takes its macro keys for a keyboard.
#[test]
fn a_device_behind_a_receiver_is_found_by_its_slot_when_the_system_says_it() {
    let mut inputs = inputs("device 1532 00ab\ndenied");
    inputs[0].state = InputState::On;
    inputs[0].slot = 2;
    let behind = |name: &str, slot| {
        let mut device = listed(name, "recorded0 place", find(0x1532, 0x00AB));
        device.way = Way::Receiver;
        device.receiver = Some(b"recorded0".to_vec());
        device.kind = input::Kind::Keyboard;
        device.slot = Some(slot);
        joined(device, &inputs, &[])
    };
    let mouse = behind("Short Name", 2);
    assert_eq!(mouse.control, Control::Ours);
    assert_eq!(mouse.shown_as, [inputs[0].peripheral.id]);
    // The same name in another slot is another device.
    let other = behind("Razer Basilisk V3 Pro", 1);
    assert_eq!(other.shown_as, []);
}

#[test]
fn a_device_that_was_unplugged_stands_for_nothing() {
    let mut inputs = inputs("device 1532 00ab\ndenied");
    inputs[0].state = InputState::Unplugged;
    let mouse = joined(listed("x", "recorded0", None), &inputs, &[]);
    assert_eq!(mouse.shown_as, []);
}

#[cfg(feature = "desktop")]
#[test]
fn one_in_the_systems_list_of_batteries_is_shown_there() {
    use dc_transport::hid::SystemEntry;

    let address = "02:00:00:00:00:02";
    let entry = |id| Peripheral {
        presence: crate::peripherals::Presence::Told,
        id,
        name: Some("Another Name".to_owned()),
        kind: Kind::Mouse,
        source: Source::System,
        link: dc_core::LinkState::Connected {
            since: Timestamp::from_millis(1),
        },
        batteries: Vec::new(),
    };
    let known = dc_desktop::power::Identity::new(address, "dev_02_00_00_00_00_02");
    let id = peripheral_id(&KEY, Source::System, known.key());
    let mut device = listed("Desk Mouse", "a", None);
    device.batteries = vec![SystemEntry {
        name: String::new(),
        serials: vec![address.to_owned()],
    }];
    let system = [entry(peripheral_id(&KEY, Source::System, b"x")), entry(id)];
    let mouse = joined(device, &[], &system);
    assert_eq!((mouse.control, mouse.shown_as), (Control::NotYet, vec![id]));
}

#[test]
fn the_list_follows_the_system_and_is_empty_of_old_devices_when_it_fails() {
    let now = Arc::new(Mutex::new(Ok(vec![listed("Desk Mouse", "a", None)])));
    let repaints = Arc::new(AtomicUsize::new(0));
    let (read, count) = (Arc::clone(&now), Arc::clone(&repaints));
    let service = ConnectedInputs::on(
        move || read.lock().unwrap().clone(),
        KEY,
        Arc::new(move || {
            count.fetch_add(1, Ordering::Relaxed);
        }),
    )
    .unwrap();
    let list = || service.list(&[], &[]);
    waited(|| matches!(list(), InputList::Listed(all) if all.len() == 1));
    waited(|| repaints.load(Ordering::Relaxed) == 1);
    *now.lock().unwrap() = Ok(Vec::new());
    service.refresh();
    waited(|| list() == InputList::Listed(Vec::new()));
    *now.lock().unwrap() = Err(HidError::Os("made up".to_owned()));
    service.refresh();
    waited(|| matches!(list(), InputList::Failed(_)));
}

#[test]
fn a_maker_in_front_is_the_same_name() {
    let same = |a, b| one_name(Some(a), Some(b));
    assert!(same("Logitech MX Mouse", "MX mouse"));
    assert!(!same("MX Mouse", "MX Mouse Mini"));
    assert!(!same("", "MX Mouse"));
    assert!(!one_name(None, None));
}
