//! Haylou, QCY and TOZO: what others recorded from real devices, and the maker's own frames.

use super::frame::{Decoder, Frame};
use super::guard::{Refused, ask, change};
use super::models::{Model, Reach, detect, model_by_name, reach};
use super::scrub::EarbudsScrubber;
use super::*;
use crate::model::DeviceFacts;

fn hex(text: &str) -> Vec<u8> {
    let digits: Vec<_> = text.chars().filter(|c| !c.is_whitespace()).collect();
    digits
        .chunks(2)
        .map(|pair| u8::from_str_radix(&pair.iter().collect::<String>(), 16).unwrap())
        .collect()
}

fn model(name: &str) -> &'static Model {
    model_by_name(name).unwrap()
}

/// What `model` says of the bytes in `text`.
fn says(model: &Model, text: &str) -> Vec<Heard> {
    let frames = Decoder::new(model.protocol).push(&hex(text));
    frames.iter().flat_map(|f| heard(model, f)).collect()
}

fn set(model: &Model, what: What, choice: Choice, last: Option<&[u8]>) -> Vec<u8> {
    change(model, what, choice, last, 1).unwrap()
}

const fn full(part: Part, level: u8, charging: Option<bool>) -> Heard {
    Heard::Battery(Cell {
        part,
        level: Some(level),
        charging,
    })
}

const fn empty(part: Part) -> Heard {
    Heard::Battery(Cell {
        part,
        level: None,
        charging: None,
    })
}

const fn key(side: Side, press: Press) -> What {
    What::Key(Key { side, press })
}

// observed by others: santiagorelancio/haylou-s40-windows a2a335e, docs/PROTOCOLO-S40.md (a real S40; "Tramas" and "Avisos
// espontáneos"), and revolutedigital/haylou-s30-pro-windows b87d65c, whose whole battery answer from a real S30 Pro is here.
#[test]
fn a_haylou_s40_asks_and_answers_as_recorded() {
    let s40 = model("HAYLOU S40");
    assert_eq!(
        ask(s40, &Ask::read(0x0202), 2).unwrap(),
        hex("aabbcc c0 02 0005 02 00000004 ddeeff")
    );
    assert_eq!(
        says(s40, "aabbcc 00 02 0005 0002 020264 ddeeff"),
        [full(Part::Single, 100, None)]
    );
    // each noise control mode, as the button makes the headphones tell it
    for (byte, choice) in [
        (0, Choice::Off),
        (1, Choice::NoiseCancelling),
        (2, Choice::Transparency),
        (4, Choice::Adaptive),
    ] {
        assert_eq!(
            says(s40, &format!("aabbcc c0 0e 0004 0a 0208{byte:02x} ddeeff")),
            [Heard::Setting(What::Noise, byte)]
        );
        assert_eq!(
            set(s40, What::Noise, choice, None),
            hex(&format!("aabbcc 80 08 0004 01 0204{byte:02x} ddeeff"))
        );
    }
    // The answer to a change says nothing: it is the same whether the headphones took it or not.
    assert_eq!(says(s40, "aabbcc 00 08 0002 0001 ddeeff"), []);
}

// derived-upstream: HL Control 5066d36, haylou_control.py: the masks and the numbers of the values.
#[test]
fn a_haylou_setting_is_asked_for_alone() {
    let s40 = model("Haylou S40");
    for (what, question, answer, write) in [
        (What::Noise, "00000200", "09", "04"),
        (What::GameMode, "00000800", "0b", "05"),
        (What::TwoDevices, "00020000", "11", "09"),
        (What::WindNoise, "00100000", "14", "0c"),
    ] {
        let q = super::question(s40.protocol, what).unwrap();
        assert_eq!(
            ask(s40, &q, 3).unwrap(),
            hex(&format!("aabbcc c0 09 0005 03 {question} ddeeff"))
        );
        assert_eq!(
            says(s40, &format!("aabbcc 00 09 0005 0003 02{answer}01 ddeeff")),
            [Heard::Setting(what, 1)]
        );
        // `FF` is a setting that the headphones do not have.
        assert_eq!(
            says(s40, &format!("aabbcc 00 09 0005 0003 02{answer}ff ddeeff")),
            []
        );
        assert_eq!(
            set(s40, what, s40.offer(what).unwrap().choice(1), None),
            hex(&format!("aabbcc 80 08 0004 01 02{write}01 ddeeff"))
        );
    }
}

