//! Tests against captures of real devices (`captures/*.txt`, which say where they come from and
//! what was left out): our encoder must build the writes the devices accepted, and our decoder
//! must read what they sent.

use super::frame::{Decoder, Frame, Operator};
use super::guard::read_off;
use super::messages::{
    AnrMode, BudId, Language, Message, Request, Sidetone, decode, encode_request, function as f,
};
use super::models::{BoseModelId, model_by_id};

const QC35: &str = include_str!("captures/qc35_3.0.3.txt");
const QC35_II: &str = include_str!("captures/qc35_ii_4.8.1.txt");
const QC_ULTRA_EARBUDS: &str = include_str!("captures/qc_ultra_earbuds_4.9.32.txt");
const QC_HEADPHONES: &str = include_str!("captures/qc_headphones_1.0.6.txt");

/// One captured frame: whether the host sent it, its bytes and what they decode to.
struct Captured {
    sent: bool,
    bytes: Vec<u8>,
    frame: Frame,
}

fn frames(capture: &str) -> Vec<Captured> {
    capture
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| {
            let mut parts = line.split_whitespace().skip(1);
            let sent = parts.next().unwrap() == ">";
            let bytes: Vec<u8> = parts.map(|b| u8::from_str_radix(b, 16).unwrap()).collect();
            let frame = Decoder::new().push(&bytes).pop().unwrap();
            Captured { sent, bytes, frame }
        })
        .collect()
}

/// What the device reported for `function`, decoded, in order.
fn reports(capture: &str, id: BoseModelId, function: u16) -> Vec<Message> {
    frames(capture)
        .iter()
        .filter(|c| !c.sent && c.frame.function == function)
        .map(|c| decode(&c.frame, model_by_id(id)).unwrap())
        .collect()
}

// observed: QuietComfort 35 II, firmware 4.8.1, Linux, 2026-07-28 and 2026-08-01.
#[test]
fn our_writes_are_the_ones_the_qc35_ii_accepted() {
    let model = model_by_id(BoseModelId::Qc35Ii);
    let captured: Vec<Vec<u8>> = frames(QC35_II)
        .into_iter()
        .filter(|c| c.sent && c.frame.operator == Operator::SetGet)
        .map(|c| c.bytes)
        .collect();
    let prompts = |enabled, language| Request::SetVoicePrompts {
        enabled,
        language,
        battery_announce: None,
    };
    let ours = [
        Request::SetAnr(AnrMode::Off),
        Request::SetAnr(AnrMode::Low),
        Request::SetAnr(AnrMode::High),
        Request::SetSidetone(Sidetone::Medium),
        Request::SetSidetone(Sidetone::Low),
        Request::SetSidetone(Sidetone::Off),
        Request::SetAutoPowerOff(60),
        Request::SetAutoPowerOff(40),
        Request::SetAutoPowerOff(20),
        Request::SetAutoPowerOff(5),
        Request::SetAutoPowerOff(0),
        Request::SetAutoPowerOff(180),
        prompts(false, Language::Swedish),
        prompts(true, Language::Swedish),
        prompts(true, Language::EnglishUs),
        prompts(true, Language::Japanese),
    ];
    for request in ours {
        let bytes = encode_request(&request, model).unwrap();
        assert!(captured.contains(&bytes), "{request:?}: {bytes:02x?}");
    }
}

// observed: as above. The device answers each noise control write with the value it now holds, and
// then repeats that answer; it refuses code 2 with an error.
#[test]
fn the_qc35_ii_answers_noise_control_writes_twice() {
    let anr = reports(QC35_II, BoseModelId::Qc35Ii, f::ANR);
    let mode = Message::Anr;
    assert_eq!(
        anr[1..8],
        [
            mode(AnrMode::Off),
            mode(AnrMode::Off),
            mode(AnrMode::Low),
            mode(AnrMode::Low),
            mode(AnrMode::High),
            mode(AnrMode::High),
            Message::DeviceError {
                function: f::ANR,
                code: Some(6)
            }
        ]
    );
}

// observed: as above. The list of languages a reply carries is exactly the set it accepts.
#[test]
fn the_qc35_ii_accepts_exactly_the_languages_it_lists() {
    let all = frames(QC35_II);
    let mut checked = 0;
    for pair in all.windows(2) {
        let [write, reply] = pair else { continue };
        if !(write.sent && write.frame.function == f::VOICE_PROMPTS) {
            continue;
        }
        let (Some(asked), Ok(Message::VoicePrompts(got))) = (
            write.frame.payload.first(),
            decode(&reply.frame, model_by_id(BoseModelId::Qc35Ii)),
        ) else {
            continue;
        };
        let listed = got.supported >> (asked & 0x1F) & 1 == 1;
        assert_eq!(got.language.code() == asked & 0x1F, listed, "{asked:#04x}");
        checked += 1;
    }
    assert!(checked > 20, "{checked}");
}

