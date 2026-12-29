//! The older Pixel Buds, and Beats over the serial port.
//!
//! provenance: derived-doc, PairFree 67877f47: `data/pixel/test_vectors.json` L22-L25 (whole messages, computed from Google's schema),
//! `docs/pixel/PROTOCOL.md` sections 2.2, 4 and 5, `docs/apple/B2P.md` and `BeatsTest.kt` L26 (the check value of the CRC). No recording of a
//! real pair is known; the answers here are made up.

use dc_core::Part;

use super::frame::{Decoder, Frame, beats_crc};
use super::guard::{Refused, ask, change};
use super::models::{Model, all, detect, model_by_name};
use super::scrub::EarbudsScrubber;
use super::*;
use crate::airpods::models::AIRPODS_UUID;
use crate::model::{DeviceFacts, SPP_UUID};

const FIRST: &str = "Pixel Buds";
const A_SERIES: &str = "Pixel Buds A-Series";

fn model(name: &str) -> &'static Model {
    model_by_name(name).unwrap()
}

fn hex(text: &str) -> Vec<u8> {
    let digits: Vec<u8> = text.bytes().filter(|b| *b != b' ').collect();
    digits
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn says(name: &str, bytes: &[u8]) -> Vec<Heard> {
    let model = model(name);
    let frames = Decoder::new(model.protocol).push(bytes);
    frames.iter().flat_map(|f| heard(model, f)).collect()
}

fn cell(part: Part, level: Option<u8>, charging: Option<bool>) -> Heard {
    Heard::Battery(Cell {
        part,
        level,
        charging,
    })
}

#[test]
fn the_older_pixel_messages_are_the_documents() {
    let question = |name, what| {
        let m = model(name);
        ask(m, &question(m.protocol, what).unwrap(), 0)
    };
    let set = |name, what, choice| change(model(name), what, choice, None, 0);
    for (got, want) in [
        (question(FIRST, What::InEar), "870800021001"),
        (set(FIRST, What::InEar, Choice::Off), "8709000412020800"),
        (
            set(A_SERIES, What::BassLevel, Choice::Step(2)),
            "870900041a027003",
        ),
        (
            set(FIRST, What::AlertDog, Choice::On),
            "8709000812064a0408011801",
        ),
        // the rest by hand, from the same layout
        (question(A_SERIES, What::Loudness), "87080002180d"),
        (
            set(FIRST, What::Alerts, Choice::Off),
            "8709000612044a020800",
        ),
        (set(A_SERIES, What::Bass, Choice::On), "870900041a026001"),
        (ask(model(FIRST), &opening(model(FIRST))[0], 0), "87040000"),
    ] {
        assert_eq!(got, Ok(hex(want)), "{want}");
    }
    // The other model's settings, and no step that the slider lacks.
    assert_eq!(
        set(A_SERIES, What::Sharing, Choice::On),
        Err(Refused::NotOnModel)
    );
    assert_eq!(
        set(A_SERIES, What::BassLevel, Choice::Step(5)),
        Err(Refused::NotOnModel)
    );
}

#[test]
fn an_older_pixel_tells_who_it_is_and_how_full() {
    // Type 2, a unit of sale, and a serial number that goes nowhere.
    let device = "87 05 00 0c 08 02 10 05 22 06 53 45 52 49 41 4c";
    assert_eq!(says(A_SERIES, &hex(device)), [Heard::Model("2".to_owned())]);
    assert!(model(A_SERIES).is_code(Some("2")) && !model(A_SERIES).is_code(Some("1")));
    assert!(model(FIRST).is_code(Some("1")) && !model(FIRST).is_code(Some("2")));
    // the case 90 and not charging, the left 80 and charging, the right without a level
    let batteries = "87 06 00 0e 32 0c 0a 04 08 5a 10 01 12 04 08 50 10 02";
    assert_eq!(
        says(FIRST, &hex(batteries)),
        [
            cell(Part::Left, Some(80), Some(true)),
            cell(Part::Case, Some(90), Some(false))
        ]
    );
    // The right earbud's, one message deeper.
    let firmware = "87 02 00 0f 22 0d 12 0b 0a 02 10 01 12 05 35 2e 36 2e 37";
    assert_eq!(
        says(FIRST, &hex(firmware)),
        [Heard::Version("5.6.7".to_owned())]
    );
}

#[test]
fn an_older_pixel_answers_with_the_value() {
    for (name, bytes, want) in [
        (FIRST, "87 0a 00 04 12 02 08 01", vec![(What::InEar, 1)]),
        (
            A_SERIES,
            "87 0a 00 04 1a 02 70 05",
            vec![(What::BassLevel, 5)],
        ),
        (
            FIRST,
            "87 0a 00 08 12 06 4a 04 08 01 20 01",
            vec![(What::Alerts, 1), (What::AlertSiren, 1)],
        ),
        // the settings of another model, two at once, and one that is never asked for
        (FIRST, "87 0a 00 04 1a 02 08 01", vec![]),
        (FIRST, "87 0a 00 06 12 04 08 01 28 01", vec![]),
        (FIRST, "87 0a 00 04 12 02 40 01", vec![]),
    ] {
        let want: Vec<_> = want
            .into_iter()
            .map(|(what, byte)| Heard::Setting(what, byte))
            .collect();
        assert_eq!(says(name, &hex(bytes)), want, "{bytes}");
    }
}

#[test]
fn older_pixel_messages_decode_split_anywhere() {
    let stream = hex("88 01 00 02 ff ff 87 0a 00 04 12 02 08 01 87 0a 00 04 12 02 58 00");
    let want = [
        Frame {
            command: 0x0801,
            payload: vec![1],
        },
        Frame {
            command: 0x080B,
            payload: vec![0],
        },
    ];
    for at in 0..stream.len() {
        let mut decoder = Decoder::new(Protocol::Pixel2020);
        let mut got = decoder.push(&stream[..at]);
        got.extend(decoder.push(&stream[at..]));
        assert_eq!(got, want, "{at}");
    }
    // A length that no message has: all of it is given up, and what comes later is read.
    let mut decoder = Decoder::new(Protocol::Pixel2020);
    assert_eq!(decoder.push(&hex("87 0a ff ff 12 02 08 01")), []);
    assert_eq!(decoder.push(&hex("87 0a 00 04 12 02 08 01")).len(), 1);
}

#[test]
fn a_recording_keeps_the_model_and_no_serial_number() {
    let mut scrubber = EarbudsScrubber::new(Protocol::PixelA);
    let out = scrubber.push(&hex("87 05 00 0c 08 02 10 05 22 06 53 45 52 49 41 4c"));
    assert_eq!((out.bytes, out.masked), (hex("87 05 00 02 08 02"), 1));
    let batteries = hex("87 06 00 0e 32 0c 0a 04 08 5a 10 01 12 04 08 50 10 02");
    let out = scrubber.push(&batteries);
    assert_eq!((out.bytes, out.masked), (batteries, 0));
    let named = hex("87 06 00 08 3a 06 41 6c 69 63 65 21");
    assert_eq!(
        scrubber.push(&named).bytes,
        hex("87 06 00 08 0000000000000000")
    );
    let beats = beats(0x0153, &[0, 0, 77, 0, 0]);
    let mut scrubber = EarbudsScrubber::new(Protocol::Beats);
    let out = scrubber.push(&beats);
    assert_eq!((out.bytes, out.masked), (beats, 0));
    // The block with the serial numbers: zeros, and a frame again.
    let out = scrubber.push(&self::beats(0x0431, b"SERIAL"));
    assert_eq!((out.bytes, out.masked), (self::beats(0x0431, &[0; 6]), 1));
}

/// A frame as the document has it, with the sequence number 1.
fn beats(command: u16, payload: &[u8]) -> Vec<u8> {
    let len = u8::try_from(payload.len().strict_add(11)).unwrap();
    let mut out = vec![0xFF, 0xB2, len, 0, 1];
    out.extend(command.to_le_bytes());
    out.extend(payload);
    out.extend(beats_crc(&out).to_le_bytes());
    out
}

#[test]
fn a_beats_frame_is_the_documents() {
    assert_eq!(beats_crc(b"123456789"), 0x765E_7680);
    let fit = model("Beats Fit Pro");
    assert_eq!(
        ask(fit, &opening(fit)[0], 0).unwrap(),
        beats(0x013A, &[]),
        "the product id"
    );
    assert_eq!(
        change(fit, What::OneEarbud, Choice::On, None, 0).unwrap(),
        beats(0x047E, &[1])
    );
    // 1 to 255 and 1 again
    let number = |sequence| ask(fit, &opening(fit)[0], sequence).unwrap()[4];
    assert_eq!([number(0), number(254), number(255)], [1, 255, 1]);
    for closed in [0x0008, 0x0154, 0x014E, 0x015A, 0x0430] {
        assert!(ask(fit, &Ask::read(closed), 0).is_err(), "{closed:04x}");
    }
    assert!(matches!(
        change(fit, What::InEar, Choice::Off, None, 0),
        Err(Refused::OnlyShown(_))
    ));
}

#[test]
fn beats_answer_by_the_layout() {
    const FIT: &str = "Beats Fit Pro";
    let answer = |command, payload: &[u8]| says(FIT, &beats(command, payload));
    assert_eq!(
        answer(0x013B, &[0x12, 0x20]),
        [Heard::Model("2012".to_owned())]
    );
    assert!(model(FIT).is_code(Some("2012")));
    assert_eq!(
        answer(0x0153, &[9, 9, 77, 1, 9]),
        [cell(Part::Single, Some(77), Some(true))]
    );
    assert_eq!(answer(0x047D, &[1]), [Heard::Setting(What::OneEarbud, 1)]);
    // Both readings have 2 for on. They disagree on off, so no other number is ever shown as off.
    let ear = model(FIT).offer(What::InEar).unwrap();
    for (raw, shown) in [
        (2, Choice::On),
        (1, Choice::Unknown(1)),
        (0, Choice::Unknown(0)),
    ] {
        assert_eq!(answer(0x014D, &[raw]), [Heard::Setting(What::InEar, raw)]);
        assert_eq!(ear.choice(raw), shown);
    }
    // not on this model, another length, and a damaged frame
    assert_eq!(answer(0x050D, &[1]), []);
    assert_eq!(answer(0x0153, &[77]), []);
    let mut bad = beats(0x047D, &[1]);
    bad[7] = 0;
    assert_eq!(says(FIT, &bad), []);
}

#[test]
fn beats_are_known_by_apples_number_too() {
    let found = |name: &str, modalias: Option<&str>, uuids: &[crate::model::Uuid128]| {
        detect(&DeviceFacts {
            name: Some(name),
            modalias,
            uuids,
        })
        .map(|m| m.name)
    };
    let fit = Some("bluetooth:v004Cp2012d0100");
    let services = [SPP_UUID, AIRPODS_UUID];
    assert_eq!(
        found("Buds of Alice", fit, &services),
        Some("Beats Fit Pro")
    );
    assert_eq!(
        found("Beats Fit Pro", None, &services),
        Some("Beats Fit Pro")
    );
    assert_eq!(found("Buds of Alice", fit, &[AIRPODS_UUID]), None);
    // AirPods are not among them.
    let pro = Some("bluetooth:v004Cp2014d0100");
    assert_eq!(found("AirPods Pro", pro, &services), None);
}

#[test]
fn a_pixel_of_2017_has_the_name_and_not_the_service() {
    let named = |uuids: &[crate::model::Uuid128]| {
        detect(&DeviceFacts {
            name: Some("Pixel Buds"),
            modalias: None,
            uuids,
        })
        .map(|m| m.name)
    };
    assert_eq!(named(&[models::PIXEL_UUID]), Some("Pixel Buds (2020)"));
    assert_eq!(named(&[SPP_UUID]), None);
    assert_eq!(
        all().filter(|m| m.maker == models::Maker::Google).count(),
        2
    );
}