// rule D7: the whole state begins with the headphones' address
#[test]
fn a_haylou_address_never_reaches_a_recording() {
    let whole = hex("aabbcc 00 09 000d 0009 0700112233445566020901 ddeeff");
    let out = EarbudsScrubber::new(Protocol::Haylou).push(&whole);
    assert_eq!(out.bytes.len(), whole.len());
    assert!(!out.bytes.windows(3).any(|w| w == [0x11, 0x22, 0x33]));
    assert_eq!((out.masked, out.unmasked), (1, 0));
    // and it is no setting
    assert_eq!(
        says(
            model("Haylou S40"),
            "aabbcc 00 09 000d 0009 0700112233445566020901 ddeeff"
        ),
        []
    );
}

// observed by others: PairFree 67877f47, QcyJieliTest.kt line 46 to 49 (the question and an answer), and
// data/qcy/reports/H3Pro_4177_0.5.3.3.txt (a real H3 Pro: `adv 0: 64 00 00`, `target 5: 05 33`, `17: 01 05 00`, `adv 5: 01`).
#[test]
fn a_qcy_h3_pro_asks_and_answers_as_recorded() {
    let h3 = model("QCY H3 Pro");
    assert_eq!(
        ask(h3, &Ask::read(0xC100), 0).unwrap(),
        hex("fedcba c0 c1 0005 00 00000001 ef")
    );
    assert_eq!(
        ask(h3, &Ask::read(0x0305), 0).unwrap(),
        hex("fedcba c0 03 0006 00 00000020 00 ef")
    );
    assert_eq!(
        says(h3, "fedcba 00 c1 0007 0007 04006400 00 ef"),
        [full(Part::Single, 100, Some(false))]
    );
    assert_eq!(
        says(h3, "fedcba 00 03 0006 0007 03050533 ef"),
        [Heard::Firmware {
            code: None,
            version: "0.5.3.3".to_owned()
        }]
    );
    assert_eq!(
        says(h3, "fedcba 00 ff 0007 0007 1703010500 ef"),
        [Heard::Setting(What::Noise, 2)]
    );
    assert_eq!(
        says(h3, "fedcba 00 c1 0005 0007 020501 ef"),
        [Heard::Setting(What::GameMode, 1)]
    );
    assert_eq!(h3.offer(What::GameMode).unwrap().choice(1), Choice::Off);
    // Its own item for game mode counts from the other end, and is not read.
    assert_eq!(says(h3, "fedcba 00 ff 0005 0007 090102 ef"), []);
}

// derived-upstream: lucianothesilva/qcy-menubar 645e6c1, README.md lines 91 to 93 (its author's H3 Pro), and
// GMarzochi/QCY_H3_WIndowsEdition 0f98016, h3_device.py lines 11 to 27 (its author's H3).
#[test]
fn a_qcy_change_is_the_one_that_owners_of_an_h3_send() {
    let h3 = model("QCY H3");
    for (choice, bytes) in [
        (Choice::Off, "020000"),
        (Choice::Transparency, "030104"),
        (Choice::NoiseCancelling, "010102"),
        (Choice::Adaptive, "010500"),
        (Choice::Wind, "010400"),
    ] {
        assert_eq!(
            set(h3, What::Noise, choice, None),
            hex(&format!("fedcba c0 ff 0006 01 1703{bytes} ef"))
        );
        assert_eq!(
            says(h3, &format!("fedcba 80 ff 0006 01 1703{bytes} ef")),
            [Heard::Setting(
                What::Noise,
                h3.offer(What::Noise).unwrap().byte(choice).unwrap()
            )]
        );
    }
    // the other scenes, strengths and levels are the same modes
    for (bytes, choice) in [
        ("010200", Choice::NoiseCancelling),
        ("010301", Choice::NoiseCancelling),
        ("030106", Choice::Transparency),
    ] {
        let told = says(h3, &format!("fedcba 00 ff 0007 0007 1703{bytes} ef"));
        let offer = h3.offer(What::Noise).unwrap();
        assert_eq!(
            told,
            [Heard::Setting(What::Noise, offer.byte(choice).unwrap())]
        );
    }
    let strange = says(h3, "fedcba 00 ff 0007 0007 1703070000 ef");
    let [Heard::Setting(What::Noise, byte)] = *strange.as_slice() else {
        panic!("{strange:?}");
    };
    assert!(matches!(
        h3.offer(What::Noise).unwrap().choice(byte),
        Choice::Unknown(_)
    ));
    assert_eq!(
        set(h3, What::GameMode, Choice::On, None),
        hex("fedcba c0 c0 0004 01 020502 ef")
    );
}

