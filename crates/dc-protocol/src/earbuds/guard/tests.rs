use super::super::commands::{COMMANDS, QUESTIONS, basis};
use super::super::models::{all, model_by_name};
use super::super::{Heard, frame::Decoder};
use super::super::{Key, Press, Side, heard, opening, question};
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
        let bytes = encode(never.protocol, &Ask::read(never.command));
        assert_eq!(bytes, Err(Refused::Command), "{}", never.what);
        for m in all().filter(|m| m.protocol == never.protocol) {
            assert_eq!(ask(m, &Ask::read(never.command)), Err(Refused::NotOnModel));
        }
    }
    // an id nobody knows
    assert_eq!(
        encode(Protocol::Soundpeats, &Ask::read(0x0399)),
        Err(Refused::Command)
    );
}

/// Every setting of every model can be asked for, and each of its values makes a change, or it is only shown.
#[test]
fn every_offer_has_its_commands() {
    for m in all() {
        for first in opening(m) {
            assert!(ask(m, &first).is_ok(), "{}", m.name);
        }
        for offer in m.offers() {
            let read = question(m.protocol, offer.what).unwrap();
            assert!(ask(m, &read).is_ok(), "{} {:?}", m.name, offer.what);
            for (choice, _) in offer.values {
                let bytes = change(m, offer.what, *choice, Some(&[0; 8]));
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
        change(clear, What::Noise, Choice::Off, None),
        Err(Refused::NotOnModel)
    );
    assert_eq!(ask(clear, &Ask::read(0x0310)), Err(Refused::NotOnModel));
    let air4 = model("SOUNDPEATS Air4");
    assert_eq!(
        change(air4, What::Noise, Choice::Transparency, None),
        Err(Refused::NotOnModel)
    );
    for m in all() {
        assert_eq!(
            change(m, What::Noise, Choice::Unknown(1), None),
            Err(Refused::NotOnModel)
        );
    }
    // more bytes than the question has
    let long = Ask {
        command: 0x0309,
        payload: vec![1],
    };
    assert_eq!(ask(clear, &long), Err(Refused::NotOnModel));
}

// derived-upstream: PairFree 67877f47 data/soundpeats/test_vectors.json and docs/soundpeats/PROTOCOL.md sections 2 and 11.
#[test]
fn a_soundpeats_change_is_the_apps() {
    let h3 = model("SOUNDPEATS H3");
    let bytes = |what, choice| change(h3, what, choice, None).unwrap();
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
        ask(h3, &Ask::read(0x0309)).unwrap(),
        [0xFF, 4, 0, 0, 0, 0x0A, 0x03, 0x09]
    );
}

// derived-upstream: PairFree 67877f47 data/earfun/emulator_vectors.json: what EarFun's own app sent for the Air Pro 4.
#[test]
fn an_earfun_game_mode_change_is_the_one_the_app_sent() {
    let m = model("EarFun Air Pro 4");
    for (choice, last) in [(Choice::On, 1), (Choice::Off, 0)] {
        assert_eq!(
            change(m, What::GameMode, choice, None).unwrap(),
            [0xFF, 4, 0, 1, 0, 0x0A, 0x03, 0x12, last]
        );
    }
    assert_eq!(
        change(m, key(Side::Right, Press::Hold), Choice::GameMode, None).unwrap(),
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
        change(m, what, Choice::PlayPause, Some(&last)).unwrap(),
        expected
    );
    for not in [None, Some(&last[..7]), Some(&[0; 12][..])] {
        assert_eq!(
            change(m, what, Choice::PlayPause, not),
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
                    (Protocol::Soundpeats | Protocol::EarfunGaia, _) => vec![0, *byte],
                    (Protocol::Earfun, _) => vec![*byte],
                };
                let raw = super::super::frame::assemble(m.protocol, read, &payload).unwrap();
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
