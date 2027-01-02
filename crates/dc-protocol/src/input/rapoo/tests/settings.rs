use dc_core::ReadError;
use dc_core::input::{LiftOff, Limits};

use super::*;

const DPI: InputField = InputField::DpiStages;
const RATE: InputField = InputField::PollingRate;

#[test]
fn a_vt2_says_all_its_settings() {
    let mut mouse = Mouse::vt2();
    for product in [0x1422, 0x4622] {
        let settings = mouse.read(product);
        let fields: Vec<InputField> = settings.offers.iter().map(|o| o.field).collect();
        assert_eq!(
            fields,
            [DPI, InputField::MotionSync, RATE, InputField::SleepAfter]
        );
        assert_eq!(value(&settings, DPI), Some(stages(&[1200, 1600, 800], 0)));
        assert_eq!(
            value(&settings, RATE),
            Some(InputSetting::PollingRate(2000))
        );
        let sync = value(&settings, InputField::MotionSync);
        assert_eq!(sync, Some(InputSetting::MotionSync(true)));
        let sleep = value(&settings, InputField::SleepAfter);
        assert_eq!(sleep, Some(InputSetting::SleepAfter(600)));
        // Others changed each of these on one.
        assert_eq!(settings.not_tried, []);
    }
    assert_eq!(mouse.changes, []);
}

#[test]
fn what_is_known_of_a_mouse_is_that_of_the_one_behind_the_receiver() {
    let mut mouse = Mouse::vt2();
    // A VT3 V2, with a sensor whose heights are known, behind the receiver of a VT2.
    mouse.says = 0x4662;
    let settings = mouse.read(0x1422);
    let height = value(&settings, InputField::LiftOff);
    assert_eq!(height, Some(InputSetting::LiftOff(LiftOff::Height(8))));
    assert_eq!(settings.not_tried.len(), settings.offers.len());
    let most = |s: &Settings| {
        let Limits::Dpi { max, .. } = s.offers[0].limits else {
            panic!("the first are the resolutions");
        };
        max
    };
    assert_eq!(most(&settings), 45_000);
    mouse.says = 0x4622;
    assert_eq!(most(&mouse.read(0x1422)), 26_000);
    // One that is not known is asked for nothing more.
    (mouse.says, mouse.asked) = (0x4427, 0);
    assert_eq!(mouse.read(0x1422), Settings::default());
    assert_eq!(mouse.asked, 1);
}

#[test]
fn a_change_goes_to_the_profile_in_use_with_everything_beside_it_as_it_was() {
    let mut mouse = Mouse::vt2().using(2);
    let set = InputSetting::PollingRate(1000);
    assert_eq!(mouse.set(0x1422, &set), Some(set));
    assert_eq!(mouse.changes, [(0x1080, bytes("01 03 ff ff"))]);
    mouse.changes.clear();
    let set = InputSetting::MotionSync(false);
    assert_eq!(mouse.set(0x1422, &set), Some(set));
    let set = InputSetting::SleepAfter(300);
    assert_eq!(mouse.set(0x1422, &set), Some(set));
    let written = [
        (0x1084, bytes("02 00 ff ff")),
        (0x10C0, bytes("04 08 05 03")),
    ];
    assert_eq!(mouse.changes, written);
    // The first profile has what it had.
    assert_eq!(
        (mouse.at(0x880), mouse.at(0x885), mouse.at(0x8C2)),
        (0x84, 1, 10)
    );
}

#[test]
fn only_the_stage_that_changes_is_written() {
    let mut mouse = Mouse::vt2();
    let set = stages(&[1200, 1650, 800], 0);
    assert_eq!(mouse.set(0x4622, &set), Some(set));
    let new = bytes("72 06");
    assert_eq!(mouse.changes, [(0x88A, new.clone()), (0x8CA, new)]);
    mouse.changes.clear();
    let set = stages(&[1200, 1650, 800], 2);
    assert_eq!(mouse.set(0x4622, &set), Some(set));
    assert_eq!(mouse.changes, [(0x898, bytes("02 00 00 00"))]);
    // Another number of stages, a resolution between two steps, and what it has already.
    for wrong in [stages(&[1200, 1650], 0), stages(&[1200, 1650, 810], 2)] {
        assert_eq!(mouse.set(0x4622, &wrong), None);
    }
    mouse.changes.clear();
    let same = stages(&[1200, 1650, 800], 2);
    assert_eq!(mouse.set(0x4622, &same), Some(same));
    assert_eq!(mouse.changes, []);
}

#[test]
fn a_height_is_counted_from_seven_tenths() {
    let mut mouse = Mouse::vt2();
    mouse.says = 0x4616;
    let set = InputSetting::LiftOff(LiftOff::Height(7));
    assert_eq!(mouse.set(0x1416, &set), Some(set));
    assert_eq!(mouse.changes, [(0x884, bytes("01 01 ff ff"))]);
    mouse.changes.clear();
    for wrong in [LiftOff::Height(18), LiftOff::Height(6), LiftOff::Low] {
        assert_eq!(mouse.set(0x1416, &InputSetting::LiftOff(wrong)), None);
    }
    // The sources do not agree on the older sensor.
    mouse.says = 0x4622;
    let set = InputSetting::LiftOff(LiftOff::Height(10));
    assert_eq!(mouse.set(0x1422, &set), None);
    assert_eq!(mouse.changes, []);
}

