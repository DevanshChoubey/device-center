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
            Heard::Setting(..)
            | Heard::Firmware { .. }
            | Heard::Model(_)
            | Heard::Leader(_)
            | Heard::Role { .. }
            | Heard::Battery(_)
            | Heard::Version(_)
            | Heard::Form(_)
            | Heard::Refused => None,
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
    // "SOUNDPEATS ECHO" and "Echo" are one model, "1MORE PistonBuds Pro" and "PRO" are two
    assert_eq!(names.len(), count - 2);
    assert_eq!(model("1MORE PistonBuds Pro").name, "1MORE PistonBuds Pro");
    assert_eq!(
        model("1MORE PistonBuds PRO").name,
        "1MORE PistonBuds PRO Q30"
    );
    assert!(model_by_name("1more pistonbuds pro").is_none());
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
            // On these three the maker's app, or an owner of one, changes it and nothing drops.
            let stays = matches!(
                m.maker,
                models::Maker::Haylou | models::Maker::Qcy | models::Maker::Tozo
            );
            let drops = offer.what == What::TwoDevices
                && !stays
                && !matches!(
                    m.name,
                    "EarFun Free Pro 3"
                        | "EarFun Air Pro 3"
                        | "EarFun Wave Life"
                        | "EarFun Tune Pro"
                        | "EarFun Wave Pro 2"
                );
            let drops =
                drops || (m.maker == models::Maker::OneMore && offer.what == What::TwoDevices);
            let whole = m.name == "EarFun Clip 2" && matches!(offer.what, What::Key(_));
            // The number for off is not certain.
            let ear = m.maker == models::Maker::Beats && offer.what == What::InEar;
            assert_eq!(
                offer.only_shown.is_some(),
                drops || whole || ear,
                "{}",
                m.name
            );
        }
    }
}

// derived-upstream: PairFree 67877f47 docs/1more/PROTOCOL.md sections 2 and 4; made-up values.
#[test]
fn a_1more_model_reads_by_the_apps_layout() {
    let q30 = "1MORE PistonBuds PRO Q30";
    let both = "00 01 02 1A 50 01 02 1A 5A 28 11";
    assert_eq!(
        says(q30, 0x004E, both),
        [
            Heard::Firmware {
                code: None,
                version: "1.2.1a".to_owned()
            },
            cell(Part::Left, Some(80)),
            cell(Part::Right, Some(90)),
            cell(Part::Case, Some(40)),
        ]
    );
    assert_eq!(says("1MORE SonoFlow", 0x004E, both).len(), 2);
    // one that is not there is 0
    assert_eq!(
        says("1MORE S11", 0x004E, "00 01 01 01 00 01 01 01 5A 00")[1],
        cell(Part::Left, None)
    );
    assert_eq!(says(q30, 0x006C, "01"), [Heard::Setting(What::GameMode, 1)]);
    assert_eq!(
        says("1MORE Q50", 0x006C, "02"),
        [Heard::Setting(What::Connection, 2)]
    );
    assert_eq!(
        keys(&says(q30, 0x0087, "05 06 02 01")),
        [
            (Side::Left, Press::Double, 5),
            (Side::Right, Press::Double, 6),
            (Side::Left, Press::Triple, 2),
            (Side::Right, Press::Triple, 1),
        ]
    );
    assert_eq!(says(q30, 0x004D, "01"), []);
    assert_eq!(says(q30, 0x004E, "00 01"), []);
}

/// The answers of a real Q30 begin with `01 01`, and its XOR is not relied on; anything else needs a right one.
#[test]
fn a_1more_answer_is_taken_with_a_wrong_xor_only_when_it_is_one_we_ask_for() {
    let frames = |text: &str| Decoder::new(Protocol::OneMore).push(&hex(text));
    let noise = [Frame {
        command: 0x005F,
        payload: vec![7],
    }];
    assert_eq!(frames("01 00 00 5F 00 01 00 03 5C 07"), noise);
    assert_eq!(frames("01 01 00 5F 00 01 00 03 00 07"), noise);
    assert_eq!(frames("FE 01 01 00 5F 00 01 00 03 00 07"), noise);
    assert_eq!(frames("01 01 00 5F 00 0D 00 03 00 07"), []);
    assert_eq!(frames("01 01 00 71 00 01 00 03 00 07"), []);
}

