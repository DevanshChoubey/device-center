use super::*;

#[test]
fn a_mouse_is_read_through_its_receiver_and_by_its_cable() {
    for (product, rate, most) in [(AIR, 4000, 8000), (O3, 1000, 1000)] {
        let known = Mouse::o3().read(product);
        let expected = [
            stages(&[400, 800, 1600], 2),
            InputSetting::PollingRate(rate),
            InputSetting::LiftOff(LiftOff::Height(10)),
            InputSetting::MotionSync(true),
            InputSetting::SleepAfter(300),
        ];
        assert_eq!(values(&known), expected);
        assert_eq!(known.not_tried.len(), 0);
        assert!(known.stage_by_button);
        let Limits::Choices(rates) = &known.offers[1].limits else {
            panic!("the rates are choices");
        };
        assert_eq!(rates.last(), Some(&most));
    }
}

#[test]
fn a_change_is_one_report_with_everything_beside_it_as_it_was() {
    for (setting, sent) in [
        (InputSetting::PollingRate(8000), "bb 0e 02 1f 40"),
        (InputSetting::LiftOff(LiftOff::Height(7)), "bb 09 01 00"),
        (InputSetting::MotionSync(false), "bb 15 01 00"),
        (
            InputSetting::SleepAfter(0),
            "bb 04 08 00 00 00 00 00 00 ea 60",
        ),
        (
            InputSetting::SleepAfter(3600),
            "bb 04 08 00 36 ee 80 00 00 ea 60",
        ),
        // The third stage that is on is in the fourth place, and has two colours of its own.
        (
            stages(&[400, 800, 3200], 2),
            "bb 0f 09 03 0c 80 00 ff 00 00 ff 01",
        ),
    ] {
        let mut mouse = Mouse::o3();
        assert_eq!(mouse.set(AIR, &setting), Some(setting));
        assert_eq!(mouse.changes, [bytes(sent)]);
    }
    let mut mouse = Mouse::o3();
    let slower = InputSetting::PollingRate(500);
    assert_eq!(mouse.set(O3, &slower), Some(slower));
    assert_eq!(mouse.changes, [bytes("bb 0d 02 01 f4")]);
}

// What can be sent is the stage it begins with, and the answer is the one in use.
#[test]
fn the_stage_in_use_is_not_changed() {
    let mut mouse = Mouse::o3();
    let known = mouse.read(AIR);
    assert!(known.moves_stage(&stages(&[400, 800, 1600], 0)));
    let dialog = change(model(AIR), 0, &known, &stages(&[400, 800, 1600], 0));
    if let Some(dialog) = dialog {
        assert_eq!(mouse.talk(dialog), Settings::default());
    }
    assert_eq!(mouse.changes.len(), 0);
}

#[test]
fn a_change_the_mouse_does_not_keep_is_not_shown_and_not_sent_twice() {
    let mut mouse = Mouse::o3();
    mouse.fault = Fault::Forgetful;
    let after = mouse.set(AIR, &InputSetting::MotionSync(false));
    assert_eq!(after, Some(InputSetting::MotionSync(true)));
    assert_eq!(mouse.changes.len(), 1);
}

#[test]
fn a_mouse_that_is_not_there_is_not_changed() {
    for fault in [Fault::Asleep, Fault::Gone] {
        for product in [AIR, O3] {
            let mut mouse = Mouse::o3();
            let known = mouse.read(product);
            mouse.fault = fault;
            let wanted = InputSetting::PollingRate(125);
            let dialog = change(model(product), 0, &known, &wanted).unwrap();
            let after = mouse.talk(dialog);
            let none = [(InputField::PollingRate, Err(ReadError::NoReply))];
            assert_eq!(after.values, none);
            assert_eq!(mouse.changes.len(), 0);
        }
    }
}

#[test]
fn a_value_that_none_of_these_mice_has_is_not_shown() {
    let mut mouse = Mouse::o3();
    for (question, value) in [
        (RATE_THROUGH_AIR, "03 e9"),
        (LIFT, "02"),
        (SYNC, "02"),
        (SLEEP, "00 00 00 01 00 00 ea 60"),
        // The stage in use is one that is switched off.
        (STAGE, "02"),
    ] {
        mouse.says.insert(question, bytes(value));
    }
    assert_eq!(mouse.read(AIR).offers.len(), 0);
}