// The panels have scenes 1 to 3 with strengths 0 to 2, and transparency levels up to 7 (PairFree 67877f47, docs/qcy/PROTOCOL.md
// section 5). What is outside of that, or another mode, is not sent back.
#[test]
fn a_qcy_change_keeps_a_known_scene_and_strength_of_the_same_mode() {
    let h3 = model("QCY H3");
    let set = |choice, last: [u8; 3]| set(h3, What::Noise, choice, Some(&last));
    let frame = |bytes: &str| hex(&format!("fedcba c0 ff 0006 01 1703{bytes} ef"));
    assert_eq!(set(Choice::NoiseCancelling, [1, 2, 1]), frame("010201"));
    assert_eq!(set(Choice::NoiseCancelling, [1, 3, 0]), frame("010300"));
    assert_eq!(set(Choice::Transparency, [3, 1, 6]), frame("030106"));
    for strange in [[1, 2, 3], [1, 0, 1], [1, 5, 0], [3, 1, 6], [2, 0, 0]] {
        assert_eq!(set(Choice::NoiseCancelling, strange), frame("010102"));
    }
    for strange in [[3, 1, 8], [3, 2, 0], [1, 1, 2]] {
        assert_eq!(set(Choice::Transparency, strange), frame("030104"));
    }
    assert_eq!(set(Choice::Off, [1, 2, 1]), frame("020000"));
    assert_eq!(set(Choice::Adaptive, [1, 2, 1]), frame("010500"));
    // a model whose panel has one kind of each
    let lite = model("QCY H3 Lite");
    let bytes = change(
        lite,
        What::Noise,
        Choice::NoiseCancelling,
        Some(&[1, 2, 1]),
        1,
    );
    assert_eq!(bytes.unwrap(), frame("010000"));
}

// observed by others: PairFree 67877f47, data/qcy/reports/MeloBudsN30_8071_2.0.3_windows.txt (a real N30).
#[test]
fn a_newer_qcy_model_tells_all_in_items() {
    let n30 = model("QCY MeloBuds N30");
    assert_eq!(
        ask(n30, &Ask::read(0xFE2F), 5).unwrap(),
        hex("fedcba c0 ff 0004 05 fe012f ef")
    );
    assert_eq!(
        says(n30, "fedcba 00 ff 0007 0005 2f035a64 00 ef"),
        [
            full(Part::Left, 90, Some(false)),
            full(Part::Right, 100, Some(false)),
            empty(Part::Case)
        ]
    );
    // two items in one message, one of them without a meaning here
    assert_eq!(
        says(n30, "fedcba 80 ff 000a 05 3003020003 1d020508 ef"),
        [Heard::Firmware {
            code: None,
            version: "2.0.3".to_owned()
        }]
    );
    let keys = says(
        n30,
        "fedcba 00 ff 0018 0005 2b14 0100 0200 0301 0401 0504 0603 0700 0800 0907 0a0b ef",
    );
    assert!(keys.contains(&Heard::Setting(key(Side::Right, Press::Triple), 3)));
    assert_eq!(keys.len(), 8);
    assert_eq!(
        set(n30, key(Side::Left, Press::Single), Choice::Next, None),
        hex("fedcba c0 ff 0005 01 2b020103 ef")
    );
    // Its panel has no hold, though the earbuds tell one.
    assert!(n30.offer(key(Side::Left, Press::Hold)).is_none());
    // 02 is off here for game mode, 00 for two devices; told the other way round, off is still off
    for (item, what, off) in [("09", What::GameMode, 2), ("24", What::TwoDevices, 0)] {
        for told in ["00", "02"] {
            assert_eq!(
                says(n30, &format!("fedcba 00 ff 0005 0005 {item}01{told} ef")),
                [Heard::Setting(what, off)]
            );
        }
        assert_eq!(
            set(n30, what, Choice::Off, None),
            hex(&format!("fedcba c0 ff 0004 01 {item}01{off:02x} ef"))
        );
    }
}

