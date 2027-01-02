//! The personal data of a state besides the serial number: the hearing test (`HearID`) with its
//! time, the gender and the age. The positions are written out here from the state parsers of
//! `OpenSCQ30` (`<code>/packets/`, b9d2bab), not taken from the rows.

use super::*;
use crate::soundcore::eq::{EqBlock, EqChange, apply, encode_set};
use crate::soundcore::messages::{Message, State, decode};
use crate::soundcore::models::{SoundcoreModel, SoundcoreModelId, model_of_vendor_uuid};

/// A value that no capture has at the personal positions.
const PLANTED: u8 = 0x5A;

struct Personal {
    model: SoundcoreModelId,
    capture: &'static str,
    /// Offset and length.
    at: &'static [(usize, usize)],
}

const PERSONAL: &[Personal] = &[
    // derived-upstream: soundcoreConfig.js decodeEqualizer :235-252, c7d169b: the curves, their time and the
    // custom curves of the block at 37. The HearID switch, type and genre are readings, so they stay. Byte 59, before the
    // switch, is the age on every sibling (a3953/packets/state_update.rs and the others); OpenSCQ30 calls it unknown here.
    Personal {
        model: SoundcoreModelId::Liberty4Nc,
        capture: include_str!("../../captures/liberty_4_nc_08.61.txt"),
        at: &[(59, 1), (61, 24), (86, 20)],
    },
    Personal {
        model: SoundcoreModelId::SpaceA40,
        capture: include_str!("../../captures/a3936_05.33.txt"),
        at: &[(54, 1), (56, 24), (81, 20)],
    },
    // the last bytes look like a time (the header of the capture)
    Personal {
        model: SoundcoreModelId::Liberty3Pro,
        capture: include_str!("../../captures/a3952_04.96.txt"),
        at: &[(54, 1), (56, 24), (81, 20), (147, 6)],
    },
    // 127 to 132 is the time and the result of the noise cancelling test, 142 and 147 to 151 are the
    // HearID volume and the health fields (a3953/packets/state_update.rs:126, :134, :139)
    Personal {
        model: SoundcoreModelId::Liberty4,
        capture: include_str!("../../captures/a3953_03.23.txt"),
        at: &[(54, 1), (56, 24), (81, 20), (127, 6), (142, 1), (147, 5)],
    },
    // 38 to 43 are the serial number of the case (SoundcoreNext .scratch/a3954-settings/issues/01-core-a3954.md:57, c1bf3e6)
    Personal {
        model: SoundcoreModelId::Liberty4Pro,
        capture: include_str!("../../captures/a3954_04.29.txt"),
        at: &[(38, 6), (66, 1), (68, 24), (93, 20)],
    },
    Personal {
        model: SoundcoreModelId::P40i,
        capture: include_str!("../../captures/a3955_01.61.txt"),
        at: &[(60, 1), (62, 24), (87, 20)],
    },
    Personal {
        model: SoundcoreModelId::P40i,
        capture: include_str!("../../captures/a3955_01.72_one_earbud.txt"),
        at: &[(60, 1), (62, 24), (87, 20)],
    },
    Personal {
        model: SoundcoreModelId::Liberty5,
        capture: include_str!("../../captures/a3957_03.90.txt"),
        at: &[(60, 1), (62, 24), (87, 20)],
    },
    Personal {
        model: SoundcoreModelId::SportX20,
        capture: include_str!("../../captures/a3968_01.65.txt"),
        at: &[(60, 1), (62, 24), (87, 20)],
    },
    Personal {
        model: SoundcoreModelId::Liberty2Pro,
        capture: include_str!("../../captures/a3909_01.28.txt"),
        at: &[(8, 23)],
    },
    // meaning not known; they change between reads
    Personal {
        model: SoundcoreModelId::AeroClip,
        capture: include_str!("../../captures/a3388_01.49.txt"),
        at: &[(30, 5)],
    },
    // no source says where this state has a hearing test, so nothing unread is kept
    Personal {
        model: SoundcoreModelId::P30i,
        capture: include_str!("../../captures/a3959_01.64.txt"),
        at: &[(44, 11), (71, 1), (79, 12)],
    },
    Personal {
        model: SoundcoreModelId::LifeQ30,
        capture: include_str!("../../captures/a3028_04.33.txt"),
        at: &[(12, 2), (15, 20)],
    },
    Personal {
        model: SoundcoreModelId::LifeQ30,
        capture: include_str!("../../captures/a3028_03.50.txt"),
        at: &[(12, 2), (15, 20)],
    },
    Personal {
        model: SoundcoreModelId::LifeQ30,
        capture: include_str!("../../captures/a3028_05.19.txt"),
        at: &[(12, 2), (15, 20)],
    },
    Personal {
        model: SoundcoreModelId::LifeQ30,
        capture: include_str!("../../captures/a3028_05.24.txt"),
        at: &[(12, 2), (15, 20)],
    },
    // the Life Q30's places (OpenSCQ30 a3028/packets/state_update_packet.rs:56-67, which it uses for this model too)
    Personal {
        model: SoundcoreModelId::LifeTune,
        capture: include_str!("../../captures/a3029_03.50.txt"),
        at: &[(12, 2), (15, 20)],
    },
    // no source says what the last bytes hold, so nothing unread is kept
    Personal {
        model: SoundcoreModelId::Q20i,
        capture: include_str!("../../captures/a3004_05.08.txt"),
        at: &[(41, 20)],
    },
    Personal {
        model: SoundcoreModelId::SpaceOnePro,
        capture: include_str!("../../captures/a3062_03.37.txt"),
        at: &[(36, 1), (38, 14), (53, 10)],
    },
    // 98 to 102 are ff in both states, like an age that is not set; no source says what they hold
    Personal {
        model: SoundcoreModelId::Space2,
        capture: include_str!("../../captures/d1402_02.59.txt"),
        at: &[(36, 1), (38, 14), (53, 10), (98, 5)],
    },
    Personal {
        model: SoundcoreModelId::Space2,
        capture: include_str!("../../captures/d1402_01.59.txt"),
        at: &[(36, 1), (38, 14), (53, 10), (98, 5)],
    },
    // no source says what the unread bytes of these are, so none is kept; the Sleep A30 has its alarms there
    Personal {
        model: SoundcoreModelId::LifeP2Mini,
        capture: include_str!("../../captures/a3944_02.27.txt"),
        at: &[(44, 10), (68, 3), (73, 15)],
    },
    Personal {
        model: SoundcoreModelId::A20i,
        capture: include_str!("../../captures/a3948_24.56.txt"),
        at: &[(44, 11), (67, 5), (73, 15)],
    },
    Personal {
        model: SoundcoreModelId::P20i,
        capture: include_str!("../../captures/a3949_08.30.txt"),
        at: &[(44, 11), (67, 4), (73, 15)],
    },
    Personal {
        model: SoundcoreModelId::V20i,
        capture: include_str!("../../captures/a3876_03.15.txt"),
        at: &[(30, 28), (67, 7), (82, 12)],
    },
    Personal {
        model: SoundcoreModelId::C50i,
        capture: include_str!("../../captures/d1101_01.28.txt"),
        at: &[(42, 1), (58, 11)],
    },
    Personal {
        model: SoundcoreModelId::SleepA30,
        capture: include_str!("../../captures/d1301_01.88.txt"),
        at: &[(30, 16), (50, 100)],
    },
    Personal {
        model: SoundcoreModelId::Q11i,
        capture: include_str!("../../captures/a3005_01.21.txt"),
        at: &[(35, 6), (48, 7)],
    },
    // the age, and HearID with its time (OpenSCQ30 d1202, a3035, a3040 and a3933, the state parser in each)
    Personal {
        model: SoundcoreModelId::P31i,
        capture: include_str!("../../captures/d1202_01.83.txt"),
        at: &[(60, 1), (62, 24), (87, 20)],
    },
    Personal {
        model: SoundcoreModelId::R60iNc,
        capture: include_str!("../../captures/d1202c_04.89.txt"),
        at: &[(60, 1), (62, 24), (87, 20)],
    },
    Personal {
        model: SoundcoreModelId::SpaceOne,
        capture: include_str!("../../captures/a3035_06.90.txt"),
        at: &[(35, 2), (38, 14), (53, 10)],
    },
    Personal {
        model: SoundcoreModelId::SpaceQ45,
        capture: include_str!("../../captures/a3040_06.34.txt"),
        at: &[(72, 5), (78, 24), (103, 30)],
    },
    Personal {
        model: SoundcoreModelId::LifeP3,
        capture: include_str!("../../captures/a3939_12.14.txt"),
        at: &[(54, 1), (56, 24), (81, 20)],
    },
];

