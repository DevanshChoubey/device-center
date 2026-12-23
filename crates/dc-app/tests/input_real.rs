//! The pages of mice and keyboards on the real service, which hears a recording: what is asked, what waits and what
//! is confirmed is the service's own doing. The other states, on a fake service: `input_page.rs`.
//!
//! The settings are made up: the recording's first line says so, and its answers about settings are synthetic. The
//! questions for the battery, the model and the version of VIA are those of docs/input-id-audit.md (derived-doc);
//! their answers are synthetic. Not tested on hardware.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test support: a recording that cannot be used must stop the test"
)]

mod rig;

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use dc_api::connected_inputs::ConnectedInput;
use dc_api::input_devices::{
    InputDevices, InputField, InputSetting, InputSnapshot, InputState, Limits, Offer,
};
use dc_api::peripherals::Peripheral;
use dc_api::testing::ReplayOptions;
use dc_app::input_devices::{Answer, InputHub, InputService};
use dc_app::route::Route;
use dc_core::{Clock, DeviceId, ReadError};
use rig::batteries::at;
use rig::{Rig, Screen, ThemeMode};

const ASK: &str = "out 00 1f 00 00 00 02 07 80 00*80 85 00\n";
const ASLEEP: &str = "in 04 1f 00 00 00 02 07 80 00*80 85 00\n";
const START: &str = "made-up settings
device 1532 00ab
out 00 1f 00 00 00 02 07 80 00*80 85 00
in 02 1f 00 00 00 02 07 80 00 d9 00*78 5c 00
out 00 1f 00 00 00 02 07 84 00*80 81 00
in 02 1f 00 00 00 02 07 84 00 01 00*78 80 00
";

/// The service, kept beside the app so that a test can have it look again.
struct Kept(Arc<InputDevices>);

impl InputService for Kept {
    fn snapshots(&self) -> Vec<InputSnapshot> {
        self.0.snapshots()
    }

    fn connected(&self, _system: &[Peripheral]) -> Vec<ConnectedInput> {
        Vec::new()
    }

    fn read(&self, id: DeviceId) -> Answer<()> {
        InputService::read(&*self.0, id)
    }

    fn set(&self, id: DeviceId, setting: InputSetting) -> Answer<dc_api::WriteOutcome> {
        InputService::set(&*self.0, id, setting)
    }

    fn check(&self, id: DeviceId) -> Answer<dc_api::check::Report> {
        InputService::check(&*self.0, id)
    }
}

/// The app at 14:32 on Home, with the devices of the recording.
fn app(recording: &str) -> (Rig, Arc<InputDevices>) {
    let clock = Clock::fixed(at("14:32"));
    let devices = InputDevices::replay(recording, [0; 32], clock, Arc::new(|| {})).unwrap();
    devices.listed().wait().unwrap();
    let devices = Arc::new(devices);
    let mut rig = Rig::new(
        "xm4_mock_base_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:32:00");
    rig.use_inputs(InputHub::on(Kept(Arc::clone(&devices))));
    rig.advance_ms(100);
    rig.show(Screen::Home);
    (rig, devices)
}

/// The page of the mouse of the recording.
fn page(recording: &str) -> (Rig, Arc<InputDevices>) {
    let (mut rig, devices) = app(recording);
    rig.resize(1140.0, 1500.0, 1.0);
    rig.go(Route::Device(
        devices.snapshots().first().unwrap().peripheral.id,
    ));
    (rig, devices)
}

fn shown(rig: &Rig) -> Vec<String> {
    rig.painted_texts().into_iter().map(|t| t.0).collect()
}