// A charging earbud has the top bit; 0 and more than 100 are not known (PairFree 67877f47, docs/qcy/PROTOCOL.md section 2).
#[test]
fn a_qcy_battery_that_is_not_known_is_none() {
    let c50 = model("QCY Crossky C50i");
    assert_eq!(
        says(c50, "fedcba 00 ff 0007 0005 2f03bc00ff ef"),
        [
            full(Part::Left, 60, Some(true)),
            empty(Part::Right),
            empty(Part::Case)
        ]
    );
}

#[test]
fn a_qcy_answer_that_refuses_or_is_cut_says_nothing() {
    let n30 = model("QCY MeloBuds N30");
    // status 1
    assert_eq!(says(n30, "fedcba 00 ff 0007 0105 2f035a6400 ef"), []);
    // a length that does not come out even
    assert_eq!(says(n30, "fedcba 00 ff 0007 0005 2f045a6400 ef"), []);
    assert_eq!(says(n30, "fedcba 00 ff 0007 0005 2f035a64"), []);
    // a damaged frame does not swallow the next
    let twice = "fedcba 00 ff 0007 0005 2f035a6400 ee fedcba 00 ff 0007 0005 2f035a6400 ef";
    assert_eq!(says(n30, twice).len(), 3);
}

// observed by others: PairFree 67877f47, data/tozo/research/vectors.json: what a real AeroSound6 Pro told the maker's app.
#[test]
fn a_tozo_aerosound6_pro_answers_as_recorded() {
    let pro = model("TOZO AeroSound6 Pro");
    assert_eq!(ask(pro, &Ask::read(0x0002), 0).unwrap(), hex("00020000"));
    assert_eq!(
        says(
            pro,
            "00 01 06 00 00 45 00 00 45 8A 00 02 02 64 63 C7 00 30 01 01 01"
        ),
        [
            Heard::Firmware {
                code: None,
                version: "0.0.69".to_owned()
            },
            full(Part::Left, 100, None),
            full(Part::Right, 99, None),
            Heard::Setting(What::Noise, 1),
        ]
    );
    let touch = says(pro, "00 03 0A 00 03 0A 06 00 01 02 00 05 00 1B");
    assert!(touch.contains(&Heard::Setting(key(Side::Left, Press::Double), 3)));
    assert!(touch.contains(&Heard::Setting(key(Side::Right, Press::Hold), 5)));
    assert_eq!(touch.len(), 8);
}

// derived-upstream: PairFree 67877f47, docs/tozo/PROTOCOL.md section 6 (`setAncMode`) and vectors.json (`set_anc_on`), and
// OurKode/tozo-control edb421b, README.md lines 81 to 87 (its author's AeroSound3) with the same bytes.
#[test]
fn a_tozo_noise_control_mode_has_a_command_of_its_own() {
    let pro = model("TOZO AeroSound6 Pro");
    for (choice, bytes) in [
        (Choice::Off, "1004010000"),
        (Choice::NoiseCancelling, "1004010101"),
        (Choice::Transparency, "1005010101"),
        (Choice::Wind, "1007010101"),
        (Choice::Adaptive, "1011010101"),
    ] {
        assert_eq!(set(pro, What::Noise, choice, None), hex(bytes));
    }
    let older = model("TOZO AeroSound3");
    assert_eq!(
        change(older, What::Noise, Choice::Adaptive, None, 0),
        Err(Refused::NotOnModel)
    );
}

#[test]
fn a_tozo_gesture_goes_with_the_others_as_they_were() {
    let pro = model("TOZO AeroSound6 Pro");
    let last = hex("00030a06000102000500");
    let what = key(Side::Right, Press::Triple);
    assert_eq!(
        set(pro, what, Choice::Assistant, Some(&last)),
        hex("10 03 0a 00030a06000102040500 1f")
    );
    for not in [None, Some(&last[..9])] {
        assert_eq!(
            change(pro, what, Choice::Assistant, not, 0),
            Err(Refused::NotReadYet)
        );
    }
}

