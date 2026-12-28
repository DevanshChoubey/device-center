//! What the pages of the popular mice have beyond the others: what a button does to the mouse itself, its second layer, the
//! shift DPI, the DPI at the start, the lift-off distance and two lights.
//!
//! derived-doc: the texts are the mock's (design/mock/popular-mice.js), the names and reasons the service's. The values
//! are made up. The service is a fake one that keeps what it was asked. Not tested on hardware.

#![expect(
    clippy::unwrap_used,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use dc_api::input_devices::{
    InputField, InputSetting, InputSnapshot, KeyChange, KeyPosition, KeyRequest, LampShows,
    LiftOff, Limits, More, MouseFunction, SensitivityCurve, WheelMode,
};
use dc_app::route::{InputSub, Route};
use dc_core::WriteState;
use rig::inputs::*;
use rig::{Rig, ThemeMode};

const NOTE: &str = "Layer 2 is what the buttons do while a button with \u{201c}Layer 2 while held\u{201d} is held.";

fn buttons_in(s: &InputSnapshot, theme: ThemeMode) -> (Rig, Fake) {
    let fake = Fake::with(vec![s.clone()]);
    fake.0.lock().unwrap().key_read_ends = None;
    let mut rig = home(&fake, theme);
    rig.resize(1140.0, 1300.0, 1.0);
    rig.go(Route::Input(s.peripheral.id, InputSub::Keys));
    rig.advance_ms(100);
    (rig, fake)
}

fn buttons_of(s: &InputSnapshot) -> (Rig, Fake) {
    buttons_in(s, ThemeMode::Dark)
}

#[test]
fn a_button_can_do_what_the_mouse_says_it_can() {
    let (mut rig, fake) = buttons_of(&g502_hero());
    shows(
        "functions",
        &rig,
        &[
            "Does now: Layer 2 while held",
            "The original is Shift DPI while held.",
            "DPI and more",
            "DPI up",
            "DPI down",
            "Next DPI stage",
            "Shift DPI while held",
            "Next profile",
            "Scroll left",
            "Scroll right",
        ],
    );
    rig.click("DPI shift button: Next DPI stage");
    let next = KeyChange::Function(MouseFunction::DpiNext);
    assert_eq!(fake.key_sets(), [KeyRequest::One(KeyPosition(5), next)]);
    // Only of what the mouse has.
    let mut fewer = g502_hero();
    fewer.keys.as_mut().unwrap().functions.truncate(2);
    let (rig, _) = buttons_of(&fewer);
    hides("fewer", &rig, &["Next DPI stage", "Scroll left"]);
    fewer.keys.as_mut().unwrap().functions.clear();
    let (rig, _) = buttons_of(&fewer);
    hides("none", &rig, &["DPI and more", "DPI up", NOTE]);
}

#[test]
fn the_second_layer_has_its_own_buttons_and_says_how_to_reach_it() {
    let (mut rig, fake) = buttons_of(&g502_hero());
    shows(
        "first",
        &rig,
        &[
            "Layer 1",
            NOTE,
            "3 changed",
            "Layer 2 while held \u{b7} changed",
        ],
    );
    hides("first", &rig, &["Volume down \u{b7} changed"]);
    rig.click("Layer 2");
    rig.advance_ms(100);
    shows(
        "second",
        &rig,
        &[
            "Back button",
            "Volume down \u{b7} changed",
            "Does now: Volume down",
            "The original: nothing.",
            "3 changed",
        ],
    );
    rig.click("Back button: Mute");
    let mute = KeyChange::Media(dc_api::input_devices::MediaKey::Mute);
    let place = KeyPosition(0x104);
    assert_eq!(fake.key_sets(), [KeyRequest::One(place, mute)]);
}

#[test]
fn a_second_layer_that_no_button_reaches_says_so() {
    let (rig, _) = buttons_of(&superlight_2());
    shows(
        "unreached",
        &rig,
        &[&format!("{NOTE} No button does that yet.")],
    );
    let told = painted(&rig).into_iter().any(|t| {
        t.ends_with(
            "As far as we know, nobody has tried to change layer 2 of this model yet. A change counts only when the \
             mouse confirms it.",
        )
    });
    assert!(told);
}

// The coordinator's decision of 2026-12-26 for the WoW Edition of the Aerox 9; the sentence is that of the protocol crate.
#[test]
fn what_is_left_out_of_a_model_is_said_once() {
    let mut s = superlight_2();
    let why = "The polling rate and the buttons are not shown: a made-up reason.";
    let (rig, _) = page(s.clone());
    assert!(!painted(&rig).iter().any(|t| t.contains(why)));
    s.settings.as_mut().unwrap().left_out = Some(why);
    let (rig, _) = page(s.clone());
    let shown = painted(&rig);
    assert_eq!(
        shown.iter().filter(|t| t.contains(why)).count(),
        1,
        "{shown:?}"
    );
    assert!(dc_api::input_devices::json_device(&s).contains("\"left_out\""));
}

