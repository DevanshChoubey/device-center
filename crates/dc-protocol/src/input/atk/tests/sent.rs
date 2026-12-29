// What can be sent at all, and the lists.
use super::*;

fn sealed(start: &[u8]) -> Vec<u8> {
    let mut report = start.to_vec();
    report.resize(16, 0);
    report.push(talk::check(&report));
    report
}

#[test]
fn bare_commands_do_not_change_anything() {
    for command in 0..=u8::MAX {
        let asked = [
            ONLINE,
            BATTERY_V1,
            IDENTITY_V1,
            PROFILE_V1,
            FIRMWARE_V1,
            RANGE,
        ];
        let known = asked.contains(&command);
        let report = sealed(&[8, command]);
        assert_eq!(
            Frame::new(Family::Atk, report).is_ok(),
            known,
            "{command:02x}"
        );
        let mut report = vec![8, 0, 0x72, 3, 0, 0, command, 0];
        report.resize(64, 0);
        report[1] = report[2..].iter().fold(0, |a: u8, b| a.wrapping_add(*b));
        assert!(Frame::new(Family::Atk, report).is_err(), "{command:02x}");
    }
    for never in NEVER_SENT {
        assert!(SENT.iter().all(|s| s.command != never.command));
    }
}

#[test]
fn profile_write_has_the_exact_derived_atk_hub_shape() {
    // Derived from atk-control protocol.py, build_frame and set_profile: command 0f,
    // address 0, literal length 1, slot 0-3, zero fill and report checksum.
    let frame = Frame::new(Family::Atk, talk::Ask::SetProfile(1).bytes()).unwrap();
    assert_eq!(
        frame.bytes(),
        &[8, 15, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x3C]
    );
    for bad in [
        [8, 15, 0, 0, 0, 1, 4],
        [8, 15, 0, 0, 1, 1, 1],
        [8, 15, 0, 0, 0, 2, 1],
    ] {
        assert!(Frame::new(Family::Atk, sealed(&bad)).is_err());
    }
    assert!(keep::report_fits(
        find(0x373B, 0x11B6).unwrap(),
        frame.bytes()
    ));
    assert!(!keep::report_fits(
        find(0x373B, 0x124C).unwrap(),
        frame.bytes()
    ));
}

#[test]
fn only_a_setting_in_its_own_form_can_be_written() {
    let write = |address: u16, data: &str| {
        let ask = talk::Ask::Write {
            address,
            data: hex(data),
        };
        Frame::new(Family::Atk, ask.bytes()).is_ok()
    };
    assert!(write(0x0A, "0b 4a") && write(0xBB, "78 dd"));
    assert!(write(0x2C, "ff 00 00 56 00 ff 00 56"));
    assert!(write(0xB5, "00 55 00 55 02 53") && write(0xB5, "01 54 0c 49 00 55"));
    assert!(write(0xBD, "e2 73 01 54") && write(0xBD, "00 55 00 55"));
    assert!(write(0x00, "01 54") && write(0x0C, "0f 0f 00 37") && write(0x68, "01 04 00 50"));
    for (address, data) in [
        // The left and the right button, alone and as the maker's app writes them.
        (0x60, "01 01 00 53"),
        (0x64, "01 02 00 52"),
        (0x60, "01 01 00 53 01 02 00 52"),
        // The keys they press.
        (0x100, "02 81 04 00 41 04 00 89"),
        (0x120, "02 81 04 00 41 04 00 89"),
        // A wrong check byte, a rate nobody knows, a stage in use that is not there, a debounce time of 21 ms.
        (0x00, "01 55"),
        // A height above the scale, no time to sleep, and colours of which one has a wrong check byte.
        (0x0A, "0c 49"),
        (0xBB, "00 55"),
        (0x2C, "ff 00 00 56 00 ff 00 57"),
        (0x30, "ff 00 00 56 00 ff 00 56"),
        (0x00, "03 52"),
        (0x02, "02 53 02 53"),
        (0xA9, "15 40"),
        // How the sensor samples without its sleep before it, a mode that only its number is known of, one with a wrong check byte in front.
        (0xB9, "01 54"),
        (0xB5, "00 55 06 4f 03 52"),
        (0xB5, "00 55 06 4e 01 54"),
        // Turned by 31 degrees, by 5 and off, by none and on, and one half of it.
        (0xBD, "1f 36 01 54"),
        (0xBD, "05 50 00 55"),
        (0xBD, "00 55 01 54"),
        (0xBD, "05 50"),
        // The wheel guard, one colour alone, a macro, and in the middle of a stage.
        (0x06, "0a 4b"),
        (0x2C, "ff 00 00 56"),
        (0x300, "08 02 02 02"),
        (0x0E, "0f 0f 00 37"),
        (0x1B02, "8f 01 8f 01 00 35"),
        (0x1B30, "8f 01 8f 01 00 35"),
    ] {
        assert!(!write(address, data), "{address:#x} {data}");
    }
    let button = |button| {
        let ask = talk::Ask::SetButton {
            behind: true,
            button,
        };
        Frame::new(Family::Atk, ask.bytes()).is_ok()
    };
    assert!(button([3, 1, 0, 4, 0]));
    for no in [
        [0, 1, 0, 0, 0],
        [1, 1, 0, 1, 0],
        [6, 1, 0, 0, 0],
        [3, 6, 0, 0, 0],
    ] {
        assert!(!button(no), "{no:?}");
    }
    // Not read either: the serial number and the macros.
    for (address, length) in [(0xF0, 10), (0x300, 10), (0x00, 0), (0x00, 11)] {
        let ask = talk::Ask::Read { address, length };
        assert!(
            Frame::new(Family::Atk, ask.bytes()).is_err(),
            "{address:#x}"
        );
    }
}

#[test]
fn every_name_is_listed_once_and_in_order() {
    let keys: Vec<_> = identities::ROWS.iter().map(|r| (r.0, r.1, r.2)).collect();
    assert!(keys.windows(2).all(|w| w[0] < w[1]));
    assert!(identities::ROWS.iter().all(|r| !r.3.is_empty()));
}

#[test]
fn only_the_id_with_a_published_descriptor_is_opened_where_keys_would_come_along() {
    let open: Vec<_> = MODELS.iter().filter(|m| !is_shared(m)).collect();
    let ids: Vec<_> = open.iter().map(|m| (m.vendor, m.product)).collect();
    assert_eq!(ids, [NK_CABLE]);
    assert_eq!(linux_interface(open[0]), Some(1));
    assert!(
        MODELS
            .iter()
            .filter(|m| is_shared(m))
            .all(|m| linux_interface(m).is_none())
    );
    assert!(!is_shared(find(0x1532, 0x00AB).expect("a Razer mouse")));
}
