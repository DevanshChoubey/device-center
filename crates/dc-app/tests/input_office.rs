//! The page of a Logitech mouse or keyboard of an office, by Bluetooth or with a receiver.
//!
//! derived-doc: the texts and the made-up values are the mock's (design/mock/logitech-office.js, approved 2026-12-24 by the
//! coordinator, under the owner's delegation). The service is a fake one. Not tested on hardware.

mod rig;

use dc_api::input_devices::{
    Dpi, InputField, InputSetting, InputSnapshot, InputState, KeyLight, Limits, NEVER_FREED, Offer,
    WheelMode,
};
use dc_api::peripherals::Kind;
#[cfg(feature = "snapshots")]
use rig::ThemeMode;
use rig::inputs::*;

const TAKEN: &str =
    "another program has taken this wheel over, so its direction can only be read here";

/// `s` with these settings, none of which anybody has tried.
fn having(mut s: InputSnapshot, all: &[(Offer, InputSetting)]) -> InputSnapshot {
    let mut settings = settings(all);
    settings.not_tried = all.iter().map(|(o, _)| o.field).collect();
    s.settings = Some(settings);
    s
}

/// An MX Master 3S by Bluetooth whose wheel is freed at `release`. `taken`: another program has its wheels.
fn master(release: u8, taken: bool) -> InputSnapshot {
    let mut s = charged(device(7, "Logitech MX Master 3S", Kind::Mouse, false), 60);
    s.by_bluetooth = true;
    let dpi = Limits::Dpi {
        fewest: 1,
        min: 200,
        max: 8000,
        step: 50,
        stages: 1,
    };
    let releases = (2..=49).chain([u16::from(NEVER_FREED)]).collect();
    let direction = |field, kept| Offer {
        read_only: taken.then(|| TAKEN.to_owned()),
        kept,
        ..can(field, Limits::Fixed)
    };
    having(
        s,
        &[
            (
                can(InputField::Dpi, dpi),
                InputSetting::Dpi(Dpi { x: 1000, y: 1000 }),
            ),
            (
                can(InputField::Wheel, Limits::Fixed),
                InputSetting::Wheel(WheelMode::Steps),
            ),
            (
                can(InputField::WheelRelease, Limits::Choices(releases)),
                InputSetting::WheelRelease(release),
            ),
            (
                direction(InputField::ScrollReversed, false),
                InputSetting::ScrollReversed(false),
            ),
            (
                direction(InputField::ThumbWheelReversed, true),
                InputSetting::ThumbWheelReversed(false),
            ),
        ],
    )
}

fn ergo() -> InputSnapshot {
    let s = charged(device(8, "Logitech MX Ergo", Kind::Mouse, false), 45);
    let limits = Limits::Range {
        min: 20,
        max: 195,
        step: 1,
    };
    let speed = InputSetting::PointerSpeed(105);
    having(s, &[(can(InputField::PointerSpeed, limits), speed)])
}

fn keys() -> InputSnapshot {
    let mut s = charged(device(9, "Logitech MX Keys S", Kind::Keyboard, false), 75);
    s.by_bluetooth = true;
    let fn_keys = can(InputField::FnKeysFirst, Limits::Fixed);
    having(s, &[(fn_keys, InputSetting::FnKeysFirst(false))])
}

/// An MX Keys S at its receiver, with a sensor for the light around it.
fn lit(light: KeyLight) -> InputSnapshot {
    let s = charged(device(9, "Logitech MX Keys S", Kind::Keyboard, false), 75);
    let levels = (0..8).map(KeyLight::Level);
    let all = [KeyLight::Automatic].into_iter().chain(levels);
    let choices = Limits::Choices(all.filter_map(KeyLight::number).collect());
    let mut offer = can(InputField::KeyLight, choices);
    offer.read_only = (light == KeyLight::SwitchedOff).then(|| {
        "another program switched the whole light off, so it can only be read here. Switch it on there first".to_owned()
    });
    let mut s = having(s, &[(offer, InputSetting::KeyLight(light))]);
    if let Some(settings) = &mut s.settings {
        settings.not_tried.clear();
    }
    s
}

