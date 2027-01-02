use dc_core::ReadError;
use dc_core::input::{LiftOff, Limits};

use super::*;

const DPI: InputField = InputField::DpiStages;
const RATE: InputField = InputField::PollingRate;

/// The setting as the only change that is wanted, and what the mouse was told.
fn told(mouse: &mut Mouse, ids: (u16, u16), wanted: &InputSetting) -> Vec<(u16, Vec<u8>)> {
    mouse.changes.clear();
    assert_eq!(mouse.set(ids, wanted).as_ref(), Some(wanted));
    std::mem::take(&mut mouse.changes)
}

#[test]
fn an_inca_says_all_its_settings() {
    let mut mouse = Mouse::inca();
    let settings = mouse.read(INCA);
    let expected = [
        InputSetting::Profile(0),
        stages(&[400, 2000, 1600, 3200, 6400], 1),
        InputSetting::LiftOff(LiftOff::Height(10)),
        InputSetting::StraightLines(false),
        InputSetting::MotionSync(false),
        InputSetting::RippleControl(false),
        InputSetting::PollingRate(4000),
        InputSetting::SleepAfter(60),
        InputSetting::Debounce(0),
    ];
    let said: Vec<InputSetting> = settings
        .values
        .iter()
        .map(|v| v.1.clone().unwrap())
        .collect();
    assert_eq!(said, expected);
    // Nobody is known to have changed anything on one.
    assert_eq!(settings.not_tried.len(), expected.len());
    assert_eq!(mouse.changes, []);
}

#[test]
fn a_change_is_one_report_for_the_profile_in_use() {
    let mut mouse = Mouse::inca();
    mouse.profile = 3;
    for (wanted, sent) in [
        (InputSetting::PollingRate(8000), (0x0100, "03 80")),
        (InputSetting::LiftOff(LiftOff::Height(7)), (0x0108, "03 87")),
        (InputSetting::StraightLines(true), (0x0104, "03 01")),
        (InputSetting::MotionSync(true), (0x0109, "03 01")),
        (InputSetting::RippleControl(true), (0x010A, "03 01")),
        (InputSetting::SleepAfter(1800), (0x0007, "03 07 08")),
        (InputSetting::Debounce(4), (0x0008, "03 04")),
    ] {
        let sent = [(sent.0, bytes(sent.1))];
        assert_eq!(told(&mut mouse, INCA, &wanted), sent);
        // It has it already.
        assert_eq!(told(&mut mouse, INCA, &wanted), []);
    }
}

#[test]
fn stages_go_out_all_together_and_the_one_in_use_always_exists() {
    let mut mouse = Mouse::inca();
    let new = stages(&[400, 850, 1600, 3200, 6400], 1);
    let sent = "01 05 01 90 01 90 03 52 03 52 06 40 06 40 0c 80 0c 80 19 00 19";
    assert_eq!(told(&mut mouse, INCA, &new), [(0x0101, bytes(sent))]);
    // The last one is used, and then there are fewer.
    let last = stages(&[400, 850, 1600, 3200, 6400], 4);
    assert_eq!(told(&mut mouse, INCA, &last), [(0x0102, bytes("01 05"))]);
    let fewer = stages(&[400, 800], 0);
    let sent = [
        (0x0102, bytes("01 01")),
        (0x0101, bytes("01 02 01 90 01 90 03 20 03 20")),
    ];
    assert_eq!(told(&mut mouse, INCA, &fewer), sent);
    // More, and the new one is used.
    let more = stages(&[400, 800, 1600], 2);
    let sent = [
        (0x0101, bytes("01 03 01 90 01 90 03 20 03 20 06 40 06 40")),
        (0x0102, bytes("01 03")),
    ];
    assert_eq!(told(&mut mouse, INCA, &more), sent);
    // Six, one above its sensor, and one between two steps.
    for wrong in [&[400; 6][..], &[30_050], &[410]] {
        assert_eq!(mouse.set(INCA, &stages(wrong, 0)), None);
    }
}

#[test]
fn two_directions_differ_only_where_the_mouse_has_that_on() {
    let own = InputSetting::DpiStages(DpiStages {
        stages: vec![Dpi { x: 800, y: 400 }],
        active: 0,
    });
    let mut mouse = Mouse::inca();
    assert_eq!(mouse.set(INCA, &own), None);
    assert_eq!(mouse.changes, []);
    mouse.says.insert(0x018D, bytes("01"));
    assert_eq!(mouse.set(INCA, &own), Some(own));
}

#[test]
fn a_wlmouse_has_six_stages_a_byte_more_with_its_height_and_can_stay_awake() {
    let mut mouse = Mouse::huan();
    let settings = mouse.read(HUANS);
    let sleep = value(&settings, InputField::SleepAfter);
    assert_eq!(sleep, Some(InputSetting::SleepAfter(0)));
    // Its author changed everything on one.
    assert_eq!(settings.not_tried, []);
    let height = InputSetting::LiftOff(LiftOff::Height(20));
    assert_eq!(
        told(&mut mouse, HUANS, &height),
        [(0x0108, bytes("01 02 03"))]
    );
    let minute = InputSetting::SleepAfter(60);
    assert_eq!(
        told(&mut mouse, HUANS, &minute),
        [(0x0007, bytes("01 00 3c"))]
    );
    let never = InputSetting::SleepAfter(0);
    assert_eq!(
        told(&mut mouse, HUANS, &never),
        [(0x0007, bytes("01 ff ff"))]
    );
    let six = stages(&[400, 800, 1200, 1600, 2400, 3200], 5);
    assert_eq!(told(&mut mouse, HUANS, &six).len(), 2);
    // An Inca can not be kept awake.
    assert_eq!(Mouse::inca().set(INCA, &never), None);
}

