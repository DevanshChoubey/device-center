use dc_core::{Freshness, LinkState, Part, PartReading, Percent, ReadError, Timestamp};
use dc_transport::input::RecordedInput;

use super::*;
use crate::peripherals::{Charge, Kind, PeripheralBattery, Source};

/// The two questions of a Basilisk V3 Pro and their answers (layout: `dc_protocol::input::razer`; the
/// requests are derived-doc, whisperers26/BatteryInfo a79bf2d).
const LEVEL: &str = "out 00 1f 00 00 00 02 07 80 00*80 85 00\n";
const CHARGE: &str = "out 00 1f 00 00 00 02 07 84 00*80 81 00\n";
const AT_85: &str = "in 02 1f 00 00 00 02 07 80 00 d9 00*78 5c 00\n";
const CHARGING: &str = "in 02 1f 00 00 00 02 07 84 00 01 00*78 80 00\n";
const ASLEEP: &str = "in 04 1f 00 00 00 02 07 80 00*80 85 00\n";

pub(super) fn devices(bus: &RecordedInput, open: bool) -> InputDevices {
    let clock = Clock::fixed(Timestamp::from_millis(1000));
    InputDevices::on(Box::new(bus.clone()), [7; 32], clock, Arc::new(|| {}), open).unwrap()
}

