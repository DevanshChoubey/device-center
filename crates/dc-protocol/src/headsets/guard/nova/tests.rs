use super::super::super::models::{MODELS, find};
use super::super::{Request, encode as ask_the_old_way};
use super::*;
use crate::headsets::extras::Tap;

fn model(product: u16) -> &'static Model {
    find(0x1038, product).unwrap()
}

fn bytes(product: u16, ask: Ask) -> Result<Vec<u8>, Refusal> {
    encode(model(product), &ask).map(|f| f.bytes().to_vec())
}

/// observed: an Arctis Nova 7P Gen 2 (2298), firmware not recorded, Linux, 2026: its answer to `32 00`, with the maker's preset "Flat", in
/// loteran/Arctis-Sound-Manager cf5ece8 `tests/test_hardware_eq_readback.py` L89-L102.
const SEVEN_FLAT: [u8; 64] = [
    0x32, 0x00, 0x20, 0x00, 0x01, 0x00, 0x86, 0x05, 0x40, 0x00, 0x01, 0x00, 0x86, 0x05, 0x7d, 0x00,
    0x01, 0x00, 0x86, 0x05, 0xfa, 0x00, 0x01, 0x00, 0x86, 0x05, 0xf4, 0x01, 0x01, 0x00, 0x86, 0x05,
    0xe8, 0x03, 0x01, 0x00, 0x86, 0x05, 0xd0, 0x07, 0x01, 0x00, 0x86, 0x05, 0xa0, 0x0f, 0x01, 0x00,
    0x86, 0x05, 0x40, 0x1f, 0x01, 0x00, 0x86, 0x05, 0x80, 0x3e, 0x01, 0x00, 0x86, 0x05, 0x00, 0x00,
];
/// observed: an Arctis Nova 5 (2232), firmware not recorded, Linux, 2026: its answer to `20`, the same file L460-L473.
const FIVE_FOCUS: [u8; 64] = [
    0x20, 0x20, 0x00, 0x04, 0x0a, 0x86, 0x05, 0x40, 0x00, 0x01, 0x0d, 0x86, 0x05, 0x7d, 0x00, 0x01,
    0x12, 0x86, 0x05, 0xfa, 0x00, 0x01, 0x0d, 0x86, 0x05, 0xf4, 0x01, 0x01, 0x0f, 0x86, 0x05, 0xe8,
    0x03, 0x01, 0x1c, 0x86, 0x05, 0xd0, 0x07, 0x01, 0x20, 0x86, 0x05, 0xa0, 0x0f, 0x01, 0x0d, 0x86,
    0x05, 0x40, 0x1f, 0x01, 0x14, 0x86, 0x05, 0x80, 0x3e, 0x01, 0x14, 0x86, 0x05, 0x0f, 0x00, 0x01,
];

fn words(product: u16, what: Extra, value: u8) -> String {
    model(product).extra(what).unwrap().words(value)
}

