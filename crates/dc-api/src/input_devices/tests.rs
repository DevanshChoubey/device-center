use dc_core::Timestamp;
use dc_transport::input::RecordedInput;

use super::*;

/// The two questions of a Basilisk V3 Pro and their answers (layout: `dc_protocol::input::razer`; the
/// requests are derived-doc, whisperers26/BatteryInfo a79bf2d).
const LEVEL: &str = "out 00 1f 00 00 00 02 07 80 00*80 85 00\n";
const CHARGE: &str = "out 00 1f 00 00 00 02 07 84 00*80 81 00\n";
const AT_85: &str = "in 02 1f 00 00 00 02 07 80 00 d9 00*78 5c 00\n";
const CHARGING: &str = "in 02 1f 00 00 00 02 07 84 00 01 00*78 80 00\n";
const ASLEEP: &str = "in 04 1f 00 00 00 02 07 80 00*80 85 00\n";

fn devices(bus: &RecordedInput, open: bool) -> InputDevices {
    let clock = Clock::fixed(Timestamp::from_millis(1000));
    InputDevices::on(Box::new(bus.clone()), [7; 32], clock, Arc::new(|| {}), open).unwrap()
}

/// Waits until everything ordered so far is done.
fn settle(devices: &InputDevices) {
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

fn only(devices: &InputDevices) -> InputSnapshot {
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

fn system(n: u8, name: &str, kind: Kind, percent: Option<u8>) -> Peripheral {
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