// PairFree 67877f47, docs/tozo/PROTOCOL.md section 4, and OurKode/tozo-control edb421b, CHANGELOG.md (a refused `1010`).
#[test]
fn a_tozo_report_is_the_value_and_a_refusal_is_none() {
    let pro = model("TOZO AeroSound6 Pro");
    assert_eq!(
        says(pro, "20 30 01 02 02"),
        [Heard::Setting(What::Noise, 2)]
    );
    assert_eq!(says(pro, "10 04 01 00 00"), []);
    assert_eq!(says(pro, "10 04 01 01 01"), [Heard::Refused]);
    // the charging case's battery is not the earbuds'
    assert_eq!(says(pro, "01 02 01 64 64"), []);
    // a wrong sum
    assert_eq!(says(pro, "00 02 02 64 63 C8"), []);
    let one = model("TOZO H20");
    assert_eq!(says(one, "00 02 01 50 50"), [full(Part::Single, 80, None)]);
}

// The Bluetooth names of PairFree's reports of real devices, 67877f47: data/tozo/reports/ and data/qcy/reports/.
#[test]
fn a_name_over_bluetooth_is_the_model() {
    for (name, model) in [
        ("TOZO-A1 ", "TOZO-A1"),
        ("TOZO NC9 Pro", "TOZO NC9 Pro"),
        ("QCY H3 Pro", "QCY H3 Pro"),
        ("QCY T13 ANC2", "QCY T13 ANC2"),
        ("QCY MeloBuds N65", "QCY MeloBuds N65"),
        ("QCY MeloBuds Pro", "QCY MeloBuds Pro"),
        ("QCY-T18", "QCY T18"),
    ] {
        let facts = DeviceFacts {
            name: Some(name),
            modalias: None,
            uuids: &[],
        };
        assert_eq!(detect(&facts).unwrap().name, model);
    }
    // a name that two kinds of chip have, or that is not whole
    for name in [
        "QCY T13",
        "QCY T8",
        "QCY Crossky Link2",
        "QCY",
        "TOZO",
        "H3",
        "TOZO-NC7",
    ] {
        assert!(model_by_name(name).is_none(), "{name}");
    }
}

// The name alone is not enough where the link would go to a service of the paired device.
#[test]
fn a_haylou_s40_must_list_its_makers_service() {
    let Reach::Serial(service) = reach(Protocol::Haylou) else {
        panic!("not serial");
    };
    let with = |uuids: &[crate::model::Uuid128]| {
        let facts = DeviceFacts {
            name: Some("Haylou S40"),
            modalias: None,
            uuids,
        };
        detect(&facts).map(|m| m.name)
    };
    assert_eq!(with(&[service]), Some("Haylou S40"));
    assert_eq!(with(&[crate::model::SPP_UUID]), None);
}

#[test]
fn a_frame_in_pieces_is_one_frame() {
    for (protocol, text, command) in [
        (Protocol::Qcy, "fedcba 00 c1 0005 0007 020501 ef", 0xC105),
        (
            Protocol::Haylou,
            "aabbcc 00 02 0005 0002 020264 ddeeff",
            0x0202,
        ),
        (Protocol::Tozo, "00 02 02 64 63 C7", 0x0002),
    ] {
        let mut decoder = Decoder::new(protocol);
        let bytes = hex(text);
        let (last, first) = bytes.split_last().unwrap();
        for byte in first {
            assert_eq!(decoder.push(&[*byte]), []);
        }
        let got: Vec<Frame> = decoder.push(&[*last]);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].command, command);
    }
}