// Typed out from Linux-Arctis-Manager 1ccd4e4: `base_arctis_nova_elite.yaml` L101-L201, `base_arctis_gamebuds_dongle.yaml` L57-L61 and
// L119-L138, `base_arctis_pro_wireless.yaml` L23-L70.
#[test]
fn the_later_bases_the_buds_and_the_pro_wireless_get_theirs() {
    for (product, what, value, expected) in [
        (0x2244, Extra::NoiseControl, 2, &[1, 0xBD, 2][..]),
        (0x2270, Extra::CancellingLevel, 3, &[1, 0xB8, 3]),
        (0x2290, Extra::AmbientLevel, 10, &[1, 0xB9, 10]),
        (0x2290, Extra::MuteLight, 1, &[1, 0xBF, 1]),
        (0x2290, Extra::StartBluetooth, 1, &[1, 0xB2, 1]),
        (0x2290, Extra::CallSound, 2, &[1, 0xB3, 2]),
        (0x2244, Extra::ScreenOff, 6, &[1, 0x83, 6]),
        (0x2244, Extra::ScreenBrightness, 10, &[1, 0x85, 10]),
        (0x2244, Extra::HomeScreen, 1, &[1, 0x89, 1]),
        (0x230A, Extra::NoiseControl, 1, &[0, 0xBD, 1]),
        (0x230A, Extra::CancellingLevel, 1, &[0, 0xB8, 1]),
        (0x2317, Extra::AmbientLevel, 6, &[0, 0xB9, 6]),
        (0x2317, Extra::WearSensor, 0, &[0, 0xC5, 0]),
        (0x1290, Extra::MuteLight, 0, &[0, 0x3E, 0xAA, 0]),
        (0x1290, Extra::ScreenBrightness, 10, &[0, 0x85, 0xAA, 10]),
        (0x1290, Extra::ScreenOff, 60, &[0, 0x60, 0xAA, 60]),
        (0x1290, Extra::StartBluetooth, 1, &[0, 0x62, 0xAA, 1]),
        (0x1290, Extra::CallSound, 1, &[0, 0x63, 0xAA, 1]),
    ] {
        assert_eq!(
            bytes(product, Ask::Set(what, value)).as_deref(),
            Ok(expected),
            "{product:#x}"
        );
    }
    assert_eq!(bytes(0x2244, Ask::Screen).unwrap(), [1, 0x80]);
    for (product, what, value) in [
        (0x2244, Extra::CancellingLevel, 0),
        (0x2244, Extra::ScreenBrightness, 0),
        (0x230A, Extra::AmbientLevel, 5),
        (0x1290, Extra::ScreenOff, 0),
        (0x1290, Extra::CallSound, 2),
    ] {
        assert!(matches!(
            bytes(product, Ask::Set(what, value)),
            Err(Refusal::Value(_))
        ));
    }
    // What they do not say, and what they do not have.
    for (product, what) in [
        (0x2244, Extra::MicrophoneLevel),
        (0x2290, Extra::NoiseFilter),
        (0x230A, Extra::ScreenOff),
        (0x1290, Extra::Preset),
    ] {
        assert!(bytes(product, Ask::Set(what, 1)).is_err());
    }
    assert!(bytes(0x230A, Ask::Screen).is_err());
    assert!(bytes(0x1290, Ask::Screen).is_err());
    assert!(bytes(0x2244, Ask::Stream([1, 1, 1])).is_err());
    assert!(bytes(0x2244, Ask::Curve(Curve::Dongle)).is_err());
}

#[test]
fn the_equalizers_of_real_headsets_are_read() {
    let seven = model(0x227E);
    let flat = bands(seven, Curve::Dongle, &SEVEN_FLAT).unwrap();
    let five = model(0x2232);
    let focus = bands(five, Curve::Dongle, &FIVE_FOCUS).unwrap();
    let hertz = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16_000];
    let gains = [
        "-5", "-3.5", "-1", "-3.5", "-2.5", "+4", "+6", "-3.5", "0", "0",
    ];
    for n in 0..10_u8 {
        let at = usize::from(n);
        assert_eq!(gain(seven, &flat, n), Some((120, hertz[at])));
        assert_eq!(words(0x227E, Extra::Band(n), 120), "0 dB");
        let (value, frequency) = gain(five, &focus, n).unwrap();
        assert_eq!(frequency, hertz[at]);
        assert_eq!(
            words(0x2232, Extra::Band(n), value),
            format!("{} dB", gains[at])
        );
    }
    // One byte further on the same bytes are bands of 8192 Hz and more, which no headset has with that width.
    assert_eq!(bands(five, Curve::Dongle, &SEVEN_FLAT), None);
    assert_eq!(bands(seven, Curve::Dongle, &SEVEN_FLAT[..61]), None);
}

