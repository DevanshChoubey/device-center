use super::*;

fn only_shown(known: &Settings) -> Vec<InputField> {
    let shown = known.offers.iter().filter(|o| o.read_only.is_some());
    shown.map(|o| o.field).collect()
}

#[test]
fn a_ten_is_read_as_its_owner_had_it() {
    for product in [TEN_RECEIVER, TEN] {
        let known = Mouse::ten().read(product);
        let expected = [
            stages(&[400, 800, 1100], 2),
            InputSetting::PollingRate(1000),
            InputSetting::LiftOff(LiftOff::Medium),
            InputSetting::MotionSync(true),
            InputSetting::SleepAfter(120),
        ];
        assert_eq!(values(&known), expected);
        assert_eq!(known.not_tried, []);
        // The one who has a TEN did not try this one.
        assert_eq!(only_shown(&known), [InputField::SleepAfter]);
        let limits = Limits::Dpi {
            min: 100,
            max: 30_000,
            step: 50,
            stages: 3,
            fewest: 3,
        };
        assert_eq!(known.offers[0].limits, limits);
    }
}

// The same bytes are another resolution on a Sora V3, and neither motion sync nor the height is shown on one.
#[test]
fn a_sora_v3_has_its_resolutions_as_they_are_and_nobody_tried_it() {
    let known = Mouse::v3().read(V3_RECEIVER);
    let expected = [
        stages(&[800, 1601], 0),
        InputSetting::PollingRate(8000),
        InputSetting::SleepAfter(300),
    ];
    assert_eq!(values(&known), expected);
    assert_eq!(known.not_tried.len(), 3);
    assert_eq!(only_shown(&known), []);
    // One with a tenth, and one above what both sources have.
    for odd in ["20 03 05", "91 65 00"] {
        let mut mouse = Mouse::v3();
        mouse.says.insert((DPI, 1), bytes(odd));
        let known = mouse.read(V3_RECEIVER);
        assert!(
            known
                .offers
                .iter()
                .all(|o| o.field != InputField::DpiStages)
        );
    }
}

#[test]
fn a_change_is_one_report_and_is_read_back() {
    for (setting, sent) in [
        (
            InputSetting::PollingRate(4000),
            "05 00 00 01 00 01 01 03 00 00 00",
        ),
        (
            InputSetting::LiftOff(LiftOff::High),
            "07 00 00 01 00 01 01 02 00 00 00",
        ),
        (
            InputSetting::MotionSync(false),
            "0d 00 00 01 00 01 01 00 00 00 00",
        ),
        (
            stages(&[400, 800, 1100], 0),
            "1b 00 00 01 00 01 01 00 00 00 00",
        ),
        (
            stages(&[400, 1600, 1100], 2),
            "03 00 00 01 00 04 01 01 1f 00 00",
        ),
    ] {
        let mut mouse = Mouse::ten();
        assert_eq!(mouse.set(TEN_RECEIVER, &setting), Some(setting));
        assert_eq!(mouse.changes, [bytes(sent)]);
    }
    let mut mouse = Mouse::v3();
    let both = stages(&[850, 1601], 1);
    assert_eq!(mouse.set(V3_RECEIVER, &both), Some(both));
    let sent = [
        bytes("03 00 00 01 00 04 01 00 52 03 00"),
        bytes("1b 00 00 01 00 01 01 01 00 00 00"),
    ];
    assert_eq!(mouse.changes, sent);
    let mut mouse = Mouse::v3();
    let later = InputSetting::SleepAfter(900);
    assert_eq!(mouse.set(V3_RECEIVER, &later), Some(later));
    assert_eq!(mouse.changes, [bytes("18 00 00 01 00 01 01 0f 00 00 00")]);
}

// One project lists it, and nobody is known to have one.
#[test]
fn a_ten_air_shows_its_settings_and_takes_no_change() {
    for product in [TEN_RECEIVER, 0xEA01] {
        let mut mouse = Mouse::ten();
        mouse.paired = 0xEA01;
        let known = mouse.read(product);
        assert_eq!(values(&known), values(&Mouse::ten().read(TEN)));
        assert_eq!(only_shown(&known).len(), 5);
        assert_eq!(known.not_tried, []);
        for wanted in [
            InputSetting::PollingRate(4000),
            InputSetting::MotionSync(false),
            InputSetting::SleepAfter(900),
            stages(&[400, 800, 1200], 2),
        ] {
            assert_eq!(mouse.set(product, &wanted), None);
        }
        assert_eq!(mouse.changes.len(), 0);
    }
    // Neither does a TEN the one that nobody tried on it.
    let mut mouse = Mouse::ten();
    assert_eq!(mouse.set(TEN, &InputSetting::SleepAfter(900)), None);
    assert_eq!(mouse.changes.len(), 0);
}

#[test]
fn a_change_the_mouse_does_not_keep_is_not_shown_and_not_sent_twice() {
    let mut mouse = Mouse::ten();
    mouse.fault = Fault::Forgetful;
    let after = mouse.set(TEN_RECEIVER, &InputSetting::PollingRate(8000));
    assert_eq!(after, Some(InputSetting::PollingRate(1000)));
    assert_eq!(mouse.changes.len(), 1);
}

#[test]
fn a_mouse_that_is_not_there_is_not_changed() {
    for (fault, why) in [
        (Fault::Off, ReadError::NotConnected),
        (Fault::Asleep, ReadError::NoReply),
        (Fault::Gone, ReadError::NoReply),
    ] {
        let mut mouse = Mouse::ten();
        let known = mouse.read(TEN_RECEIVER);
        mouse.fault = fault;
        let wanted = InputSetting::PollingRate(2000);
        let dialog = change(model(TEN_RECEIVER), 0, &known, &wanted).unwrap();
        let after = mouse.talk(dialog);
        assert_eq!(after.values, [(InputField::PollingRate, Err(why))]);
        assert_eq!(mouse.changes.len(), 0);
    }
}

// Another mouse came behind the receiver: it has no motion sync here.
#[test]
fn what_the_mouse_that_is_there_now_does_not_take_is_not_sent() {
    let mut mouse = Mouse::ten();
    let known = mouse.read(TEN_RECEIVER);
    let wanted = InputSetting::MotionSync(false);
    let dialog = change(model(TEN_RECEIVER), 0, &known, &wanted).unwrap();
    let mut other = Mouse::v3();
    assert_eq!(other.talk(dialog), Settings::default());
    assert_eq!(other.changes.len(), 0);
}

#[test]
fn answers_that_come_late_do_not_become_another_setting() {
    let mut mouse = Mouse::ten();
    mouse.fault = Fault::Older;
    let known = mouse.read(TEN_RECEIVER);
    assert_eq!(values(&known), values(&Mouse::ten().read(TEN_RECEIVER)));
}

#[test]
fn a_value_that_none_of_these_mice_has_is_not_shown() {
    let mut mouse = Mouse::ten();
    for (command, value) in [
        (RATE, "00"),
        (LIFT, "03"),
        (SYNC, "02"),
        (SLEEP, "00"),
        (STAGE, "03"),
    ] {
        mouse.says.insert((command, 0), bytes(value));
    }
    assert_eq!(mouse.read(TEN_RECEIVER).offers.len(), 0);
}