// Fictional states independently laid out from the OpenSCQ30 packet parsers (b9d2bab).
// These are not captures. Each range is personal or unread; an empty range means that
// the parser has no personal field besides the serial number.
struct Synthetic {
    model: SoundcoreModelId,
    len: usize,
    serial: Option<(usize, &'static [u8; 4])>,
    at: &'static [(usize, usize)],
}

const SYNTHETIC: &[Synthetic] = &[
    // A3027: gender and age, then the two eight-band HearID curves and time.
    Synthetic {
        model: SoundcoreModelId::LifeQ35,
        len: 61,
        serial: Some((44, b"3027")),
        at: &[(12, 2), (15, 20)],
    },
    Synthetic {
        model: SoundcoreModelId::LifeTunePro,
        len: 61,
        serial: Some((44, b"3030")),
        at: &[(12, 2), (15, 20)],
    },
    // A3033 and A3945 have no personal fields apart from the serial.
    Synthetic {
        model: SoundcoreModelId::Life2Neo,
        len: 34,
        serial: Some((17, b"3033")),
        at: &[],
    },
    Synthetic {
        model: SoundcoreModelId::LifeNote3s,
        len: 72,
        serial: Some((16, b"3945")),
        at: &[],
    },
    // A3933: age, two ten-band curves, their time, and custom curves.
    Synthetic {
        model: SoundcoreModelId::LifeNote3,
        len: 132,
        serial: Some((16, b"3933")),
        at: &[(54, 1), (56, 24), (81, 20)],
    },
    // A3926: gender, age and the complete basic HearID including timestamp.
    Synthetic {
        model: SoundcoreModelId::LifeDot2s,
        len: 59,
        serial: None,
        at: &[(24, 2), (27, 20)],
    },
    // A3930: gender, age and custom HearID. Unmapped bytes are all private by default.
    Synthetic {
        model: SoundcoreModelId::Liberty2ProPlus,
        len: 82,
        serial: None,
        at: &[(24, 2), (27, 20), (49, 16)],
    },
    // A3951: gender, age, basic HearID and custom HearID curves.
    Synthetic {
        model: SoundcoreModelId::LibertyAir2Pro,
        len: 84,
        serial: None,
        at: &[(24, 2), (27, 20), (49, 16)],
    },
    // A3931 has no HearID; byte 40 is an unread side-tone value and must be removed.
    Synthetic {
        model: SoundcoreModelId::LifeDot2Nc,
        len: 44,
        serial: None,
        at: &[(40, 1)],
    },
    Synthetic {
        model: SoundcoreModelId::LifeA2Nc,
        len: 44,
        serial: None,
        at: &[(40, 1)],
    },
];

#[test]
fn synthetic_older_states_mask_private_fields_and_keep_known_readings() {
    for p in SYNTHETIC {
        let model = model_of(p.model);
        let mut body = vec![0; p.len];
        if let Some((offset, code)) = p.serial {
            body[offset..offset + 4].copy_from_slice(code);
            body[offset + 4..offset + 16].fill(PLANTED);
        }
        for &(offset, len) in p.at {
            body[offset..offset + len].fill(PLANTED);
        }
        let frame = Frame {
            command: 0x0101,
            body,
        };
        let got = scrubbed(
            SoundcoreScrubber::for_model(rules(), model),
            Direction::DeviceToHost,
            &frame,
        );
        for &(offset, len) in p.at {
            for (at, byte) in got.iter().enumerate().skip(offset).take(len) {
                assert_ne!(*byte, PLANTED, "{} byte {at}", model.name);
            }
        }
        if let Some((offset, _)) = p.serial {
            assert!(
                got[offset + 4..offset + 16].iter().all(|b| *b != PLANTED),
                "{} serial",
                model.name
            );
        }
        assert_eq!(
            readings(&got, model),
            readings(&frame.body, model),
            "{}",
            model.name
        );
        // Without a model, collisions between equal-length layouts may mask extra bytes,
        // but personal bytes must still never survive.
        let unknown = scrubbed(scrubber(), Direction::DeviceToHost, &frame);
        for &(offset, len) in p.at {
            assert!(
                unknown[offset..offset + len].iter().all(|b| *b != PLANTED),
                "{}",
                model.name
            );
        }
    }
}

fn model_of(id: SoundcoreModelId) -> &'static SoundcoreModel {
    SOUNDCORE_MODELS.iter().find(|m| m.id == id).unwrap()
}