#[test]
fn a_mouse_of_the_first_hsdm_line_takes_its_resolutions_all_at_once() {
    let mut mouse = Mouse::vt9();
    let settings = mouse.read(0x1205);
    assert_eq!(value(&settings, DPI), Some(stages(&[400, 800, 1200], 1)));
    assert_eq!(
        value(&settings, RATE),
        Some(InputSetting::PollingRate(4000))
    );
    assert_eq!(settings.not_tried.len(), 4);
    let set = stages(&[400, 850, 1200], 1);
    assert_eq!(mouse.set(0x1205, &set), Some(set));
    let new = bytes("90 01 52 03 b0 04 40 06 80 0c 00 19 90 65 02 00");
    assert_eq!(mouse.changes, [(0x888, new.clone()), (0x8C8, new)]);
    mouse.changes.clear();
    let set = InputSetting::PollingRate(500);
    assert_eq!(mouse.set(0x1205, &set), Some(set.clone()));
    assert_eq!(mouse.changes, [(0x880, bytes("02 00 82 ff"))]);
    // No 8000, and by the cable it is not known which byte counts.
    assert_eq!(mouse.set(0x1205, &InputSetting::PollingRate(8000)), None);
    assert_eq!(mouse.set(0x4405, &set), None);
    assert_eq!(value(&mouse.read(0x4405), RATE), None);
}

#[test]
fn a_change_the_mouse_does_not_keep_is_not_done_and_is_sent_once() {
    let mut mouse = Mouse::vt2();
    mouse.fault = Fault::Forgetful;
    let after = mouse.set(0x1422, &InputSetting::PollingRate(1000));
    assert_eq!(after, Some(InputSetting::PollingRate(2000)));
    assert_eq!(mouse.changes.len(), 1);
}

#[test]
fn answers_that_come_one_too_late_are_not_believed() {
    for product in [0x1422, 0x4622] {
        let mut mouse = Mouse::vt2();
        mouse.fault = Fault::Late;
        let settings = mouse.read(product);
        assert_eq!(settings.offers, [], "{product:04x}");
        assert!(settings.values.iter().all(|v| v.1.is_err()));
        assert_eq!(mouse.changes, []);
    }
}

#[test]
fn a_mouse_that_sleeps_says_that_and_nothing_is_written() {
    for fault in [Fault::Asleep, Fault::Busy] {
        let mut mouse = Mouse::vt2();
        let known = mouse.read(0x1422);
        mouse.fault = fault;
        let settings = mouse.read(0x1422);
        assert_eq!(settings.values, [(DPI, Err(ReadError::NotConnected))]);
        let wanted = InputSetting::PollingRate(1000);
        let dialog = change(model(0x1422), 0, &known, &wanted).unwrap();
        let after = mouse.talk(model(0x1422), dialog);
        assert_eq!(after.values, [(RATE, Err(ReadError::NotConnected))]);
        assert_eq!(mouse.changes, []);
    }
}

#[test]
fn a_memory_that_fits_no_such_mouse_is_not_believed_and_not_written() {
    // A rate, a stage behind the last, a resolution above the sensor's, motion sync, a height, and a ninth profile.
    let wrong = [
        (0x880, 0x03),
        (0x898, 0x03),
        (0x889, 0xFF),
        (0x885, 0x02),
        (0x884, 0x0C),
        (0x10C, 0x08),
    ];
    for (address, byte) in wrong {
        let mut mouse = Mouse::vt2();
        let known = mouse.read(0x1422);
        mouse.memory.insert(address, byte);
        let settings = mouse.read(0x1422);
        assert_eq!(settings.offers, [], "{address:x}");
        assert_eq!(settings.values, [(DPI, Err(ReadError::NotReported))]);
        let wanted = InputSetting::SleepAfter(120);
        let dialog = change(model(0x1422), 0, &known, &wanted).unwrap();
        mouse.talk(model(0x1422), dialog);
        assert_eq!(mouse.changes, [], "{address:x}");
    }
}

#[test]
fn a_time_that_is_no_time_is_not_shown_and_one_of_another_program_stays_a_choice() {
    let mut mouse = Mouse::vt2();
    mouse.memory.insert(0x8C2, 0xFF);
    let settings = mouse.read(0x1422);
    assert_eq!(value(&settings, InputField::SleepAfter), None);
    assert_eq!(
        value(&settings, RATE),
        Some(InputSetting::PollingRate(2000))
    );
    mouse.memory.insert(0x8C2, 50);
    let settings = mouse.read(0x1422);
    let now = InputSetting::SleepAfter(3000);
    assert_eq!(value(&settings, InputField::SleepAfter), Some(now.clone()));
    assert!(settings.offers.iter().any(|o| o.takes(&now)));
}

/// A mouse with Realtek's chip does not tell which profile is in use. What is read and changed is the first one, that is said, and
/// no stage passes as the one in use.
#[test]
fn a_realtek_mouse_shows_and_changes_its_first_profile_and_says_so() {
    let mut mouse = Mouse::vt9();
    let settings = mouse.read(0x1205);
    assert!(settings.stage_by_button);
    let words = crate::input::settings::left_out(model(0x1205)).unwrap();
    assert!(
        words.starts_with("These are the settings of the first profile."),
        "{words}"
    );
    assert_eq!(crate::input::settings::left_out(model(0x1422)), None);
    // Another stage is not chosen from here.
    let other = stages(&[400, 800, 1200], 2);
    assert!(settings.moves_stage(&other));
    assert!(!Mouse::vt2().read(0x1422).stage_by_button);
}
