use super::super::commands::{COMMANDS, QUESTIONS, basis};
use super::super::models::{all, model_by_name};
use super::super::{Heard, frame::Decoder};
use super::super::{Key, Press, Side, batteries, heard, opening, question};
use super::*;

fn model(name: &str) -> &'static Model {
    model_by_name(name).unwrap()
}

const fn key(side: Side, press: Press) -> What {
    What::Key(Key { side, press })
}

/// Every id that can be sent has an official source, and none is on the list of what never is.
#[test]
fn every_id_names_its_source() {
    let sent = COMMANDS
        .iter()
        .flat_map(|c| [(c.protocol, c.read), (c.protocol, c.write)])
        .chain(QUESTIONS.iter().map(|(p, id, _)| (*p, *id)));
    for (protocol, id) in sent {
        assert_eq!(basis(protocol, id).lacks(id), None, "{protocol:?} {id:04X}");
        assert!(name_of(protocol, id).is_some_and(|n| !n.is_empty()));
        assert!(
            !NEVER_SENT
                .iter()
                .any(|n| n.protocol == protocol && n.command == id),
            "{protocol:?} {id:04X}"
        );
    }
}

#[test]
fn what_is_never_sent_is_refused_even_as_a_question() {
    for never in NEVER_SENT {
        let bytes = encode(never.protocol, &Ask::read(never.command), 0);
        assert_eq!(bytes, Err(Refused::Command), "{}", never.what);
        for m in all().filter(|m| m.protocol == never.protocol) {
            assert_eq!(
                ask(m, &Ask::read(never.command), 0),
                Err(Refused::NotOnModel)
            );
        }
    }
    // an id nobody knows
    assert_eq!(
        encode(Protocol::Soundpeats, &Ask::read(0x0399), 0),
        Err(Refused::Command)
    );
}

/// Every setting of every model can be asked for, and each of its values makes a change, or it is only shown.
#[test]
fn every_offer_has_its_commands() {
    for m in all() {
        for first in opening(m).into_iter().chain(batteries(m)) {
            assert!(ask(m, &first, 0).is_ok(), "{}", m.name);
        }
        for offer in m.offers() {
            let read = question(m.protocol, offer.what).unwrap();
            assert!(ask(m, &read, 0).is_ok(), "{} {:?}", m.name, offer.what);
            for (choice, _) in offer.values {
                // Technics carries two strengths back, `EarFun` and TOZO the other gestures.
                let last: &[u8] = match (m.protocol, offer.what) {
                    (Protocol::Technics, What::Noise) => &[0, 1, 50, 60],
                    (Protocol::Tozo, What::Key(_)) => &[0; 10],
                    _ => &[0; 8],
                };
                let bytes = change(m, offer.what, *choice, Some(last), 0);
                match offer.only_shown {
                    Some(why) => assert_eq!(bytes, Err(Refused::OnlyShown(why))),
                    None => assert!(bytes.is_ok(), "{} {:?} {bytes:?}", m.name, offer.what),
                }
            }
            for (at, (choice, byte)) in offer.values.iter().enumerate() {
                assert_eq!(offer.byte(*choice), Some(*byte), "a value twice");
                assert_eq!(offer.choice(*byte), *choice);
                assert!(!offer.values[..at].iter().any(|(_, b)| b == byte));
            }
        }
    }
}

#[test]
fn a_setting_or_a_value_the_model_does_not_have_is_refused() {
    let clear = model("SOUNDPEATS Clear");
    assert_eq!(
        change(clear, What::Noise, Choice::Off, None, 0),
        Err(Refused::NotOnModel)
    );
    assert_eq!(ask(clear, &Ask::read(0x0310), 0), Err(Refused::NotOnModel));
    let air4 = model("SOUNDPEATS Air4");
    assert_eq!(
        change(air4, What::Noise, Choice::Transparency, None, 0),
        Err(Refused::NotOnModel)
    );
    for m in all() {
        assert_eq!(
            change(m, What::Noise, Choice::Unknown(1), None, 0),
            Err(Refused::NotOnModel)
        );
    }
    // more bytes than the question has
    let long = Ask {
        command: 0x0309,
        payload: vec![1],
    };
    assert_eq!(ask(clear, &long, 0), Err(Refused::NotOnModel));
}

