//! Tests of the custom equalizer list.

use super::*;

const COMMAND: u16 = 0x8122;

/// One preset, laid out by hand from derived-private: PN-OPPO-368 (`<selected> <min> <max> <id>
/// <nameLen> <name> <bands> [<freq u16 LE> <gain s8>]`) with the values of PN-OPPO-376: id 4,
/// "Custom1", selected, `FA 06` (-6..6), the default six bands 62, 250, 1000, 4000, 8000, 16000 Hz
/// with gains -6, 0, 2, 0, 0, 6. The same layout: realme-buds-control `buds/protocol.py:254-282`
/// (e095201).
const CUSTOM1: [u8; 31] = [
    0x01, 0xFA, 0x06, 0x04, 0x07, b'C', b'u', b's', b't', b'o', b'm', b'1', 0x06, 0x3E, 0x00, 0xFA,
    0xFA, 0x00, 0x00, 0xE8, 0x03, 0x02, 0xA0, 0x0F, 0x00, 0x40, 0x1F, 0x00, 0x80, 0x3E, 0x06,
];

fn band(hz: u16, gain: i8) -> CustomBand {
    CustomBand { hz, gain }
}

fn custom1() -> CustomPreset {
    // derived-private: PN-OPPO-376 (the preset), PN-OPPO-368 (`FA 06` is -6..+6).
    CustomPreset {
        id: 4,
        name: "Custom1".to_owned(),
        selected: true,
        min: -6,
        max: 6,
        bands: vec![
            band(62, -6),
            band(250, 0),
            band(1000, 2),
            band(4000, 0),
            band(8000, 0),
            band(16000, 6),
        ],
    }
}

fn list(entries: &[&[u8]]) -> Vec<u8> {
    let mut out = vec![u8::try_from(entries.len()).unwrap()];
    for e in entries {
        out.extend_from_slice(e);
    }
    out
}

#[test]
fn one_preset_reads_as_the_earbuds_report_it() {
    assert_eq!(presets(COMMAND, &list(&[&CUSTOM1])), Ok(vec![custom1()]));
}

// The T500 Pro capture's ids 04 to 06 (derived-private: PN-OPPO-368); a second preset with ten bands
// (PN-OPPO-377: `customEqBands` 31 to 16000 Hz) and range `FB 05` (-5..5, PN-OPPO-368), not selected,
// with an empty name.
#[test]
fn several_presets_and_ten_bands() {
    let ten: [u8; 36] = [
        0x00, 0xFB, 0x05, 0x05, 0x00, 0x0A, 0x1F, 0x00, 0x05, 0x3E, 0x00, 0x04, 0x7D, 0x00, 0x03,
        0xFA, 0x00, 0x02, 0xF4, 0x01, 0x01, 0xE8, 0x03, 0x00, 0xD0, 0x07, 0xFF, 0xA0, 0x0F, 0xFE,
        0x40, 0x1F, 0xFD, 0x80, 0x3E, 0xFB,
    ];
    let got = presets(COMMAND, &list(&[&CUSTOM1, &ten])).unwrap();
    assert_eq!(got.len(), 2);
    assert_eq!(got[0], custom1());
    let second = &got[1];
    assert_eq!(
        (second.id, second.name.as_str(), second.selected),
        (5, "", false)
    );
    assert_eq!((second.min, second.max), (-5, 5));
    let hz: Vec<u16> = second.bands.iter().map(|b| b.hz).collect();
    assert_eq!(hz, [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000]);
    let gains: Vec<i8> = second.bands.iter().map(|b| b.gain).collect();
    assert_eq!(gains, [5, 4, 3, 2, 1, 0, -1, -2, -3, -5]);
}

#[test]
fn an_empty_list_has_no_preset() {
    assert_eq!(presets(COMMAND, &[0x00]), Ok(Vec::new()));
}

