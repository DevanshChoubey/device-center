use super::*;

#[test]
fn a_mouse_says_its_name_and_the_battery_that_is_built_in() {
    for (mut mouse, product, name) in [
        (Mouse::o3(), AIR, "Glorious Model O 3 Wireless"),
        (Mouse::o3(), O3, "Glorious Model O 3 Wireless"),
        (
            Mouse::new("MOUSE_D3_WIRELESS"),
            AIR,
            "Glorious Model D 3 Wireless",
        ),
        (
            Mouse::new("MOUSE_D3_WIRELESS"),
            D3,
            "Glorious Model D 3 Wireless",
        ),
    ] {
        let found = mouse.found(product);
        assert_eq!(found.name.as_deref(), Some(name));
        assert_eq!(found.presence, Presence::On);
        assert_eq!((found.percent, found.charging), (Some(76), Some(true)));
    }
}

#[test]
fn a_battery_that_is_not_there_has_no_level() {
    for (says, percent, charging) in [
        // Only the one that can be taken out; none; a state that nobody knows; full; and numbers that are no level.
        ("02 50 0f a0 00 00 00 00", Some(80), Some(false)),
        ("00 00 00 00 00 00 00 00", None, None),
        ("02 50 0f a0 07 4c 0f a0", None, None),
        ("00 00 00 00 03 64 10 68", Some(100), Some(false)),
        ("00 00 00 00 02 00 0c 00", None, None),
        ("00 00 00 00 02 65 0c 00", None, None),
    ] {
        let mut mouse = Mouse::o3();
        mouse.says.insert(BATTERY, bytes(says));
        let found = mouse.found(AIR);
        assert_eq!(found.presence, Presence::On);
        assert_eq!(
            (found.percent, found.charging),
            (percent, charging),
            "{says}"
        );
    }
}

#[test]
fn a_mouse_that_sleeps_is_off_and_an_unplugged_receiver_is_silent() {
    let mut mouse = Mouse::o3();
    mouse.fault = Fault::Asleep;
    let found = mouse.found(AIR);
    assert_eq!((found.presence, found.percent), (Presence::Off, None));
    mouse.fault = Fault::Gone;
    let found = mouse.found(AIR);
    assert_eq!((found.presence, found.percent), (Presence::NoAnswer, None));
    let found = mouse.found(O3);
    assert_eq!((found.presence, found.percent), (Presence::NoAnswer, None));
}

#[test]
fn a_question_that_was_not_heard_is_asked_again() {
    let mut mouse = Mouse::o3();
    mouse.fault = Fault::Deaf;
    let found = mouse.found(AIR);
    assert_eq!((found.percent, found.charging), (Some(76), Some(true)));
    let known = mouse.read(AIR);
    assert_eq!(values(&known), values(&Mouse::o3().read(AIR)));
}

#[test]
fn a_mouse_with_another_name_has_its_battery_and_no_settings() {
    let mut mouse = Mouse::new("MOUSE_X9_WIRELESS");
    let found = mouse.found(AIR);
    assert_eq!((found.name, found.percent), (None, Some(76)));
    assert_eq!(mouse.read(AIR), Settings::default());
}
