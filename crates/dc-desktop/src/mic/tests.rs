use std::cell::Cell;

use super::*;

#[test]
fn addresses_parse_with_any_of_the_three_separators() {
    let want = Some([0xAA, 0xBB, 0xCC, 0x0D, 0xEE, 0xFF]);
    assert_eq!(parse_address("AA:BB:CC:0D:EE:FF"), want);
    assert_eq!(parse_address("aa_bb_cc_0d_ee_ff"), want);
    // macOS writes a Bluetooth device's id as its address followed by more text.
    assert_eq!(parse_address("aa-bb-cc-0d-ee-ff:input"), want);
}

#[test]
fn anything_else_is_not_an_address() {
    for text in [
        "",
        "AA:BB:CC:DD:EE",
        "AA:BB:CC:DD:EE:GG",
        "+A:BB:CC:DD:EE:FF",
        "AABBCCDDEEFF00000",
    ] {
        assert_eq!(parse_address(text), None, "{text}");
    }
}

fn reading(muted: bool, keep: Keep) -> MicReading {
    MicReading {
        headsets: BTreeMap::from([(
            DeviceId::from_bytes([1; 16]),
            Headset {
                muted,
                quality: Quality::Music,
            },
        )]),
        keep,
        other_mic: true,
    }
}

#[test]
fn a_change_is_confirmed_by_the_first_reading_that_shows_it() {
    let reads = Cell::new(0);
    let got = confirm(
        5,
        Duration::ZERO,
        "the mute",
        || {
            reads.set(reads.get() + 1);
            Ok(reading(reads.get() >= 3, Keep::Off))
        },
        |r| mute_is(r, DeviceId::from_bytes([1; 16]), true),
    );
    assert_eq!(got, Ok(reading(true, Keep::Off)));
    assert_eq!(reads.get(), 3);
}

#[test]
fn a_change_that_never_reads_back_is_refused() {
    let got = confirm(
        3,
        Duration::ZERO,
        "the setting",
        || Ok(reading(false, Keep::Off)),
        |r| keep_is(r, true),
    );
    assert_eq!(
        got,
        Err(DesktopError::Refused(
            "the setting did not read back".to_owned()
        ))
    );
    // A headset that is not listed is not muted.
    assert!(!mute_is(
        &reading(true, Keep::Off),
        DeviceId::from_bytes([2; 16]),
        true
    ));
    assert!(!keep_is(&reading(false, Keep::NotOnThisSystem), true));
    assert!(!keep_is(&reading(false, Keep::NotOnThisSystem), false));
}
