//! JBL's models with Airoha's chips.
//!
//! The bytes of what is sent: PairFree 67877f47 `data/jbl/test_vectors.json` `race`, built the way JBL Headphones 5.37.10 builds them. The
//! answers: observed by others, `data/jbl/reports`: a real Live Buds 3 (`20F1_v8.1.5_0.4.1.txt`), Tour Pro 3 (`20F2_v6.0.1.txt`) and Wave
//! Beam 2 (`20FE_Wave_Beam_2_0.24.2.txt`); the ones of the chip and the model id are made up in the layout of the document.

use std::fmt::Write as _;

use dc_core::Part;

use super::frame::{Decoder, Frame};
use super::guard::{NEVER_SENT, Refused, ask, change};
use super::models::{Maker, Model, all, at_first, in_form, model_by_name};
use super::scrub::EarbudsScrubber;
use super::{Ask, Cell, Choice, Heard, Protocol, Side, What, batteries, heard, opening, question};

const FORMS: [Protocol; 3] = [Protocol::JblAb155, Protocol::JblAb1562, Protocol::JblAb158];

fn model(name: &str, protocol: Protocol) -> &'static Model {
    in_form(model_by_name(name).unwrap(), protocol).unwrap()
}

fn buds() -> &'static Model {
    model("JBL Live Buds 3", Protocol::JblAb158)
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::new();
    for b in bytes {
        write!(out, "{b:02x}").unwrap();
    }
    out
}

fn unhex(text: &str) -> Vec<u8> {
    let digits: String = text.split_whitespace().collect();
    let digits: Vec<char> = digits.chars().collect();
    let byte = |p: &[char]| u8::from_str_radix(&p.iter().collect::<String>(), 16).unwrap();
    digits.chunks(2).map(byte).collect()
}

/// What `model` says with the chip's command `id`, as an answer (`5B`).
fn says(model: &Model, id: u16, payload: &str) -> Vec<Heard> {
    let frames = Decoder::new(model.protocol).push(&answer(id, &unhex(payload)));
    frames.iter().flat_map(|f| heard(model, f)).collect()
}

fn answer(id: u16, payload: &[u8]) -> Vec<u8> {
    let len = u16::try_from(payload.len().strict_add(2)).unwrap();
    let mut out = vec![0x05, 0x5B];
    out.extend(len.to_le_bytes());
    out.extend(id.to_le_bytes());
    out.extend(payload);
    out
}

/// A key's answer: its length, 20 bytes and the text.
fn id_key(text: &str) -> String {
    hex(&[&[24, 0], &[0; 20][..], text.as_bytes()].concat())
}

#[test]
fn nothing_but_the_chip_is_asked_for_at_first() {
    let first = at_first(buds());
    assert_eq!(first.protocol, Protocol::JblChip);
    assert_eq!(opening(first).len(), 1);
    assert_eq!(batteries(first), []);
    assert_eq!(
        hex(&ask(first, &opening(first)[0], 0).unwrap()),
        "055a0600000a0210e803"
    );
    for offer in first.offers() {
        assert_eq!(question(first.protocol, offer.what), None);
        for (choice, _) in offer.values {
            assert!(change(first, offer.what, *choice, Some(&[0; 8]), 0).is_err());
        }
    }
    for (chip, form) in [
        ("AB1577S_Earbuds", Protocol::JblAb158),
        ("AB1585_Earbuds", Protocol::JblAb158),
        ("AB1568_DUAL_CHIP", Protocol::JblAb158),
        ("AB1562E", Protocol::JblAb1562),
        ("AB1552", Protocol::JblAb155),
    ] {
        let len = u8::try_from(chip.len()).unwrap();
        let told = hex(&[&[len, 0], chip.as_bytes()].concat());
        assert_eq!(
            says(first, 0x0A00, &told),
            [Heard::Form(Some(form))],
            "{chip}"
        );
    }
    // A chip that nobody knows, and no answer about it.
    assert_eq!(
        says(first, 0x0A00, "06 00 41 42 31 35 39 39"),
        [Heard::Form(None)]
    );
    assert_eq!(says(first, 0x0A00, "00 00"), []);
}

