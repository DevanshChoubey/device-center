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