#[test]
fn a_list_cut_short_is_too_short() {
    let short = Err(MessageError::TooShort { command: COMMAND });
    assert_eq!(presets(COMMAND, &[]), short);
    let whole = list(&[&CUSTOM1]);
    // Every cut inside the preset: header, name, band count, a band.
    for len in 1..whole.len() {
        assert_eq!(presets(COMMAND, &whole[..len]), short, "cut at {len}");
    }
    // A count of two with one preset.
    let mut two = whole.clone();
    two[0] = 2;
    assert_eq!(presets(COMMAND, &two), short);
}

#[test]
fn a_flag_range_or_gain_outside_the_layout_is_invalid() {
    let mut flag = CUSTOM1;
    flag[0] = 0x02;
    assert!(matches!(
        presets(COMMAND, &list(&[&flag])),
        Err(MessageError::Invalid {
            what: "custom equalizer selected flag",
            raw: 2,
            ..
        })
    ));
    let mut range = CUSTOM1;
    range[1] = 0x06;
    range[2] = 0xFA;
    assert!(matches!(
        presets(COMMAND, &list(&[&range])),
        Err(MessageError::Invalid {
            what: "custom equalizer range",
            ..
        })
    ));
    // The last band at 7, one above the preset's max.
    let mut gain = CUSTOM1;
    gain[30] = 0x07;
    assert!(matches!(
        presets(COMMAND, &list(&[&gain])),
        Err(MessageError::Invalid {
            what: "custom equalizer gain",
            raw: 7,
            ..
        })
    ));
}

#[test]
fn a_name_that_is_not_utf8_is_kept_with_a_replacement() {
    let mut odd = CUSTOM1;
    odd[5] = 0xFF;
    let got = presets(COMMAND, &list(&[&odd])).unwrap();
    assert_eq!(got[0].name, "\u{FFFD}ustom1");
}

// Bytes after the last preset the count names are not read as nothing: the list is exact, as the
// dual connection list is (`hosts.rs`), so the scrubber can say where every name lies (rule D7).
// The layout (derived-private: PN-OPPO-368) names no byte after the presets.
#[test]
fn bytes_after_the_last_preset_are_invalid() {
    let mut trailing = list(&[&CUSTOM1]);
    trailing.push(0x00);
    assert_eq!(
        presets(COMMAND, &trailing),
        Err(MessageError::Invalid {
            command: COMMAND,
            what: "custom equalizer list length",
            raw: 1,
        })
    );
    // A count of one with two presets: the second is 31 bytes the count does not name.
    let mut two = list(&[&CUSTOM1, &CUSTOM1]);
    two[0] = 1;
    assert_eq!(
        presets(COMMAND, &two),
        Err(MessageError::Invalid {
            command: COMMAND,
            what: "custom equalizer list length",
            raw: 31,
        })
    );
}

// A preset's name is the user's own words, personal data as a host's name is (rule D7): `Debug`
// prints no name, as `Host`'s does, and every other field as it is.
#[test]
fn debug_prints_no_preset_name() {
    let shown = format!("{:?}", custom1());
    assert!(!shown.contains("Custom1"), "{shown}");
    assert!(shown.contains("name: \"<redacted>\""), "{shown}");
    for field in ["id: 4", "selected: true", "min: -6", "max: 6", "hz: 16000"] {
        assert!(shown.contains(field), "{field} in {shown}");
    }
    let pretty = format!("{:#?}", custom1());
    assert!(!pretty.contains("Custom1"), "{pretty}");
}

#[test]
fn a_change_keeps_everything_but_the_gains() {
    let preset = custom1();
    let gains: Vec<i8> = preset.bands.iter().map(|_| -1).collect();
    let payload = change_payload(&preset, &gains).unwrap();
    // Read back as the list would show it, the action byte aside.
    let mut bytes = vec![1, u8::from(preset.selected)];
    bytes.extend_from_slice(&payload[1..]);
    let mut wanted = preset.clone();
    for band in &mut wanted.bands {
        band.gain = -1;
    }
    assert_eq!(presets(0x8122, &bytes).unwrap(), [wanted]);
    assert_eq!(change_payload(&preset, &gains[1..]), None);
    let mut unnameable = preset;
    unnameable.name = String::from("a\u{FFFD}");
    assert_eq!(change_payload(&unnameable, &gains), None);
}
