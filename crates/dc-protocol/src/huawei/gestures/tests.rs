//! The gestures against frames of real earbuds and the maker's lists.

use std::collections::HashSet;

use super::super::frame::Decoder;
use super::super::guard::{Refusal, encode, never_sent};
use super::super::messages::Request;
use super::super::models::{HUAWEI_MODELS, Maker, model_by_name};
use super::*;

const T: [GestureAction; 3] = [
    GestureAction::Next,
    GestureAction::Previous,
    GestureAction::Nothing,
];

fn model(name: &str) -> &'static HuaweiModel {
    model_by_name(name).unwrap()
}

/// Bytes written without spaces.
fn hex(s: &str) -> Vec<u8> {
    s.as_bytes()
        .chunks(2)
        .map(|two| u8::from_str_radix(std::str::from_utf8(two).unwrap(), 16).unwrap())
        .collect()
}

fn frame(bytes: &str) -> Frame {
    Decoder::new().push(&hex(bytes)).remove(0)
}

fn read(name: &str, bytes: &str) -> (Ask, Vec<Said>) {
    of(name).unwrap().read(&frame(bytes)).unwrap()
}

fn values(name: &str, bytes: &str) -> Vec<(Slot, GestureAction)> {
    let (_, said) = read(name, bytes);
    said.into_iter().map(|s| (s.slot, s.action)).collect()
}

// provenance: derived-upstream, OpenFreebuds d362277 test/test_gestures.py and test_buds_se4.py: "Real device traffic dumps"
#[test]
fn the_questions_and_changes_are_the_recorded_frames() {
    use GestureAction as A;
    let six = model("HUAWEI FreeBuds 6i");
    let se4 = model("HUAWEI FreeBuds SE 4 ANC");
    for (model, request, bytes) in [
        (
            six,
            Request::Gesture(Ask::DoubleTap),
            "5a000700012001000200e897",
        ),
        (
            six,
            Request::Gesture(Ask::Swipe),
            "5a0007002b1f01000200328a",
        ),
        (six, Request::Gesture(Ask::Hold), "5a0007002b170100020030a7"),
        (
            six,
            Request::Gesture(Ask::Steps),
            "5a0007002b1901000200ff0f",
        ),
        (
            se4,
            Request::Gesture(Ask::TripleTap),
            "5a0007000126010002002512",
        ),
        (
            six,
            Request::SetGesture(Slot::DoubleTapLeft, A::Next),
            "5a000600011f01010203c1",
        ),
        (
            six,
            Request::SetGesture(Slot::Swipe, A::Nothing),
            "5a0009002b1e0101ff0201ff9d9b",
        ),
        (
            six,
            Request::SetGesture(Slot::StepsRight, A::OffAwareness),
            "5a0006002b180201042560",
        ),
        (
            six,
            Request::SetGesture(Slot::HoldLeft, A::Nothing),
            "5a0006002b160101ff801e",
        ),
        (
            se4,
            Request::SetGesture(Slot::TripleTapLeft, A::Next),
            "5a00060001250101024783",
        ),
        (
            se4,
            Request::SetGesture(Slot::HoldLeft, A::Assistant),
            "5a0006002b160101009eee",
        ),
    ] {
        assert_eq!(encode(model, request).unwrap(), hex(bytes), "{request:?}");
    }
    // provenance: derived-upstream, the same project, test_buds7.py L105: captured from Huawei AI Life
    let off = Request::SetGesture(Slot::PinchTwice, A::Nothing);
    let sent = encode(model("HUAWEI FreeBuds 7"), off).unwrap();
    assert_eq!(sent, hex("5a000f002b920101010201020301ff0401ff28be"));
}

// provenance: derived-upstream, the same files: answers of real earbuds
#[test]
fn recorded_answers_are_read() {
    use GestureAction as A;
    let taps = "5a0017000120010101020102030501070200ff0401ff060200ffcf60";
    assert_eq!(
        values("HUAWEI FreeBuds 6i", taps),
        [
            (Slot::DoubleTapLeft, A::PlayPause),
            (Slot::DoubleTapRight, A::Next)
        ]
    );
    // The swipe has one tag, and the list of what it can do in the third.
    let (ask, swipe) = read("HUAWEI FreeBuds 6i", "5a000a002b1f010100030200ff9e79");
    assert_eq!(ask, Ask::Swipe);
    let one = Said {
        slot: Slot::Swipe,
        action: A::Volume,
        offered: vec![A::Volume, A::Nothing],
    };
    assert_eq!(swipe, [one]);
    let hold = "5a001a002b1701010a02010a0305000a1213ff0401ff0501ff060200fff9b1";
    let (_, hold) = read("HUAWEI FreeBuds SE 4 ANC", hold);
    let all = [
        A::NoiseControl,
        A::VolumeUp,
        A::VolumeDown,
        A::Assistant,
        A::Nothing,
    ];
    assert_eq!(hold.len(), 2);
    for said in hold {
        assert_eq!(
            (said.action, &said.offered[..]),
            (A::NoiseControl, &all[..])
        );
    }
    let steps = "5a0015002b19010102020102030a0102030405060708090a7d45";
    assert_eq!(
        values("HUAWEI FreeBuds 6i", steps),
        [
            (Slot::StepsLeft, A::AllModes),
            (Slot::StepsRight, A::AllModes)
        ]
    );
    let (_, triple) = read(
        "HUAWEI FreeBuds SE 4 ANC",
        "5a000e00012601010702010203030207ff372b",
    );
    assert_eq!((triple[0].action, triple[1].action), (A::Previous, A::Next));
    assert_eq!(triple[0].offered, T);
}