fn capture_body(capture: &str) -> Vec<u8> {
    hex(capture
        .lines()
        .find_map(|l| l.strip_prefix("< 0101 "))
        .unwrap())
}

fn state(body: &[u8], model: &SoundcoreModel) -> State {
    let frame = Frame {
        command: 0x0101,
        body: body.to_vec(),
    };
    let Message::State(state) = decode(&frame, model).unwrap() else {
        panic!("{}: not a state", model.name);
    };
    *state
}

/// What a state shows: the equalizer as its reading, not the block with the curves.
fn readings(body: &[u8], model: &SoundcoreModel) -> (Option<String>, State) {
    let mut state = state(body, model);
    let equalizer = state.equalizer.take().map(|e| format!("{:?}", e.state()));
    (equalizer, state)
}

fn scrubbed(mut scrubber: SoundcoreScrubber, dir: Direction, frame: &Frame) -> Vec<u8> {
    let out = scrubber.push(&assemble(dir, frame).unwrap());
    assert_eq!(out.unmasked, 0);
    decode_frame(dir, &out.bytes).unwrap().body
}

fn planted(p: &Personal) -> Vec<u8> {
    let mut body = capture_body(p.capture);
    for &(offset, len) in p.at {
        body[offset..][..len].fill(PLANTED);
    }
    body
}