// observed by others: PairFree 67877f47, data/qcy/reports/MeloBudsPro_4D4A_2.0.6.txt and T18_4A11_1.0.98.txt (what real ones
// have on each characteristic and in each item). The link's own form of a characteristic is ours (`address::Aside`).
#[test]
fn qcy_models_with_other_chips_have_values_on_characteristics_of_their_own() {
    let pro = model("QCY MeloBuds Pro");
    assert_eq!(pro.protocol, Protocol::QcyItems);
    assert_eq!(ask(pro, &Ask::read(0x0008), 0).unwrap(), [8, 0]);
    assert_eq!(ask(pro, &Ask::read(0x0007), 0).unwrap(), [7, 0]);
    let version = |of: &str| Heard::Firmware {
        code: None,
        version: of.to_owned(),
    };
    assert_eq!(says(pro, "0706 020006020006"), [version("2.0.6")]);
    assert_eq!(
        says(pro, "0803 5f5f00"),
        [
            full(Part::Left, 95, Some(false)),
            full(Part::Right, 95, Some(false)),
            empty(Part::Case)
        ]
    );
    assert_eq!(
        says(pro, "ff05 1703020000 ff03 090102"),
        [
            Heard::Setting(What::Noise, 0),
            Heard::Setting(What::GameMode, 2)
        ]
    );
    let keys = says(
        pro,
        "0d14 0106 0205 0301 0401 0502 0603 0700 0800 0000 0000",
    );
    assert_eq!(
        keys[..2],
        [
            Heard::Setting(key(Side::Left, Press::Single), 6),
            Heard::Setting(key(Side::Right, Press::Single), 5)
        ]
    );
    assert_eq!(keys.len(), 6);
    let t18 = model("QCY-T18");
    assert_eq!(
        says(t18, "0714 010062 010062 c5ec 0600 38514343333035300000"),
        [version("1.0.98")]
    );
    assert_eq!(
        says(t18, "0803 3264ff"),
        [
            full(Part::Left, 50, Some(false)),
            full(Part::Right, 100, Some(false)),
            empty(Part::Case)
        ]
    );
    // Some have text there.
    assert_eq!(says(t18, "0705 312e322e33"), [version("1.2.3")]);
    // Something nobody read is no version, and a cut message is none yet.
    assert_eq!(says(t18, "0706 000000000000"), []);
    assert_eq!(says(t18, "0803 32"), []);
}

// observed by others: GiorgioRafael/OpenQCY-Desktop ee7e849, docs/protocol-research.md L60-L82: questions, answers and changes of a
// real MeloBuds N70 (firmware 3.0.13). Two devices and the gesture are derived-upstream: PairFree 67877f47 docs/qcy/PROTOCOL.md.
#[test]
fn a_qcy_n70_asks_answers_and_changes_as_recorded() {
    let n70 = model("QCY MeloBuds N70");
    for (what, question, answer, value) in [
        (What::Noise, "ff03fe0117", "ff051703010302", 1),
        (What::GameMode, "ff03fe0109", "ff03090102", 2),
        (What::TwoDevices, "ff03fe0124", "ff03240101", 1),
        (What::WindNoise, "ff03fe012a", "ff032a0101", 1),
    ] {
        let q = super::question(n70.protocol, what).unwrap();
        assert_eq!(ask(n70, &q, 9).unwrap(), hex(question));
        assert_eq!(says(n70, answer), [Heard::Setting(what, value)], "{what:?}");
    }
    let noise = |choice, last: Option<&[u8]>| set(n70, What::Noise, choice, last);
    assert_eq!(noise(Choice::Adaptive, None), hex("ff051703010500"));
    assert_eq!(noise(Choice::Wind, None), hex("ff051703010400"));
    assert_eq!(noise(Choice::NoiseCancelling, None), hex("ff051703010102"));
    // The scene and strength that the earbuds told stay.
    assert_eq!(
        noise(Choice::NoiseCancelling, Some(&[1, 3, 2])),
        hex("ff051703010302")
    );
    let two = set(n70, What::TwoDevices, Choice::Off, None);
    assert_eq!(two, hex("ff03240102"));
    // One gesture alone: writing the whole table did nothing on a real T18.
    let hold = set(
        n70,
        key(Side::Right, Press::Hold),
        Choice::NoiseControl,
        None,
    );
    assert_eq!(hold, hex("0d020a0b"));
}

