//! Baseus: the two serial framings, and what each model's noise control takes.
//!
//! derived-upstream: PairFree 67877f47, `docs/baseus/TRANSPORT.md` (the computed requests and the wrapped reply's layout),
//! `COMMANDS.md` and `BaseusAnc.kt`.

use dc_core::Part;

use super::frame::{Decoder, assemble};
use super::models::{Model, all, model_by_name};
use super::{Cell, Choice, Heard, Protocol, What, guard, heard, opening};

fn model(name: &str) -> &'static Model {
    model_by_name(name).unwrap()
}

fn hex(text: &str) -> Vec<u8> {
    let digits: Vec<u32> = text.chars().filter_map(|c| c.to_digit(16)).collect();
    digits
        .chunks(2)
        .map(|c| u8::try_from((c[0] << 4) | c[1]).unwrap())
        .collect()
}

#[test]
fn a_wrapped_request_is_as_the_app_builds_it() {
    for (command, frame) in [
        (0x02, "789c000a020101 02a852"),
        (0x30, "789c000a020101 307dd3"),
    ] {
        assert_eq!(
            assemble(Protocol::BaseusWrapped, command, &[], 0).unwrap(),
            hex(frame)
        );
    }
}

/// A reply as `BaseusTalk`'s tests build it: the length, `02 01`, the record's size, the record, and the CRC.
fn wrapped(record: &str) -> Vec<u8> {
    let record = hex(record);
    let mut out = vec![
        0x78,
        0x9C,
        0,
        u8::try_from(record.len()).unwrap().wrapping_add(9),
        2,
        1,
    ];
    out.push(u8::try_from(record.len()).unwrap());
    out.extend(record);
    let mut crc: u16 = 0xFFFF;
    for byte in &out {
        crc ^= u16::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 0 {
                crc >> 1
            } else {
                (crc >> 1) ^ 0xA001
            };
        }
    }
    out.extend(crc.to_be_bytes());
    out
}

fn told(name: &str, bytes: &[u8]) -> Vec<Heard> {
    let model = model(name);
    let mut decoder = Decoder::new(model.protocol);
    decoder
        .push(bytes)
        .iter()
        .flat_map(|f| heard(model, f))
        .collect()
}

#[test]
fn a_wrapped_reply_is_read_only_with_its_own_crc() {
    let name = "Baseus Bowie M4s";
    let mut frame = wrapped("330166");
    assert_eq!(told(name, &frame), [Heard::Setting(What::Noise, 0x66)]);
    let last = frame.len() - 1;
    frame[last] ^= 1;
    assert_eq!(told(name, &frame), []);
    // cut in the middle, and two messages in one
    let two = wrapped("2301");
    let model = model(name);
    let mut decoder = Decoder::new(model.protocol);
    assert_eq!(decoder.push(&two[..5]), []);
    assert_eq!(decoder.push(&two[5..]).len(), 1);
}

#[test]
fn earbuds_tell_two_levels_without_a_side_and_no_case() {
    let cell = |part, level| {
        Heard::Battery(Cell {
            part,
            level,
            charging: None,
        })
    };
    let name = "Baseus Bowie M3s";
    assert_eq!(
        told(name, &hex("aa02 46 00 50 01 aa27 5a")),
        [
            cell(Part::FirstEarbud, Some(70)),
            cell(Part::SecondEarbud, Some(80)),
        ]
    );
    // headphones have no case and one level, which is not asked for twice
    assert_eq!(
        told("Baseus Bowie MH1", &hex("aa02 46 00 00 01")),
        [cell(Part::Single, Some(70))]
    );
    let asks: Vec<u16> = opening(model(name)).iter().map(|a| a.command).collect();
    // No source says which models' panels take the `27` battery as their case's, so it is not asked for.
    assert_eq!(asks, [0x19, 0x02]);
    let asks: Vec<u16> = opening(model("Baseus Bowie MH1"))
        .iter()
        .map(|a| a.command)
        .collect();
    assert_eq!(asks, [0x19, 0x02]);
}

