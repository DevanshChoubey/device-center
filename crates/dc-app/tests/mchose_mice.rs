//! The page of an MCHOSE mouse. It has the rows that other mice have, and two switches of its sensor (derived-doc:
//! `design/mock/unblock.js`, scenes unb-sync, approved 2026-12-26 by the coordinator, under the owner's delegation).
//!
//! The reasons are those of `dc-protocol`, `input/mchose/settings.rs`. The values are made up. The service is a fake one that
//! keeps what it was asked. Not tested on hardware.

#![expect(
    clippy::unwrap_used,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use dc_api::input_devices::{
    InputField, InputSetting, InputSnapshot, LiftOff, Limits, More, SensorMode, rotation_number,
};
use dc_api::peripherals::Kind;
#[cfg(feature = "snapshots")]
use rig::ThemeMode;
use rig::inputs::*;

const NO_MODEL: &str = "through its receiver this mouse does not say which model it is, and how high it goes depends on that; it can \
                        be changed with the cable";

fn dpi() -> Limits {
    Limits::Dpi {
        min: 200,
        max: 42_000,
        step: 1,
        stages: 6,
        fewest: 1,
    }
}

fn mchose(name: &str, first: Vec<(dc_api::input_devices::Offer, InputSetting)>) -> InputSnapshot {
    let minutes = Limits::Range {
        min: 0,
        max: 6000,
        step: 60,
    };
    let ms = Limits::Range {
        min: 0,
        max: 20,
        step: 1,
    };
    let rates = Limits::Choices(vec![125, 500, 1000, 2000, 4000, 8000]);
    let mut all = first;
    all.extend([
        (
            can(InputField::PollingRate, rates),
            InputSetting::PollingRate(2000),
        ),
        (
            can(InputField::SleepAfter, minutes),
            InputSetting::SleepAfter(180),
        ),
        (can(InputField::Debounce, ms), InputSetting::Debounce(8)),
        (
            can(InputField::StraightLines, Limits::Fixed),
            InputSetting::StraightLines(false),
        ),
        (
            can(InputField::MotionSync, Limits::Fixed),
            InputSetting::MotionSync(true),
        ),
        (
            can(InputField::RippleControl, Limits::Fixed),
            InputSetting::RippleControl(false),
        ),
    ]);
    let mut s = charged(device(9, name, Kind::Mouse, false), 85);
    s.settings = Some(settings(&all));
    s
}

/// An A7 V2 Ultra: three heights.
fn a7_v2() -> InputSnapshot {
    let heights = Limits::Choices(
        [LiftOff::Low, LiftOff::Medium, LiftOff::High]
            .map(LiftOff::number)
            .to_vec(),
    );
    let first = vec![
        (
            can(InputField::DpiStages, dpi()),
            stages(&[400, 800, 1600], 1),
        ),
        (
            can(InputField::LiftOff, heights),
            InputSetting::LiftOff(LiftOff::Medium),
        ),
    ];
    mchose("MCHOSE A7 V2 Ultra", first)
}

/// An A7 V2 Ultra+ with the two rows of 2026-12-29 (`unb-turn`), turned by this and in this mode.
fn turned(degrees: i8, mode: SensorMode) -> InputSnapshot {
    let mut s = a7_v2();
    let (min, max) = (rotation_number(-30), rotation_number(30));
    let modes = SensorMode::OF_MCHOSE.map(SensorMode::number).to_vec();
    s.peripheral.name = Some("MCHOSE A7 V2 Ultra+".to_owned());
    let added = settings(&[
        (
            can(InputField::Rotation, Limits::Range { min, max, step: 1 }),
            InputSetting::Rotation(degrees),
        ),
        (
            can(InputField::SensorMode, Limits::Choices(modes)),
            InputSetting::SensorMode(mode),
        ),
    ]);
    let all = s.settings.as_mut().unwrap();
    all.offers.extend(added.offers);
    all.values.extend(added.values);
    s
}

// `unb-turn`, `unb-turn-set`.
#[test]
fn the_sensor_can_be_turned_and_has_three_modes() {
    let (mut rig, fake) = page(turned(-5, SensorMode::Esports));
    let texts = [
        "Rotation of the sensor",
        "-5 degrees",
        "Performance mode",
        "How hard the sensor works. The names are the maker's. A faster one can use more battery.",
        "Performance",
        "eSports",
        "Ultra",
    ];
    shows("both", &rig, &texts);
    let all = painted(&rig).join("\n");
    assert!(
        all.contains("No source says to which side + turns"),
        "{all}"
    );
    rig.click("Performance mode: Ultra");
    let ultra = InputSetting::SensorMode(SensorMode::Ultra);
    assert_eq!(fake.sets(), [ultra]);

    let (mut rig, fake) = page(turned(0, SensorMode::Performance));
    shows("straight", &rig, &["Not turned"]);
    // After that of the debounce.
    rig.resize(1140.0, 1500.0, 1.0);
    let slider = rig.sliders()[1].0;
    rig.click_at(slider.right_center() - egui::vec2(10.0, 0.0));
    let most = InputSetting::Rotation(30);
    assert_eq!(fake.sets(), [most]);
}

