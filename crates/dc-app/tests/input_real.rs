//! The pages of mice and keyboards on the real service, which hears a recording: what is asked, what waits and what
//! is confirmed is the service's own doing. The other states, on a fake service: `input_page.rs`.
//!
//! The settings are made up: the recording's first line says so, and its answers about settings are synthetic. The
//! questions for the battery, the model and the version of VIA are those of docs/input-id-audit.md (derived-doc);
//! their answers are synthetic. Not tested on hardware.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "test support: a recording that cannot be used must stop the test"
)]

mod rig;

use std::fmt::Write as _;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use dc_api::ApiError;
use dc_api::connected_inputs::ConnectedInput;
use dc_api::input_devices::{
    InputDevices, InputField, InputSetting, InputSnapshot, InputState, KeyCopyChoice, KeyPosition,
    KeyRequest, Limits, Macro, MacroEnd, MacroId, Offer,
};
use dc_api::peripherals::{Kind, Peripheral, Source, SystemStatus, peripheral_id};
use dc_api::testing::ReplayOptions;
use dc_app::input_devices::{Answer, InputHub, InputService};
use dc_app::route::{InputSub, Route};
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
struct Kept {
    service: Arc<InputDevices>,
    /// Whether the recording has what its keys do.
    keys: bool,
}

impl InputService for Kept {
    fn snapshots(&self) -> Vec<InputSnapshot> {
        self.service.snapshots()
    }

    fn connected(&self, _system: &[Peripheral]) -> Vec<ConnectedInput> {
        Vec::new()
    }

    fn read(&self, id: DeviceId) -> Answer<()> {
        InputService::read(&*self.service, id)
    }

    fn set(&self, id: DeviceId, setting: InputSetting) -> Answer<dc_api::WriteOutcome> {
        InputService::set(&*self.service, id, setting)
    }

    fn read_keys(&self, id: DeviceId) -> Answer<()> {
        if !self.keys {
            let reason = "the recording has no keys";
            return Box::new(move || Some(Err(ApiError::NotSupported { reason })));
        }
        InputService::read_keys(&*self.service, id)
    }

    fn set_keys(&self, id: DeviceId, requested: KeyRequest) -> Answer<dc_api::WriteOutcome> {
        InputService::set_keys(&*self.service, id, requested)
    }

    fn read_macros(&self, _id: DeviceId) -> Answer<()> {
        let reason = "the recording has no macros";
        Box::new(move || Some(Err(ApiError::NotSupported { reason })))
    }

    fn store_macro(
        &self,
        id: DeviceId,
        to: KeyPosition,
        name: &str,
        new: Macro,
    ) -> Answer<MacroEnd> {
        InputService::store_macro(&*self.service, id, to, name, new)
    }

    fn give_macro(&self, id: DeviceId, to: KeyPosition, given: MacroId) -> Answer<MacroEnd> {
        InputService::give_macro(&*self.service, id, to, given)
    }

    fn delete_macro(&self, id: DeviceId, which: MacroId) -> Answer<MacroEnd> {
        InputService::delete_macro(&*self.service, id, which)
    }

    fn forget_macro(&self, id: DeviceId, which: MacroId) -> Answer<MacroEnd> {
        InputService::forget_macro(&*self.service, id, which)
    }

    fn choose_copy(&self, id: DeviceId, choice: KeyCopyChoice) -> Answer<()> {
        InputService::choose_copy(&*self.service, id, choice)
    }

    fn check(&self, id: DeviceId) -> Answer<dc_api::check::Report> {
        InputService::check(&*self.service, id)
    }
}

/// The app at 14:32 on Home, with the devices of the recording.
fn app(recording: &str) -> (Rig, Arc<InputDevices>) {
    app_with(recording, None)
}

