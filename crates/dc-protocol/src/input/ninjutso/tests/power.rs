use super::*;

#[test]
fn a_real_ten_is_asked_and_answers_as_was_recorded() {
    let mut mouse = Mouse::ten();
    for (question, answer) in [
        (ONLINE, "06 13 00 00 00 00 01 00 01 00 00 00 00 00 00 00"),
        (BATTERY, "06 12 00 00 00 00 01 00 5d 00 00 00 00 00 00 00"),
        (CHARGING, "06 11 00 00 00 00 01 00 00 00 00 00 00 00 00 00"),
    ] {
        let asked = report::report(question, 1, &[]);
        assert_eq!(mouse.hear(&asked), bytes(answer));
        assert!(is_answer(&asked, &bytes(answer)));
    }
    let asked = |c, data: &[u8]| report::report(c, 1, data);
    let profile = "06 10 00 00 01 00 00 00 00 00 00 00 00 00 00 00";
    assert_eq!(asked(PROFILE, &[]), bytes(profile));
    let rate = "06 06 00 00 01 00 00 01 00 00 00 00 00 00 00 00";
    assert_eq!(asked(RATE, &[]), bytes(rate));
    let dpi = "06 04 00 00 01 00 01 01 02 00 00 00 00 00 00 00";
    assert_eq!(asked(DPI, &[2]), bytes(dpi));
}

#[test]
fn a_mouse_says_its_name_and_battery_by_cable_and_receiver() {
    for product in [TEN_RECEIVER, TEN] {
        let found = Mouse::ten().found(product);
        assert_eq!(found.name.as_deref(), Some("Ninjutso TEN"));
        assert_eq!(found.presence, Presence::On);
        assert_eq!((found.percent, found.charging), (Some(93), Some(false)));
    }
    let found = Mouse::v3().found(V3_RECEIVER);
    assert_eq!(found.name.as_deref(), Some("Ninjutso Sora V3"));
    assert_eq!((found.percent, found.charging), (Some(80), Some(true)));
}

#[test]
fn off_asleep_and_unplugged_have_no_level() {
    for (fault, presence) in [
        (Fault::Off, Presence::Off),
        (Fault::Asleep, Presence::NoAnswer),
        (Fault::Gone, Presence::NoAnswer),
    ] {
        let mut mouse = Mouse::ten();
        mouse.fault = fault;
        let found = mouse.found(TEN_RECEIVER);
        assert_eq!((found.presence, found.percent), (presence, None));
        assert_eq!(found.charging, None);
    }
}

// The answer of a sleeping Sora V3 has a 0 where the level is (`SoraV3Battery`, which once showed it).
#[test]
fn a_level_of_0_or_above_100_is_not_known() {
    for level in ["00", "65", "ff"] {
        let mut mouse = Mouse::v3();
        mouse.says.insert((BATTERY, 0), bytes(level));
        let found = mouse.found(V3_RECEIVER);
        assert_eq!((found.presence, found.percent), (Presence::On, None));
    }
}

#[test]
fn an_older_answer_and_the_question_itself_are_not_taken() {
    let mut mouse = Mouse::ten();
    mouse.fault = Fault::Older;
    let found = mouse.found(TEN_RECEIVER);
    assert_eq!((found.percent, found.charging), (Some(93), Some(false)));
    let asked = report::report(BATTERY, 0, &[]);
    assert!(!is_answer(&asked, &asked));
    assert!(!is_answer(&asked, &report::report(CHARGING, 0, &[])));
    assert!(!is_answer(&asked, &bytes("06 12 00 00 00 00 01 00 5d")));
}

#[test]
fn a_mouse_that_is_not_listed_has_its_battery_and_no_settings() {
    let mut mouse = Mouse::ten();
    mouse.paired = 0xE999;
    let found = mouse.found(TEN_RECEIVER);
    assert_eq!((found.name, found.percent), (None, Some(93)));
    assert_eq!(mouse.read(TEN_RECEIVER), Settings::default());
}
