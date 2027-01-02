use super::super::report::report;
use super::super::*;
use super::*;
use crate::input::Family;
use crate::input::guard::{Frame, Purpose, allowed};

fn filled(text: &str) -> Vec<u8> {
    let mut all = bytes(text);
    all.resize(64, 0);
    all
}

fn takes(text: &str) -> bool {
    allowed(Family::Lamzu, &filled(text))
}

// derived-upstream: `DenzoNL/lamzuctl` `d16e85ae`, `PROTOCOL.md` 253-278, without the number of the report.
#[test]
fn a_report_is_as_the_makers_app_builds_it() {
    assert_eq!(report(RATE, &[1]), filled("00 00 02 02 01 80 01"));
    assert_eq!(
        report(RATE ^ ASKS, &[1, 1]),
        filled("00 00 02 02 01 00 01 01")
    );
    assert_eq!(report(PAIRED, &[2]), filled("00 00 01 06 00 8b 02"));
    assert_eq!(report(DPI, &[1, 6]), filled("00 00 02 0a 01 81 01 06"));
    assert_eq!(report(BATTERY, &[]), filled("00 00 02 02 00 83"));
}

#[test]
fn every_command_can_be_sent_and_only_as_it_is_built() {
    for s in SENT {
        let data = match s.command {
            BATTERY | PROFILE => Vec::new(),
            PAIRED => vec![2],
            BUTTON => vec![3, 3, 0, 0xFF, 10],
            c if c == BUTTON ^ ASKS => vec![3, 3, 0, 1, 1, 3],
            DPI => vec![3, 6],
            c if c == DPI ^ ASKS => bytes("03 02 03 20 03 20 06 40 06 40"),
            c if c == PROFILE ^ ASKS => vec![3],
            c if c == SLEEP ^ ASKS => vec![3, 0, 60],
            _ => vec![3, u8::from(s.purpose != Purpose::Ask)],
        };
        let mut good = report(s.command, &data);
        if s.purpose == Purpose::Ask && data == [3, 0] {
            good = report(s.command, &[3]);
        }
        assert_eq!(command_of(&good), Some(s.command), "{}", s.name);
        let frame = Frame::new(Family::Lamzu, good.clone()).unwrap();
        assert_eq!(frame.command().name, s.name);
        let changed = |at: usize, to: u8| {
            let mut wrong = good.clone();
            wrong[at] = to;
            wrong
        };
        // A number in front, a state, another target, another length, and something behind it.
        for wrong in [
            [&[0], good.as_slice()].concat(),
            good[..63].to_vec(),
            changed(0, 1),
            changed(1, 1),
            changed(2, 0),
            changed(3, 9),
            changed(63, 1),
        ] {
            assert_eq!(command_of(&wrong), None, "{}", s.name);
        }
    }
}

#[test]
fn what_harms_the_mouse_is_not_sent() {
    for text in [
        "00 00 02 01 00 00 b0",                      // the start of a firmware update
        "00 00 02 02 00 00 c0 01",                   // factory reset
        "00 00 00 02 00 00 c0 01",                   // of the receiver
        "00 00 02 01 00 0d 01",                      // a profile
        "00 00 00 08 00 10 37 b0 00 01",             // other ids for the receiver
        "00 00 02 14 00 82",                         // the serial number
        "00 00 02 08 b0 01",                         // erasing the firmware
        "00 00 02 02 01 0d 01 01",                   // two directions
        "00 00 02 06 03 00 01 01 00 01 01 02",       // the left button
        "00 00 02 06 04 01 00 01 00 00 00 08",       // a macro
        "00 00 02 08 02 00 01 00 01 00 01 ff 00 00", // a light
        "00 00 00 02 01 80 01",                      // a question to the receiver
        "00 00 02 06 03 00 01 02 00 01 01 01",       // the right button
        "00 00 02 06 03 00 01 06 00 01 01 02",       // a button that no mouse has
        "00 00 02 08 03 00 01 03 00 10 03 00 01 01", // a macro on a button
        "00 00 02 0f 03 80 04 03 00 ff 0a",          // a fourth profile
    ] {
        assert!(!takes(text), "{text}");
    }
}

#[test]
fn a_value_that_no_mouse_has_is_not_sent() {
    let good = [
        "00 00 02 02 01 00 03 80",
        "00 00 02 03 01 08 01 87 03",
        "00 00 02 02 01 08 01 02",
        "00 00 02 02 00 08 01 0f",
        "00 00 02 03 00 07 01 ff ff",
        "00 00 02 1a 01 01 01 01 c3 50 00 32",
        "00 00 02 01 00 05 03",
    ];
    assert!(good.iter().all(|t| takes(t)));
    let wrong = [
        "00 00 02 02 01 00 01 10", // the older number for 1000
        "00 00 02 02 01 00 04 01", // a fourth profile
        "00 00 02 02 01 00 00 01",
        "00 00 02 02 01 08 01 03", // a height
        "00 00 02 02 01 08 01 13",
        "00 00 02 02 00 08 01 10",    // a delay
        "00 00 02 03 00 07 01 00 05", // a time
        "00 00 02 03 00 07 01 00 00",
        "00 00 02 02 01 04 01 02", // a switch
        "00 00 02 02 01 02 01 07", // a stage
        "00 00 02 02 01 02 01 00",
        "00 00 02 1a 01 01 01 00", // no stage, seven, one without a value, too high, and one more than said
        "00 00 02 1a 01 01 01 07 03 20 03 20",
        "00 00 02 1a 01 01 01 02 03 20 03 20",
        "00 00 02 1a 01 01 01 01 c3 51 03 20",
        "00 00 02 1a 01 01 01 01 03 20 03 20 03 20 03 20",
        "00 00 02 01 00 05 04",
        "00 00 02 01 00 05 00",
    ];
    for text in wrong {
        assert!(!takes(text), "{text}");
    }
}