/// The same with a folder for the copies of what its keys did.
fn app_with(recording: &str, copies: Option<&Path>) -> (Rig, Arc<InputDevices>) {
    let clock = Clock::fixed(at("14:32"));
    let devices = InputDevices::replay(recording, [0; 32], clock, Arc::new(|| {})).unwrap();
    devices.listed().wait().unwrap();
    if let Some(dir) = copies {
        devices.keep_backups_in(dir);
    }
    let devices = Arc::new(devices);
    let mut rig = Rig::new(
        "xm4_mock_base_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:32:00");
    rig.use_inputs(InputHub::on(Kept {
        service: Arc::clone(&devices),
        keys: copies.is_some(),
    }));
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
        rig.step();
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
        kept: true,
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
    rig.click_and_step(AT_1000);
    for _ in 0..500 {
        if rig.selected(AT_1000) == Some(true) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        rig.step();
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
    rig.click_and_step(AT_1000);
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
    rig.click_and_step(AT_1000);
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

// ---- Its keys. The questions and answers are in the layout of docs/research/input/remapping.md (derived-doc); the
// mouse is synthetic: every button does what it did when it was new, as that file says.

/// One of Razer's reports, as a line of a recording.
fn report(line: &str, status: u8, command: [u8; 2], length: u8, args: &[u8]) -> String {
    let mut bytes = vec![0_u8; 90];
    let head = [status, 0x1F, 0, 0, 0, length, command[0], command[1]];
    bytes.splice(..8, head);
    bytes.splice(8..8 + args.len(), args.iter().copied());
    bytes[88] = bytes[2..88].iter().fold(0, |sum, b| sum ^ b);
    let mut text = line.to_owned();
    for byte in bytes {
        write!(text, " {byte:02x}").unwrap();
    }
    text + "\n"
}

/// A question and its answer.
fn exchange(command: [u8; 2], length: u8, question: &[u8], answer: &[u8]) -> String {
    report("out", 0, command, length, question) + &report("in", 2, command, length, answer)
}

const BUTTONS: [u8; 13] = [1, 2, 3, 4, 5, 0x0F, 0x34, 0x35, 0x60, 9, 0x0A, 0x6A, 0x0E];

fn does(button: u8, back: [u8; 7]) -> [u8; 7] {
    match button {
        4 => back,
        1..=10 => [1, 1, button, 0, 0, 0, 0],
        _ => [6, 1, 6, 0, 0, 0, 0],
    }
}

fn button(profile: u8, button: u8, layer: u8, block: [u8; 7]) -> String {
    let place = [profile, button, layer];
    let ask = [&place[..], &[0; 7]].concat();
    exchange([0x02, 0x8C], 10, &ask, &[&place[..], &block].concat())
}

/// All buttons in these layers. `back` is what the back button does in the first.
fn buttons(layers: &[u8], back: [u8; 7]) -> String {
    let was = [1, 1, 4, 0, 0, 0, 0];
    let layer = |l: &u8| {
        let (l, back) = (*l, if *l == 0 { back } else { was });
        BUTTONS.map(|b| button(1, b, l, does(b, back))).concat()
    };
    layers.iter().map(layer).collect()
}

/// The first copy is kept on disk, the change is written and read back, and only then is it shown.
#[test]
fn a_button_is_changed_on_the_real_service() {
    let start = START.split_once('\n').unwrap().1;
    let was = [1, 1, 4, 0, 0, 0, 0];
    let mute = [0x0A, 2, 0, 0xE2, 0, 0, 0];
    let profile = exchange([0x05, 0x84], 2, &[0, 0], &[1, 0]);
    let read = format!("{profile}{}{profile}", buttons(&[0, 1], was));
    let set = [&[1, 4, 0][..], &mute].concat();
    let change = [
        format!("{profile}{}{profile}", buttons(&[0, 1], was)),
        exchange([0x02, 0x0C], 10, &set, &set),
        buttons(&[0, 1], mute),
        button(0, 4, 0, mute),
    ]
    .concat();
    let dir = tempfile::tempdir().unwrap();
    let (mut rig, devices) = app_with(&format!("{start}{read}{read}{change}"), Some(dir.path()));
    rig.resize(1140.0, 1300.0, 1.0);
    let id = devices.snapshots().first().unwrap().peripheral.id;
    rig.go(Route::Input(id, InputSub::Keys));
    until(&mut rig, "Nothing is changed here");
    assert!(!dir.path().join("key-backups").exists());
    rig.click("Back button, in the drawing");
    rig.click("Media");
    rig.click_and_step("Back button: Mute");
    until(&mut rig, "Does now: Mute");
    assert!(dir.path().join("key-backups").exists());
    for text in ["The original is Back.", "1 changed", "1 button changed"] {
        assert!(
            shown(&rig).iter().any(|t| t == text),
            "{text}: {:#?}",
            shown(&rig)
        );
    }
    // The page shows what the mouse says now; the end of the change is heard after that.
    for _ in 0..500 {
        if !rig.disabled("Put the original back") {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
        rig.step();
    }
    panic!("the original could not be put back: {:#?}", shown(&rig));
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

/// A Lightspeed receiver that the kernel runs, with one mouse; synthetic reports in the layout of
/// docs/input-id-audit.md, "Logitech". The name comes in two parts.
fn lightspeed() -> String {
    let mut all = "device 046d c547\nsystem\nbehind 1 aa-01 hidpp_battery_0\n\
        out 10 01 00 1c 00 00 51\nin 11 01 00 1c 04 05 51 00*13\n\
        out 10 01 00 0c 00 05 00\nin 11 01 00 0c 03 00*15\n\
        out 10 01 03 0c 00 00 00\nin 11 01 03 0c 11 00*15\n\
        out 10 01 03 1c 00 00 00\nin 11 01 03 1c 47 35 30 32 20 58 20 4c 49 47 48 54 53 50 45 45\n\
        out 10 01 03 1c 10 00 00\nin 11 01 03 1c 44 00*15\n\
        out 10 01 03 2c 00 00 00\nin 11 01 03 2c 03 00*15\n"
        .to_owned();
    for slot in 2..=6 {
        let mark = 0x50 + slot;
        let _ = write!(
            all,
            "out 10 {slot:02x} 00 1c 00 00 {mark:02x}\nin 10 {slot:02x} 8f 00 1c 08 00\n"
        );
    }
    all
}

// A user's G502 X on Linux (0.1.22, 2026-12-24) was there twice: the kernel has its short name, and a keyboard for
// its macros.
#[test]
fn a_mouse_the_system_calls_something_else_is_one_mouse_with_its_battery_everywhere() {
    let (mut rig, _devices) = app(&lightspeed());
    let mut entry = rig::batteries::other(
        9,
        "Logitech G502 X LS",
        Kind::Keyboard,
        rig::batteries::pct(74),
    );
    entry.id = peripheral_id(&[0; 32], Source::System, b"serial aa-01");
    let system = rig::batteries::system(SystemStatus::Listed, vec![entry]);
    rig.use_batteries(system);
    rig.advance_ms(100);
    // The headphones of the rig, and it.
    assert!(rig.has("2 connected"), "{:?}", shown(&rig));
    assert!(rig.has("Logitech G502 X LIGHTSPEED, 74%"));
    let nowhere = |rig: &Rig| {
        shown(rig)
            .iter()
            .all(|t| !t.contains("LS") && !t.contains("own list"))
    };
    assert!(nowhere(&rig), "{:?}", shown(&rig));
    let page = rig.core().batteries_page();
    let rows = page.groups.iter().flat_map(|g| &g.rows);
    let rows: Vec<_> = rows.filter(|r| r.name.contains("G502")).collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "Logitech G502 X LIGHTSPEED");
    rig.go(Route::Device(rows[0].page.unwrap()));
    assert!(shown(&rig).iter().any(|t| t == "74"));
    assert!(shown(&rig).iter().any(|t| t == "Mouse \u{b7} USB receiver"));
    assert!(nowhere(&rig), "{:?}", shown(&rig));
}
