use super::super::super::Family;
use super::super::super::guard::{Frame, never_sent, sent};
use super::super::{command_of, models::MODELS};
use super::*;

fn ok(bytes: Vec<u8>) -> bool {
    Frame::new(Family::Mchose, bytes).is_ok()
}

#[test]
fn what_is_never_sent_is_not_on_the_list() {
    for n in never_sent(Family::Mchose) {
        assert!(sent(Family::Mchose).iter().all(|s| s.command != n.command));
    }
}

#[test]
fn a_question_is_the_bytes_the_sources_give() {
    let battery = hub::report(hub::BATTERY, &[]);
    assert_eq!(battery, plain(0x11, &[0x06]));
    assert_eq!(hub::report(hub::CONFIG, &[]), plain(0x12, &[0x67]));
    let g3 = g3::question(g3::BATTERY);
    assert_eq!(g3[..9], [0, 0x55, 0x30, 0xA5, 0x0B, 0x2E, 1, 1, 1]);
    // `mitsimi/mchose-tray` `f76a748b` `PROTOCOL.md`.
    assert_eq!(
        v3::report(v3::INFO, &[])[..9],
        [0x4D, 1, 1, 0, 0, 9, 0, 0, 8]
    );
    assert_eq!(
        a5::report(a5::DPI, &[1, 6])[..8],
        [0, 0, 2, 10, 1, 0x81, 1, 6]
    );
    let all = [
        battery,
        g3,
        v3::report(v3::DPI, &[0, 0]),
        a5::report(a5::DPI, &[1, 6]),
    ];
    assert!(all.into_iter().all(ok));
}

#[test]
fn what_would_harm_a_mouse_is_refused() {
    let refused = [
        // Reset, profile switch, game mode, macro, the whole configuration, a profile's name.
        plain(0x11, &[0x0B, 0, 0xAA]),
        plain(0x11, &[0x0B, 1, 1]),
        plain(0x11, &[0x58, 1]),
        plain(0x11, &[0x02, 0]),
        plain(0x12, &[0x55, 3]),
        plain(0x12, &[&[0x57][..], &L7_BLOCK].concat()),
        plain(0x12, &[0x59, 1, 0x41]),
        // The left and the right button, and a place there is none of.
        plain(0x12, &[0x52, 0, 0, 9, 0xFF, 0xFF, 0xFF]),
        plain(0x12, &[0x52, 2, 0, 0, 0, 0, 0]),
        plain(0x12, &[0x52, 6, 0, 0, 0, 0, 0]),
        // A performance mode and angles that the maker's app does not have. Those it has pass since 2026-12-29 (the test below).
        plain(0x11, &[0x42, 1, 0, 0, 0, 0, 0, 4]),
        plain(0x11, &[0x42, 1, 0, 0, 0, 0, 0, 0, 1, 31]),
        plain(0x11, &[0x42, 1, 0, 0, 0, 0, 0, 0, 0, 5]),
        // Two switches of the sensor at once.
        plain(0x11, &[0x42, 1, 1, 0, 1]),
        // Values that no mouse has.
        plain(0x11, &[0x42, 1, 3]),
        plain(0x11, &[0x42, 3]),
        plain(0x11, &[0x43, 21]),
        plain(0x11, &[0x41, 6, 0]),
        plain(0x11, &[0x41, 2, 2]),
        plain(0x11, &[0x0A, 1, 0]),
        plain(0x11, &[0x0A, 1, 101]),
        // A question with something in it, and the interface for the firmware.
        plain(0x11, &[0x06, 1]),
        vec![0x2A; 21],
        // V3: buttons, reset, profile, a single stage.
        v3::report(0x0101, &[0, 0, 6]),
        v3::report(0x0105, &[]),
        v3::report(0x0906, &[1]),
        v3::report(0x0104, &[0, 0, 0, 0x20, 3]),
        // A5: reset, the reset of a profile, its switch, a button.
        a5::report(0xA0C0, &[0xC0, 1]),
        a5::report(0xA10D, &[1]),
        a5::report(0xA005, &[2]),
        a5::report(0xA300, &[1, 1, 0, 0, 0]),
        Vec::new(),
    ];
    for bytes in refused {
        assert!(!ok(bytes.clone()), "{bytes:02x?}");
    }
}