// The gains: SteelSeries' own words, 0 dB = 00, 12 dB = 78, -12 dB = 88 (Linux-Arctis-Manager 1ccd4e4, `docs/v3-backlog.md` L416); on a
// Nova 5 2 x (10 + dB) (the same, L370).
#[test]
fn a_change_moves_one_gain_and_nothing_else() {
    let seven = model(0x227E);
    let flat = bands(seven, Curve::Dongle, &SEVEN_FLAT).unwrap();
    for (value, raw) in [(0, 0x88), (120, 0), (240, 0x78), (125, 5), (115, 0xFB)] {
        let changed = with_gain(seven, flat, 9, value).unwrap();
        let mut expected = flat;
        expected[57] = raw;
        assert_eq!(changed, expected);
        assert_eq!(gain(seven, &changed, 9), Some((value, 16_000)));
    }
    assert_eq!(with_gain(seven, flat, 0, 241), None);
    assert_eq!(with_gain(seven, flat, 10, 120), None);
    let five = model(0x2232);
    let focus = bands(five, Curve::Dongle, &FIVE_FOCUS).unwrap();
    assert_eq!(with_gain(five, focus, 0, 40).unwrap()[3], 40);
    assert_eq!(with_gain(five, focus, 0, 41), None);
    // A Nova 3 writes them as a Nova 7 does, in the frame of a Nova 5.
    let three = model(0x2269);
    assert_eq!(with_gain(three, flat, 0, 0).unwrap()[3], 0x88);
}

// Typed out from the files at each entry, so that a change to the lists cannot move with the test.
#[test]
fn each_headset_gets_the_bytes_of_its_sources() {
    let flat = bands(model(0x227E), Curve::Dongle, &SEVEN_FLAT).unwrap();
    let after = |head: &[u8]| [head, &flat].concat();
    for (product, ask, expected) in [
        (0x227E, Ask::Curve(Curve::Dongle), vec![0, 0x32, 0]),
        (0x227E, Ask::Curve(Curve::Microphone), vec![0, 0x32, 2]),
        (
            0x227E,
            Ask::Name(Curve::Bluetooth),
            [&[0, 0xA7, 1, 1][..], b"Custom"].concat(),
        ),
        (
            0x227E,
            Ask::Bands(Curve::Bluetooth, flat),
            after(&[0, 0x33, 1]),
        ),
        (0x227E, Ask::Apply, vec![0, 0x27]),
        (
            0x22A9,
            Ask::Set(Extra::MicrophoneLevel, 7),
            vec![0, 0x37, 7],
        ),
        (0x227E, Ask::Set(Extra::MuteLight, 3), vec![0, 0xAE, 3]),
        (0x227E, Ask::Set(Extra::StartBluetooth, 1), vec![0, 0xB2, 1]),
        (0x227E, Ask::Set(Extra::CallSound, 2), vec![0, 0xB3, 2]),
        (0x2269, Ask::Bands(Curve::Dongle, flat), after(&[0, 0x33])),
        (
            0x2269,
            Ask::Bands(Curve::Bluetooth, flat),
            after(&[0, 0x34]),
        ),
        (0x2269, Ask::Curve(Curve::Bluetooth), vec![0, 0x22]),
        (
            0x2269,
            Ask::Set(Extra::MicrophoneLevel, 15),
            vec![0, 0x37, 15],
        ),
        (0x2232, Ask::Set(Extra::MuteLight, 10), vec![0, 0xAE, 10]),
        (0x12E0, Ask::Screen, vec![6, 0x80]),
        (
            0x12E0,
            Ask::Set(Extra::MicrophoneLevel, 10),
            vec![6, 0x37, 10],
        ),
        (0x12E0, Ask::Set(Extra::Preset, 18), vec![6, 0x2E, 18]),
        (0x12E0, Ask::Set(Extra::LineOut, 2), vec![6, 0x43, 2]),
        (0x12E0, Ask::Set(Extra::StartBluetooth, 0), vec![6, 0xB2, 0]),
        (0x12E0, Ask::Set(Extra::CallSound, 1), vec![6, 0xB3, 1]),
        (0x12E0, Ask::Set(Extra::MuteLight, 1), vec![6, 0xBF, 1]),
        (0x12E0, Ask::Set(Extra::ScreenOff, 6), vec![6, 0x83, 6]),
        (
            0x12E0,
            Ask::Set(Extra::ScreenBrightness, 10),
            vec![6, 0x85, 10],
        ),
        (0x12E0, Ask::Set(Extra::HomeScreen, 1), vec![6, 0x89, 1]),
        (
            0x12E0,
            Ask::Stream([100, 0, 30]),
            vec![6, 0x47, 100, 100, 0, 30],
        ),
        (
            0x12E0,
            Ask::Gains([20; 10]),
            [&[6, 0x33][..], &[20; 10]].concat(),
        ),
    ] {
        assert_eq!(
            bytes(product, ask).as_ref(),
            Ok(&expected),
            "{product:X} {ask:?}"
        );
    }
}

