//! Tests of the gesture table.

use super::*;
use crate::nothing::frame::encode;
use crate::nothing::guard::Refusal;
use crate::nothing::message::Request;
use crate::nothing::models::model_by_id;

fn bytes(text: &str) -> Vec<u8> {
    text.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

fn gesture(control: Control, press: Press, action: Action) -> Gesture {
    Gesture {
        control,
        press,
        action,
    }
}

// provenance: observed by a third party (derived-doc): a CMF Buds Pro 2 after a reset,
// arslanovngc/nada `gesture.rs` L220-221, commit 415eb84.
const BUDS_PRO_2: &str = "0f 02 01 02 02 02 01 03 08 02 01 07 0a 02 01 09 13 03 01 02 02 \
    03 01 03 09 03 01 07 0a 03 01 09 12 04 01 01 01 04 01 02 02 04 09 02 19 04 01 03 01 \
    04 09 03 01 04 01 07 0a 04 01 0a 17";
// provenance: derived-doc: a Headphone (1), marc-alexis-com/nothing-toolbox `src/decode.rs` L606,
// commit eaa27f1.
const HEADPHONE_1: &str = "03 06 01 07 01 06 0a 01 16 06 0a 07 0b";

#[test]
fn a_reported_table_is_read() {
    let table = parse(&bytes(BUDS_PRO_2)).unwrap();
    assert_eq!(table.len(), 15);
    for want in [
        gesture(Control::Left, Press::Triple, Previous),
        gesture(Control::Right, Press::Triple, Next),
        gesture(Control::Left, Press::DoubleHold, VolumeDown),
        gesture(Control::CaseDialInCall, Press::Double, MuteMic),
        gesture(Control::CaseDial, Press::Rotate, Volume),
    ] {
        assert!(table.contains(&want), "{want:?}");
    }
    assert_eq!(
        parse(&bytes(HEADPHONE_1)).unwrap(),
        [
            gesture(Control::Wheel, Press::Hold, Action::None),
            gesture(Control::Button, Press::Single, NoiseAncTransparency),
            gesture(Control::Button, Press::Hold, Assistant),
        ]
    );
}

// Every press a B172 reports has a list of its own, and what the device had set is on it.
#[test]
fn every_reported_press_has_its_actions() {
    for (id, text) in [(0xB172, BUDS_PRO_2), (0xB170, HEADPHONE_1)] {
        for g in parse(&bytes(text)).unwrap() {
            assert!(
                accepted(id, g.control, g.press).contains(&g.action),
                "{id:#06x} {g:?}"
            );
        }
    }
}

// Not from a source: the shape rules of `parse`.
#[test]
fn a_table_of_another_shape_is_not_read() {
    for bad in ["", "02 02 01 02 02", "01 02 01 02", "01 02 01 02 02 00"] {
        assert_eq!(parse(&bytes(bad)), None, "{bad:?}");
    }
    // One press nobody names, next to one with a name; then nothing with a name.
    let known = gesture(Control::Left, Press::Double, PlayPause);
    assert_eq!(
        parse(&bytes("02 02 01 02 02 07 01 02 02")).unwrap(),
        [known]
    );
    assert_eq!(parse(&bytes("01 07 01 02 02")), None);
    // An action nobody names is kept as its number.
    assert_eq!(
        parse(&bytes("01 02 01 02 7f")).unwrap(),
        [Gesture {
            action: Action::Unknown(0x7F),
            ..known
        }]
    );
}

// provenance: observed by a third party (derived-doc): the vendor app's first write in the capture,
// and its press-and-hold write; arslanovngc/nada `gesture.rs` L259-268, commit 415eb84.
#[test]
fn a_buds_pro_2_gets_the_captured_writes() {
    let buds = model_by_id(0xB172);
    let set = |g| Request::SetGesture(GestureWrite::Changed(g));
    assert_eq!(
        set(gesture(Control::Left, Press::Double, Previous))
            .frame(buds, 0x32)
            .unwrap(),
        bytes("55 60 01 03 f0 05 00 32 01 02 01 02 08 16 fa")
    );
    assert_eq!(
        set(gesture(Control::Right, Press::Hold, NoiseTransparencyOff)).payload(),
        bytes("02 02 01 07 15 03 01 07 15")
    );
    // provenance: the same test: the read.
    assert_eq!(
        encode(Request::Gestures.kind(), 0x35, &Request::Gestures.payload()).unwrap(),
        bytes("55 60 01 18 c0 00 00 35 38 ca")
    );
}

// provenance: derived-doc: nothing-toolbox writes the list it read, with one entry changed
// (`src/main.rs` L1149-1157, commit eaa27f1); the bytes are HEADPHONE_1 with one action changed.
#[test]
fn a_headphone_1_gets_its_whole_table_back() {
    let table = parse(&bytes(HEADPHONE_1)).unwrap();
    let next = changed(
        false,
        &table,
        gesture(Control::Button, Press::Hold, NextEqPreset),
    );
    let write = GestureWrite::WholeHeadphone(next.try_into().unwrap());
    assert_eq!(
        write.payload(),
        bytes("03 06 01 07 01 06 0a 01 16 06 0a 07 22")
    );
    assert!(
        Request::SetGesture(write)
            .frame(model_by_id(0xB170), 1)
            .is_ok()
    );
}

// provenance: observed by a third party (derived-doc): the vendor app with a Nothing Ear (open), Omega-Destroyer/PairFree
// `data/nothing/reports/B174_1.0.1.28.txt` L112-130, commit 629c1344: a press and hold goes to one earbud.
#[test]
fn an_ear_open_gets_the_recorded_writes() {
    let open = model_by_id(0xB174);
    for (press, action, wanted) in [
        (Press::Hold, VolumeUp, "01 02 01 07 12"),
        (Press::Hold, VolumeDown, "01 02 01 07 13"),
        (Press::DoubleHold, Assistant, "01 02 01 09 0b"),
        (Press::DoubleHold, Action::None, "01 02 01 09 01"),
    ] {
        let write = single_write(0xB174, gesture(Control::Left, press, action)).unwrap();
        assert_eq!(write.payload(), bytes(wanted));
        assert!(Request::SetGesture(write).frame(open, 1).is_ok());
    }
    // Not in the vendor's list for it.
    let off = single_write(0xB174, gesture(Control::Left, Press::Double, Action::None)).unwrap();
    assert!(Request::SetGesture(off).frame(open, 1).is_err());
    let change = gesture(Control::Left, Press::Hold, Assistant);
    assert!(!change.for_both_earbuds(0xB174) && change.for_both_earbuds(0xB172));
}

// The guard refuses an action the model was never seen to take, a form it was not tested with and
// every model without evidence.
#[test]
fn an_unchecked_gesture_never_leaves() {
    let volume_on_double = GestureWrite::Changed(gesture(Control::Left, Press::Double, VolumeUp));
    let fine = GestureWrite::Changed(gesture(Control::Left, Press::Double, Next));
    let unknown =
        GestureWrite::Changed(gesture(Control::Left, Press::Double, Action::Unknown(0x7F)));
    for (id, write, sent) in [
        (0xB172, fine, true),
        (0xB172, volume_on_double, false),
        (0xB172, unknown, false),
        (0xB170, fine, false),
        (0xB155, fine, false),
        (0xB171, fine, false),
        (0xB187, fine, false),
    ] {
        let frame = Request::SetGesture(write).frame(model_by_id(id), 1);
        assert_eq!(frame.is_ok(), sent, "{id:#06x} {write:?}");
        if let Err(error) = frame {
            assert!(matches!(
                error,
                crate::nothing::frame::FrameError::Refused(Refusal::Disabled { .. })
            ));
        }
    }
}

#[test]
fn a_change_touches_its_press_only() {
    let table = parse(&bytes(BUDS_PRO_2)).unwrap();
    let next = changed(true, &table, gesture(Control::Left, Press::Hold, Assistant));
    let differ: Vec<Gesture> = next
        .iter()
        .zip(&table)
        .filter(|(a, b)| a != b)
        .map(|(a, _)| *a)
        .collect();
    // Press and hold is shared by both earbuds.
    assert_eq!(
        differ,
        [
            gesture(Control::Left, Press::Hold, Assistant),
            gesture(Control::Right, Press::Hold, Assistant),
        ]
    );
}

/// One change, and the payload its sources give.
type Case = (u16, Control, Press, Action, [u8; 5]);

// provenance: derived-doc, read 2026-12-25: the payloads of the sources at `guard/lists.rs` `WRITES_BY_MODEL`, one entry each:
// Louis15c/eartray `docs/PROTOCOL.md` L265-L266 (B162); the vendor app's own frame `F003 01 02 01 02 08` (Omega-Destroyer/PairFree
// 629c1344 `data/nothing/emulator_vectors.json` L86) for the form; usamabinshahid97/cmf-companion `Protocol.swift` L185 (B179);
// abhinavbahadursingh/cmfBuds2 `docs/CMF_Buds_2a_app_build_brief.md` L110 (B185); Kaizeur-io/simple-nothing-macos
// `docs/protocol.md` L97 (B175); VesselWave/nothing-x `docs/investigation.md` L113, L119 (B187: `2,1,9`, `4,1,2`).
const ONE_ENTRY: [Case; 13] = [
    // The vendor app's own frame, and the right earbud as its list for the model has it (`defaultControl`, `03 01 02 09`).
    (
        0xB155,
        Control::Left,
        Press::Double,
        Action::Previous,
        [1, 2, 1, 2, 0x08],
    ),
    (
        0xB155,
        Control::Right,
        Press::Double,
        Action::Next,
        [1, 3, 1, 2, 0x09],
    ),
    // The list's `defaultControl` for the Headphone (a): `06 0A 01 0B`.
    (
        0xB186,
        Control::Button,
        Press::Single,
        Action::Assistant,
        [1, 6, 0x0A, 1, 0x0B],
    ),
    (
        0xB162,
        Control::Left,
        Press::Double,
        Action::Previous,
        [1, 2, 1, 2, 0x08],
    ),
    (
        0xB162,
        Control::Right,
        Press::Hold,
        Action::VolumeUp,
        [1, 3, 1, 7, 0x12],
    ),
    (
        0xB173,
        Control::Right,
        Press::Hold,
        Action::Assistant,
        [1, 3, 1, 7, 0x0B],
    ),
    (
        0xB175,
        Control::Button,
        Press::Hold,
        Action::None,
        [1, 6, 0x0A, 7, 0x01],
    ),
    (
        0xB175,
        Control::Wheel,
        Press::Hold,
        Action::NoiseCycle,
        [1, 6, 1, 7, 0x0A],
    ),
    (
        0xB179,
        Control::Left,
        Press::Hold,
        Action::NoiseAncOff,
        [1, 2, 1, 7, 0x14],
    ),
    (
        0xB184,
        Control::Left,
        Press::Double,
        Action::PlayPause,
        [1, 2, 1, 2, 0x02],
    ),
    (
        0xB185,
        Control::Right,
        Press::DoubleHold,
        Action::VolumeDown,
        [1, 3, 1, 9, 0x13],
    ),
    (
        0xB187,
        Control::Left,
        Press::DoubleHold,
        Action::Assistant,
        [1, 2, 1, 9, 0x0B],
    ),
    (
        0xB187,
        Control::CaseDial,
        Press::Double,
        Action::Next,
        [1, 4, 1, 2, 0x09],
    ),
];

#[test]
fn the_models_that_take_one_entry_get_one_entry() {
    use crate::nothing::message::Request;
    use crate::nothing::models::model_by_id;
    for (id, control, press, action, payload) in ONE_ENTRY {
        let change = gesture(control, press, action);
        assert!(!change.for_both_earbuds(id), "{id:04X}");
        let write = single_write(id, change).unwrap();
        assert_eq!(write.payload(), payload, "{id:04X} {change:?}");
        let frame = Request::SetGesture(write).frame(model_by_id(id), 1);
        assert!(frame.is_ok(), "{id:04X} {change:?}");
    }
    // The B170 takes its whole table. No write for a B190, which keeps the change and does not act on it. (A B155 stood here until
    // 2026-12-25, for its right earbud: the maker's list and the table of a real one have device 03.)
    let next = gesture(Control::Left, Press::Double, Action::Next);
    assert_eq!(single_write(0xB170, next), None);
    let write = Request::SetGesture(single_write(0xB190, next).unwrap());
    assert!(write.frame(model_by_id(0xB190), 1).is_err());
}
