use super::super::models::Line;
use super::super::report::report;
use super::super::*;
use super::*;
use crate::input::guard::{Frame, Purpose, allowed};
use crate::input::{Family, Plug};

/// The report with these bytes, filled up as the line needs it.
fn filled(line: Line, text: &str) -> Vec<u8> {
    let (number, length) = line.report();
    let mut all = vec![number];
    all.extend(bytes(text));
    all.resize(length, 0);
    all
}

fn takes(line: Line, text: &str) -> bool {
    allowed(Family::Rapoo, &filled(line, text))
}

// observed: what Rapoo's web driver sent, `baoru0908/rapoo-vt2-hid-protocol` `132cb3c5`, `docs/protocol.md` 48-50 and 252-257.
#[test]
fn a_report_is_what_the_makers_app_sends() {
    let ours = report(
        Line::Nordic,
        Plug::Receiver,
        WRITE | DPI_X,
        0,
        &[0xD6, 0x06],
    );
    assert_eq!(ours, filled(Line::Nordic, "a5 a5 02 88 08 00 00 d6 06"));
    let ours = report(
        Line::Nordic,
        Plug::Receiver,
        WRITE | SENSOR,
        0,
        &bytes("02 00 ff ff"),
    );
    assert_eq!(
        ours,
        filled(Line::Nordic, "a5 a5 04 84 08 00 00 02 00 ff ff")
    );
    let ours = report(Line::Nordic, Plug::Cable, READ | SENSOR, 0, &[]);
    assert_eq!(ours, filled(Line::Nordic, "ff a4 04 84 08 00 00"));
    // `OpenMouse` `ef29e64d`, `docs/rapoo-vt9-pro-testing.md` 165-167.
    let ours = report(Line::Lossy, Plug::Receiver, READ | RATE, 0, &[]);
    assert_eq!(ours, filled(Line::Lossy, "a5 a4 04 80 08 00 00"));
}

#[test]
fn every_command_can_be_sent_and_only_as_it_is_built() {
    for s in SENT {
        let data = match s.command {
            c if c == WRITE | RATE => bytes("01 03 ff ff"),
            c if c == WRITE | SENSOR => bytes("01 01 ff ff"),
            c if c == WRITE | STAGE => bytes("06 00 00 00"),
            c if c == WRITE | TIMES => bytes("04 08 0a 03"),
            c if c == WRITE | DPI_X || c == WRITE | DPI_Y => bytes("20 03"),
            // The four bytes of one button.
            c if (WRITE..WRITE + 0x40).contains(&c) => bytes("03 00 04 00"),
            _ => Vec::new(),
        };
        assert_eq!(data.is_empty(), s.purpose == Purpose::Ask, "{}", s.name);
        let good = report(Line::Nordic, Plug::Receiver, s.command, 3, &data);
        assert_eq!(command_of(&good), Some(s.command), "{}", s.name);
        let frame = Frame::new(Family::Rapoo, good.clone()).unwrap();
        assert_eq!(frame.command().name, s.name);
        assert!(is_answer(&good, &[6, 1]) && !is_answer(&good, &[0xBA, 1]));
        // Shorter, longer, by another number, with another link, and with something behind it.
        let changed = |at: usize, to: u8| {
            let mut wrong = good.clone();
            wrong[at] = to;
            wrong
        };
        let longer = [good.as_slice(), &[0]].concat();
        for wrong in [
            good[..32].to_vec(),
            longer,
            changed(0, 0xBA),
            changed(1, 0),
            changed(32, 1),
        ] {
            assert_eq!(command_of(&wrong), None, "{}", s.name);
        }
    }
}

