use super::*;
use crate::input::{Kind, Presence};

#[test]
fn a_receiver_says_which_mouse_it_has_and_the_mouse_its_battery() {
    let mut mouse = Mouse::vt2();
    let found = mouse.found(0x1422);
    assert_eq!((found.kind, found.presence), (Kind::Mouse, Presence::On));
    assert_eq!((found.percent, found.charging), (Some(100), Some(false)));
    assert_eq!(found.name, None);
    // The id, and the battery.
    assert_eq!(mouse.asked, 2);
    assert_eq!(mouse.changes, []);
    // Paired with another mouse of ours, it is that one.
    mouse.says = 0x4616;
    let found = mouse.found(0x1422);
    assert_eq!(found.name.as_deref(), Some("Rapoo VT7 MAX"));
    assert_eq!(found.percent, Some(100));
}

#[test]
fn a_mouse_we_do_not_know_behind_a_receiver_is_not_asked() {
    let mut mouse = Mouse::vt2();
    // Nothing, a receiver, and a mouse with another command set.
    for says in [0, 0x1422, 0x4427, 0xFFFF] {
        (mouse.says, mouse.asked) = (says, 0);
        let found = mouse.found(0x1422);
        assert_eq!((found.presence, found.percent), (Presence::On, None));
        assert_eq!(mouse.asked, 1, "{says:04x}");
    }
}

#[test]
fn by_its_cable_and_from_another_line_it_is_asked_at_once() {
    let mut mouse = Mouse::vt2();
    mouse.battery = bytes("01 02 38");
    let found = mouse.found(0x4622);
    assert_eq!((found.percent, found.charging), (Some(56), Some(true)));
    assert_eq!(mouse.asked, 1);
    let mut mouse = Mouse::vt9();
    for product in [0x1205, 0x4405] {
        let found = mouse.found(product);
        assert_eq!((found.percent, found.charging), (Some(98), Some(false)));
    }
}

#[test]
fn a_mouse_that_sleeps_has_no_battery_and_is_not_unplugged() {
    for fault in [Fault::Asleep, Fault::Busy] {
        let mut mouse = Mouse::vt2();
        mouse.fault = fault;
        for (product, presence) in [(0x1422, Presence::Off), (0x4622, Presence::NoAnswer)] {
            let found = mouse.found(product);
            assert_eq!((found.presence, found.percent), (presence, None));
        }
        let mut mouse = Mouse::vt9();
        mouse.fault = fault;
        assert_eq!(mouse.found(0x1205).presence, Presence::Off);
    }
}

#[test]
fn a_question_that_was_lost_is_asked_again() {
    let mut mouse = Mouse::vt9();
    mouse.fault = Fault::Loses(3);
    assert_eq!(mouse.found(0x1205).percent, Some(98));
    let mut mouse = Mouse::vt9();
    mouse.fault = Fault::Loses(200);
    let found = mouse.found(0x1205);
    assert_eq!((found.presence, found.percent), (Presence::NoAnswer, None));
    assert_eq!(mouse.asked, 8);
}

#[test]
fn what_is_no_battery_is_not_taken_for_one() {
    // A block of the memory, the version of the mouse, more than 100, no battery at all, and only a state.
    let wrong = [
        "01 00 00 00 38",
        "01 91 00 00 00 22 46",
        "01 01 65",
        "01 01 00",
        "01",
    ];
    for text in wrong {
        let mut mouse = Mouse::vt2();
        mouse.battery = bytes(text);
        for product in [0x1422, 0x4622] {
            assert_eq!(mouse.found(product).percent, None, "{text}");
        }
    }
    // By the cable 1 also stands for "not known"; by the receiver it is 1 percent.
    let mut mouse = Mouse::vt2();
    mouse.battery = bytes("01 02 01");
    assert_eq!(mouse.found(0x4622).percent, None);
    assert_eq!(mouse.found(0x1422).percent, Some(1));
}

// observed: `OpenMouse` `ef29e64d`, `docs/rapoo-mt760.md` 29-51 (MT760, macOS): 59 percent, and a block with the last battery in its head.
#[test]
fn an_office_mouse_says_only_its_battery() {
    let mut mouse = Mouse::vt9();
    mouse.battery = bytes("01 01 3b");
    let found = mouse.found(0x1870);
    assert_eq!((found.percent, found.charging), (Some(59), None));
    mouse.battery = bytes("01 01 58 00 20 03");
    assert_eq!(mouse.found(0x1870).percent, None);
    for product in [0x1870, 0x4500, 0x185A, 0x418A] {
        assert!(read(model(product), 0).is_none(), "{product:04x}");
    }
    mouse.battery = bytes("01 02 30");
    let found = mouse.found(0x185A);
    assert_eq!((found.percent, found.charging), (Some(48), Some(true)));
}
