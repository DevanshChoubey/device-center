//! "Check my device" for a mouse: each way it fails is named in the first line. The recordings are those of
//! `tests.rs` and `tests_settings.rs`: the battery as a Basilisk V3 Pro answers it, the settings made up.

use dc_core::Timestamp;

use super::*;

const ASK: &str = "out 00 1f 00 00 00 02 07 80 00*80 85 00\n";
const CHARGE: &str = "out 00 1f 00 00 00 02 07 84 00*80 81 00\n";
const AT_85: &str = "in 02 1f 00 00 00 02 07 80 00 d9 00*78 5c 00\n";
const CHARGING: &str = "in 02 1f 00 00 00 02 07 84 00 01 00*78 80 00\n";
const ASLEEP: &str = "in 04 1f 00 00 00 02 07 80 00*80 85 00\n";

/// What the device says of its polling rate, and that it takes these.
fn rate(hertz: u16) -> String {
    let offers = vec![Offer {
        field: InputField::PollingRate,
        limits: Limits::Choices(vec![125, 500, 1000]),
        read_only: None,
        kept: true,
    }];
    let said: Result<_, dc_core::ReadError> = Ok(InputSetting::PollingRate(hertz));
    let json = serde_json::to_vec(&(offers, vec![(InputField::PollingRate, said)])).unwrap();
    let bytes: Vec<String> = json.iter().map(|b| format!("{b:02x}")).collect();
    format!("in {}\n", bytes.join(" "))
}

fn service(steps: &str) -> InputDevices {
    let service = InputDevices::replay(
        &format!("made-up settings\ndevice 1532 00ab\n{steps}"),
        [7; 32],
        Clock::fixed(Timestamp::from_millis(1000)),
        Arc::new(|| {}),
    )
    .unwrap();
    service.listed().wait().unwrap();
    service
}

fn id(service: &InputDevices) -> DeviceId {
    service.snapshots()[0].peripheral.id
}

fn check(service: &InputDevices) -> Report {
    service.check(id(service)).wait().unwrap()
}

fn on() -> String {
    format!("{ASK}{AT_85}{CHARGE}{CHARGING}")
}

#[test]
fn a_mouse_that_works_is_well() {
    let report = check(&service(&format!("{}{ASK}{}", on(), rate(500))));
    assert!(report.well, "{}", report.text);
    assert!(report.first_line.starts_with("All is well"));
    assert!(
        report
            .text
            .contains("1. Plugged in and known: ok, Razer Basilisk V3 Pro")
    );
    assert!(
        report
            .text
            .contains("4. Settings read: ok, 1 of 1\n   polling rate 500 Hz")
    );
    assert!(report.text.contains("None was asked for"));
}

// derived-doc: the ids and the name are docs/input-id-audit.md's; the settings are the recording's.
#[test]
fn an_owner_can_tell_of_a_mouse_what_was_checked() {
    use crate::works::{Group, Told};
    let report = check(&service(&format!("{}{ASK}{}", on(), rate(500))));
    let told = Told::about(report.subject.unwrap());
    let text = told.text();
    assert!(text.starts_with(
        "Brand and model: Razer Basilisk V3 Pro\nProduct id: 1532:00AB\nFirmware: not known\n"
    ));
    assert!(
        text.contains("\nConnection: USB receiver\nWhat was tried:\n- Connecting: not tried\n")
    );
    assert_eq!(
        told.subject().groups(),
        [
            Group::Connecting,
            Group::Battery,
            Group::PollingRate,
            Group::Keys
        ]
    );
    // docs/confirmed.json has this one by its receiver.
    let known = told.subject().confirmed().unwrap();
    assert_eq!(known.title(), "Confirmed by 1 owner");
}

#[test]
fn a_receiver_is_not_a_model() {
    let service = service(&on());
    let mut device = service.snapshots().remove(0);
    let mut model = |name: &str| {
        device.peripheral.name = Some(name.to_owned());
        crate::works::model_of_input(&device).map(str::to_owned)
    };
    for listed in dc_protocol::input::logitech::MODELS {
        let name = format!("{} {}", listed.maker, listed.name);
        let known = (!name.ends_with("receiver")).then(|| name.clone());
        assert_eq!(model(&name), known);
    }
    assert_eq!(model("Corsair wireless device"), None);
    assert_eq!(
        model("Logitech G502 X LIGHTSPEED").as_deref(),
        Some("Logitech G502 X LIGHTSPEED")
    );
}