#[test]
fn what_is_offered_is_what_its_maker_offers_for_the_mouse_and_its_link() {
    let mut mouse = Mouse::huan();
    let rates = |s: &Settings| {
        let offer = s.offers.iter().find(|o| o.field == RATE).unwrap();
        let Limits::Choices(all) = &offer.limits else {
            panic!("the rates are choices");
        };
        (all[0], *all.last().unwrap())
    };
    assert_eq!(rates(&mouse.read(HUANS)), (125, 8000));
    // The receiver of WLmouse's that has 1000, now at 4000 because of another receiver.
    let settings = mouse.read((0x36A7, 0xA882));
    assert_eq!(rates(&settings), (125, 4000));
    assert_eq!(
        value(&settings, RATE),
        Some(InputSetting::PollingRate(4000))
    );
    assert_eq!(
        mouse.set((0x36A7, 0xA882), &InputSetting::PollingRate(2000)),
        None
    );
    // A Beast Mini has no height of 0.7 mm and a sensor up to 26000.
    mouse.paired = bytes("00 00 36 a7 a8 86");
    mouse.says.insert(0x0188, bytes("01 03"));
    let settings = mouse.read((0x36A7, 0xA882));
    let limits = |f| {
        &settings
            .offers
            .iter()
            .find(|o| o.field == f)
            .unwrap()
            .limits
    };
    assert_eq!(limits(InputField::LiftOff), &Limits::Choices(vec![10, 20]));
    assert!(matches!(limits(DPI), Limits::Dpi { max: 26_000, .. }));
    // One that is not listed is not asked for its settings.
    mouse.paired = bytes("00 00 36 a7 12 34");
    assert_eq!(mouse.read(HUANS), Settings::default());
}

#[test]
fn after_another_profile_the_mouse_links_again_and_is_waited_for() {
    let mut mouse = Mouse::inca();
    let set = InputSetting::Profile(2);
    assert_eq!(told(&mut mouse, INCA, &set), [(0x0005, vec![3])]);
    mouse.fault = Fault::Links(2);
    let set = InputSetting::Profile(1);
    assert_eq!(told(&mut mouse, INCA, &set), [(0x0005, vec![2])]);
    assert_eq!(mouse.set(INCA, &InputSetting::Profile(3)), None);
}

#[test]
fn a_change_the_mouse_does_not_keep_is_not_done_and_is_sent_once() {
    let mut mouse = Mouse::inca();
    mouse.fault = Fault::Forgetful;
    let after = mouse.set(INCA, &InputSetting::PollingRate(1000));
    assert_eq!(after, Some(InputSetting::PollingRate(4000)));
    assert_eq!(mouse.changes.len(), 1);
}

#[test]
fn an_older_answer_is_never_taken_for_a_value() {
    let mut mouse = Mouse::inca();
    let right = mouse.read(INCA);
    mouse.fault = Fault::Older;
    assert_eq!(mouse.read(INCA), right);
}

#[test]
fn a_mouse_that_sleeps_says_that_and_nothing_is_sent() {
    let mut mouse = Mouse::inca();
    let known = mouse.read(INCA);
    mouse.fault = Fault::Asleep;
    assert_eq!(
        mouse.read(INCA).values,
        [(RATE, Err(ReadError::NotConnected))]
    );
    let wanted = InputSetting::MotionSync(true);
    let dialog = change(model(INCA.0, INCA.1), 0, &known, &wanted).unwrap();
    let after = mouse.talk(dialog);
    let away = [(InputField::MotionSync, Err(ReadError::NotConnected))];
    assert_eq!(after.values, away);
    assert_eq!(mouse.changes, []);
    // A receiver that answers for a mouse that is gone says profile 0.
    (mouse.fault, mouse.profile) = (Fault::None, 0);
    assert_eq!(
        mouse.read(INCA).values,
        [(RATE, Err(ReadError::NotConnected))]
    );
}

#[test]
fn what_makes_no_sense_is_not_shown_and_a_setting_it_does_not_have_is_not_offered() {
    let mut mouse = Mouse::inca();
    for (question, wrong, field) in [
        (0x0180, "03", RATE),
        (0x0181, "07 03 20 03 20", DPI),
        (0x0181, "01 00 00 00 00", DPI),
        (0x0182, "06", DPI),
        (0x0189, "02", InputField::MotionSync),
        (0x0188, "00", InputField::LiftOff),
        (0x0087, "ff 00", InputField::SleepAfter),
        (0x0088, "10", InputField::Debounce),
    ] {
        let mut wrong_one = Mouse::inca();
        wrong_one.says.insert(question, bytes(wrong));
        let settings = wrong_one.read(INCA);
        assert_eq!(value(&settings, field), None, "{question:04x} {wrong}");
        assert_eq!(settings.values.len(), 9);
    }
    mouse.says.remove(&0x018A);
    let settings = mouse.read(INCA);
    assert_eq!(settings.values.len(), 8);
    assert_eq!(mouse.set(INCA, &InputSetting::RippleControl(true)), None);
}

/// `ak4duy/lamzu-hub-linux` `f0755ac6` changed every setting on the mouse that says 0040, not on the older Thorn V2.
#[test]
fn only_the_thorn_v2_that_was_tried_counts_as_tried() {
    for (paired, tried) in [("00 00 37 b0 00 40", true), ("00 00 37 b0 00 21", false)] {
        let mut mouse = Mouse::inca();
        mouse.paired = bytes(paired);
        let settings = mouse.read((0x37B0, 0x002E));
        assert_eq!(settings.not_tried.is_empty(), tried, "{paired}");
    }
}