#[test]
fn nothing_but_the_settings_is_written() {
    let never = [
        "a5 a5 04 00 06 00 00 03 00 01 00", // the left button
        "a5 a5 04 08 06 00 00 03 00 02 00", // the right button
        "a5 a5 04 24 06 00 00 0b ff 00 ff", // a wheel place
        "a5 a5 04 00 06 00 00 03 00 04 00", // the left button, with anything
        "a5 a5 02 0c 01 00 00 01 01",       // use another profile
        "a5 a5 04 20 00 00 00 01 02 03 04", // the address of the radio
        "a5 a5 01 60 00 00 00 02",          // the protocol of the radio
        "a5 a5 10 ec 09 00 00",             // the name of a profile: it resets the profile
        "a5 a5 00 00 00 01 00",             // the end of a macro
        "a5 a5 04 c4 08 00 00 1e 00 00 00", // the angle
        "a5 a5 04 80 26 00 00 01 03 ff ff", // a ninth profile
        "a5 a0 81",
        "a5 a1 82",
        "a5 a1 8f 01 02 03 04",
        "a5 a7",
        "a5 a8",
        "a5 ab b2",
        "a5 ad 52 3d",
        "b0 00",
        "a7",
        "ff a3",
    ];
    for text in never {
        for line in [Line::Nordic, Line::Lossy] {
            assert!(!takes(line, text), "{text}");
        }
    }
    // The addresses of the radio are not read either, nor a longer part than ours.
    for text in [
        "a5 a4 08 20 00 00 00",
        "a5 a4 18 80 08 00 00",
        "a5 a4 04 24 06 00 00",
    ] {
        assert!(!takes(Line::Nordic, text), "{text}");
    }
}

#[test]
fn a_value_that_no_mouse_has_is_not_written() {
    let good = [
        "a5 a5 04 80 08 00 00 81 03 ff ff",
        "a5 a5 04 84 08 00 00 0b 01 ff ff",
        "a5 a5 02 94 08 00 00 32 00",
        "a5 a5 02 d4 08 00 00 60 ea",
        "a5 a5 04 c0 08 00 00 04 08 78 03",
    ];
    assert!(good.iter().all(|t| takes(Line::Nordic, t)));
    let wrong = [
        "a5 a5 04 80 08 00 00 03 03 ff ff", // a rate
        "a5 a5 04 84 08 00 00 0c 01 ff ff", // a height
        "a5 a5 04 84 08 00 00 00 01 ff ff",
        "a5 a5 04 84 08 00 00 01 02 ff ff",
        "a5 a5 02 94 08 00 00 31 00", // a resolution
        "a5 a5 02 d4 08 00 00 61 ea",
        "a5 a5 02 89 08 00 00 20 03", // between two stages
        "a5 a5 02 96 08 00 00 20 03", // behind the last stage: how many there are
        "a5 a5 04 98 08 00 00 07 00 00 00",
        "a5 a5 04 c0 08 00 00 04 08 01 03", // minutes
        "a5 a5 04 c0 08 00 00 04 08 79 03",
        "a5 a5 04 c0 08 00 00 04 08 ff 03",
    ];
    for text in wrong {
        assert!(!takes(Line::Nordic, text), "{text}");
    }
}

#[test]
fn each_line_takes_resolutions_only_its_own_way() {
    let all = "a5 a5 10 88 08 00 00 90 01 20 03 b0 04 40 06 80 0c 00 19 90 65 02 00";
    let one = "a5 a5 02 88 08 00 00 20 03";
    assert!(takes(Line::Lossy, all) && !takes(Line::Nordic, all));
    assert!(takes(Line::Nordic, one) && !takes(Line::Lossy, one));
    // A stage that is used and has none, and more stages than there are.
    let none = "a5 a5 10 88 08 00 00 90 01 ff ff b0 04 40 06 80 0c 00 19 90 65 02 00";
    let eight = "a5 a5 10 88 08 00 00 90 01 20 03 b0 04 40 06 80 0c 00 19 90 65 07 00";
    assert!(!takes(Line::Lossy, none) && !takes(Line::Lossy, eight));
    // Only an `nRF54` mouse has profiles, and only its receiver is asked for its id.
    assert!(!takes(Line::Lossy, "a5 a4 04 80 0c 00 00"));
    assert!(!takes(Line::Lossy, "a5 a4 04 0c 01 00 00"));
    assert!(!takes(Line::Lossy, "a5 a3"));
}