// observed by others: Samakz777/qcy-pc 90c67ed, qcypc/protocol.py L84-L115 and docs/PROCESSO-QCY-PC.md section 7: a real HT05
// (firmware 5.0.3) took each of these values and told it back. `ff030c0163` is also in PairFree 67877f47 data/qcy/test_vectors.json.
#[test]
fn a_qcy_ht05_has_one_byte_for_noise_control() {
    let ht05 = model("QCY TWS HT05");
    assert_eq!(ht05.protocol, Protocol::QcyItemsOld);
    let q = super::question(ht05.protocol, What::Noise).unwrap();
    assert_eq!(ask(ht05, &q, 0).unwrap(), hex("ff03fe010c"));
    let noise = |choice, last: Option<&[u8]>| set(ht05, What::Noise, choice, last);
    for (byte, choice) in [
        (0x02, Choice::Off),
        (0x41, Choice::NoiseCancelling),
        (0x63, Choice::NoiseCancelling),
        (0xA4, Choice::Transparency),
    ] {
        let [Heard::Setting(What::Noise, told)] = says(ht05, &format!("ff030c01{byte:02x}"))[..]
        else {
            panic!("{byte:02x}");
        };
        assert_eq!(ht05.offer(What::Noise).unwrap().choice(told), choice);
        // Back to what it was, with its strength.
        assert_eq!(
            noise(choice, Some(&[byte])),
            hex(&format!("ff030c01{byte:02x}"))
        );
    }
    assert_eq!(noise(Choice::NoiseCancelling, None), hex("ff030c0163"));
    assert_eq!(
        noise(Choice::Transparency, Some(&[0x63])),
        hex("ff030c01a4")
    );
    // The panel of this model does not list wind, and the byte is not known here.
    for unknown in ["71", "77", "00"] {
        let [Heard::Setting(What::Noise, told)] = says(ht05, &format!("ff030c01{unknown}"))[..]
        else {
            panic!("{unknown}");
        };
        let choice = ht05.offer(What::Noise).unwrap().choice(told);
        assert_eq!(choice, Choice::Unknown(told), "{unknown}");
    }
    // Each mode's strength is kept for itself.
    let frame = |byte| Frame {
        command: 0xFE0C,
        payload: vec![byte],
    };
    let replaces = |new, old| super::replaces(ht05.protocol, &frame(new), &frame(old));
    assert!(replaces(0x41, 0x63) && replaces(0xA0, 0xA6));
    assert!(!replaces(0x02, 0x63) && !replaces(0xA4, 0x41));
}

// QCY's items mean the same however they travel, so what is never sent is the same.
#[test]
fn what_is_never_sent_to_qcy_holds_for_every_chip() {
    use super::guard::NEVER_SENT;
    for name in ["QCY MeloBuds N70", "QCY TWS HT05"] {
        let m = model(name);
        for never in NEVER_SENT.iter().filter(|n| n.protocol == Protocol::QcyNew) {
            let q = Ask::read(never.command);
            assert_eq!(ask(m, &q, 0), Err(Refused::NotOnModel), "{never:?}");
            let sent = commands::COMMANDS
                .iter()
                .filter(|c| c.protocol == m.protocol);
            assert!(sent.clone().all(|c| c.write != never.command), "{never:?}");
        }
        // Nothing but the gestures is written to a characteristic of its own.
        for own in [0x0007, 0x0008, 0x000B] {
            assert_eq!(super::frame::assemble(m.protocol, own, &[1], 0), None);
        }
    }
}

#[test]
fn a_qcy_name_that_two_kinds_of_chip_share_is_the_one_or_none() {
    let mut names = std::collections::HashSet::new();
    for m in models::all().filter(|m| m.maker == models::Maker::Qcy) {
        for name in m.names {
            assert!(names.insert(name.to_ascii_lowercase()), "{name}");
        }
    }
    assert_eq!(model_by_name("QCY Crossky Link2"), None);
    let Reach::LowEnergy(le) = reach(Protocol::QcyItems) else {
        panic!("not on low energy");
    };
    assert_eq!(le.asides.len(), 3);
}

// rule D7
#[test]
fn a_recording_of_qcy_items_keeps_the_numbers_and_masks_the_rest() {
    let known = hex("0803 5f5f00 0706 020006020006 ff03fe0117 ff05 1703010500 0d02 0a0b");
    let out = EarbudsScrubber::new(Protocol::QcyItems).push(&known);
    assert_eq!((out.bytes, out.masked, out.unmasked), (known, 0, 0));
    // the name of the earbuds, and the paired phones
    for private in ["ff06 1804 4a6f6861", "ff08 4d06 010201aabbcc"] {
        let raw = hex(private);
        let out = EarbudsScrubber::new(Protocol::QcyItems).push(&raw);
        assert_eq!((out.bytes.len(), out.masked), (raw.len(), 1), "{private}");
        assert!(out.bytes[4..].iter().all(|b| *b == 0), "{private}");
    }
}