// derived-upstream: PairFree 67877f47 data/soundpeats/test_vectors.json and docs/soundpeats/PROTOCOL.md sections 2 and 11.
#[test]
fn a_soundpeats_change_is_the_apps() {
    let h3 = model("SOUNDPEATS H3");
    let bytes = |what, choice| change(h3, what, choice, None, 0).unwrap();
    assert_eq!(
        bytes(What::Noise, Choice::Transparency),
        [0xFF, 4, 0, 1, 0, 0x0A, 0x03, 0x11, 2]
    );
    assert_eq!(
        bytes(What::Cancelling, Choice::Outdoor),
        [0xFF, 4, 0, 1, 0, 0x0A, 0x03, 0x25, 0x13]
    );
    assert_eq!(
        bytes(key(Side::Right, Press::Triple), Choice::Assistant),
        [0xFF, 4, 0, 2, 0, 0x0A, 0x03, 0xAB, 6, 8]
    );
    // the switch says whether touch is off
    assert_eq!(
        bytes(What::Touch, Choice::On),
        [0xFF, 4, 0, 1, 0, 0x0A, 0x03, 0x13, 0]
    );
    assert_eq!(
        ask(h3, &Ask::read(0x0309), 0).unwrap(),
        [0xFF, 4, 0, 0, 0, 0x0A, 0x03, 0x09]
    );
}

// derived-upstream: PairFree 67877f47 data/earfun/emulator_vectors.json: what EarFun's own app sent for the Air Pro 4.
#[test]
fn an_earfun_game_mode_change_is_the_one_the_app_sent() {
    let m = model("EarFun Air Pro 4");
    for (choice, last) in [(Choice::On, 1), (Choice::Off, 0)] {
        assert_eq!(
            change(m, What::GameMode, choice, None, 0).unwrap(),
            [0xFF, 4, 0, 1, 0, 0x0A, 0x03, 0x12, last]
        );
    }
    assert_eq!(
        change(m, key(Side::Right, Press::Hold), Choice::GameMode, None, 0).unwrap(),
        [0xFF, 4, 0, 4, 0, 0x0A, 0x03, 0x0A, 0, 0, 0x11, 7]
    );
}

/// The other seven gestures go back as the earbuds told them, and never as anything else.
#[test]
fn an_earfun_gesture_carries_the_other_seven() {
    let m = model("EarFun Air 2 NC");
    let what = key(Side::Right, Press::Double);
    let last = [1, 2, 3, 4, 5, 6, 7, 8];
    let body = [8, 1, 2, 3, 4, 5, 1, 7, 8];
    let sum = body.iter().sum::<u8>();
    let expected = [&[0xEF, 0x20, 0x75][..], &body, &[sum, 0xFE]].concat();
    assert_eq!(
        change(m, what, Choice::PlayPause, Some(&last), 0).unwrap(),
        expected
    );
    for not in [None, Some(&last[..7]), Some(&[0; 12][..])] {
        assert_eq!(
            change(m, what, Choice::PlayPause, not, 0),
            Err(Refused::NotReadYet)
        );
    }
}