// The same two rows with the names of another maker, and its long range beside the polling rate.
#[test]
fn an_atk_mouse_has_modes_of_its_own_and_a_long_range() {
    let modes = SensorMode::OF_ATK.map(SensorMode::number).to_vec();
    let far = |on: bool| InputSetting::More(More::LongRange, on.into());
    let first = vec![
        (
            can(InputField::DpiStages, dpi()),
            stages(&[400, 800, 1600], 1),
        ),
        (
            can(InputField::SensorMode, Limits::Choices(modes)),
            InputSetting::SensorMode(SensorMode::Competitive),
        ),
        (
            can(
                InputField::More(More::LongRange),
                Limits::Choices(vec![0, 1]),
            ),
            far(false),
        ),
    ];
    let (mut rig, fake) = page(mchose("ATK F1 PRO MAX", first));
    let texts = [
        "Performance mode",
        "Basic",
        "Competitive",
        "Competitive Max",
        "Long range",
        "For playing far away from the receiver. The maker calls it Ultra Long Range Mode",
    ];
    shows("rows", &rig, &texts);
    rig.switch_and_step("Long range");
    assert_eq!(fake.sets(), [far(true)]);
}

/// A V3 mouse behind its receiver.
fn v3() -> InputSnapshot {
    let mut list = can(InputField::DpiStages, dpi());
    list.read_only = Some(NO_MODEL.to_owned());
    let mut s = mchose(
        "MCHOSE 8K receiver of a V3 mouse",
        vec![(list, stages(&[400, 800], 1))],
    );
    let settings = s.settings.as_mut().unwrap();
    settings.not_tried = vec![
        InputField::PollingRate,
        InputField::SleepAfter,
        InputField::Debounce,
        InputField::StraightLines,
        InputField::MotionSync,
        InputField::RippleControl,
    ];
    s
}

#[test]
fn a_mouse_has_the_rows_that_others_have() {
    let (mut rig, fake) = page(a7_v2());
    shows(
        "a7",
        &rig,
        &["Lift-off distance", "Polling rate", "Debounce"],
    );
    rig.click("Lift-off distance: High");
    assert_eq!(fake.sets(), [InputSetting::LiftOff(LiftOff::High)]);
}

#[test]
fn a_receiver_that_does_not_name_its_mouse_says_why_the_dpi_stays() {
    let (rig, _) = page(v3());
    let all = painted(&rig).join("\n");
    assert!(all.contains("which model it is"), "{all}");
    assert!(all.contains("nobody has tried"), "{all}");
    assert!(!rig.has("Add or change\u{2026}"));
}

#[test]
#[cfg(not(windows))]
fn a_mouse_that_is_left_alone_says_why_on_its_page() {
    let mut s = device(9, "MCHOSE A7e", Kind::Mouse, true);
    s.ids = (0x3837, 0x4012);
    s.state = dc_api::input_devices::InputState::NoAccess;
    let (rig, _) = page(s);
    let all = painted(&rig).join("\n");
    assert!(
        all.contains("does not open this mouse on this computer yet"),
        "{all}"
    );
    assert!(all.contains("Check my device"), "{all}");
    assert!(!all.contains("60-device-center"), "{all}");
}

// Beside the straight lines, each with what it is for.
#[test]
fn the_switches_of_the_sensor_are_with_the_movement() {
    let (mut rig, fake) = page(a7_v2());
    let texts = [
        "Movement",
        "Straight lines",
        "Motion sync",
        "Reads the sensor in step with the reports to the computer, so the pointer moves more evenly.",
        "Ripple control",
        "Smooths small trembling of the pointer at a high DPI. The pointer can follow a little later.",
    ];
    shows("the sensor", &rig, &texts);
    rig.switch_and_step("Motion sync");
    assert_eq!(fake.sets(), [InputSetting::MotionSync(false)]);
    let (mut rig, fake) = page(a7_v2());
    rig.switch_and_step("Ripple control");
    assert_eq!(fake.sets(), [InputSetting::RippleControl(true)]);
}

#[cfg(feature = "snapshots")]
#[test]
fn the_page_looks_like_the_mock() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        let mut rig = page_in(&Fake::with(vec![a7_v2()]), mode);
        rig.resize(1140.0, 1300.0, 1.0);
        rig.snapshot(&format!("mchose_mouse_{theme}"));
        results.extend(rig.take_snapshot_results());
        let turned = turned(-5, SensorMode::Esports);
        let mut rig = page_in(&Fake::with(vec![turned]), mode);
        rig.resize(1140.0, 1500.0, 1.0);
        rig.snapshot(&format!("mchose_mouse_turned_{theme}"));
        results.extend(rig.take_snapshot_results());
    }
}