/// An answer with these fields.
fn answer(command: u16, fields: &[u8]) -> Frame {
    let bytes = super::super::frame::assemble(command, fields).unwrap();
    Decoder::new().push(&bytes).remove(0)
}

#[test]
fn a_shared_setting_with_two_values_or_without_one_side_is_not_made_up() {
    use GestureAction as A;
    let seven = of("HUAWEI FreeBuds 7").unwrap();
    let (_, said) = seven
        .read(&answer(DOUBLE_TAP, &[1, 1, 1, 2, 1, 0xFF]))
        .unwrap();
    assert_eq!(said[0].action, A::Differs(1, 0xFF));
    // Without the right earbud nothing is said of a setting for both.
    let (_, said) = seven.read(&answer(DOUBLE_TAP, &[1, 1, 1])).unwrap();
    assert_eq!(said, []);
    // The swipe is told by one value; a second one must say the same.
    let six = of("HUAWEI FreeBuds 6i").unwrap();
    for (fields, action) in [
        (&[1, 1, 0][..], A::Volume),
        (&[1, 1, 0, 2, 1, 0], A::Volume),
        (&[1, 1, 0, 2, 1, 0xFF], A::Differs(0, 0xFF)),
    ] {
        let (_, said) = six.read(&answer(SWIPE, fields)).unwrap();
        assert_eq!(said[0].action, action);
    }
    // One of two separate settings is still told.
    let (_, said) = six.read(&answer(DOUBLE_TAP, &[2, 1, 7])).unwrap();
    assert_eq!(said.len(), 1);
    assert_eq!(
        (said[0].slot, said[0].action),
        (Slot::DoubleTapRight, A::Previous)
    );
}

#[test]
fn a_pinch_is_told_by_its_gesture_and_scene() {
    use GestureAction as A;
    let five = of("HUAWEI FreeBuds Pro 5").unwrap();
    let pinch = |fields: &[u8]| five.read(&answer(PINCH, fields));
    let (ask, said) = pinch(&[1, 1, 2, 2, 1, 2, 3, 1, 3, 4, 1, 3]).unwrap();
    assert_eq!((ask, said[0].action), (Ask::PinchThreeTimes, A::Previous));
    assert_eq!(said[0].offered, [A::Previous, A::Nothing]);
    let (ask, said) = pinch(&[1, 1, 3, 2, 1, 0, 3, 1, 6, 4, 1, 5]).unwrap();
    assert_eq!(ask, Ask::PinchHold);
    assert_eq!(
        (said[0].action, said[1].action),
        (A::NoiseControl, A::Assistant)
    );
    // The same pinch during a call is another setting, and not one of ours.
    assert_eq!(pinch(&[1, 1, 0, 2, 1, 1, 3, 1, 0, 4, 1, 0]), None);
    // The Pro 3 has no pinch and hold in Huawei's list.
    let hold = answer(PINCH, &[1, 1, 3, 2, 1, 0, 3, 1, 6, 4, 1, 5]);
    assert_eq!(of("HUAWEI FreeBuds Pro 3").unwrap().read(&hold), None);
}

#[test]
fn a_value_only_huaweis_app_can_use_is_unknown_and_never_sent() {
    let six = model("HUAWEI FreeBuds 6i");
    let row = six.gestures().unwrap();
    // 15 is quick play, 3 the noise control of older models, 18 volume up of others.
    for byte in [15, 3, 18, 14, 21] {
        assert_eq!(
            row.action(Slot::HoldLeft, byte),
            GestureAction::Unknown(byte)
        );
    }
    for action in [
        GestureAction::Unknown(15),
        GestureAction::Unknown(10),
        GestureAction::Differs(10, 10),
        GestureAction::VolumeUp,
        GestureAction::GameMode,
    ] {
        let refused = encode(six, Request::SetGesture(Slot::HoldLeft, action));
        assert_eq!(refused, Err(Refusal::Value("gesture")), "{action:?}");
    }
    let elsewhere = Request::SetGesture(Slot::PinchOnce, GestureAction::Nothing);
    assert!(matches!(
        encode(six, elsewhere),
        Err(Refusal::NotOnModel(_))
    ));
    let honor = model("HONOR Earbuds 3 Pro");
    let tap = Request::SetGesture(Slot::DoubleTapLeft, GestureAction::Next);
    assert!(matches!(encode(honor, tap), Err(Refusal::NotOnModel(_))));
}