// observed: QuietComfort 35, firmware 3.0.3, and QuietComfort 35 II, firmware 4.8.1, Linux,
// 2026-08-04 and 2026-08-01: both refuse the charging request, so it is turned off for them.
#[test]
fn the_qc35_family_refuses_the_charging_request() {
    for (capture, id) in [(QC35, BoseModelId::Qc35), (QC35_II, BoseModelId::Qc35Ii)] {
        for reply in reports(capture, id, f::CHARGING) {
            assert!(matches!(reply, Message::DeviceError { code: Some(4), .. }));
        }
        assert!(read_off(model_by_id(id), f::CHARGING).is_some());
    }
}

// observed: QuietComfort Ultra Earbuds, firmware 4.9.32, Linux, 2026-08-10: each earbud, and a
// third record whose id (4) no source settles, so it names no part here.
#[test]
fn the_ultra_earbuds_report_each_earbud_and_no_case() {
    let Some(Message::Battery(records)) =
        reports(QC_ULTRA_EARBUDS, BoseModelId::QcUltraEarbuds, f::BATTERY).pop()
    else {
        panic!("no battery report");
    };
    let got: Vec<_> = records.iter().map(|r| (r.bud, r.level)).collect();
    assert_eq!(
        got,
        [
            (BudId::Right, 100),
            (BudId::Left, 100),
            (BudId::Unknown(4), 100)
        ]
    );
    let eq = reports(QC_ULTRA_EARBUDS, BoseModelId::QcUltraEarbuds, f::EQ);
    let [Message::Eq(bands)] = eq.as_slice() else {
        panic!("{eq:?}");
    };
    assert!(bands.len() == 3 && bands.iter().all(|b| (b.min, b.max, b.gain) == (-10, 10, 0)));
}

// observed: QuietComfort Headphones (4075), firmware 1.0.6, Linux, 2026-11-23. Not a model this app
// lists; it is the only capture of a mode switch. The same START from us, answered by PROCESSING
// (not a report) and then RESULT with the new mode.
#[test]
fn a_mode_switch_is_answered_by_processing_and_then_the_result() {
    let model = model_by_id(BoseModelId::QcUltraEarbuds);
    let all = frames(QC_HEADPHONES);
    let start = all
        .iter()
        .position(|c| c.sent && c.frame.operator == Operator::Start)
        .unwrap();
    let ours = encode_request(&Request::SelectAudioMode(1), model).unwrap();
    assert_eq!(all[start].bytes, ours);
    let [processing, result] = &all[start + 1..] else {
        panic!("two frames answer it");
    };
    assert_eq!(processing.frame.operator, Operator::Processing);
    assert!(matches!(
        decode(&processing.frame, model),
        Ok(Message::Ignored { .. })
    ));
    assert_eq!(decode(&result.frame, model), Ok(Message::AudioMode(1)));
}

// derived-doc: the vendor's app reads an auto power off reply of three or more bytes as a two-byte
// time (earshot bmap-from-bose-app-13.3.4.md, 2da98aa, read 2026-12-05). The captured ones are one
// byte; a longer one is refused, never read as its first byte.
#[test]
fn a_longer_auto_power_off_reply_is_not_read_as_minutes() {
    let mut frame = Frame {
        function: f::AUTO_POWER_OFF,
        operator: Operator::Status,
        flags: 0,
        payload: vec![0x3C],
    };
    let model = model_by_id(BoseModelId::Qc35Ii);
    assert_eq!(decode(&frame, model), Ok(Message::AutoPowerOff(60)));
    frame.payload = vec![0x3C, 0x00, 0x01];
    assert!(decode(&frame, model).is_err());
}

// observed: QuietComfort Headphones (4075), firmware 1.0.6, Linux, 2026-11-23: it accepts the
// subscription with a five-byte list. The list is big-endian, so the blocks we know are its last four
// bytes, the same ones that were asked for.
#[test]
fn a_five_byte_list_of_notification_blocks_keeps_its_last_four() {
    let model = model_by_id(BoseModelId::QcUltraEarbuds);
    let all = frames(QC_HEADPHONES);
    let reply = all
        .iter()
        .find(|c| !c.sent && c.frame.function == f::NOTIFICATIONS)
        .unwrap();
    assert_eq!(reply.frame.payload.len(), 5);
    let asked = [0x80, 0x00, 0x02, 0x33];
    assert_eq!(
        decode(&reply.frame, model),
        Ok(Message::Notifications(asked))
    );
    let mut other = reply.frame.clone();
    other.payload = vec![0x00, 0x3E];
    assert!(decode(&other, model).is_err(), "no guess for other lengths");
    other.payload = vec![0; 6];
    assert!(decode(&other, model).is_err(), "no guess for other lengths");
}
