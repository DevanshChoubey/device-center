use dc_core::Part;
use proptest::prelude::*;

use super::frame::{Decoder, Frame};
use super::models::{Model, all, detect, model_by_name};
use super::*;
use crate::model::{DeviceFacts, SPP_UUID};

fn model(name: &str) -> &'static Model {
    model_by_name(name).unwrap()
}

fn hex(text: &str) -> Vec<u8> {
    text.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

fn says(name: &str, command: u16, payload: &str) -> Vec<Heard> {
    let frame = Frame {
        command,
        payload: hex(payload),
    };
    heard(model(name), &frame)
}

fn cell(part: Part, level: Option<u8>) -> Heard {
    Heard::Battery(Cell {
        part,
        level,
        charging: None,
    })
}

fn keys(heard: &[Heard]) -> Vec<(Side, Press, u8)> {
    heard
        .iter()
        .filter_map(|h| match h {
            Heard::Setting(What::Key(k), byte) => Some((k.side, k.press, *byte)),
            Heard::Setting(..) | Heard::Firmware { .. } | Heard::Battery(_) | Heard::Refused => {
                None
            }
        })
        .collect()
}

// observed by others: PairFree 67877f47 data/soundpeats/reports/S5_0.4.9.txt, an H3, firmware S5 0.4.9, Windows 11,
// 2026-10-10.
#[test]
fn an_h3_reads_as_its_owner_reported() {
    let h3 = "SOUNDPEATS H3";
    assert_eq!(
        says(
            h3,
            0x0309,
            "00 53 35 5f 32 30 32 35 30 36 30 35 5f 56 30 2e 34 2e 39"
        ),
        [Heard::Firmware {
            code: Some("S5".to_owned()),
            version: "0.4.9".to_owned()
        }]
    );
    assert_eq!(says(h3, 0x0306, "00 64"), [cell(Part::Left, Some(100))]);
    assert_eq!(says(h3, 0x0323, "00 2f"), [cell(Part::Case, Some(47))]);
    assert_eq!(says(h3, 0x0310, "00 00"), [Heard::Setting(What::Noise, 0)]);
    assert_eq!(
        says(h3, 0x0324, "00 11 01 12 00 13 00 14 00"),
        [Heard::Setting(What::Cancelling, 0x11)]
    );
    assert_eq!(
        says(h3, 0x034C, "00 01 00 02 01"),
        [Heard::Setting(What::Ambient, 2)]
    );
}

// observed by others: PairFree 67877f47 data/soundpeats/reports/S22_0.7.5.txt, a C30, firmware S22 0.7.5, Android 16,
// 2026-10-30. This one sends its text and its gestures without a status byte.
#[test]
fn a_c30_without_status_bytes_reads_the_same() {
    let c30 = "SOUNDPEATS C30";
    assert_eq!(
        says(
            c30,
            0x0309,
            "53 32 32 5f 32 30 32 35 31 32 30 39 5f 76 30 2e 37 2e 35"
        ),
        [Heard::Firmware {
            code: Some("S22".to_owned()),
            version: "0.7.5".to_owned()
        }]
    );
    let told = says(
        c30,
        0x03AA,
        "01 02 02 01 03 07 04 03 05 04 06 08 07 05 08 06",
    );
    assert_eq!(told.len(), 8);
    assert_eq!(keys(&told)[0], (Side::Left, Press::Single, 2));
    assert_eq!(keys(&told)[7], (Side::Right, Press::Hold, 6));
    let with = says(
        c30,
        0x03AA,
        "00 01 02 02 01 03 07 04 03 05 04 06 08 07 05 08 06",
    );
    assert_eq!(told, with);
}

// derived-upstream: PairFree 67877f47 docs/earfun/PROTOCOL.md section 4 and data/earfun/commands.json; made-up values.
#[test]
fn an_earfun_model_reads_by_the_apps_layout() {
    let pro4 = "EarFun Air Pro 4";
    assert_eq!(says(pro4, 0x0306, "00 50"), [cell(Part::Left, Some(80))]);
    // the case's top bit is no part of the level
    assert_eq!(says(pro4, 0x0317, "00 D0"), [cell(Part::Case, Some(80))]);
    assert_eq!(
        says("EarFun Wave Pro X", 0x0306, "00 50"),
        [cell(Part::Single, Some(80))]
    );
    let told = says(
        pro4,
        0x030B,
        "00 01 05 01 04 02 01 02 02 03 06 03 10 11 07 11 09 04 01 04 01",
    );
    assert_eq!(
        keys(&told),
        [
            (Side::Left, Press::Single, 5),
            (Side::Right, Press::Single, 4),
            (Side::Left, Press::Double, 1),
            (Side::Right, Press::Double, 2),
            (Side::Left, Press::Triple, 6),
            (Side::Right, Press::Triple, 0x10),
            (Side::Left, Press::Hold, 7),
            (Side::Right, Press::Hold, 9),
        ]
    );
    let air2 = "EarFun Air 2 NC";
    assert_eq!(
        says(air2, 0x1014, "50 00"),
        [cell(Part::Left, Some(80)), cell(Part::Right, None)]
    );
    assert_eq!(
        says("EarFun Tune Pro", 0x1014, "50 00"),
        [cell(Part::Single, Some(80))]
    );
    assert_eq!(
        says(air2, 0x1010, "01 02 0A"),
        [Heard::Firmware {
            code: None,
            version: "1.2.10".to_owned()
        }]
    );
    let told = says(air2, 0x2070, "01 02 03 04 05 06 07 08");
    assert_eq!(keys(&told)[0], (Side::Left, Press::Single, 1));
    assert_eq!(keys(&told)[4], (Side::Right, Press::Single, 5));
}

#[test]
fn a_level_that_is_none_is_not_known() {
    for raw in ["00 FF", "00 00", "00 65", "01 64", "00"] {
        let told = says("SOUNDPEATS H3", 0x0307, raw);
        assert_eq!(told, [cell(Part::Right, None)], "{raw}");
    }
    assert_eq!(says("SOUNDPEATS H3", 0x0310, "01 00"), [Heard::Refused]);
    assert_eq!(says("SOUNDPEATS H3", 0x0310, ""), []);
    // a list with none in use
    assert_eq!(says("SOUNDPEATS H3", 0x0324, "00 11 00 12 00"), []);
}

#[test]
fn a_name_alone_or_a_part_of_one_is_no_model() {
    let name = |name, uuids| {
        detect(&DeviceFacts {
            name: Some(name),
            modalias: None,
            uuids,
        })
        .map(|m| m.name)
    };
    assert_eq!(name("SOUNDPEATS H3", &[SPP_UUID]), Some("SOUNDPEATS H3"));
    assert_eq!(name("soundpeats h3 ", &[SPP_UUID]), Some("SOUNDPEATS H3"));
    assert_eq!(name("SOUNDPEATS H3", &[]), None);
    for other in [
        "SOUNDPEATS H3 Pro",
        "my SOUNDPEATS H3",
        "SOUNDPEATS",
        "SOUNDPEATS Capsule3 Pro",
        "EarFun Air",
        "EarFun Free Pro 2",
        "EarFun",
        "",
    ] {
        assert_eq!(name(other, &[SPP_UUID]), None, "{other}");
    }
}

#[test]
fn a_model_is_listed_once_and_knows_its_codes() {
    let mut names: Vec<String> = all()
        .flat_map(|m| m.names)
        .map(|n| n.to_lowercase())
        .collect();
    let count = names.len();
    names.sort();
    names.dedup();
    // "SOUNDPEATS ECHO" and "SOUNDPEATS Echo" are one name in two spellings
    assert_eq!(names.len(), count - 1);
    let h3 = model("SOUNDPEATS H3");
    assert!(h3.is_code(Some("S5")));
    assert!(!h3.is_code(Some("S2")) && !h3.is_code(None));
    assert!(model("EarFun Clip").is_code(None));
    assert!(!h3.untried(What::Noise) && h3.untried(What::Bass));
    assert!(model("SOUNDPEATS C30").untried(What::Noise));
}

/// A scene that means another thing on the C30, and a switch that is the other way round on some models.
#[test]
fn what_the_audit_leaves_out_is_not_offered() {
    assert!(model("SOUNDPEATS C30").offer(What::Cancelling).is_none());
    // the server lists it; a real H3 says nothing to it (reports/S5_0.4.9.txt)
    assert!(model("SOUNDPEATS H3").offer(What::MovieMode).is_none());
    assert!(model("SOUNDPEATS C30").offer(What::MovieMode).is_some());
    assert!(model("SOUNDPEATS Air3 Pro").offer(What::Touch).is_none());
    assert!(
        model("SOUNDPEATS Air5 Lite")
            .offer(What::MovieMode)
            .is_none()
    );
    assert!(model("SOUNDPEATS Cove Pro").offer(What::Bass).is_none());
    for m in all() {
        for offer in m.offers() {
            let drops = offer.what == What::TwoDevices
                && !matches!(
                    m.name,
                    "EarFun Free Pro 3"
                        | "EarFun Air Pro 3"
                        | "EarFun Wave Life"
                        | "EarFun Tune Pro"
                        | "EarFun Wave Pro 2"
                );
            let whole = m.name == "EarFun Clip 2" && matches!(offer.what, What::Key(_));
            assert_eq!(offer.only_shown.is_some(), drops || whole, "{}", m.name);
        }
    }
}

proptest! {
    #[test]
    fn no_bytes_make_a_panic(bytes in prop::collection::vec(any::<u8>(), 0..80), at in 0_usize..200) {
        let models: Vec<_> = all().collect();
        let m = models[at % models.len()];
        for frame in Decoder::new(m.protocol).push(&bytes) {
            let _ = heard(m, &frame);
        }
    }

    #[test]
    fn no_answer_makes_a_panic(command in any::<u16>(), payload in prop::collection::vec(any::<u8>(), 0..40)) {
        for m in all() {
            let _ = heard(m, &Frame { command, payload: payload.clone() });
        }
    }
}