#[test]
fn what_a_headset_does_not_take_is_not_sent() {
    let flat = bands(model(0x227E), Curve::Dongle, &SEVEN_FLAT).unwrap();
    let focus = bands(model(0x2232), Curve::Dongle, &FIVE_FOCUS).unwrap();
    let mut loud = flat;
    loud[3] = 0x79;
    let mut nowhere = flat;
    nowhere[0] = 0;
    for (product, ask) in [
        // Silence is for the button of the headset.
        (0x227E, Ask::Set(Extra::MicrophoneLevel, 0)),
        (0x12E0, Ask::Set(Extra::MicrophoneLevel, 0)),
        (0x227E, Ask::Set(Extra::MicrophoneLevel, 8)),
        (0x2232, Ask::Set(Extra::MuteLight, 2)),
        (0x2269, Ask::Set(Extra::MuteLight, 1)),
        (0x12E0, Ask::Set(Extra::Preset, 19)),
        (0x12E0, Ask::Set(Extra::Surround, 1)),
        (0x12E0, Ask::Stream([101, 0, 0])),
        (0x12E0, Ask::Gains([41; 10])),
        (0x12E0, Ask::Apply),
        (0x12E0, Ask::Curve(Curve::Dongle)),
        (0x227E, Ask::Bands(Curve::Dongle, loud)),
        (0x227E, Ask::Bands(Curve::Dongle, nowhere)),
        // The gains of a Nova 7 are none of a Nova 5: 88 is -12 dB there and too much here.
        (
            0x2232,
            Ask::Bands(Curve::Dongle, with_gain(model(0x227E), flat, 0, 0).unwrap()),
        ),
        (0x2232, Ask::Bands(Curve::Microphone, focus)),
        // One source alone: only shown.
        (0x2232, Ask::Bands(Curve::Bluetooth, focus)),
        // 27 is the volume limiter of a Nova 5.
        (0x2232, Ask::Apply),
        (0x2269, Ask::Apply),
        (0x2202, Ask::Set(Extra::MicrophoneLevel, 1)),
        (0x12C2, Ask::Screen),
    ] {
        assert!(bytes(product, ask).is_err(), "{product:X} {ask:?}");
    }
    for product in [0x2232, 0x2269] {
        let refused = check(model(product), &[0, 0x27, 1]);
        assert_eq!(refused, Err(Refusal::NeverSent("volume limiter")));
        let radio = check(model(product), &[0, 0x35, 1]);
        assert_eq!(radio, Err(Refusal::NeverSent("radio mode")));
    }
    assert_eq!(
        check(model(0x227E), &[0, 0x3A, 1]),
        Err(Refusal::NeverSent("volume limiter"))
    );
    assert!(check(model(0x12E0), &[6, 0xC3, 1]).is_err());
}

#[test]
fn every_setting_has_a_command_with_a_source_and_none_is_on_a_list_of_never() {
    for m in MODELS {
        let nova = [Family::NovaPro, Family::NovaPercent, Family::NovaFive].contains(&m.family);
        if !nova {
            continue;
        }
        for offer in m.extras {
            let whole = offer.what.band().is_some()
                || [Extra::StreamMain, Extra::StreamAux, Extra::StreamMicrophone]
                    .contains(&offer.what);
            assert_eq!(setting(m, offer.what).is_some(), !whole, "{:?}", offer.what);
        }
    }
    let all = SETTINGS.iter().chain(FIVE).chain(THREE);
    for (families, command, basis) in all.map(|s| (vec![s.family], s.command, s.basis)).chain(
        SENT.iter()
            .map(|s| (s.families.to_vec(), s.command, s.basis)),
    ) {
        assert_eq!(basis.lacks(u16::from(command)), None, "{command:X}");
        for family in families {
            assert_eq!(denied(family, u32::from(command)), None, "{command:X}");
        }
    }
    // The old way knows none of them.
    assert!(ask_the_old_way(model(0x12E0), Request::Charging, None).is_err());
}