// The sentence: the coordinator's decision of 2026-12-26 for most Razer Vipers.
#[test]
fn a_second_layer_that_is_left_alone_says_why() {
    let mut s = superlight_2();
    let buttons = s.keys.as_mut().unwrap();
    buttons.layer_not_tried = false;
    buttons.layer_unsure = true;
    let (rig, _) = buttons_of(&s);
    let shown = painted(&rig);
    let why = "Layer 2 is not shown and not changed: some mice of this kind answer for layer 1 when they are asked \
               about layer 2.";
    assert!(shown.iter().any(|t| t.contains(why)), "{shown:?}");
    assert!(dc_api::input_devices::json_device(&s).contains("\"layer_unsure\""));
}

#[test]
fn everything_that_goes_back_is_named() {
    let (mut rig, _) = buttons_of(&g502_hero());
    shows(
        "row",
        &rig,
        &["Changed: 3 buttons, the shift DPI and the lights"],
    );
    rig.click("Put every original back\u{2026}");
    shows(
        "question",
        &rig,
        &[
            "All buttons, the DPI stages, the shift DPI, the lights and the polling rate, in the profile in use",
            "3 buttons and the shift DPI and the lights put back",
        ],
    );
}

#[test]
fn the_steps_and_the_lights_of_a_stored_profile_have_their_rows() {
    let (mut rig, fake) = page(g502_hero());
    shows(
        "hero",
        &rig,
        &[
            "Shift DPI",
            "The DPI while a button with \u{201c}Shift DPI while held\u{201d} is held",
            "DPI at the start",
            "Logo",
            "DPI lights",
        ],
    );
    hides("hero", &rig, &["Lift-off distance", "Speed", "Brightness"]);
    rig.click("Shift DPI: 1200");
    assert_eq!(fake.sets(), [InputSetting::DpiShift(1)]);
    let (mut rig, fake) = page(g502_hero());
    rig.click("DPI at the start: 3200");
    assert_eq!(fake.sets(), [InputSetting::DpiStart(4)]);
}

#[test]
fn a_shift_dpi_that_was_not_confirmed_says_which_stage_it_still_is() {
    let s = failed(g502_hero(), InputSetting::DpiShift(1));
    let (rig, _) = page(s);
    let text = "Logitech G502 HERO did not confirm the change. Still stage 1.";
    let said = painted(&rig).into_iter().any(|t| t.starts_with(text));
    assert!(said, "{:#?}", painted(&rig));
}

#[test]
fn the_lift_off_distance_is_one_of_three() {
    let (mut rig, fake) = page(superlight_2());
    shows(
        "lift",
        &rig,
        &[
            "Lift-off distance",
            "How far above the pad the mouse still follows, for all its DPI stages",
            "Medium",
        ],
    );
    rig.click("Lift-off distance: Low");
    assert_eq!(fake.sets(), [InputSetting::LiftOff(LiftOff::Low)]);
}

/// A Viper V4 Pro (`popviper`, scene `pop-viper-page`), as far as what only few mice have, with the wheel of a Naga V3 Pro.
fn viper_v4() -> InputSnapshot {
    let mut s = superlight_2();
    s.peripheral.name = Some("Razer Viper V4 Pro".to_owned());
    let lamps = Limits::Choices(vec![0, 1, 3, 4, 5]);
    let on = [
        LampShows::Battery,
        LampShows::Connection,
        LampShows::Nothing,
    ];
    let fixed = |field| can(field, Limits::Fixed);
    s.settings = Some(settings(&[
        (
            can(InputField::Wheel, Limits::Choices(vec![0, 1, 2])),
            InputSetting::Wheel(WheelMode::Steps),
        ),
        (fixed(InputField::Rotation), InputSetting::Rotation(-10)),
        (
            fixed(InputField::DynamicSensitivity),
            InputSetting::DynamicSensitivity(false),
        ),
        (
            fixed(InputField::SensitivityCurve),
            InputSetting::SensitivityCurve(SensitivityCurve::Classic),
        ),
        (
            can(InputField::ReceiverLamps, lamps),
            InputSetting::ReceiverLamps(on),
        ),
    ]));
    s
}