#[test]
fn every_row_is_a_huawei_model_with_a_place_in_the_list_for_each_gesture() {
    assert_eq!(GESTURES.len(), 27);
    let mut seen = HashSet::new();
    let mut lines = HashSet::new();
    for row in GESTURES {
        assert!(seen.insert(row.model), "{} twice", row.model);
        assert_eq!(model(row.model).maker, Maker::Huawei);
        assert_eq!(row.product.len(), 4, "{}", row.model);
        assert_ne!(row.offers, []);
        let mut slots = HashSet::new();
        for offer in row.offers {
            assert!(
                offer.line > 100 && lines.insert((offer.listed_only, offer.line)),
                "{} {offer:?}",
                row.model
            );
            for slot in offer.kind.slots() {
                assert!(slots.insert(*slot), "{} {slot:?} twice", row.model);
                let actions = row.actions(*slot);
                assert!(actions.len() >= 2, "{} {slot:?} is no choice", row.model);
                for (action, byte) in actions {
                    assert!(
                        !matches!(action, GestureAction::Unknown(_)),
                        "{slot:?} {byte}"
                    );
                    let bytes = encode(model(row.model), Request::SetGesture(*slot, action));
                    assert!(bytes.is_ok(), "{} {slot:?} {action:?}", row.model);
                }
            }
        }
        for ask in row.asks() {
            assert!(!never_sent(ask.command()) && !never_sent(ask.set_command()));
            assert!(encode(model(row.model), Request::Gesture(ask)).is_ok());
        }
    }
    for row in HUAWEI_MODELS {
        assert_eq!(row.gestures().is_some(), seen.contains(row.name));
    }
    assert!(matches!(BASIS, Basis::Official { .. }));
}

// provenance: derived-upstream, PairFree 67877f47 docs/huawei/PROTOCOL.md L194-L195 and HuaweiControls.kt: the reading of AI Life
// 11.0.2.305 for the Walrus earbuds. The frames are assembled from its tags and values; none was captured.
#[test]
fn the_freebuds_3i_asks_for_the_list_and_offers_only_what_is_in_it() {
    use GestureAction as A;
    let model = model("HUAWEI FreeBuds 3i");
    let row = model.gestures().unwrap();
    assert_eq!(
        row.slots().collect::<Vec<_>>(),
        [Slot::DoubleTapLeft, Slot::DoubleTapRight, Slot::HoldCycle]
    );
    let sent = |request| encode(model, request).unwrap();
    let wire = |command, fields: &[u8]| super::super::frame::assemble(command, fields).unwrap();
    for ask in [Ask::DoubleTap, Ask::Hold] {
        assert_eq!(
            sent(Request::Gesture(ask)),
            wire(ask.command(), &[1, 0, 2, 0, 3, 0])
        );
    }
    assert_eq!(
        sent(Request::SetGesture(Slot::DoubleTapRight, A::Next)),
        wire(DOUBLE_TAP_SET, &[2, 1, 2])
    );
    // Press and hold is one setting, which the app writes in the second tag.
    assert_eq!(
        sent(Request::SetGesture(Slot::HoldCycle, A::OffAwareness)),
        wire(HOLD_SET, &[2, 1, 9])
    );
    // 4 and 8 mean the next and the previous track too.
    let taps = [1, 1, 4, 2, 1, 8, 3, 5, 0, 1, 4, 7, 0xFF];
    let (_, said) = row.read(&answer(DOUBLE_TAP, &taps)).unwrap();
    assert_eq!((said[0].action, said[1].action), (A::Next, A::Previous));
    assert_eq!(
        said[0].offered,
        [A::PlayPause, A::Previous, A::Assistant, A::Nothing]
    );
    let hold = [1, 1, 0xFF, 2, 1, 5, 3, 4, 3, 5, 9, 0xFF];
    let (_, said) = row.read(&answer(HOLD, &hold)).unwrap();
    assert_eq!(
        (said.len(), said[0].slot, said[0].action),
        (1, Slot::HoldCycle, A::AllModes)
    );
    assert_eq!(
        said[0].offered,
        [A::CancellingOff, A::AllModes, A::OffAwareness, A::Nothing]
    );
    // Without the list nothing is offered.
    let (_, said) = row.read(&answer(DOUBLE_TAP, &[1, 1, 1, 2, 1, 1])).unwrap();
    assert_eq!(said[0].offered, []);
    // The other earbuds read these bytes as before.
    let six = of("HUAWEI FreeBuds 6i").unwrap();
    for byte in [3, 4, 8] {
        assert_eq!(six.action(Slot::DoubleTapLeft, byte), A::Unknown(byte));
    }
}