// our rule D7: the positions above are gone from a recording, and it replays to the same readings.
#[test]
fn personal_data_is_masked_and_the_readings_stay() {
    for p in PERSONAL {
        let model = model_of(p.model);
        let frame = Frame {
            command: 0x0101,
            body: planted(p),
        };
        for s in [scrubber(), SoundcoreScrubber::for_model(rules(), model)] {
            let got = scrubbed(s, Direction::DeviceToHost, &frame);
            for (offset, len) in p.at {
                for at in (*offset..).take(*len) {
                    assert_ne!(got.get(at), Some(&PLANTED), "{} byte {at}", model.name);
                }
            }
            assert_eq!(
                readings(&got, model),
                readings(&frame.body, model),
                "{}",
                model.name
            );
        }
    }
}

// Every row with a layout has either a capture or an independently specified synthetic privacy case.
// The Liberty 5 Pro is sent nothing, and its row is the Liberty 4 NC's. The R50i VI's layout is the P20i's, checked here.
// The A30i, Life Note C and Life Q20+ have the layouts of the P30i, Life P2 Mini and Life Q30 (`models/app_rows_tests.rs`).
#[test]
fn every_row_with_a_layout_is_checked() {
    for model in &SOUNDCORE_MODELS {
        assert!(
            model.layout.body_len == 0
                || model.id == SoundcoreModelId::Liberty5Pro
                || model.id == SoundcoreModelId::R50iVi
                || matches!(
                    model.id,
                    SoundcoreModelId::A30i
                        | SoundcoreModelId::LifeNoteC
                        | SoundcoreModelId::LifeQ20Plus
                )
                || PERSONAL.iter().any(|p| p.model == model.id)
                || SYNTHETIC.iter().any(|p| p.model == model.id),
            "{}",
            model.name
        );
    }
}

// our rule D7: a row that masks a byte it reads would leave it unmasked, as a reading comes first. The
// test above checks two models of one length (143 and 153 bytes) without the model too.
#[test]
fn no_row_masks_what_it_reads() {
    for model in &SOUNDCORE_MODELS {
        for at in 0..model.layout.body_len {
            assert!(
                !model.reads(at) || model.blank(at).is_none(),
                "{} byte {at}",
                model.name
            );
        }
    }
}

// With the model known, only its own layout counts: the P40i's state is as long as the Liberty 3 Pro's, whose age
// and HearID start at 54, and a state of that length is not one the Sport X20 sends.
#[test]
fn a_known_model_is_masked_by_its_own_row() {
    let p40i = model_of(SoundcoreModelId::P40i);
    let frame = Frame {
        command: 0x0101,
        body: planted(PERSONAL.iter().find(|p| p.model == p40i.id).unwrap()),
    };
    let own = SoundcoreScrubber::for_model(rules(), p40i);
    let got = scrubbed(own, Direction::DeviceToHost, &frame);
    assert_eq!(got.get(54..60), frame.body.get(54..60));
    let x20 = SoundcoreScrubber::for_model(rules(), model_of(SoundcoreModelId::SportX20));
    let got = scrubbed(x20, Direction::DeviceToHost, &frame);
    assert_eq!(got, vec![0; frame.body.len()]);
}

