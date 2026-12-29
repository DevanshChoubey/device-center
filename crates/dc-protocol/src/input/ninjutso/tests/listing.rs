use super::super::models::{MICE, Rests};
use super::*;
use crate::input::{Channel, sends_keys_too, through_helper};

#[test]
fn the_listed_ids_are_these_and_their_interface_is_not_opened_by_the_app() {
    let ids: Vec<u16> = MODELS.iter().map(|m| m.product).collect();
    assert_eq!(ids, [0xE020, 0xEA01, 0xE010, 0xEB01, 0xEB02]);
    for m in MODELS {
        assert_eq!((m.vendor, m.interface), (0x093A, 2), "{}", m.name);
        assert_eq!(m.usage, (0xFF01, 1));
        assert_eq!(m.channel, Channel::Numbered(&[(6, 15)]));
        assert!(sends_keys_too(m) && through_helper(m), "{}", m.name);
    }
    let receivers = MODELS.iter().filter(|m| m.plug == Plug::Receiver);
    let named: Vec<_> = RECEIVERS.iter().map(|r| (r.0, r.1)).collect();
    let listed: Vec<_> = receivers.map(|m| (m.vendor, m.product)).collect();
    assert_eq!(named, listed);
}

// The vendor's number is that of the chip's maker, so another mouse with it is nobody's here; and the Sora V1 and V2, which are not read yet.
#[test]
fn no_other_mouse_is_taken_for_one_of_these() {
    for (vendor, product) in [
        (0x093A, 0x2510),
        (0x093A, 0xE011),
        (0x1915, 0xAE1C),
        (0x1915, 0xAE11),
        (0x248A, 0x5B2F),
    ] {
        assert!(find(vendor, product).is_none(), "{product:04x}");
    }
}

#[test]
fn only_a_question_and_a_change_in_its_own_form_may_be_sent() {
    let takes = |text: &str| {
        let mut report = bytes(text);
        report.resize(16, 0);
        Frame::new(Family::Ninjutso, report).is_ok()
    };
    for good in [
        "06 13 00 00 01 00 00 00",
        "06 04 00 00 01 00 01 01 03",
        "06 03 00 00 01 00 04 01 03 0f 00 00",
        "06 05 00 00 01 00 01 02 04",
        "06 07 00 00 01 00 01 01 02",
        "06 0d 00 00 01 00 01 01 01",
        "06 18 00 00 01 00 01 01 0f",
        "06 1b 00 00 01 00 01 01 03",
    ] {
        assert!(takes(good), "{good}");
    }
    for wrong in [
        "06 13 00 00 01 00 00 01",    // a profile where there is none
        "06 06 00 00 01 00 00 00",    // and none where there is one
        "06 06 00 00 01 00 00 01 01", // something with a question
        "06 04 00 00 01 00 01 01 04", // a fifth stage
        "06 03 00 00 01 00 04 01 04 0f 00 00",
        "06 03 00 00 01 00 04 01 00 0f 00 05", // a tenth
        "06 03 00 00 01 00 04 01 00 00 00 00",
        "06 03 00 00 01 00 04 01 00 91 65 00", // above 26000
        "06 03 00 00 01 00 04 01 00 0f 00 00 01",
        "06 05 00 00 01 00 01 01 00", // a rate, a height, a switch and a time that are none
        "06 05 00 00 01 00 01 01 05",
        "06 07 00 00 01 00 01 01 03",
        "06 0d 00 00 01 00 01 01 02",
        "06 18 00 00 01 00 01 01 00",
        "06 18 00 00 01 00 01 01 10",
        "06 1b 00 00 01 00 01 01 04",
        "05 13 00 00 01 00 00 00",
        "06 13 00 00 00 00 00 00",
    ] {
        assert!(!takes(wrong), "{wrong}");
    }
}

#[test]
fn nothing_that_is_never_sent_can_be_built() {
    for command in 0..=u8::MAX {
        let known = SENT.iter().any(|s| s.command == u16::from(command));
        for profile in [0, 1] {
            for (count, data) in [(0, 0), (1, 1), (1, 0), (4, 1)] {
                let mut report = vec![6, command, 0, 0, 1, 0, count, profile, data, 9];
                report.resize(16, 0);
                let taken = Frame::new(Family::Ninjutso, report).is_ok();
                assert!(known || !taken, "{command:02x}");
            }
        }
    }
    for n in NEVER_SENT {
        assert!(SENT.iter().all(|s| s.command != n.command), "{}", n.name);
    }
}

#[test]
fn what_may_be_changed_rests_on_a_try_or_two_sources_for_this_very_model() {
    let owner = |url: &str| url.split('/').nth(3).unwrap().to_owned();
    for mouse in MICE {
        for (at, (field, rests)) in mouse.settings.iter().enumerate() {
            let name = mouse.name;
            assert_eq!(mouse.settings.iter().position(|s| s.0 == *field), Some(at));
            match rests {
                // The only one of whom that is known has a TEN.
                Rests::Tried(url) => {
                    assert_eq!((mouse.product, &*owner(url)), (TEN, "Turducken1984"));
                    assert_ne!(*field, InputField::SleepAfter, "{name}");
                }
                Rests::Twice(urls) => {
                    let [first, second] = urls.map(owner);
                    assert_ne!(first, second, "{name} {field:?}");
                    // Its numbers are those of `OpenMouse`.
                    assert!([&first, &second].iter().all(|o| *o != "Turducken1984"));
                }
                Rests::One(url) => assert!(!rests.may_change() && url.contains("/blob/")),
            }
        }
        // One without an entry has no change at all.
        assert_eq!(mouse.rests(InputField::Debounce), None);
    }
}