// observed by others: benk7557/technics-az100-windows-app fe4ce85 docs/PROTOCOL.md, a real EAH-AZ100E, 2026-10-20.
#[test]
fn a_technics_model_reads_as_a_real_az100_did() {
    let az100 = "EAH-AZ100";
    let raw = hex("05 5B 09 00 00 00 00 A1 00 00 FA F9 01 05 5B 06 00 0A 00 00 02 64 64");
    let frames = Decoder::new(Protocol::Technics).push(&raw);
    assert_eq!(
        heard(model(az100), &frames[0]),
        [Heard::Model("00A1".to_owned())]
    );
    assert!(model(az100).is_code(Some("00A1")) && !model(az100).is_code(Some("0070")));
    assert_eq!(
        heard(model(az100), &frames[1]),
        [Heard::Setting(What::Noise, 2)]
    );
    assert_eq!(says(az100, 0x0CD4, "00 00"), [Heard::Leader(Side::Left)]);
    // the answer has only a status, and the level comes in a report
    assert_eq!(says(az100, 0x0CD6, "00"), []);
    assert_eq!(
        says(az100, 0x0CD6, "00 01 50"),
        [Heard::Role {
            leads: false,
            level: Some(80)
        }]
    );
    assert_eq!(
        says("EAH-A800", 0x0CD6, "00 00 50"),
        [cell(Part::Single, Some(80))]
    );
    assert_eq!(
        says(az100, 0x0901, "00 00 00 05"),
        [Heard::Setting(What::Equalizer, 5)]
    );
    assert_eq!(says(az100, 0x000A, "01"), [Heard::Refused]);
}

// observed by others: PairFree 67877f47 data/moondrop/reports/SpaceTravel2_1.6.0.txt; herikk04/moondrop-pc 4198d9a (noise
// control); shitodcy/moondrop-space-travel-linux 2e1c917 (the frames of the preset); jericho-falls ab7bd18 (EDGE and MIRAGE).
#[test]
fn moondrop_models_read_as_real_ones_did() {
    let frames = |text: &str| Decoder::new(Protocol::Moondrop).push(&hex(text));
    let told = |name: &str, text: &str| heard(model(name), &frames(text)[0]);
    let two = "Space Travel 2";
    assert_eq!(told(two, "FF 04 00 04 00 0A 83 00 00 04 03 01"), []);
    assert_eq!(
        frames("FF 04 00 04 00 0A 83 00 00 04 03 01")[0].command,
        0x0300
    );
    assert_eq!(
        told(two, "FF 04 00 05 00 1D 01 05 31 2E 36 2E 30"),
        [Heard::Firmware {
            code: None,
            version: "1.6.0".to_owned()
        }]
    );
    assert_eq!(
        told(two, "FF 04 00 04 00 1D 1B 01 01 32 02 32"),
        [cell(Part::Left, Some(50)), cell(Part::Right, Some(50))]
    );
    assert_eq!(
        told(two, "FF 04 00 04 00 1D 11 03 02 01 00 00"),
        [Heard::Setting(What::Noise, 2)]
    );
    // the answer to a question, and the report after a change
    for number in ["0B 02", "0A 81"] {
        assert_eq!(
            told(
                "Moondrop Space Travel",
                &format!("FF 04 00 01 00 1D {number} 02")
            ),
            [Heard::Setting(What::Equalizer, 2)]
        );
    }
    assert_eq!(
        told("MOONDROP EDGE", "FF 04 00 02 00 1D 1B 01 00 5A"),
        [cell(Part::Single, Some(90))]
    );
    assert_eq!(
        told(
            "MOONDROP MIRAGE",
            "FF 04 00 06 00 1D 1B 01 01 00 02 50 03 FF"
        ),
        [
            cell(Part::Left, None),
            cell(Part::Right, Some(80)),
            cell(Part::Case, None)
        ]
    );
    // an error, whose byte is no value
    assert_eq!(told(two, "FF 04 00 01 00 1D 11 83 01"), []);
}

// observed by others: PairFree 67877f47 docs/baseus/PROTOCOL.md, recordings of a real Bowie MH1, firmware 1.0.18; the level
// is ours.
#[test]
fn a_bowie_mh1_reads_as_recorded() {
    let mut decoder = Decoder::new(Protocol::Baseus);
    let mh1 = model("Baseus Bowie MH1");
    let mut told = Vec::new();
    // cut in the middle, and with the start byte of an answer inside a payload
    for piece in [
        "AA 19 00 10 12 10",
        "12 AA 02 46 00 46",
        "01 AA 33 01 66 AA 33 02 FF",
    ] {
        told.extend(decoder.push(&hex(piece)).iter().flat_map(|f| heard(mh1, f)));
    }
    assert_eq!(
        told,
        [
            Heard::Firmware {
                code: None,
                version: "1.0.18".to_owned()
            },
            cell(Part::Single, Some(70)),
            Heard::Setting(What::Noise, 0x66),
            Heard::Setting(What::Noise, 2),
        ]
    );
    // an answer whose length nobody knows takes what came with it along, and no value is made of it
    assert_eq!(decoder.push(&hex("AA 80 AA 33 01 66")), []);
    assert_eq!(
        says("Baseus Bowie MH1", 0x33, "01 02"),
        [Heard::Setting(What::Noise, 0xF2)]
    );
}