// `33 01 00`: noise cancelling with scene or strength 0. Off is the byte 0 of this table, so the reading must not be it.
#[test]
fn noise_cancelling_with_nothing_chosen_is_not_off() {
    for (name, told_as) in [
        ("Baseus Bowie M4s", wrapped("330100")),
        ("Baseus Bowie MH1", hex("aa33 01 00")),
    ] {
        let heard = told(name, &told_as);
        let [Heard::Setting(What::Noise, byte)] = heard[..] else {
            panic!("{name}: {heard:?}");
        };
        let offered = model(name).offer(What::Noise).unwrap().values;
        assert!(
            offered.iter().all(|(_, b)| *b != byte),
            "{name}: {byte:02x}"
        );
    }
}

#[test]
fn a_strength_and_a_scene_are_the_apps() {
    let travel = model("Baseus Bowie M4s");
    for (choice, sent) in [
        (Choice::Off, "3400ff"),
        (Choice::Transparency, "3402ff"),
        (Choice::Travelling, "34016c"),
        (Choice::Level(5), "340105"),
    ] {
        let last = [1, 0x68];
        let got = guard::change(travel, What::Noise, choice, Some(&last), 0).unwrap();
        assert_eq!(got, wrapped_request(&hex(sent)), "{choice:?}");
    }
    assert_eq!(
        guard::change(travel, What::Noise, Choice::NoiseCancelling, None, 0),
        Err(guard::Refused::NotOnModel)
    );
}

/// The request with its wrapping, made by our own writer, which the first test holds to the app's.
fn wrapped_request(message: &[u8]) -> Vec<u8> {
    assemble(
        Protocol::BaseusWrapped,
        u16::from(message[0]),
        &message[1..],
        0,
    )
    .unwrap()
}

#[test]
fn a_model_with_no_scenes_has_one_noise_cancelling() {
    let name = "Baseus Bass BH1 Air";
    for scene in ["68", "ff", "03"] {
        assert_eq!(
            told(name, &hex(&format!("aa3301{scene}"))),
            [Heard::Setting(What::Noise, 0xFF)]
        );
    }
    assert_eq!(
        guard::change(model(name), What::Noise, Choice::NoiseCancelling, None, 0).unwrap(),
        hex("ba3401ff")
    );
}

#[test]
fn what_a_model_does_not_offer_is_not_made_to_fit() {
    // BS1 NC has adaptive and strengths alone: a scene of another model is unrecognised.
    let name = "Baseus Bass BS1 NC";
    assert_eq!(
        told(name, &hex("aa330166")),
        [Heard::Setting(What::Noise, 0x66)]
    );
    let offer = model(name).offer(What::Noise).unwrap();
    assert_eq!(offer.choice(0x66), Choice::Unknown(0x66));
    assert_eq!(offer.choice(0xF2), Choice::Level(2));
}

#[test]
fn the_kind_of_transparency_goes_back_as_told() {
    let m = model("Baseus Bowie M4s");
    let last = [2, 0xFF, 2];
    assert_eq!(
        guard::change(m, What::Noise, Choice::Transparency, Some(&last), 0).unwrap(),
        wrapped_request(&hex("340202"))
    );
}

#[test]
fn every_serial_model_is_listed_once() {
    let names: Vec<_> = all()
        .filter(|m| matches!(m.protocol, Protocol::Baseus | Protocol::BaseusWrapped))
        .flat_map(|m| m.names.iter())
        .collect();
    let mut once = names.clone();
    once.sort_unstable();
    once.dedup();
    assert_eq!(once.len(), names.len());
    let with = |what| {
        all()
            .filter(|m| matches!(m.protocol, Protocol::Baseus | Protocol::BaseusWrapped))
            .filter(|m| m.offer(what).is_some())
            .count()
    };
    assert_eq!((with(What::Noise), with(What::GameMode)), (22, 31));
}

// rule D7; made up from the layout
#[test]
fn a_masked_wrapped_message_keeps_its_shape_and_loses_what_it_carries() {
    let mut scrubber = super::scrub::EarbudsScrubber::new(Protocol::BaseusWrapped);
    // an answer that is not read: it holds an address
    let out = scrubber.push(&wrapped("80 02 00 00 00 00 01"));
    assert_eq!(out.bytes, wrapped("80 00 00 00 00 00 00"));
    assert_eq!((out.masked, out.unmasked), (1, 0));
    let known = wrapped("33 01 66");
    assert_eq!(scrubber.push(&known).bytes, known);
}