#[test]
fn the_questions_are_the_apps() {
    let bytes = |m, a: &Ask| hex(&ask(m, a, 0).unwrap());
    let all: Vec<String> = opening(buds())
        .iter()
        .chain(&batteries(buds()))
        .map(|a| bytes(buds(), a))
        .collect();
    assert_eq!(
        all,
        [
            "055a0600000a03106400",
            "055a0600000a00f56400",
            "055a0300071c00",
            "055a0200d40c",
            "055a0300d60c00",
            "055a0300d60c01",
            "055a02000b00",
        ]
    );
    let of = |what| bytes(buds(), &question(buds().protocol, what).unwrap());
    assert_eq!(of(What::Noise), "055a040001090500");
    assert_eq!(of(What::AutoOff), "055a0400832c0100");
    let beam = model("JBL Wave Beam 2", Protocol::JblAb1562);
    assert_eq!(bytes(beam, &opening(beam)[0]), "055a0400091c01ff");
    // The other earbud's battery takes a command that is never sent.
    assert!(!batteries(beam).iter().any(|a| a.payload == [1]));
    let tune = model("JBL Tune 770NC", Protocol::JblAb158);
    assert_eq!(batteries(tune).len(), 2);
}

#[test]
fn a_change_has_the_form_of_the_chip() {
    let to = |form, choice| {
        let name = if form == Protocol::JblAb1562 {
            "JBL Wave Beam 2"
        } else {
            "JBL Vibe Beam 2"
        };
        let m = model(name, form);
        hex(&change(m, What::Noise, choice, None, 0).unwrap())
    };
    for (form, choice, bytes) in [
        (
            Protocol::JblAb158,
            Choice::NoiseCancelling,
            "055a0600060e000a0100",
        ),
        (
            Protocol::JblAb158,
            Choice::AmbientAware,
            "055a0600060e000a0904",
        ),
        (Protocol::JblAb158, Choice::Off, "055a0400060e000b"),
        // Mode 0, right on the later chips, made a real Wave Beam 2 drop its link.
        (
            Protocol::JblAb1562,
            Choice::NoiseCancelling,
            "055a0700060e000a010101",
        ),
        (Protocol::JblAb1562, Choice::Off, "055a0500060e000b01"),
        (Protocol::JblAb155, Choice::TalkThru, "055a0500060e000a06"),
        (Protocol::JblAb155, Choice::Off, "055a0400060e000b"),
    ] {
        assert_eq!(to(form, choice), bytes, "{form:?}");
    }
    let last = unhex("00 00 00 08 07 00 00 b0 04");
    let to = |what, choice, last| change(buds(), what, choice, last, 0).map(|b| hex(&b));
    assert_eq!(
        to(What::AutoOff, Choice::Minutes(30), Some(&last)).unwrap(),
        "055a0800822c010001000807"
    );
    // Off keeps the time.
    assert_eq!(
        to(What::AutoOff, Choice::Never, Some(&last)).unwrap(),
        "055a0800822c010000000807"
    );
    assert_eq!(
        to(What::AutoOff, Choice::Never, None),
        Err(Refused::NotReadYet)
    );
    assert_eq!(
        to(What::Prompts, Choice::Tones, None).unwrap(),
        "055a0500822c0900ff"
    );
    assert_eq!(
        to(What::VoiceAware, Choice::On, None).unwrap(),
        "055a0500822c070001"
    );
    assert_eq!(
        to(What::SpatialAudio, Choice::On, Some(&[0, 0, 2])).unwrap(),
        "055a040012000102"
    );
    assert_eq!(
        to(What::SpatialAudio, Choice::On, Some(&[0])),
        Err(Refused::NotReadYet)
    );
}