// derived-doc: the texts are the mock's (design/mock/unblock.js, scene unb-light, approved 2026-12-24 by the coordinator,
// under the owner's delegation).
#[test]
fn the_light_of_the_keys_has_levels_and_the_way_back() {
    let (mut rig, fake) = page(lit(KeyLight::Level(5)));
    let texts = [
        "Lighting",
        "Light of the keys",
        "Automatic follows the light around the keyboard. A level stays until you choose something else.",
        "Automatic",
        "Off",
        "7",
    ];
    shows("light", &rig, &texts);
    rig.click("Light of the keys: Automatic");
    assert_eq!(fake.sets(), [InputSetting::KeyLight(KeyLight::Automatic)]);

    let (mut rig, fake) = page(lit(KeyLight::Automatic));
    rig.click("Light of the keys: Off");
    assert_eq!(fake.sets(), [InputSetting::KeyLight(KeyLight::Level(0))]);

    let failed = failed(
        lit(KeyLight::Automatic),
        InputSetting::KeyLight(KeyLight::Level(5)),
    );
    let (rig, _) = page(failed);
    let shown = painted(&rig);
    assert!(
        shown.iter().any(|t| t.contains("Still automatic")),
        "{shown:?}"
    );
}

#[test]
fn a_light_that_cannot_be_chosen_here_is_said_in_words() {
    let (rig, _) = page(lit(KeyLight::ByHand(5)));
    let shown = painted(&rig);
    let hand = "level 5, set with the keyboard's own keys";
    assert!(shown.iter().any(|t| t.contains(hand)), "{shown:?}");
    assert_eq!(rig.count("Light of the keys: Automatic"), 1);

    let (rig, _) = page(lit(KeyLight::SwitchedOff));
    shows("off", &rig, &["Switched off"]);
    assert_eq!(rig.count("Light of the keys: Automatic"), 0);
}

#[test]
fn a_mouse_by_bluetooth_has_its_wheels() {
    let (rig, _) = page(master(16, false));
    shows(
        "master",
        &rig,
        &[
            "Mouse \u{b7} Bluetooth",
            "DPI now",
            "How the wheel turns",
            "A fast turn frees the wheel",
            "16 quarter turns a second",
            "Scroll the other way",
            "Thumb wheel the other way",
            "A change here can be lost when it is switched off.",
        ],
    );
    // Every change of the page, so none is named.
    let note = "nobody has tried these changes on this model yet. A change counts only";
    assert!(
        painted(&rig).iter().any(|t| t.contains(note)),
        "{:?}",
        painted(&rig)
    );
    hides(
        "master",
        &rig,
        &["USB receiver", "Pointer speed", "Smart reel"],
    );
}

#[test]
fn each_control_asks_for_its_own_setting() {
    let asked = |s: InputSnapshot, name: &str| {
        let (mut rig, fake) = page(s);
        rig.click(name);
        fake.sets()
    };
    let reversed = [InputSetting::ScrollReversed(true)];
    assert_eq!(asked(master(16, false), "Scroll the other way"), reversed);
    let thumb = [InputSetting::ThumbWheelReversed(true)];
    assert_eq!(asked(master(16, false), "Thumb wheel the other way"), thumb);
    let fn_keys = [InputSetting::FnKeysFirst(true)];
    assert_eq!(asked(keys(), "F1 to F12 without Fn"), fn_keys);
    // The right end of the slider is "never", as the device has it.
    let (mut rig, fake) = page(master(16, false));
    let held = rig.drag_nth_slider_to_max(1);
    rig.release_at(held);
    assert_eq!(fake.sets(), [InputSetting::WheelRelease(NEVER_FREED)]);
    let (rig, _) = page(master(NEVER_FREED, false));
    shows("never", &rig, &["Never"]);
}

/// Everything of a device with these settings, which nobody has tried.
fn office(name: &str, kind: Kind, all: &[(Offer, InputSetting)]) -> InputSnapshot {
    having(charged(device(10, name, kind, false), 60), all)
}

fn holding(force: u8) -> InputSnapshot {
    let limits = Limits::Range {
        min: 1,
        max: 100,
        step: 1,
    };
    let steps = InputSetting::Wheel(WheelMode::Steps);
    let all = [
        (can(InputField::Wheel, Limits::Fixed), steps),
        (
            can(InputField::WheelForce, limits),
            InputSetting::WheelForce(force),
        ),
    ];
    office("Logitech MX Anywhere 3", Kind::Mouse, &all)
}

fn switched(on: bool) -> InputSnapshot {
    let offer = can(InputField::KeysLit, Limits::Fixed);
    let all = [(offer, InputSetting::KeysLit(on))];
    office("Logitech MX Keys", Kind::Keyboard, &all)
}

fn quick(on: bool) -> InputSnapshot {
    let rates = Limits::Choices(vec![125, 250, 500, 1000]);
    let all = [
        (
            can(InputField::PollingRate, rates),
            InputSetting::PollingRate(1000),
        ),
        (
            can(InputField::PerformanceMode, Limits::Fixed),
            InputSetting::PerformanceMode(on),
        ),
    ];
    office("Logitech G305", Kind::Mouse, &all)
}