#[test]
fn a_mouse_can_be_turned_and_goes_further_when_it_is_fast() {
    let (rig, _) = page(viper_v4());
    let texts = [
        "Movement",
        "Rotation of the sensor",
        "-10 degrees",
        "Dynamic sensitivity",
        "Left lamp of the receiver",
        "Right lamp of the receiver",
    ];
    shows("viper", &rig, &texts);
    // What is said of the lamps is said once.
    let told = "What the small light on the receiver tells you";
    assert_eq!(painted(&rig).iter().filter(|t| *t == told).count(), 1);
    let off = LampShows::Nothing;
    let lamps = [LampShows::Battery, LampShows::DpiStage, off];
    for (name, asks) in [
        (
            "How the wheel turns: In fine steps",
            InputSetting::Wheel(WheelMode::FineSteps),
        ),
        (
            "Dynamic sensitivity",
            InputSetting::DynamicSensitivity(true),
        ),
        (
            "Curve of dynamic sensitivity: Jump",
            InputSetting::SensitivityCurve(SensitivityCurve::Jump),
        ),
        (
            "Middle lamp of the receiver: DPI stage",
            InputSetting::ReceiverLamps(lamps),
        ),
    ] {
        let (mut rig, fake) = page(viper_v4());
        rig.click(name);
        assert_eq!(fake.sets(), [asks], "{name}");
    }
}

#[test]
fn the_slider_of_the_rotation_has_a_place_for_each_degree() {
    let mut s = viper_v4();
    let all = s.settings.as_mut().unwrap();
    all.offers.retain(|o| o.field == InputField::Rotation);
    let (mut rig, fake) = page(s);
    rig.drag_slider_to_the_end();
    assert_eq!(fake.sets(), [], "nothing is sent while the thumb is held");
    rig.release_slider();
    assert_eq!(fake.sets(), [InputSetting::Rotation(44)]);
    let (rig, _) = page(failed(viper_v4(), InputSetting::Rotation(5)));
    let text = "Razer Viper V4 Pro did not confirm the change. Still -10 degrees.";
    let said = painted(&rig).into_iter().any(|t| t.starts_with(text));
    assert!(said, "{:#?}", painted(&rig));
}

/// A keyboard with everything that only a few have, opened by its owner.
fn rare_keyboard() -> InputSnapshot {
    let mut s = keyboard();
    s.peripheral.name = Some("Razer BlackWidow V4 Pro 75%".to_owned());
    let minutes = vec![0, 60, 120, 180, 300, 600, 900];
    let more = |more, limits, value| {
        (
            can(InputField::More(more), limits),
            InputSetting::More(more, value),
        )
    };
    s.settings = Some(settings(&[
        more(More::Dial, Limits::Choices((0..9).collect()), 0),
        more(More::TunedPresses, Limits::Fixed, 0),
        more(More::DimOnBattery, Limits::Choices(minutes), 300),
    ]));
    s
}

#[test]
fn what_only_few_keyboards_have_can_be_chosen() {
    let texts = ["What the dial does", "Key presses made for typing"];
    let (rig, _) = page(rare_keyboard());
    shows("rare", &rig, &texts);
    shows("rare", &rig, &["Light gets darker, on the battery"]);
    // The maker's app can have set a time that is not offered here.
    let mut other = rare_keyboard();
    let time = InputField::More(More::DimOnBattery);
    let values = &mut other.settings.as_mut().unwrap().values;
    values.insert(
        time,
        read(WriteState::Confirmed(InputSetting::More(
            More::DimOnBattery,
            240,
        ))),
    );
    assert!(
        painted(&page(other).0)
            .iter()
            .any(|t| t.contains("After 4 minutes"))
    );
    for (name, more, value) in [
        ("What the dial does: Zoom", More::Dial, 5),
        ("Key presses made for typing", More::TunedPresses, 1),
        (
            "Light gets darker, on the battery: Never",
            More::DimOnBattery,
            0,
        ),
    ] {
        let (mut rig, fake) = page(rare_keyboard());
        rig.click(name);
        let asked = InputSetting::More(more, value);
        assert_eq!(fake.sets(), [asked], "{name}: {:#?}", painted(&rig));
    }
}

#[cfg(feature = "snapshots")]
#[test]
fn the_pages_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, s, height) in [
            ("popular_hero", g502_hero(), 1400.0),
            ("popular_superlight_2", superlight_2(), 1200.0),
            ("popular_viper_4", viper_v4(), 1400.0),
            ("popular_rare", rare_keyboard(), 1000.0),
        ] {
            let mut rig = page_in(&Fake::with(vec![s]), mode);
            rig.resize(1140.0, height, 1.0);
            rig.snapshot(&format!("{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
        let (mut rig, _) = buttons_in(&g502_hero(), mode);
        rig.resize(1140.0, 1100.0, 1.0);
        rig.snapshot(&format!("popular_buttons_{theme}"));
        results.extend(rig.take_snapshot_results());
        rig.click("Layer 2");
        rig.advance_ms(300);
        rig.snapshot(&format!("popular_layer_{theme}"));
        results.extend(rig.take_snapshot_results());
    }
}