#[test]
fn real_earbuds_answers_read_as_their_owners_saw_them() {
    let cell = |part, level| {
        Heard::Battery(Cell {
            part,
            level,
            charging: None,
        })
    };
    let role = |leads, level| Heard::Role {
        leads,
        level: Some(level),
    };
    for (id, payload, told) in [
        (0x0CD4, "00 00", vec![Heard::Leader(Side::Left)]),
        (
            0x1C07,
            "00 00 06 76 38 2e 31 2e 35",
            vec![Heard::Version("v8.1.5".to_owned())],
        ),
        // The status alone comes first.
        (0x0CD6, "00", vec![]),
        (0x0CD6, "00 00 64", vec![role(true, 100)]),
        (0x0CD6, "00 01 64", vec![role(false, 100)]),
        (0x000B, "00 3f", vec![cell(Part::Case, Some(63))]),
        (
            0x0901,
            "05 00 00 01 07 00",
            vec![Heard::Setting(What::Noise, 1)],
        ),
        (
            0x2C83,
            "00 09 00 00",
            vec![Heard::Setting(What::Prompts, 0)],
        ),
        (
            0x2C83,
            "00 07 00 00",
            vec![Heard::Setting(What::VoiceAware, 0)],
        ),
        (
            0x2C83,
            "00 01 00 00 00 08 07 00 00 b0 04",
            vec![Heard::Setting(What::AutoOff, 0)],
        ),
        (
            0x0013,
            "00 00 02",
            vec![Heard::Setting(What::SpatialAudio, 0)],
        ),
    ] {
        assert_eq!(says(buds(), id, payload), told, "{id:04X} {payload}");
    }
    let tour = model("JBL Tour Pro 3", Protocol::JblAb158);
    assert_eq!(
        says(tour, 0x0901, "05 00 00 0a 07 00 06"),
        [Heard::Setting(What::Noise, 10)]
    );
    assert_eq!(
        says(tour, 0x2C83, "00 09 00 ff"),
        [Heard::Setting(What::Prompts, 255)]
    );
    let beam = model("JBL Wave Beam 2", Protocol::JblAb1562);
    assert_eq!(
        says(beam, 0x1C07, "00 01 ff 07 30 2e 34 2e 36 2e 30"),
        [Heard::Version("0.4.6.0".to_owned())]
    );
    // Bytes that are no version, and a case that says it does not know.
    assert_eq!(says(beam, 0x1C07, "00 00 01 00 04 68 be 50 04 68 be"), []);
    assert_eq!(says(beam, 0x000B, "00 ff"), [cell(Part::Case, None)]);
    // The answer to a change says nothing of the value.
    assert_eq!(says(beam, 0x0E06, "00 0a 01 01 01 00"), []);
    assert_eq!(says(buds(), 0x2C82, "00 07 00 01"), []);
}

#[test]
fn the_model_id_must_be_the_models() {
    let told = says(buds(), 0x0A00, &id_key("20F1"));
    assert_eq!(told, [Heard::Model("20F1".to_owned())]);
    assert!(buds().is_code(Some("20F1")) && !buds().is_code(Some("20F2")));
    // Behind the address on the AB1562.
    let beam = model("JBL Wave Beam 2", Protocol::JblAb1562);
    let info = [&[0, 1, 2, 49][..], &[0xEE; 29], b"20FE", &[0; 16]].concat();
    assert_eq!(
        says(beam, 0x1C09, &hex(&info)),
        [Heard::Model("20FE".to_owned())]
    );
    assert_eq!(says(beam, 0x1C09, &hex(&info[..30])), []);
}

#[test]
fn the_oldest_chip_has_other_numbers_for_the_outside_sound() {
    let tune = model("JBL Tune 670NC", Protocol::JblAb155);
    for (filter, choice) in [
        ("00", Choice::Off),
        ("01", Choice::NoiseCancelling),
        ("05", Choice::AmbientAware),
        ("06", Choice::TalkThru),
    ] {
        let told = says(tune, 0x0901, &format!("05 00 00 {filter} 00 00"));
        let [Heard::Setting(What::Noise, byte)] = told[..] else {
            panic!("{told:?}");
        };
        assert_eq!(tune.offer(What::Noise).unwrap().choice(byte), choice);
    }
    let odd = says(tune, 0x0901, "05 00 00 09 00 00");
    assert_eq!(odd, [Heard::Setting(What::Noise, 255)]);
}