/// Waits until everything ordered so far is done.
pub(super) fn settle(devices: &InputDevices) {
    let listed = devices.listed();
    let start = Instant::now();
    while listed.poll().is_none() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "the thread does not answer"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

pub(super) fn only(devices: &InputDevices) -> InputSnapshot {
    let mut all = devices.snapshots();
    assert_eq!(all.len(), 1);
    all.remove(0)
}

#[test]
fn a_mouse_has_its_level_and_is_stale_once_unplugged() {
    let bus = RecordedInput::parse(&format!(
        "device 1532 00ab\n{LEVEL}{AT_85}{CHARGE}{CHARGING}"
    ))
    .unwrap();
    let service = devices(&bus, true);
    settle(&service);
    assert!(bus.finished());
    let mouse = only(&service);
    assert_eq!(
        mouse.peripheral.name.as_deref(),
        Some("Razer Basilisk V3 Pro")
    );
    assert_eq!(
        (mouse.peripheral.kind, &mouse.state),
        (Kind::Mouse, &InputState::On)
    );
    assert!(mouse.peripheral.has_current_value());
    let value = mouse.battery().unwrap().value().unwrap();
    assert_eq!(value.charge, Charge::Percent(Percent::new(85).unwrap()));
    assert_eq!(value.charging, Some(true));
    bus.unplug(0);
    service.refresh();
    settle(&service);
    let mouse = only(&service);
    assert_eq!(mouse.state, InputState::Unplugged);
    assert!(!mouse.peripheral.has_current_value());
}

#[test]
fn a_mouse_that_sleeps_is_not_connected_and_never_zero() {
    let bus =
        RecordedInput::parse(&format!("device 1532 00ab\n{LEVEL}{ASLEEP}{LEVEL}{ASLEEP}")).unwrap();
    let service = devices(&bus, true);
    settle(&service);
    let mouse = only(&service);
    assert_eq!(mouse.state, InputState::Off);
    assert_eq!(
        mouse.battery(),
        Some(&Reading::Error(ReadError::NotConnected))
    );
}

#[test]
fn one_that_may_not_be_opened_says_so() {
    let bus = RecordedInput::parse("device 1532 00ab\ndenied").unwrap();
    let service = devices(&bus, true);
    settle(&service);
    assert_eq!(only(&service).state, InputState::NoAccess);
}

#[test]
fn beside_the_app_nothing_is_opened() {
    let bus = RecordedInput::parse(&format!("device 1532 00ab\n{LEVEL}{AT_85}")).unwrap();
    let service = devices(&bus, false);
    settle(&service);
    assert!(!bus.finished(), "nothing was sent");
    assert!(matches!(
        only(&service).battery(),
        Some(Reading::Unsupported { .. })
    ));
}

// It is plugged in: that the system refuses is not that it is gone, and the reason is what is shown.
#[test]
fn one_that_may_not_be_opened_is_plugged_in_and_says_why() {
    let bus = RecordedInput::parse("device 1532 00ab\ndenied").unwrap();
    let service = devices(&bus, true);
    settle(&service);
    let mouse = only(&service);
    assert!(matches!(mouse.peripheral.link, LinkState::Connected { .. }));
    assert_eq!(
        mouse.battery(),
        Some(&Reading::Unsupported {
            reason: NO_ACCESS.to_owned()
        })
    );
}

pub(super) fn system(n: u8, name: &str, kind: Kind, percent: Option<u8>) -> Peripheral {
    let reading = percent.map_or(Reading::Error(ReadError::NotReported), |p| Reading::Value {
        value: PeripheralBattery {
            charge: Charge::Percent(Percent::new(p).unwrap()),
            charging: None,
        },
        freshness: Freshness::Snapshot {
            read_at: Timestamp::from_millis(0),
        },
    });
    Peripheral {
        presence: crate::peripherals::Presence::Told,
        id: DeviceId::from_bytes([n; 16]),
        name: Some(name.to_owned()),
        kind,
        source: Source::System,
        link: LinkState::Connected {
            since: Timestamp::from_millis(0),
        },
        batteries: vec![PartReading {
            part: Part::Single,
            reading,
        }],
    }
}

fn seen(recording: &str, open: bool) -> Vec<InputSnapshot> {
    let bus = RecordedInput::parse(recording).unwrap();
    let service = devices(&bus, open);
    settle(&service);
    service.snapshots()
}

fn mouse_on() -> Vec<InputSnapshot> {
    seen(
        &format!("device 1532 00ab\n{LEVEL}{AT_85}{CHARGE}{CHARGING}"),
        true,
    )
}

fn mouse_asleep() -> Vec<InputSnapshot> {
    seen(
        &format!("device 1532 00ab\n{LEVEL}{ASLEEP}{LEVEL}{ASLEEP}"),
        true,
    )
}

fn sources(list: &[Peripheral]) -> Vec<Source> {
    list.iter().map(|p| p.source).collect()
}

#[test]
fn the_same_mouse_in_the_systems_list_is_shown_once() {
    // The kernel puts the maker before a USB name that has it already.
    for name in ["Razer Basilisk V3 Pro", "Razer Razer Basilisk V3 Pro"] {
        for kind in [Kind::Mouse, Kind::Other] {
            let list = beside(&mouse_on(), vec![system(1, name, kind, Some(40))]);
            assert_eq!(sources(&list), [Source::InputDevice], "{name}");
        }
    }
}

#[test]
fn what_is_not_certainly_the_same_stays() {
    let others = vec![
        system(1, "Razer Basilisk V3", Kind::Mouse, Some(40)),
        system(2, "Razer Basilisk V3 Pro", Kind::Keyboard, Some(40)),
    ];
    assert_eq!(beside(&mouse_on(), others).len(), 3);
    let two = vec![
        system(1, "Razer Basilisk V3 Pro", Kind::Mouse, Some(40)),
        system(2, "Razer Basilisk V3 Pro", Kind::Mouse, Some(50)),
    ];
    assert_eq!(beside(&mouse_on(), two).len(), 3);
    // Two of ours and one of the system's: which of the two it is cannot be told.
    let ours = seen("device 1532 00ab\ndenied\ndevice 1532 00aa\ndenied", true);
    let one = vec![system(1, "Razer Basilisk V3 Pro", Kind::Mouse, None)];
    assert_eq!(beside(&ours, one).len(), 3);
}

#[test]
fn a_sleeping_mouse_never_shows_the_systems_level() {
    let others = vec![system(1, "Razer Basilisk V3 Pro", Kind::Mouse, Some(40))];
    let list = beside(&mouse_asleep(), others);
    assert_eq!(sources(&list), [Source::InputDevice]);
    assert!(!list[0].has_current_value());
}

#[test]
fn the_systems_level_is_shown_when_ours_cannot_be_read() {
    let denied = seen("device 1532 00ab\ndenied", true);
    let passive = seen(&format!("device 1532 00ab\n{LEVEL}{AT_85}"), false);
    for ours in [denied, passive] {
        let entry = |percent| vec![system(1, "Razer Basilisk V3 Pro", Kind::Mouse, percent)];
        assert_eq!(sources(&beside(&ours, entry(Some(40)))), [Source::System]);
        // Without a level of its own the system says nothing more: ours says why.
        assert_eq!(sources(&beside(&ours, entry(None))), [Source::InputDevice]);
    }
}

#[test]
fn only_a_change_of_what_is_shown_counts() {
    assert!(shows_the_same(&mouse_on(), &mouse_on()));
    assert!(!shows_the_same(&mouse_on(), &mouse_asleep()));
    assert!(!shows_the_same(&mouse_on(), &[]));
}

#[test]
fn json_names_the_source_and_says_when_only_the_app_can_read() {
    let ours = seen(&format!("device 1532 00ab\n{LEVEL}{AT_85}"), false);
    let text = crate::json::batteries_without_app(&[], &beside(&ours, Vec::new()), None);
    assert!(text.contains(r#""source":"input-device""#), "{text}");
    assert!(text.contains(r#""error":"app-not-running""#), "{text}");
}

/// The status question of a `RongYuan` receiver, and answers with its keyboard away.
const STATUS: &str = "out f7 00*6 08 00*56\n";
const MOUSE_AT_50: &str = "in 00 00 32 01 00 01 03 00*57\n";
const NO_MOUSE: &str = "in 00 00 00 01 01 01 01 00*57\n";
const NOTHING: &str = "in 00*64\n";

fn mouse_of(devices: &InputDevices) -> InputSnapshot {
    let is_mouse = |s: &InputSnapshot| s.peripheral.kind == Kind::Mouse;
    devices.snapshots().into_iter().find(is_mouse).unwrap()
}

#[test]
fn a_device_its_receiver_no_longer_names_keeps_no_current_level() {
    let silent = format!("{STATUS}{NOTHING}").repeat(3);
    for (then, state) in [
        (format!("{STATUS}{NO_MOUSE}"), InputState::Off),
        (silent, InputState::NoAnswer),
    ] {
        let recording = format!("device 38ee 0002\n{STATUS}{MOUSE_AT_50}{then}");
        let bus = RecordedInput::parse(&recording).unwrap();
        let service = devices(&bus, true);
        settle(&service);
        assert!(mouse_of(&service).peripheral.has_current_value());
        service.refresh();
        settle(&service);
        assert!(bus.finished());
        let mouse = mouse_of(&service);
        assert_eq!(mouse.state, state);
        assert!(!mouse.peripheral.has_current_value());
    }
}

// A receiver that was not asked yet is listed once, under what it is. What it carries takes that place,
// whatever slot it has: a mouse receiver's mouse is its second. The last status byte says which it carries:
// 2 a mouse, 3 a keyboard too (`dc_protocol::input::rongyuan`).
#[test]
fn what_a_receiver_carries_takes_the_place_of_what_stood_for_it() {
    let only_a_mouse = "in 00 00 32 01 00 01 02 00*57\n";
    for (answer, kinds) in [
        (only_a_mouse, vec![Kind::Mouse]),
        (MOUSE_AT_50, vec![Kind::Keyboard, Kind::Mouse]),
    ] {
        let recording = format!("device 3151 402d\n{STATUS}{answer}");
        let bus = RecordedInput::parse(&recording).unwrap();
        let service = devices(&bus, false);
        settle(&service);
        assert_eq!(only(&service).peripheral.kind, Kind::Mouse);
        service.open_devices(true);
        settle(&service);
        assert!(bus.finished());
        let mut listed: Vec<Kind> = service.peripherals().iter().map(|p| p.kind).collect();
        listed.sort_by_key(|k| *k != Kind::Keyboard);
        assert_eq!(listed, kinds);
        assert!(mouse_of(&service).peripheral.has_current_value());
    }
}

#[test]
fn a_mouse_on_its_cable_and_its_receiver_is_listed_once() {
    // While it charges by cable, its receiver says that it is away.
    let cable = format!("device 1532 00aa\n{LEVEL}{AT_85}{CHARGE}{CHARGING}");
    let away = format!("device 1532 00ab\n{LEVEL}{ASLEEP}{LEVEL}{ASLEEP}");
    let bus = RecordedInput::parse(&format!("{cable}{away}")).unwrap();
    let service = devices(&bus, true);
    settle(&service);
    let one = |service: &InputDevices| {
        let mut all = beside(&service.snapshots(), Vec::new());
        assert_eq!(all.len(), 1, "{all:?}");
        all.remove(0)
    };
    assert!(one(&service).has_current_value());
    // The cable is pulled: the receiver's entry is the one that stays.
    bus.unplug(0);
    service.refresh();
    settle(&service);
    let receiver = service.snapshots().into_iter().find(|s| !s.by_cable);
    assert_eq!(one(&service).id, receiver.unwrap().peripheral.id);
}

#[test]
fn two_mice_of_one_model_are_both_listed() {
    let on = format!("device 1532 00ab\n{LEVEL}{AT_85}{CHARGE}{CHARGING}");
    let away = format!("device 1532 00ab\n{LEVEL}{ASLEEP}{LEVEL}{ASLEEP}");
    let bus = RecordedInput::parse(&format!("{on}{away}")).unwrap();
    let service = devices(&bus, true);
    settle(&service);
    assert_eq!(beside(&service.snapshots(), Vec::new()).len(), 2);
}

/// Another look at what is plugged in, which asks only the devices whose time has come.
fn look(service: &InputDevices) {
    service.open_devices(true);
    settle(service);
}

fn names(service: &InputDevices) -> Vec<String> {
    let list = beside(&service.snapshots(), Vec::new());
    list.into_iter().filter_map(|p| p.name).collect()
}

#[test]
fn plugging_in_the_cable_asks_the_receiver_again_at_once() {
    let receiver =
        format!("device 1532 00ab\n{LEVEL}{AT_85}{CHARGE}{CHARGING}{LEVEL}{ASLEEP}{LEVEL}{ASLEEP}");
    let cable = format!("device 1532 00aa\n{LEVEL}{AT_85}{CHARGE}{CHARGING}");
    let bus = RecordedInput::parse(&format!("{receiver}{cable}")).unwrap();
    bus.unplug(1);
    let service = devices(&bus, true);
    settle(&service);
    assert_eq!(names(&service).len(), 1);
    bus.plug(1);
    look(&service);
    assert_eq!(names(&service).len(), 1, "{:?}", service.snapshots());
}

#[test]
fn a_cable_hides_one_receiver_only() {
    let on = format!("device 1532 00aa\n{LEVEL}{AT_85}{CHARGE}{CHARGING}");
    let away = format!("device 1532 00ab\n{LEVEL}{ASLEEP}{LEVEL}{ASLEEP}");
    let list = beside(&seen(&format!("{on}{away}{away}"), true), Vec::new());
    assert_eq!(list.len(), 2, "the second mouse is another one");
}

#[test]
fn a_receiver_moved_to_another_port_is_listed_once() {
    let here = format!("device 1532 00ab\n{LEVEL}{AT_85}{CHARGE}{CHARGING}");
    let bus = RecordedInput::parse(&format!("{here}{here}")).unwrap();
    bus.unplug(1);
    let service = devices(&bus, true);
    settle(&service);
    bus.unplug(0);
    look(&service);
    assert_eq!(only(&service).state, InputState::Unplugged);
    bus.plug(1);
    look(&service);
    assert_eq!(only(&service).state, InputState::On);
}

// The level was read; the error came with the second question.
#[test]
fn an_error_after_the_level_does_not_lose_it() {
    let service = devices(
        &RecordedInput::parse(&format!("device 1532 00ab\n{LEVEL}{AT_85}{CHARGE}")).unwrap(),
        true,
    );
    settle(&service);
    let mouse = only(&service);
    assert_eq!(mouse.state, InputState::On);
    let value = mouse.battery().unwrap().value().unwrap();
    assert_eq!(value.charge, Charge::Percent(Percent::new(85).unwrap()));
    assert_eq!(value.charging, None);
}

// What a receiver carries is not known until it answers, so nothing is made up for good.
#[test]
fn a_receiver_that_answers_late_lists_only_what_it_carries() {
    let silent = format!("{STATUS}{NOTHING}").repeat(3);
    let only_a_mouse = "in 00 00 32 01 00 01 02 00*57\n";
    let bus =
        RecordedInput::parse(&format!("device 38ee 0002\n{silent}{STATUS}{only_a_mouse}")).unwrap();
    let service = devices(&bus, true);
    settle(&service);
    assert_eq!(only(&service).state, InputState::NoAnswer);
    service.refresh();
    settle(&service);
    assert_eq!(only(&service).peripheral.kind, Kind::Mouse);
}

// derived-doc: the frames are those of `dc_protocol::input::rongyuan` (docs/input-id-audit.md); 4212 is
// MonsGeek M1 V5 TMR.
#[test]
fn a_keyboard_that_does_not_say_its_model_again_keeps_its_name() {
    let there = "in 00 32 00 00 01 01 01 00*57\n";
    let waiting = "in 01 32 00 00 01 01 01 00*57\n";
    let ask = "out f6 0a 00*5 ff 00*56\nout 8f 00*6 70 00*56\n";
    let named = format!(
        "{STATUS}{there}{ask}{STATUS}{waiting}out fc 00*6 03 00*56\nin 8f 74 10 00 00 00*59\n"
    );
    let unnamed = format!(
        "{STATUS}{there}{ask}{}",
        format!("{STATUS}{there}").repeat(40)
    );
    let bus = RecordedInput::parse(&format!("device 38ee 0002\n{named}{unnamed}")).unwrap();
    let service = devices(&bus, true);
    settle(&service);
    assert_eq!(names(&service), ["MonsGeek M1 V5 TMR"]);
    service.refresh();
    settle(&service);
    assert_eq!(only(&service).state, InputState::On);
    assert_eq!(names(&service), ["MonsGeek M1 V5 TMR"]);
}

// While the cable is in, the receiver's entry is not shown; it is the same mouse when it comes back.
#[test]
fn what_is_not_shown_is_still_known_to_the_alerts() {
    let cable = format!("device 1532 00aa\n{LEVEL}{AT_85}{CHARGE}{CHARGING}");
    let away = format!("device 1532 00ab\n{LEVEL}{ASLEEP}{LEVEL}{ASLEEP}");
    let inputs = seen(&format!("{cable}{away}"), true);
    let shown = beside(&inputs, Vec::new());
    assert_eq!(shown.len(), 1);
    let ids: Vec<DeviceId> = for_alerts(&inputs, shown).iter().map(|p| p.id).collect();
    assert!(inputs.iter().all(|i| ids.contains(&i.peripheral.id)));
}

// 00D3 (Basilisk Mobile by cable) is not asked whether it charges: on its cable a low level is no news.
#[test]
fn a_cable_that_does_not_say_whether_it_charges_warns_of_nothing() {
    let inputs = seen(&format!("device 1532 00d3\n{LEVEL}{AT_85}"), true);
    let shown = beside(&inputs, Vec::new());
    assert!(shown[0].has_current_value());
    assert_eq!(for_alerts(&inputs, shown), Vec::new());
}

// Logitech: synthetic reports (derived-doc, the layout of `dc_protocol::input::logitech`;
// docs/research/input/logitech.md, 2026-12-23). The receiver is a Bolt one.

/// The ping of `slot` and the receiver's answer for one that is empty (08) or asleep (09).
pub(super) fn refused(slot: u8, code: u8) -> String {
    let mark = 0x50_u8.wrapping_add(slot);
    format!("out 10 {slot:02x} 00 1c 00 00 {mark:02x}\nin 10 {slot:02x} 8f 00 1c {code:02x} 00\n")
}

pub(super) fn empty_from(first: u8) -> String {
    (first..=6).map(|slot| refused(slot, 8)).collect()
}

/// A mouse in slot 1 that says it is an MX Master 3 at 70 %.
pub(super) fn mouse_in_slot_1() -> String {
    [
        "out 10 01 00 1c 00 00 51\nin 11 01 00 1c 04 05 51 00*13\n",
        "out 10 01 00 0c 00 05 00\nin 11 01 00 0c 03 00*15\n",
        "out 10 01 03 0c 00 00 00\nin 11 01 03 0c 0b 00*15\n",
        "out 10 01 03 1c 00 00 00\nin 11 01 03 1c 4d 58 20 4d 61 73 74 65 72 20 33 00*5\n",
        "out 10 01 03 2c 00 00 00\nin 11 01 03 2c 03 00*15\n",
        "out 10 01 00 0c 10 00 00\nin 11 01 00 0c 08 00*15\n",
        "out 10 01 08 0c 00 00 00\nin 11 01 08 0c 46 32 00 00*13\n",
    ]
    .concat()
}

/// Every ping left without an answer.
fn silent() -> String {
    let unanswered = |slot: u8| {
        let mark = 0x50_u8.wrapping_add(slot);
        format!("out 10 {slot:02x} 00 1c 00 00 {mark:02x}\nsilent\n")
    };
    (1..=6).map(unanswered).collect::<Vec<_>>().concat()
}

#[test]
fn a_logitech_mouse_that_falls_asleep_or_silent_keeps_its_name_and_no_current_level() {
    for (then, state) in [
        (
            format!("{}{}", refused(1, 9), empty_from(2)),
            InputState::Off,
        ),
        (silent(), InputState::NoAnswer),
    ] {
        let first = format!("{}{}", mouse_in_slot_1(), empty_from(2));
        let bus = RecordedInput::parse(&format!("device 046d c548\n{first}{then}")).unwrap();
        let service = devices(&bus, true);
        settle(&service);
        let mouse = only(&service);
        assert_eq!(
            mouse.peripheral.name.as_deref(),
            Some("Logitech MX Master 3")
        );
        assert!(mouse.peripheral.has_current_value());
        service.refresh();
        settle(&service);
        assert!(bus.finished());
        let mouse = only(&service);
        assert_eq!(mouse.state, state);
        assert_eq!(mouse.peripheral.kind, Kind::Mouse);
        assert_eq!(
            mouse.peripheral.name.as_deref(),
            Some("Logitech MX Master 3")
        );
        assert!(!mouse.peripheral.has_current_value());
    }
}

#[test]
fn a_logitech_receiver_that_carries_nothing_lists_nothing() {
    let bus = RecordedInput::parse(&format!("device 046d c548\n{}", empty_from(1))).unwrap();
    // Not asked yet, the receiver stands for what it may carry; asked, it carries nothing.
    let service = devices(&bus, false);
    settle(&service);
    assert_eq!(only(&service).peripheral.kind, Kind::Other);
    service.open_devices(true);
    settle(&service);
    assert!(bus.finished());
    assert_eq!(service.snapshots(), Vec::new());
}

#[test]
fn a_logitech_receiver_that_answers_nothing_is_listed_once_and_then_replaced() {
    let answers = format!("{}{}", mouse_in_slot_1(), empty_from(2));
    let bus = RecordedInput::parse(&format!("device 046d c548\n{}{answers}", silent())).unwrap();
    let service = devices(&bus, true);
    settle(&service);
    assert_eq!(only(&service).state, InputState::NoAnswer);
    service.refresh();
    settle(&service);
    assert!(bus.finished());
    assert_eq!(only(&service).state, InputState::On);
}

// A Logitech device the kernel drives is never asked, so the system's entry of the same name is another way to
// the same model: a mouse also paired over Bluetooth, say. Its level is not to be hidden by the receiver's.
#[test]
fn a_logitech_receivers_entry_never_hides_the_systems() {
    let first = format!("{}{}", mouse_in_slot_1(), empty_from(2));
    let asleep = format!("{}{}", refused(1, 9), empty_from(2));
    let bus = RecordedInput::parse(&format!("device 046d c548\n{first}{asleep}")).unwrap();
    let service = devices(&bus, true);
    settle(&service);
    service.refresh();
    settle(&service);
    let others = vec![system(1, "Logitech MX Master 3", Kind::Mouse, Some(40))];
    let list = beside(&service.snapshots(), others);
    assert_eq!(list.len(), 2, "{list:?}");
    let system = list.iter().find(|p| p.source == Source::System);
    assert!(system.is_some_and(Peripheral::has_current_value));
}

// The request is the model id question of `dc_protocol::input::rongyuan`; the answer is synthetic: id 4211.
#[test]
fn a_keyboard_that_cannot_say_its_level_by_cable_is_listed_and_says_so() {
    let bus =
        RecordedInput::parse("device 38ee 0040\nout 8f 00*6 70 00*56\nin 8f 73 10 00 00 00*59\n")
            .unwrap();
    let service = devices(&bus, true);
    settle(&service);
    assert!(bus.finished());
    let keyboard = only(&service);
    assert_eq!(
        keyboard.peripheral.name.as_deref(),
        Some("MonsGeek M1 V5 TMR ISO")
    );
    assert_eq!(keyboard.state, InputState::On);
    assert!(matches!(
        keyboard.battery(),
        Some(Reading::Unsupported { reason }) if reason.contains("on its cable")
    ));
}

// On macOS it would show the system's question.
#[cfg(not(target_os = "macos"))]
#[test]
fn there_is_no_permission_to_ask_for_elsewhere() {
    let answer = ask_for_access(Arc::new(|| {})).wait();
    assert!(matches!(answer, Err(ApiError::NotSupported { .. })));
}

// Synthetic bytes, in the layout of `docs/input-id-audit.md`, "Razer settings": a mouse without a battery is asked
// for its resolution, only to hear whether it is there.
#[test]
fn a_mouse_without_a_battery_is_listed_and_is_not_among_the_batteries() {
    let bus = RecordedInput::parse(
        "device 1532 0084\n\
         out 00 1f 00 00 00 07 04 85 01 00*79 87 00\n\
         in 02 1f 00 00 00 07 04 85 01 06 40 06 40 00*75 87 00\n",
    )
    .unwrap();
    let service = devices(&bus, true);
    settle(&service);
    assert!(bus.finished());
    let mouse = only(&service);
    assert_eq!(mouse.state, InputState::On);
    assert_eq!(mouse.battery(), None);
    assert_eq!(beside(&service.snapshots(), Vec::new()), []);
    bus.unplug(0);
    service.refresh();
    settle(&service);
    assert_eq!(for_alerts(&service.snapshots(), Vec::new()), []);
}

/// The question for the version of VIA, and synthetic answers: version 12, and an unknown command.
const VIA: &str = "via feed 0001 Hobby Board\n";
const VERSION: &str = "out 00 01 00*31\n";
const IS_12: &str = "in 00 01 00 0c 00*29\n";
const UNKNOWN: &str = "in 00 ff 00*31\n";

#[test]
fn a_keyboard_that_speaks_via_is_there_and_not_among_the_batteries() {
    let bus = RecordedInput::parse(&format!("{VIA}{VERSION}{IS_12}")).unwrap();
    let service = devices(&bus, true);
    settle(&service);
    assert!(bus.finished());
    let keyboard = only(&service);
    assert_eq!(keyboard.state, InputState::On);
    assert_eq!(keyboard.peripheral.name.as_deref(), Some("Hobby Board"));
    assert_eq!(keyboard.battery(), None);
    let all = [keyboard];
    assert_eq!(beside(&all, Vec::new()), Vec::new());
    assert_eq!(for_alerts(&all, Vec::new()), Vec::new());
    bus.unplug(0);
    service.refresh();
    settle(&service);
    assert_eq!(only(&service).state, InputState::Unplugged);
}

#[test]
fn one_that_answers_something_else_is_not_listed_and_not_asked_again() {
    let bus = RecordedInput::parse(&format!("{VIA}{VERSION}{UNKNOWN}{VERSION}{IS_12}")).unwrap();
    let service = devices(&bus, true);
    settle(&service);
    assert_eq!(service.snapshots(), []);
    assert!(!bus.finished());
    // It was unplugged and is back, maybe with other firmware.
    bus.unplug(0);
    service.refresh();
    settle(&service);
    bus.plug(0);
    service.refresh();
    settle(&service);
    assert_eq!(only(&service).state, InputState::On);
}

#[test]
fn a_keyboard_that_may_speak_via_and_may_not_be_opened_says_so() {
    let bus = RecordedInput::parse(&format!("{VIA}denied")).unwrap();
    let service = devices(&bus, true);
    settle(&service);
    assert_eq!(only(&service).state, InputState::NoAccess);
    assert_eq!(beside(&service.snapshots(), Vec::new()), Vec::new());
}

#[test]
fn beside_the_app_a_keyboard_is_not_asked_and_not_guessed() {
    let bus = RecordedInput::parse(&format!("{VIA}{VERSION}{IS_12}")).unwrap();
    let service = devices(&bus, false);
    settle(&service);
    assert_eq!(service.snapshots(), []);
    assert!(!bus.finished());
}

// All of them share one entry of the table: the ids are what tells them apart.
#[test]
fn another_keyboard_does_not_take_the_place_of_one_that_was_unplugged() {
    let second = format!("via feed 0002 Other Board\n{VERSION}{IS_12}");
    let bus = RecordedInput::parse(&format!("{VIA}{VERSION}{IS_12}{second}")).unwrap();
    bus.unplug(1);
    let service = devices(&bus, true);
    settle(&service);
    bus.unplug(0);
    bus.plug(1);
    service.refresh();
    settle(&service);
    let states: Vec<_> = service.snapshots().into_iter().map(|s| s.state).collect();
    assert_eq!(states, [InputState::Unplugged, InputState::On]);
}

#[test]
fn one_that_comes_back_with_other_firmware_is_not_listed_any_more() {
    let bus = RecordedInput::parse(&format!("{VIA}{VERSION}{IS_12}{VERSION}{UNKNOWN}")).unwrap();
    let service = devices(&bus, true);
    settle(&service);
    bus.unplug(0);
    service.refresh();
    settle(&service);
    bus.plug(0);
    service.refresh();
    settle(&service);
    assert!(bus.finished());
    assert_eq!(service.snapshots(), []);
}

// The kernel reads this battery: it is not asked for, and the one entry has the system's.
#[test]
fn a_device_whose_battery_the_system_reads_is_listed_once() {
    // The conversation ends after the kind: nothing of a battery is sent.
    let lines: Vec<String> = mouse_in_slot_1()
        .lines()
        .take(10)
        .map(str::to_owned)
        .collect();
    let named = lines.join("\n") + "\n";
    let recording = format!("device 046d c539\nsystem\n{named}{}", empty_from(2));
    let bus = RecordedInput::parse(&recording).unwrap();
    let service = devices(&bus, true);
    settle(&service);
    assert!(bus.finished());
    let mouse = only(&service);
    assert!(mouse.battery_from_system && !mouse.peripheral.has_current_value());
    let others = vec![system(1, "Logitech MX Master 3", Kind::Mouse, Some(40))];
    let list = beside(&service.snapshots(), others);
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!(list[0].id, mouse.peripheral.id);
    assert!(list[0].has_current_value());
}

#[test]
fn a_device_without_a_name_is_left_to_the_systems_entry() {
    let recording = format!(
        "device 046d c539\nsystem\n{}{}",
        refused(1, 9),
        empty_from(2)
    );
    let bus = RecordedInput::parse(&recording).unwrap();
    let service = devices(&bus, true);
    settle(&service);
    assert!(bus.finished());
    assert_eq!(service.snapshots(), Vec::new());
}