// derived-upstream: PairFree 67877f47 docs/motorola/PROTOCOL.md sections 3 and 6; made-up values.
#[test]
fn a_motorola_answer_and_a_report_say_the_same() {
    let moto = "moto buds 2";
    let battery = |part, level, charging| {
        Heard::Battery(Cell {
            part,
            level,
            charging,
        })
    };
    assert_eq!(
        says(moto, 5, "5C DD FF"),
        [
            battery(Part::Left, Some(92), Some(false)),
            battery(Part::Right, Some(93), Some(true)),
            battery(Part::Case, None, None),
        ]
    );
    assert_eq!(
        says(moto, 0x0200, "01 03"),
        [Heard::Setting(What::Noise, 2)]
    );
    assert_eq!(
        says(moto, 0x0200, "02 04"),
        [Heard::Setting(What::Noise, 3)]
    );
    let mut raw = super::frame::assemble(Protocol::Motorola, 0x0204, &[1, 1], 7).unwrap();
    // the same as a report: its type, and the CRC again
    raw[8] = 0x40;
    let end = raw.len() - 8;
    let crc = crate::pixel::hdlc::crc32(&raw[..end]).to_le_bytes();
    raw[end..end + 4].copy_from_slice(&crc);
    let cut = [b"xHEA".as_slice(), &raw].concat();
    let frames = Decoder::new(Protocol::Motorola).push(&cut);
    assert_eq!(frames.len(), 1);
    assert_eq!(
        heard(model(moto), &frames[0]),
        [Heard::Setting(What::Noise, 1)]
    );
    raw[14] = 2;
    assert_eq!(
        Decoder::new(Protocol::Motorola).push(&raw),
        [],
        "a wrong CRC"
    );
}

/// The words of the audit's tables for each setting.
fn setting_of(words: &str) -> Option<&'static str> {
    Some(match words {
        "noise control" | "noise cancelling on or off" => "noise-control",
        "kind of noise cancelling" => "noise-cancelling",
        "transparency" => "transparency",
        "game mode" => "game-mode",
        "movie mode" => "movie-mode",
        "spatial audio" => "spatial-audio",
        "dynamic equalizer" => "dynamic-equalizer",
        "bass boost" => "bass-boost",
        "two devices" => "two-devices",
        "in-ear detection" => "in-ear-detection",
        "touch controls" => "touch-controls",
        "microphone" => "microphone",
        "automatic power off" => "auto-power-off",
        "equalizer preset" => "equalizer",
        "connection" => "connection",
        "what happens when an earbud is taken out" => "taken-out",
        "wind noise reduction" => "wind-noise-reduction",
        "gestures" => "gestures",
        "VoiceAware" => "voice-aware",
        "voice prompts" => "voice-prompts",
        "volume on hold" => "hold-volume",
        "ignoring touches while fitting" => "mistouch-prevention",
        "call noise reduction" => "call-noise-reduction",
        "drop alert" => "drop-alert",
        "both channels in one earbud" => "one-ear-stereo",
        "either earbud in either ear" => "swap-sides",
        "audio delay" => "audio-delay",
        "button sounds" => "button-sounds",
        "busy light" => "busy-light",
        "refusing calls" => "refuse-calls",
        "mute reminder" => "mute-reminder",
        "lift to mute" => "lift-to-mute",
        _ => return None,
    })
}

/// The tables of `docs/earbuds-id-audit.md` that have a row for every model say what its list has.
#[test]
fn the_audit_says_of_each_model_what_its_list_has() {
    const AUDIT: &str = include_str!("../../../../docs/earbuds-id-audit.md");
    let mut missing = Vec::new();
    for m in all().filter(|m| {
        !matches!(
            m.maker,
            // Their tables name several models in one row, in short.
            models::Maker::Technics
                | models::Maker::Moondrop
                | models::Maker::Motorola
                | models::Maker::Baseus
                | models::Maker::Haylou
                | models::Maker::Google
                | models::Maker::Beats
        )
    }) {
        let mut has: Vec<(String, bool)> = m
            .offers()
            .map(|o| {
                let key = if matches!(o.what, What::Key(_)) {
                    "gestures".to_owned()
                } else {
                    o.what.key()
                };
                (key, o.only_shown.is_some())
            })
            .collect();
        has.sort();
        has.dedup();
        let row = AUDIT.lines().find(|l| {
            let first = l.strip_prefix("| ").and_then(|l| l.split(" | ").next());
            first.is_some_and(|names| names.split(", ").any(|n| n == m.name))
        });
        let Some(row) = row else {
            missing.push(m.name);
            continue;
        };
        let last = row.trim_end_matches(" |").rsplit(" | ").next().unwrap();
        let mut says: Vec<(String, bool)> = if last == "batteries and firmware only" {
            Vec::new()
        } else {
            last.split(", ")
                .map(|part| {
                    let (words, aside) = part.split_once(" (").unwrap_or((part, ""));
                    let key = setting_of(words).unwrap_or_else(|| panic!("{}: {words}", m.name));
                    (key.to_owned(), aside == "shown)")
                })
                .collect()
        };
        says.sort();
        assert_eq!(says, has, "{}", m.name);
    }
    assert_eq!(missing, Vec::<&str>::new());
}

proptest! {
    #[test]
    fn no_bytes_make_a_panic(bytes in prop::collection::vec(any::<u8>(), 0..80), at in 0_usize..200) {
        let models = all().count();
        let m = all().nth(at.checked_rem(models).unwrap()).unwrap();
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