/// Each setting is read and changed in the form of every chip that its model may have; the forms that are there are named here one by one.
#[test]
fn a_model_and_its_chip_decide_together() {
    let mut pairs = Vec::new();
    for listed in all().filter(|m| m.maker == Maker::Jbl) {
        for form in FORMS {
            let Some(m) = in_form(listed, form) else {
                continue;
            };
            assert_eq!(m.protocol, form, "{}", m.name);
            pairs.push((m.name, form));
            for offer in m.offers() {
                let read = question(form, offer.what).unwrap();
                assert!(ask(m, &read, 0).is_ok());
                for (choice, _) in offer.values {
                    let last = if offer.what == What::SpatialAudio {
                        &[0; 3][..]
                    } else {
                        &[0; 9]
                    };
                    assert!(change(m, offer.what, *choice, Some(last), 0).is_ok());
                }
            }
        }
    }
    let of = |name| -> Vec<Protocol> {
        let mine = pairs.iter().filter(|(n, _)| *n == name);
        mine.map(|(_, form)| *form).collect()
    };
    // Real ones said which chip they have.
    assert_eq!(of("JBL Live Buds 3"), [Protocol::JblAb158]);
    assert_eq!(of("JBL Tour Pro 3"), [Protocol::JblAb158]);
    assert_eq!(of("JBL Wave Beam 2"), [Protocol::JblAb1562]);
    // For the others neither the maker's list nor a report names the chip: its app asks each device, and takes any of the three.
    assert_eq!(pairs.len(), 3 + 8 * 3);
}

/// Harm that was seen: noise cancelling in the form of the later chips made a real Wave Beam 2 drop its link (PairFree 67877f47
/// `docs/jbl/PROTOCOL.md` L869-L871 and `data/jbl/reports/20FE_Wave_Beam_2_0.23.1.txt`). No value of it can be built for that model in any way.
#[test]
fn a_wave_beam_2_never_gets_the_form_of_the_later_chips() {
    let listed = model_by_name("JBL Wave Beam 2").unwrap();
    assert_eq!(listed.protocol, Protocol::JblAb1562);
    assert!(in_form(listed, Protocol::JblAb158).is_none());
    assert!(in_form(listed, Protocol::JblAb155).is_none());
    let harmful = [
        "055a0600060e000a0100",
        "055a0600060e000a0904",
        "055a0600060e000a0a04",
        "055a0400060e000b",
    ];
    for start in [listed, at_first(listed)] {
        for (choice, _) in listed.offer(What::Noise).unwrap().values {
            let bytes = change(start, What::Noise, *choice, Some(&[0; 9]), 0);
            assert!(
                !bytes.is_ok_and(|b| harmful.contains(&hex(&b).as_str())),
                "{choice:?}"
            );
        }
    }
}

#[test]
fn what_jbl_never_sends_is_refused_in_every_form() {
    for never in NEVER_SENT
        .iter()
        .filter(|n| n.protocol == Protocol::JblChip)
    {
        for form in FORMS.into_iter().chain([Protocol::JblChip]) {
            let tune = model("JBL Tune 770NC", form);
            let refused = ask(tune, &Ask::read(never.command), 0);
            assert!(refused.is_err(), "{:04X}", never.command);
        }
    }
    // A number of ours in the place of the chip's.
    assert_eq!(
        Decoder::new(Protocol::JblAb158).push(&answer(0xC009, &[0, 1])),
        []
    );
    let foreign = Ask {
        command: 0xC2FF,
        payload: vec![],
    };
    assert_eq!(ask(buds(), &foreign, 0), Err(Refused::NotOnModel));
}

// rule D7; made-up secrets
#[test]
fn a_recording_keeps_no_address_and_no_list() {
    let masked = |id, payload: &[u8]| {
        let out = EarbudsScrubber::new(Protocol::JblAb1562).push(&answer(id, payload));
        (out.masked, out.bytes[6..].to_vec())
    };
    let info = [&[0, 1, 2, 49][..], &[0xEE; 29], b"20FE"].concat();
    assert_eq!(masked(0x1C09, &info), (1, vec![0; info.len()]));
    let list = [&[0, 1][..], b"Phone of Alice"].concat();
    assert_eq!(masked(0x0055, &list), (1, vec![0; list.len()]));
    let version = unhex("00 01 ff 07 30 2e 34 2e 36 2e 30");
    assert_eq!(masked(0x1C07, &version), (0, version));
    let chip = [&[7, 0][..], b"AB1562E"].concat();
    assert_eq!(masked(0x0A00, &chip), (0, chip));
    let frame = Frame {
        command: 0x0901,
        payload: vec![5, 0, 0, 1, 7, 0],
    };
    assert_eq!(
        Decoder::new(Protocol::JblAb1562).push(&answer(0x0901, &frame.payload)),
        [frame]
    );
}