#[test]
fn only_the_modes_and_angles_of_the_makers_app_pass() {
    for byte in 0..=u8::MAX {
        let angle = (-30..=30).contains(&byte.cast_signed());
        let sent = |fields: &[u8]| ok(plain(0x11, &[&[0x42, 1][..], fields].concat()));
        assert_eq!(sent(&[0, 0, 0, 0, 0, byte]), byte <= 3, "mode {byte}");
        assert_eq!(sent(&[0, 0, 0, 0, 0, 0, 1, byte]), angle, "angle {byte}");
        assert_eq!(sent(&[0, 0, 0, 0, 0, 0, byte, 5]), byte == 1, "{byte}");
        // The fields that nobody names, and what comes behind.
        for at in [3, 4, 8] {
            let mut fields = [0; 9];
            fields[at] = byte;
            assert_eq!(sent(&fields), byte == 0, "{at} {byte}");
        }
        let mut block = V3_SETTINGS;
        block[6] = byte;
        assert_eq!(ok(v3::report(v3::SET_SETTINGS, &block)), angle);
        (block[5], block[6]) = (byte, 0);
        assert_eq!(ok(v3::report(v3::SET_SETTINGS, &block)), byte & 3 != 3);
    }
    // Two things at once.
    assert!(!ok(plain(0x11, &[0x42, 1, 0, 0, 0, 0, 0, 2, 1, 5])));
    assert!(!ok(plain(0x11, &[0x42, 1, 1, 0, 0, 0, 0, 2])));
}

// The left button is 0 and the right one 2, in every protocol the only commands with a button in them are these.
#[test]
fn no_report_can_have_the_left_or_the_right_button_in_it() {
    for place in 0..=u8::MAX {
        for kind in 0..=u8::MAX {
            let bytes = plain(0x12, &[0x52, place, 0, kind, 0, 1, 0]);
            let writable = [1, 3, 4, 5].contains(&place) && kind <= 10;
            assert_eq!(ok(bytes), writable, "{place} {kind}");
        }
    }
    let never: Vec<u16> = never_sent(Family::Mchose)
        .iter()
        .map(|n| n.command)
        .collect();
    for block in [0x1257, 0x5509, 0x0101, 0xA300] {
        assert!(never.contains(&block), "{block:04x}");
    }
    // What a G3 V2 is written holds none, and its command for them is refused whatever is in it.
    let mut buttons = g3::write(&G3_CONFIG);
    buttons[2] = 0x09;
    assert!(!ok(buttons));
}

#[test]
fn a_block_that_is_none_is_not_written() {
    assert!(ok(g3::write(&G3_CONFIG)));
    for (at, wrong) in [
        (10, 5),
        (11, 0),
        (11, 7),
        (12, 7),
        (14, 0),
        (51, 21),
        (52, 101),
    ] {
        let mut block = G3_CONFIG;
        block[at] = wrong;
        assert!(!ok(g3::write(&block)), "{at}");
    }
    let settings = |at: usize, wrong: u8| {
        let mut all = V3_SETTINGS;
        all[at] = wrong;
        v3::report(v3::SET_SETTINGS, &all)
    };
    assert!(ok(settings(0, 0)));
    for (at, wrong) in [
        (0, 9),
        (1, 0x11),
        (2, 0x46),
        (3, 61),
        (4, 2),
        (7, 21),
        (8, 21),
    ] {
        assert!(!ok(settings(at, wrong)), "{at}");
    }
    assert!(!ok(v3::report(v3::SET_SETTINGS, &V3_SETTINGS[..9])));
    // The resolutions as they are read, where the count has another place.
    assert!(!ok(v3::report(v3::SET_DPI, &V3_DPI)));
}

#[test]
fn no_byte_of_a_report_can_change_unseen() {
    let mut right = v3::report(v3::INFO, &[]);
    assert_eq!(command_of(&right), Some(v3::INFO));
    for at in 0..right.len() {
        right[at] ^= 0x10;
        assert_eq!(command_of(&right), None, "{at}");
        right[at] ^= 0x10;
    }
}

#[test]
fn every_question_fits_the_channel_of_its_mouse() {
    for m in MODELS {
        let mut talk = ask(m);
        let frame = talk.next().unwrap().frame.unwrap();
        assert!(m.channel.kind_of(frame.bytes()).is_some(), "{}", m.name);
    }
}