// derived-doc: the texts are the mock's (design/mock/logitech-office.js, scenes in-office-force, -lit and -perf, approved
// 2026-12-25 by the coordinator, under the owner's delegation).
#[test]
fn the_force_of_the_wheel_the_whole_light_and_performance_mode_have_a_row() {
    let (mut rig, fake) = page(holding(50));
    let force = [
        "Wheel force",
        "How strongly the wheel holds between its steps",
        "50%",
    ];
    shows("force", &rig, &force);
    let held = rig.drag_nth_slider_to_max(0);
    rig.release_at(held);
    assert_eq!(fake.sets(), [InputSetting::WheelForce(100)]);

    let (mut rig, fake) = page(switched(true));
    let lit = [
        "Lighting",
        "Light of the keys",
        "Off: the keys stay dark, and the light keys of the keyboard do nothing.",
    ];
    shows("lit", &rig, &lit);
    rig.click("Light of the keys");
    assert_eq!(fake.sets(), [InputSetting::KeysLit(false)]);

    let (mut rig, fake) = page(quick(false));
    let mode = [
        "Connection and power",
        "Performance mode",
        "Reacts as fast as it can and uses more battery. Off saves the battery.",
    ];
    shows("quick", &rig, &mode);
    rig.click("Performance mode");
    assert_eq!(fake.sets(), [InputSetting::PerformanceMode(true)]);
}

#[test]
fn a_change_of_one_of_the_three_that_was_not_confirmed_says_what_it_still_is() {
    for (s, wanted, still) in [
        (holding(50), InputSetting::WheelForce(75), "Still 50%."),
        (switched(true), InputSetting::KeysLit(false), "Still On."),
        (
            quick(true),
            InputSetting::PerformanceMode(false),
            "Still On.",
        ),
    ] {
        let (rig, _) = page(failed(s, wanted));
        let shown = painted(&rig);
        assert!(shown.iter().any(|t| t.contains(still)), "{shown:?}");
    }
}

#[test]
fn a_wheel_another_program_has_is_only_shown() {
    let (rig, _) = page(master(16, true));
    let why = "Another program has taken this wheel over, so its direction can only be read here.";
    assert_eq!(painted(&rig).iter().filter(|t| t.contains(why)).count(), 2);
    assert_eq!(rig.count("Scroll the other way: On"), 0);
}

#[test]
fn a_pointer_speed_is_in_percent() {
    let (rig, _) = page(ergo());
    shows(
        "ergo",
        &rig,
        &[
            "Pointer",
            "Pointer speed",
            "105%",
            "Mouse \u{b7} USB receiver",
        ],
    );
    hides("ergo", &rig, &["DPI now", "Wheel"]);
}

#[test]
fn one_that_is_not_connected_has_no_receiver_to_plug_in() {
    let (rig, _) = page(away(master(16, false), InputState::Unplugged));
    let shown = painted(&rig);
    let has = |text: &str| shown.iter().any(|t| t.contains(text));
    assert!(has("The mouse is not connected."), "{shown:?}");
    assert!(has("asleep, off, out of reach or with another computer"));
    assert!(has("Changes are off until the mouse is connected."));
    assert!(!has("receiver") && !has("Plug it in") && !has("nplugged"));
}

#[cfg(feature = "snapshots")]
#[test]
fn the_pages_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    let scenes = [
        ("input_office", master(16, false), 1140.0),
        (
            "input_office_failed",
            failed(master(16, false), InputSetting::WheelRelease(30)),
            1140.0,
        ),
        ("input_office_taken", master(NEVER_FREED, true), 1140.0),
        (
            "input_office_gone",
            away(master(16, false), InputState::Unplugged),
            780.0,
        ),
        ("input_office_ergo", ergo(), 780.0),
        ("input_office_keys", keys(), 780.0),
        ("input_office_light", lit(KeyLight::Automatic), 780.0),
        (
            "input_office_light_by_hand",
            lit(KeyLight::ByHand(5)),
            780.0,
        ),
        ("input_office_force", holding(50), 780.0),
        ("input_office_lit", switched(true), 780.0),
        ("input_office_quick", quick(true), 780.0),
    ];
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, s, height) in &scenes {
            let fake = Fake::with(vec![s.clone()]);
            fake.0.lock().unwrap().read_ends = Some(Ok(()));
            let mut rig = page_in(&fake, mode);
            rig.resize(1140.0, *height, 1.0);
            rig.snapshot(&format!("{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}
