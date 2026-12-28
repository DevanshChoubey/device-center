use super::*;
use crate::input::Presence;

const OMNI: u16 = 0x1ACE;

#[test]
fn the_omni_receiver_names_its_mouse_and_says_how_full_it_is() {
    let found = Mouse::keris().found(OMNI);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name.as_deref(), Some("ASUS ROG Keris II Origin"));
    assert_eq!(found[0].presence, Presence::On);
    assert_eq!(
        (found[0].percent, found[0].charging),
        (Some(80), Some(false))
    );
    // While it charges.
    let mut mouse = Mouse::keris();
    let charging = "12 07 00 00 4d 02 14 1f 10 01 00 01";
    mouse.says.insert([0x12, 7, 0], bytes(charging));
    let found = mouse.found(OMNI);
    assert_eq!(
        (found[0].percent, found[0].charging),
        (Some(77), Some(true))
    );
}

#[test]
fn a_mouse_that_sleeps_is_off_and_has_no_level() {
    let mut mouse = Mouse::keris();
    mouse.asleep = true;
    let found = mouse.found(OMNI);
    assert_eq!((found[0].presence, found[0].percent), (Presence::Off, None));
    // Asked again a few times, and then not any more.
    assert_eq!(mouse.asked, NOTHING);
    // By its own receiver, too; by cable there is nothing that could have said it.
    let mut own = Mouse::new(0, &[POWER]);
    own.asleep = true;
    assert_eq!(own.found(0x1A72)[0].presence, Presence::Off);
    assert_eq!(own.found(0x1A70)[0].presence, Presence::NoAnswer);
}

#[test]
fn a_mouse_that_refuses_the_first_question_while_it_wakes_up_is_asked_again() {
    let mut mouse = Mouse::keris();
    mouse.waking = 1;
    assert_eq!(mouse.found(OMNI)[0].percent, Some(80));
}

#[test]
fn zero_without_charging_is_a_mouse_that_is_not_there_and_never_an_empty_battery() {
    let mut mouse = Mouse::new(0, &["12 07"]);
    let found = mouse.found(0x1A72);
    assert_eq!((found[0].presence, found[0].percent), (Presence::Off, None));
}

#[test]
fn a_receiver_with_only_a_keyboard_carries_no_mouse_and_asks_the_keyboard_nothing() {
    let mut mouse = Mouse::keris();
    mouse
        .says
        .insert([0xA0, 0, 0], bytes("a0 00 01 00 06 1b 02 04"));
    assert_eq!(mouse.found(OMNI), []);
    assert_eq!(mouse.asked, NOTHING);
}

#[test]
fn a_mouse_the_receiver_names_and_we_do_not_know_is_not_asked() {
    let mut mouse = Mouse::keris();
    mouse
        .says
        .insert([0xA0, 0, 0], bytes("a0 00 01 00 34 12 03 05"));
    let found = mouse.found(OMNI);
    assert_eq!(
        (found[0].presence, found[0].percent),
        (Presence::NoAnswer, None)
    );
    assert_eq!(found[0].name, None);
    assert_eq!(mouse.asked, NOTHING);
}

#[test]
fn an_older_mouse_counts_quarters_and_a_number_that_could_be_one_is_not_shown() {
    let level = |product, number: &str| {
        let answer = format!("12 07 00 00 {number}");
        Mouse::new(0, &[&answer]).found(product)[0].percent
    };
    assert_eq!(level(0x1960, "03 02 01"), Some(75));
    assert_eq!(level(0x1960, "05 02 01"), None);
    // The Strix Carry has it two bytes further on.
    assert_eq!(level(0x18B4, "02 00 04"), Some(100));
    // A TUF M4 Wireless: G-Helper alone says that it is in percent.
    assert_eq!(level(0x19F4, "03 02 14"), None);
    assert_eq!(level(0x19F4, "37 02 14"), Some(55));
    assert_eq!(level(0x19F4, "65 02 14"), None);
    // A Gladius III Wireless, observed in `BillyNeverDies/rog-mouse-battery` `0e2874cd`, `README.md`.
    assert_eq!(level(0x197F, "64 02 14"), Some(100));
}

#[test]
fn another_device_that_answers_something_else_has_no_level() {
    for answer in [
        "12 01 00 00 50 02 14",
        "12 07 01 00 50",
        "ff 07 00 00 50",
        "13 07 00 00 50",
    ] {
        let mut mouse = Mouse::new(0, &[]);
        mouse.says.insert([0x12, 7, 0], bytes(answer));
        assert_eq!(mouse.found(0x1A66)[0].percent, None, "{answer}");
    }
}

#[test]
fn a_mouse_without_a_battery_only_says_that_it_is_there() {
    let mut mouse = Mouse::new(0, &[PROFILE]);
    let found = mouse.found(0x1A88);
    assert_eq!((found[0].presence, found[0].percent), (Presence::On, None));
    assert_eq!(mouse.asked, [vec![0x12, 0, 0]]);
    assert!(!crate::input::has_battery(model(0x1A88)));
    assert!(crate::input::has_battery(model(OMNI)));
}

#[test]
fn nothing_that_comes_by_itself_is_taken_for_an_answer() {
    // What it says when its profile changes (`RIGStats` `0cc3106d`, `docs/control-architecture.md`, "A reply repeats the whole
    // question"), and what its buttons do.
    let mut talk = ask(model(0x1A66));
    let next = talk.next().unwrap();
    assert!(next.frame.is_some());
    for report in ["00 12 00 09 00 01", "00 12 01 00 00 02"] {
        let mut report = bytes(report);
        report.resize(65, 0);
        talk.answer(&report);
        let next = talk.next().unwrap();
        assert!(next.frame.is_none() && next.read);
    }
    let mut report = bytes("00 12 07 00 00 4d");
    report.resize(65, 0);
    talk.answer(&report);
    assert_eq!(talk.next(), None);
    assert_eq!(talk.found()[0].percent, Some(77));
}