/// Lets the app run until it shows `text`. The service answers on a thread of its own.
fn until(rig: &mut Rig, text: &str) {
    for _ in 0..500 {
        rig.advance_ms(20);
        if shown(rig).iter().any(|t| t == text) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("{text} never came: {:#?}", shown(rig));
}

/// What the made-up mouse answers.
fn says(offers: &[Offer], value: &InputSetting) -> String {
    let values: Vec<(InputField, Result<InputSetting, ReadError>)> =
        vec![(value.field(), Ok(value.clone()))];
    let mut line = "in".to_owned();
    for byte in serde_json::to_vec(&(offers, values)).unwrap() {
        write!(line, " {byte:02x}").unwrap();
    }
    line + "\n"
}

fn polling_rate(read_only: Option<&str>) -> [Offer; 1] {
    [Offer {
        field: InputField::PollingRate,
        limits: Limits::Choices(vec![125, 500, 1000]),
        read_only: read_only.map(str::to_owned),
    }]
}

/// The first look at the settings: 500 a second.
fn reads() -> String {
    let now = says(&polling_rate(None), &InputSetting::PollingRate(500));
    format!("{ASK}{now}")
}

/// A change, and what the mouse says when it is read back.
fn changes(says: &str) -> String {
    format!("{ASK}{ASK}{says}")
}

const CONFIRMED: &str = "Every setting shows what the mouse last confirmed.";
const AT_500: &str = "Polling rate: 500";
const AT_1000: &str = "Polling rate: 1000";

#[test]
fn a_change_is_shown_once_the_mouse_confirms_it() {
    let back = says(&polling_rate(None), &InputSetting::PollingRate(1000));
    let (mut rig, _) = page(&format!("{START}{}{}", reads(), changes(&back)));
    until(&mut rig, CONFIRMED);
    assert_eq!(
        (rig.selected(AT_500), rig.selected(AT_1000)),
        (Some(true), Some(false))
    );
    rig.click(AT_1000);
    for _ in 0..500 {
        if rig.selected(AT_1000) == Some(true) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        rig.advance_ms(20);
    }
    assert_eq!(
        (rig.selected(AT_500), rig.selected(AT_1000)),
        (Some(false), Some(true))
    );
    assert!(!shown(&rig).iter().any(|t| t.contains("did not confirm")));
}

#[test]
fn a_change_the_mouse_does_not_keep_is_not_confirmed() {
    let back = says(&polling_rate(None), &InputSetting::PollingRate(500));
    let (mut rig, _) = page(&format!("{START}{}{}", reads(), changes(&back)));
    until(&mut rig, CONFIRMED);
    rig.click(AT_1000);
    until(
        &mut rig,
        "Razer Basilisk V3 Pro did not confirm the change. Still 500 a second.",
    );
    assert_eq!(rig.selected(AT_500), Some(true));
    assert!(rig.has("Try again"));
}

#[test]
fn a_change_the_mouse_cannot_take_now_says_why() {
    let why = "The mouse uses its stored profile 2.";
    let back = says(&polling_rate(Some(why)), &InputSetting::PollingRate(500));
    let (mut rig, _) = page(&format!("{START}{}{}", reads(), changes(&back)));
    until(&mut rig, CONFIRMED);
    rig.click(AT_1000);
    until(&mut rig, why);
    assert!(!rig.has(AT_1000), "it cannot be chosen any more");
    assert!(!shown(&rig).iter().any(|t| t.contains("did not confirm")));
}

#[test]
fn an_error_of_the_system_names_no_other_kind_of_device() {
    // The recording ends, which the service hears as an error of the system.
    let (mut rig, devices) = page(&format!("{START}{}", reads()));
    until(&mut rig, CONFIRMED);
    devices.refresh();
    devices.listed().wait().unwrap();
    until(&mut rig, "Not readable");
    assert!(rig.has("The system could not reach the device: "));
    assert!(!rig.has("dongle"), "{:#?}", shown(&rig));
}

#[test]
fn a_mouse_that_falls_asleep_keeps_its_values_as_old_ones() {
    let (mut rig, devices) = page(&format!(
        "{START}{}{}",
        reads(),
        format!("{ASK}{ASLEEP}").repeat(2)
    ));
    until(&mut rig, CONFIRMED);
    devices.refresh();
    devices.listed().wait().unwrap();
    until(&mut rig, "Asleep \u{b7} last read 14:32");
    until(
        &mut rig,
        "Values from 14:32. Changes are off until the mouse answers.",
    );
    assert!(rig.disabled(AT_1000));
}

// As a keyboard on its cable, whose battery cannot be read there, and as one that speaks VIA and has none.
#[test]
fn a_keyboard_without_a_battery_is_in_the_sidebar_and_on_home() {
    let rongyuan = "device 38ee 0040\nout 8f 00*6 70 00*56\nin 8f 73 10 00 00 00*59\n";
    let via = "via feed 0001 Hobby Board\nout 00 01 00*31\nin 00 01 00 0c 00*29\n";
    for (recording, name, line) in [
        (
            rongyuan,
            "MonsGeek M1 V5 TMR ISO",
            "Keyboard \u{b7} by cable",
        ),
        (via, "Hobby Board", "Keyboard \u{b7} by cable"),
    ] {
        let (mut rig, devices) = app(recording);
        assert_eq!(devices.snapshots().first().unwrap().state, InputState::On);
        let times = shown(&rig).iter().filter(|t| *t == name).count();
        assert_eq!(times, 2, "{name}: in the sidebar and on Home");
        // By its line in the sidebar: both have no number to show.
        rig.click(&format!("{name}, {line}"));
        let id = devices.snapshots().first().unwrap().peripheral.id;
        assert_eq!(rig.route(), Route::Device(id));
    }
}

/// "Check my device" on the page of a real service: the way back is Home first, then the device.
#[test]
fn the_page_checks_a_mouse_and_leaves_its_settings_alone() {
    let (mut rig, devices) = page(&format!("{START}{}", format!("{ASK}silent\n").repeat(6)));
    // The rows move when the first reading of the settings ends.
    let id = devices.snapshots().first().unwrap().peripheral.id;
    let read = |rig: &Rig| rig.core().input_devices.read_ended(id).is_some();
    for _ in 0..500 {
        if read(&rig) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        rig.advance_ms(100);
    }
    assert!(read(&rig));
    rig.click("Check my device");
    assert_eq!(rig.route(), Route::Check(Some(id)));
    rig.wait_until_shown("Save report");
    let dc_app::checks::Stage::Done(report) = rig.core().checks.stage() else {
        panic!("{:?}", rig.core().checks.stage());
    };
    assert_eq!(
        report.first_line, "The device answers, but its settings could not be read.",
        "{}",
        report.text
    );
    let (home, up) = (
        rig.rect_of("Back to Home"),
        rig.rect_of("Back to Razer Basilisk V3 Pro"),
    );
    assert!(home.right() < up.left());
    rig.click("Back to Razer Basilisk V3 Pro");
    assert!(matches!(rig.route(), Route::Device(_)));
}