// our rule D7: with no known model, the serial number says whose state it is. When it names none, what is personal in one
// model is masked although another model of the same length has a reading there: the Liberty 3 Pro has its touch controls
// at 104, where the P40i still has HearID.
#[test]
fn an_unknown_model_keeps_no_hearing_test() {
    let p = PERSONAL
        .iter()
        .find(|p| p.model == SoundcoreModelId::P40i)
        .unwrap();
    let mut frame = Frame {
        command: 0x0101,
        body: planted(p),
    };
    for serial in [*b"3955", *b"3952", *b"0000"] {
        frame.body[16..20].copy_from_slice(&serial);
        let got = scrubbed(scrubber(), Direction::DeviceToHost, &frame);
        let kept = (60..109).filter(|at| got.get(*at) == Some(&PLANTED));
        // a serial number that says Liberty 3 Pro is believed: its touch controls and its HearID switch, type and genre
        let expected = if serial == *b"3952" { 7 } else { 0 };
        assert_eq!(kept.count(), expected, "{serial:?}");
    }
}

// The offsets of a Liberty 4 state hold only for one value of byte 103, so with another one nothing is
// known to be safe.
#[test]
fn a_state_arranged_otherwise_is_zeroed() {
    let p = PERSONAL
        .iter()
        .find(|p| p.model == SoundcoreModelId::Liberty4)
        .unwrap();
    let mut body = planted(p);
    body[103] = 20;
    let frame = Frame {
        command: 0x0101,
        body,
    };
    for s in [
        scrubber(),
        SoundcoreScrubber::for_model(rules(), model_of(p.model)),
    ] {
        let got = scrubbed(s, Direction::DeviceToHost, &frame);
        assert_eq!(got, vec![0; frame.body.len()]);
    }
}

/// The Liberty 4 NC's equalizer block with a hearing test in it.
fn tested_block() -> (Vec<u8>, EqBlock) {
    let body = planted(&PERSONAL[0]);
    let block = EqBlock::decode(&body[37..108]).unwrap();
    (body, block)
}

// derived-upstream: soundcoreConfig.js encodeEqualizer :334-365, c7d169b: the write carries the curves back.
// our rule D7: a recorded write is masked as the state is, so a replay that builds it from the masked
// state builds the recorded bytes.
#[test]
fn a_recorded_equalizer_write_is_masked_like_the_state() {
    let (body, block) = tested_block();
    let change = EqChange::Custom([1, 2, 3, 0, 0, -1, -2, -4]);
    let write = |block: &EqBlock| Frame {
        command: 0x0387,
        body: encode_set(&apply(block, change).unwrap()),
    };
    let sent = write(&block);
    assert!(contains(&sent.body, &[PLANTED; 20]));
    let recorded = scrubbed(scrubber(), Direction::HostToDevice, &sent);
    assert!(!recorded.contains(&PLANTED));
    let frame = Frame {
        command: 0x0101,
        body,
    };
    let masked = scrubbed(scrubber(), Direction::DeviceToHost, &frame);
    let from_masked = EqBlock::decode(&masked[37..108]).unwrap();
    assert_eq!(write(&from_masked).body, recorded);
}

// Another app can write the equalizer with HearID on. The last 20 bytes are then made from the hearing
// test, so they are masked too. A write of another model has another length, and nothing of it is kept.
#[test]
fn a_recorded_hearing_test_write_is_masked() {
    let (_, mut block) = tested_block();
    block.hear_enabled = true;
    let mut body = encode_set(&block);
    // the gender, which another app can write; this app writes 0
    body[24] = PLANTED;
    assert_eq!(body[25], PLANTED);
    let derived = body[72..92].to_vec();
    let frame = Frame {
        command: 0x0387,
        body: body.clone(),
    };
    let got = scrubbed(scrubber(), Direction::HostToDevice, &frame);
    assert!(!got.contains(&PLANTED));
    assert_ne!(got[72..92], derived);
    assert_eq!(got[..24], body[..24]);
    assert_eq!(got[24..27], [0, 0xff, body[26]]);
    let other = Frame {
        command: 0x0387,
        body: vec![PLANTED; 53],
    };
    let got = scrubbed(scrubber(), Direction::HostToDevice, &other);
    assert_eq!(got, vec![0; 53]);
}