// derived-upstream: elegos/Linux-Arctis-Manager 1ccd4e4, base_arctis_nova_5.yaml L162-L169: 34 and the ten bands. The bands are those of a real one.
#[test]
fn a_trial_turns_the_lowest_three_bands_down_and_nothing_else() {
    let five = model(0x2232);
    let old = bands(five, Curve::Dongle, &FIVE_FOCUS).unwrap();
    let new = lower(five, &old).unwrap();
    let (before, after) = (gains(&old), gains(&new));
    for n in 0..10 {
        let expected = if n < 3 {
            before[n].saturating_sub(12)
        } else {
            before[n]
        };
        assert_eq!(after[n], expected, "never louder");
        assert!(after[n] <= before[n]);
    }
    let mut back = new;
    for n in 0..3 {
        back[n * 6 + 3] = old[n * 6 + 3];
    }
    assert_eq!(back, old, "only gains were touched");
    let frame = encode_tried(five, &new).unwrap();
    assert_eq!(frame.bytes()[..2], [0, 0x34]);
    assert_eq!(frame.bytes()[2..], new);
    // At -10 dB there is nothing to turn down.
    let mut low = old;
    for n in 0..3 {
        low[n * 6 + 3] = 0;
    }
    assert_eq!(lower(five, &low), None);
}

#[test]
fn the_tried_command_goes_only_to_a_nova_5_and_never_on_the_ordinary_way() {
    let old = bands(model(0x2232), Curve::Dongle, &FIVE_FOCUS).unwrap();
    for m in MODELS {
        let five = m.products.contains(&0x2232);
        assert_eq!(encode_tried(m, &old).is_ok(), five, "{}", m.name);
        assert_eq!(lower(m, &old).is_some(), five, "{}", m.name);
    }
    let mut loud = old;
    loud[3] = 41;
    assert!(
        encode_tried(model(0x2232), &loud).is_err(),
        "+10 dB is the most"
    );
    assert!(bytes(0x2232, Ask::Bands(Curve::Bluetooth, old)).is_err());
    assert_eq!(denied(Family::NovaFive, u32::from(TRIED.command)), None);
    // One source, at a commit, for this command: that is what a trial needs.
    let id = u16::from(TRIED.command);
    assert_eq!(Basis::Seen(TRIED.source).lacks(id), None);
}

// observed: a real 1038:2232 (loteran/Arctis-Sound-Manager 86ab0ef, tests/test_nova_5_probe_queries.py).
#[test]
fn the_firmware_is_two_texts_and_none_while_the_headset_is_off() {
    assert_eq!(bytes(0x2232, Ask::Versions).unwrap(), [0, 0x10]);
    assert!(bytes(0x2269, Ask::Versions).is_err() && bytes(0x227E, Ask::Versions).is_err());
    let mut answer = vec![0x10];
    answer.extend_from_slice(b"0.01.022.000");
    answer.extend_from_slice(&[0; 12]);
    answer.extend_from_slice(b"000000001.07");
    let said = versions(&answer).unwrap();
    assert_eq!(
        (said.headset.as_str(), said.dongle.as_str()),
        ("1.7", "0.1.22.0")
    );
    answer[25..].fill(0);
    assert_eq!(versions(&answer), None);
    assert_eq!(versions(&answer[..20]), None);
}

/// derived-doc: the places of loteran/Arctis-Sound-Manager cf5ece8, `devices/gamebuds.yaml` L225-L254 (its action numbers, L416-L520), with a
/// number of its own in each byte that must come back unchanged.
const TAPS: [u8; 26] = [
    0xCD, 0xCD, 0x50, 0xB5, 0xB5, 0x52, 0x31, 0x32, 0x33, 0x49, 0x49, 0x51, 0xB6, 0xE9, 0x53, 0x34,
    0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x01, 0x02,
];