/// What our own changes say is what the model's reader finds in an answer of the same form.
#[test]
fn an_answer_with_a_changed_value_reads_as_that_value() {
    for m in all() {
        for offer in m.offers().filter(|o| !matches!(o.what, What::Key(_))) {
            for (_, byte) in offer.values {
                let read = question(m.protocol, offer.what).unwrap().command;
                let payload = match (m.protocol, offer.what) {
                    (Protocol::Soundpeats, What::Cancelling | What::Ambient) => vec![0, *byte, 1],
                    (Protocol::Motorola, What::Noise) => match byte {
                        0 => vec![0, 0],
                        1 => vec![1, 1],
                        2 => vec![1, 3],
                        _ => vec![2, 0],
                    },
                    (Protocol::Motorola, What::SpatialAudio) => vec![*byte, 0],
                    // An answer begins otherwise than a question there; `tests.rs` has a real one.
                    // A question cannot carry a value on the other three; `le_tests.rs` has the answers.
                    (
                        Protocol::Baseus
                        | Protocol::BaseusWrapped
                        | Protocol::Haylou
                        | Protocol::Qcy
                        | Protocol::QcyNew
                        | Protocol::QcyItems
                        | Protocol::QcyItemsOld,
                        _,
                    ) => {
                        continue;
                    }
                    (
                        Protocol::Earfun
                        | Protocol::OneMore
                        | Protocol::Moondrop
                        | Protocol::Motorola
                        | Protocol::Tozo
                        | Protocol::Beats,
                        _,
                    ) => vec![*byte],
                    // A status of 0 comes first, but for the switches of the OpenMeet.
                    (Protocol::Shokz | Protocol::ShokzMeet2, _) => {
                        if matches!(read, 0x13..=0x15) {
                            vec![*byte]
                        } else {
                            vec![0, *byte]
                        }
                    }
                    // `serial_tests.rs`, `jbl_tests.rs` and `skullcandy_tests.rs` have the answers.
                    (
                        Protocol::Pixel2020
                        | Protocol::PixelA
                        | Protocol::JblChip
                        | Protocol::JblAb155
                        | Protocol::JblAb1562
                        | Protocol::JblAb158
                        | Protocol::TozoAiroha
                        | Protocol::SkullcandyRail,
                        _,
                    ) => continue,
                    (Protocol::Technics, What::Noise) => vec![0, *byte, 50, 60],
                    (Protocol::Technics, What::Ambient) => vec![0, *byte, *byte],
                    (Protocol::Technics, What::Equalizer) => vec![0, 0, 0, *byte],
                    (Protocol::Technics, What::AutoOff) => vec![0, u8::from(*byte > 0), *byte],
                    (Protocol::Soundpeats | Protocol::EarfunGaia | Protocol::Technics, _) => {
                        vec![0, *byte]
                    }
                };
                let raw = super::super::frame::assemble(m.protocol, read, &payload, 0).unwrap();
                let frames = Decoder::new(m.protocol).push(&raw);
                assert_eq!(
                    heard(m, &frames[0]),
                    [Heard::Setting(offer.what, *byte)],
                    "{}",
                    m.name
                );
            }
        }
    }
}

// derived-upstream: PairFree 67877f47 docs/1more/PROTOCOL.md section 2 (what a running app sent to an imitated Aero) and
// data/1more/test_vectors.json (whole frames that the app has written out).
#[test]
fn a_1more_frame_is_the_apps() {
    let aero = model("1MORE Aero");
    assert_eq!(
        ask(aero, &opening(aero)[0], 1).unwrap(),
        [0x11, 0x01, 0x00, 0x4D, 0x00, 0x01, 0x00, 0x01, 0x5D, 0x01]
    );
    let bytes = change(
        aero,
        key(Side::Right, Press::Triple),
        Choice::Assistant,
        None,
        0x0102,
    );
    let head = [0x11, 0x01, 0x00, 0x84, 0x00, 0x02, 0x01, 0x02];
    let xor = head.iter().fold(0, |x, b| x ^ b);
    assert_eq!(bytes.unwrap(), [&head[..], &[xor, 4, 6]].concat());
}