#[test]
fn a_change_that_never_left_is_told_from_one_that_was_not_confirmed() {
    // Here the made-up dialog is taken by its word: it sends only questions, and nothing that changes the mouse.
    let steps = format!(
        "{}{ASK}{}{ASK}{ASK}{}{ASK}{}",
        on(),
        rate(500),
        rate(500),
        rate(500)
    );
    let dialogs = Dialogs {
        alters: Dialogs::REAL.alters,
        ..made_up::DIALOGS
    };
    let bus = dc_transport::input::RecordedInput::parse(&format!("device 1532 00ab\n{steps}"));
    let clock = Clock::fixed(Timestamp::from_millis(1000));
    let (bus, repaint) = (Box::new(bus.unwrap()), Arc::new(|| {}));
    let service = InputDevices::with(bus, [7; 32], clock, repaint, true, dialogs).unwrap();
    service.listed().wait().unwrap();
    service.read_settings(id(&service)).wait().unwrap();
    let wanted = InputSetting::PollingRate(1000);
    let ended = service.set(id(&service), wanted).wait();
    assert!(
        ended
            .as_ref()
            .is_err_and(|e| e.to_string().contains("was not sent")),
        "{ended:?}"
    );
    // The page has nothing that waits to be confirmed.
    let settings = service.snapshots().remove(0).settings.unwrap();
    assert_eq!(
        settings.values[&InputField::PollingRate].value(),
        Some(&WriteState::Confirmed(InputSetting::PollingRate(500)))
    );
    let report = check(&service);
    assert!(
        report
            .first_line
            .contains("the last change was never sent to it"),
        "{}",
        report.text
    );
    assert!(
        report
            .text
            .contains("before this report: polling rate 1000 Hz")
    );
    assert!(report.text.contains("Sent to the device: NO"));
    assert!(
        report
            .text
            .contains("The device said afterwards: polling rate 500 Hz")
    );
    assert!(report.text.contains("It ended: refused: "));
}

#[test]
fn a_mouse_that_sleeps_is_named() {
    let report = check(&service(&format!("{ASK}{ASLEEP}").repeat(4)));
    assert!(
        report
            .first_line
            .contains("asleep, switched off or out of reach"),
        "{}",
        report.text
    );
    assert!(report.text.contains("3. Answers: FAILED"));
    assert!(report.text.contains("4. Settings read: not reached"));
}

#[test]
fn a_device_nobody_knows_is_named() {
    let service = service(&on());
    let other = DeviceId::from_bytes([3; 16]);
    let report = service.check(other).wait().unwrap();
    assert!(report.first_line.contains("cannot control this device yet"));
    assert!(!report.well);
}

#[test]
fn a_mouse_that_may_not_be_opened_is_named() {
    let report = check(&service("denied\n"));
    assert!(
        report.first_line.contains("does not let this app open it"),
        "{}",
        report.text
    );
    assert!(report.text.contains("1. Plugged in and known: ok"));
    assert!(report.text.contains("2. May be opened: FAILED"));
    assert!(report.text.contains("3. Answers: not reached"));
}

#[test]
fn a_mouse_that_was_pulled_out_is_named() {
    let service = service(&format!("{}unplug\n", on()));
    let id = id(&service);
    let report = service.check(id).wait().unwrap();
    assert!(
        report.first_line.contains("not plugged in"),
        "{}",
        report.text
    );
    assert!(report.text.contains("1. Plugged in and known: FAILED"));
}

#[test]
fn a_mouse_that_does_not_tell_its_settings_is_named() {
    let silent = format!("{ASK}silent\n").repeat(3);
    let report = check(&service(&format!("{}{silent}", on())));
    assert!(
        report.first_line.contains("could not be read"),
        "{}",
        report.text
    );
    assert!(report.text.contains("4. Settings read: FAILED"));
}

#[test]
fn an_error_of_the_system_is_named() {
    // The recording is over: the made-up system gives an error.
    let report = check(&service(&on()));
    assert!(
        report.first_line.contains("the system reported an error"),
        "{}",
        report.text
    );
    assert!(report.text.contains("2. May be opened: FAILED"));
}
