use super::*;
use crate::input::{Kind, Presence};

#[test]
fn a_mouse_says_its_battery_by_its_receiver_and_by_its_cable() {
    let mut mouse = Mouse::inca();
    let found = mouse.found(INCA);
    assert_eq!((found.kind, found.presence), (Kind::Mouse, Presence::On));
    assert_eq!((found.percent, found.charging), (Some(100), Some(false)));
    // Its receiver comes with no other, so it is not asked for the name.
    assert_eq!((found.name, mouse.asked), (None, 1));
    mouse.says.insert(0x0083, bytes("01 37"));
    let found = mouse.found((0x37B0, 0x0009));
    assert_eq!((found.percent, found.charging), (Some(55), Some(true)));
    assert_eq!(mouse.changes, []);
}

#[test]
fn a_receiver_that_comes_with_several_says_which_mouse_it_has() {
    let mut mouse = Mouse::huan();
    let found = mouse.found(HUANS);
    assert_eq!(found.name.as_deref(), Some("WLmouse HUAN"));
    assert_eq!((found.percent, mouse.asked), (Some(100), 2));
    // Two receivers whose vendor id is that of the other maker.
    assert_eq!(
        mouse.found((0x373E, 0x0065)).name.as_deref(),
        Some("WLmouse HUAN")
    );
    mouse.paired = bytes("00 00 37 b0 00 3c");
    let found = mouse.found((0x37B0, 0x0036));
    assert_eq!(found.name.as_deref(), Some("Lamzu Maya (54H20)"));
    // One that is not listed: the battery is the same on all of them.
    mouse.paired = bytes("00 00 36 a7 12 34");
    let found = mouse.found(HUANS);
    assert_eq!((found.name, found.percent), (None, Some(100)));
}

#[test]
fn a_mouse_that_sleeps_has_no_battery() {
    let mut mouse = Mouse::huan();
    mouse.fault = Fault::Asleep;
    for (ids, presence) in [
        (INCA, Presence::Off),
        (HUANS, Presence::Off),
        ((0x37B0, 0x0009), Presence::NoAnswer),
    ] {
        let found = mouse.found(ids);
        assert_eq!((found.presence, found.percent), (presence, None));
        assert_eq!(found.charging, None);
    }
}

#[test]
fn an_older_answer_is_not_the_battery() {
    let mut mouse = Mouse::inca();
    mouse.fault = Fault::Older;
    for _ in 0..6 {
        assert_eq!(mouse.found(INCA).percent, Some(100));
    }
}

#[test]
fn what_is_no_battery_is_not_taken_for_one() {
    for text in ["00 65", "02 32", "00 00", "ff ff"] {
        let mut mouse = Mouse::inca();
        mouse.says.insert(0x0083, bytes(text));
        assert_eq!(mouse.found(INCA).percent, None, "{text}");
    }
    // Empty and with the charger.
    let mut mouse = Mouse::inca();
    mouse.says.insert(0x0083, bytes("01 00"));
    let found = mouse.found(INCA);
    assert_eq!((found.percent, found.charging), (Some(0), Some(true)));
}

// What the answers are: `Ryu-CZ/hid-glorious-battery` `b13c2a2f`, `README.md` (a Model O Wireless, Linux, 2026-11-29), and a real Series One Pro in
// `docs/glorious-series-one-pro.md`, 2.2 (`OpenMouse` `ef29e64d`).
#[test]
fn a_glorious_mouse_says_its_battery_and_a_receiver_without_its_mouse_does_not() {
    let answer = |state: u8, charging: u8, percent: u8| {
        let mut said = vec![state, 0, 2, 2, 0, 0x83, charging, percent];
        said.resize(64, 0);
        said
    };
    let found = |product: u16, said: &[u8]| {
        let mut talk = ask(model(0x258A, product));
        for _ in 0..500 {
            let Some(next) = talk.next() else {
                return talk.found().remove(0);
            };
            if let Some(frame) = &next.frame {
                assert_eq!(frame.bytes()[..7], [0, 0, 2, 2, 0, 0x83, 0]);
            }
            if next.read {
                talk.answer(said);
            }
        }
        panic!("it never ends");
    };
    let cable = found(0x2011, &answer(0xA1, 1, 36));
    assert_eq!((cable.percent, cable.charging), (Some(36), Some(true)));
    let air = found(0x2022, &answer(0xA1, 0, 41));
    assert_eq!((air.percent, air.charging), (Some(41), Some(false)));
    // The mouse sleeps or is off: the receiver has the numbers of before.
    let gone = found(0x2022, &answer(0xA4, 0, 41));
    assert_eq!((gone.presence, gone.percent), (Presence::Off, None));
    let odd = found(0x2022, &answer(0xA1, 0, 101));
    assert_eq!((odd.presence, odd.percent), (Presence::NoAnswer, None));
}