// observed, second hand: captures/a3936_06.43.txt, a Space A40 without a hearing test. The write is built only on those bytes, so they stay in
// the state and in the write. With a hearing test in it (our rule D7) the state is masked as before and nothing of the write is kept.
#[test]
fn a_space_a40_without_a_hearing_test_replays_its_equalizer_write() {
    let capture = include_str!("../../captures/a3936_06.43.txt");
    let model = model_of(SoundcoreModelId::SpaceA40);
    let state = Frame {
        command: 0x0101,
        body: capture_body(capture),
    };
    let write = |start: &str| {
        let line = capture.lines().find_map(|l| l.strip_prefix(start));
        Frame {
            command: 0x0387,
            body: hex(line.unwrap()),
        }
    };
    let sent = write("> 0387 ");
    for s in [scrubber(), SoundcoreScrubber::for_model(rules(), model)] {
        let got = scrubbed(s.clone(), Direction::DeviceToHost, &state);
        assert_eq!(got[54..103], state.body[54..103]);
        assert_eq!(
            scrubbed(s.clone(), Direction::HostToDevice, &sent),
            sent.body
        );
        // a curve of a hearing test
        let mut tested = state.clone();
        tested.body[56..76].fill(PLANTED);
        let got = scrubbed(s.clone(), Direction::DeviceToHost, &tested);
        assert!(!got.contains(&PLANTED));
        // the gender, the age, a curve, the time and a custom curve
        for at in [24, 25, 30, 48, 60] {
            let mut tested = sent.clone();
            tested.body[at] = PLANTED;
            let got = scrubbed(s.clone(), Direction::HostToDevice, &tested);
            assert_eq!(got, vec![0; 92], "{at}");
        }
    }
}

// our rule: a recording is masked by the row its vendor service names, so each row's UUID must lead back to it. No source names
// the service of the R50i VI (`the_scheme_alone_does_not_recognise_the_r50i_vi`).
#[test]
fn every_vendor_service_leads_to_its_own_row() {
    for model in SOUNDCORE_MODELS {
        let found = model_of_vendor_uuid(&model.vendor_uuid()).map(|m| m.id);
        // No source names a service for these.
        let unnamed = [
            SoundcoreModelId::R50iVi,
            SoundcoreModelId::A30i,
            SoundcoreModelId::LifeNoteC,
            SoundcoreModelId::LifeQ20Plus,
        ];
        let named = (!unnamed.contains(&model.id)).then_some(model.id);
        assert_eq!(found, named, "{}", model.name);
    }
}

// our rule D7: of a state of a length nobody has published, from earbuds whose state holds no hearing data, the bytes of the
// published layout are kept for a report and the rest are zeroed, with every run of letters and digits that could be a serial number masked. derived: the A3949 recording with bytes added.
#[test]
fn an_unknown_length_of_the_r50i_state_is_kept_with_no_serial() {
    use crate::soundcore::frame::{Direction, Frame, encode};
    let line = include_str!("../../captures/a3949_19.43.txt")
        .lines()
        .find_map(|l| l.strip_prefix("< 0101 "))
        .unwrap();
    let mut body: Vec<u8> = line
        .split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect();
    body[16..32].copy_from_slice(b"3969ABCDEF012345");
    body.extend_from_slice(b"\x003969FEDCBA987654\x01");
    let frame = Frame {
        command: 0x0101,
        body: body.clone(),
    };
    let bytes = encode(Direction::DeviceToHost, &frame).unwrap();
    let rules = ScrubRules {
        address: [2, 0, 0, 0, 0, 7],
        names: Vec::new(),
    };
    let model = SOUNDCORE_MODELS
        .iter()
        .find(|m| m.id == SoundcoreModelId::R50iVi)
        .unwrap();
    // for the model alone it is still zeroed
    let zeroed = SoundcoreScrubber::for_model(rules.clone(), model)
        .push(&bytes)
        .bytes;
    assert!(zeroed[9..zeroed.len() - 1].iter().all(|b| *b == 0));
    let kept = SoundcoreScrubber::keeping_unknown_state(rules, model)
        .push(&bytes)
        .bytes;
    let kept = &kept[9..kept.len() - 1];
    assert_eq!(kept.len(), body.len());
    assert_eq!(&kept[..16], &body[..16]);
    assert_eq!(&kept[16..32], b"3969************");
    assert_eq!(&kept[32..88], &body[32..88]);
    // past the published layout a new firmware may hold anything
    assert!(body.len() > 88);
    assert!(kept[88..].iter().all(|b| *b == 0));
}