// observed by others: benk7557/technics-az100-windows-app fe4ce85 docs/PROTOCOL.md, a recording of Technics' app with a real
// EAH-AZ100E, firmware JNZ1ZE 1.040, 2026-10-20 and -21.
#[test]
fn a_technics_change_is_the_one_a_real_az100_took() {
    let az100 = model("EAH-AZ100");
    let last = Some(&[0, 2, 0x64, 0x4C][..]);
    assert_eq!(
        change(az100, What::Noise, Choice::Off, last, 9).unwrap(),
        [0x05, 0x5A, 0x05, 0x00, 0x0B, 0x00, 0x00, 0x64, 0x4C]
    );
    assert_eq!(
        change(az100, What::AdaptiveCancelling, Choice::On, None, 9).unwrap(),
        [0x05, 0x5A, 0x03, 0x00, 0x68, 0x00, 1]
    );
    assert_eq!(
        change(az100, What::Ambient, Choice::Attention, None, 9).unwrap(),
        [0x05, 0x5A, 0x04, 0x00, 0x22, 0x00, 1, 1]
    );
    assert_eq!(
        change(az100, What::Delay, Choice::Video, None, 9).unwrap(),
        [0x05, 0x5A, 0x03, 0x00, 0x3B, 0x00, 2]
    );
    // strengths that were not told, or that the app never sends, are not made up
    for not in [
        None,
        Some(&[0, 1, 0, 50][..]),
        Some(&[0, 1, 50, 101]),
        Some(&[1]),
    ] {
        assert_eq!(
            change(az100, What::Noise, Choice::Off, not, 9),
            Err(Refused::NotReadYet)
        );
    }
}

// observed by others: herikk04/moondrop-pc 4198d9a (a Space Travel 2, read back after each change),
// shitodcy/moondrop-space-travel-linux 2e1c917 (a recording of Moondrop's app with a first Space Travel).
#[test]
fn a_moondrop_change_is_the_one_real_earbuds_took() {
    let two = model("Space Travel 2");
    for (choice, byte) in [
        (Choice::Off, 1),
        (Choice::NoiseCancelling, 2),
        (Choice::Transparency, 4),
    ] {
        assert_eq!(
            change(two, What::Noise, choice, None, 0).unwrap(),
            [0xFF, 4, 0, 1, 0, 0x1D, 0x10, 0x04, byte]
        );
    }
    let first = model("Moondrop Space Travel");
    let monitor = Choice::Preset(crate::earbuds::Preset::Monitor);
    assert_eq!(
        change(first, What::Equalizer, monitor, None, 0).unwrap(),
        [0xFF, 4, 0, 1, 0, 0x1D, 0x0A, 0x03, 2]
    );
    assert_eq!(
        ask(first, &opening(first)[0], 0).unwrap(),
        [0xFF, 1, 0, 0, 0, 0x0A, 0x03, 0x00]
    );
}

// derived-upstream: PairFree 67877f47 docs/motorola/PROTOCOL.md section 7, made with the app's own builder.
#[test]
fn a_motorola_frame_is_the_apps() {
    let moto = model("moto buds 2");
    let hex = |text: &str| -> Vec<u8> {
        let digits: Vec<char> = text.chars().collect();
        let byte = |p: &[char]| u8::from_str_radix(&p.iter().collect::<String>(), 16).unwrap();
        digits.chunks(2).map(byte).collect()
    };
    assert_eq!(
        ask(moto, &Ask::read(5), 0).unwrap(),
        hex("4845414408000005800000000000c158f1915441494c")
    );
    assert_eq!(
        change(moto, What::Noise, Choice::NoiseCancelling, None, 0).unwrap(),
        hex("484541440a00020180000200000001039962708e5441494c")
    );
    assert_eq!(
        change(moto, What::Equalizer, Choice::Balanced, None, 0).unwrap(),
        hex("484541440900030380000100000004d8eb913a5441494c")
    );
}

// derived-upstream: PairFree 67877f47 docs/baseus/PROTOCOL.md, recorded with a real Bowie MH1 but for the scene.
#[test]
fn a_baseus_change_is_the_apps() {
    let mh1 = model("Baseus Bowie MH1");
    let noise = |choice| change(mh1, What::Noise, choice, None, 0).unwrap();
    assert_eq!(noise(Choice::Transparency), [0xBA, 0x34, 0x02, 0xFF]);
    assert_eq!(noise(Choice::Off), [0xBA, 0x34, 0x00, 0xFF]);
    assert_eq!(noise(Choice::Indoor), [0xBA, 0x34, 0x01, 0x66]);
}