#[test]
fn a_tap_of_the_buds_is_changed_and_every_other_byte_goes_back() {
    let buds = model(0x230A);
    let head = [0xB0, 1, 1, 3, 3, 80, 78, 6, 3, 2, 0, 30, 1, 1];
    let answer = [&head[..], &TAPS, &[0, 1]].concat();
    let table = taps(buds, &answer).unwrap();
    assert_eq!(table, TAPS);
    for (tap, now, places) in [
        (Tap::RightSingle, 0xCD, [0, 1]),
        (Tap::RightDouble, 0xB5, [3, 4]),
        (Tap::LeftSingle, 0x49, [9, 10]),
    ] {
        assert_eq!(action(&table, tap), Some(now));
        let changed = with_action(buds, table, tap, 0xEA).unwrap();
        let mut expected = TAPS;
        for place in places {
            expected[place] = 0xEA;
        }
        assert_eq!(changed, expected);
        assert_eq!(
            bytes(0x2317, Ask::Taps(changed)).unwrap(),
            [&[0, 0xC9][..], &expected].concat()
        );
        // Only the actions of the maker's app.
        for value in [0x50, DIFFERENT] {
            assert_eq!(with_action(buds, table, tap, value), None);
        }
    }
    // Another action over Bluetooth is not called the one over the dongle.
    assert_eq!(action(&table, Tap::LeftDouble), Some(DIFFERENT));
    assert_eq!(words(0x230A, Extra::Tap(Tap::LeftSingle), 0), "Nothing");
    // Without a connection the table is empty: sending that back would clear every gesture.
    let empty = [&head[..], &[0; 28]].concat();
    assert_eq!(taps(buds, &empty), None);
    assert!(bytes(0x230A, Ask::Taps([0; 26])).is_err());
    assert_eq!(taps(buds, &answer[..39]), None);
    // Nobody else has it, and no single byte goes out under this number.
    assert_eq!(taps(model(0x2244), &answer), None);
    assert!(bytes(0x2244, Ask::Taps(TAPS)).is_err());
    assert!(bytes(0x227E, Ask::Taps(TAPS)).is_err());
    assert!(bytes(0x230A, Ask::Set(Extra::Tap(Tap::LeftSingle), 0)).is_err());
}

#[test]
fn a_tap_that_could_not_be_put_back_is_locked() {
    let buds = model(0x230A);
    let with = |a: u8, b: u8| {
        let mut table = TAPS;
        (table[12], table[13]) = (a, b);
        table
    };
    let changed = |table| with_action(buds, table, Tap::LeftDouble, 0xEA);
    // Another one over Bluetooth, though both are known; and one that is not on the list.
    assert_eq!(changed(with(0xB6, 0xE9)), None);
    assert_eq!(changed(with(0x77, 0x77)), None);
    assert!(changed(with(0xB6, 0xB6)).is_some());
    let offer = buds.extra(Extra::Tap(Tap::LeftDouble)).unwrap();
    for value in [DIFFERENT, 0x77] {
        assert!(
            no_way_back(offer, value)
                .unwrap()
                .contains("SteelSeries GG first")
        );
    }
    assert_eq!(no_way_back(offer, 0xB6), None);
    // Every other setting says what it has in the values it takes.
    let noise = buds.extra(Extra::NoiseControl).unwrap();
    assert_eq!(no_way_back(noise, 0x77), None);
}

#[test]
fn three_taps_and_the_longer_press_are_closed_by_name() {
    let buds = model(0x230A);
    let mut now = TAPS;
    // Its second one is another action over Bluetooth, and locked.
    now[13] = now[12];
    for tap in [
        Tap::LeftSingle,
        Tap::LeftDouble,
        Tap::RightSingle,
        Tap::RightDouble,
    ] {
        let changed = with_action(buds, now, tap, 0).unwrap();
        for (name, place) in super::taps::CLOSED {
            let three = place..place + 3;
            assert_eq!(
                changed[three.clone()],
                TAPS[three],
                "{name}: {}",
                super::taps::WHY_CLOSED
            );
        }
        // The action during a call and the two hold switches, too.
        for place in [2, 5, 11, 14, 24, 25] {
            assert_eq!(changed[place], TAPS[place]);
        }
    }
}
