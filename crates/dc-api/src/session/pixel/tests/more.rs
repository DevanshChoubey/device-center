//! The settings beyond `BudsLink`'s five on an identified model: read after the init chain, and written.

use dc_core::{Freshness, ReadError, Reading};
use dc_protocol::pixel::models::{PIXEL_MODELS, PixelModel};

use super::*;
use crate::pixel::{GestureLoop, HoldAction, HoldActions, PixelSide, PixelSwitch};

fn model(name: &str) -> &'static PixelModel {
    PIXEL_MODELS.iter().find(|m| m.name == name).unwrap()
}

// provenance: the frames below were computed by an independent script that reproduces W_ANC1 and READ_18
// (derived-upstream: googleBudsProtocol.js, c7d169b). The values are those a Pixel Buds Pro 2 gave
// (dc-protocol, pixel/captures/pro2_settings.txt), except 21, which is on as its notes say, and 29,
// which is refused with status 2 as an owner's Pixel Buds Pro does (Allobrogis/kbuds, cc4c762).
const MORE: [(&str, &str); 11] = [
    // 2
    (
        "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 02 30 00 38 65 ed b5 9c 0f 7e",
        "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 10 01 30 00 38 65 6c 67 6d 20 7e",
    ),
    // 4
    (
        "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 04 30 00 38 67 61 21 d2 6e 7e",
        "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 20 01 30 00 38 67 ed 01 19 ca 7e",
    ),
    // 7
    (
        "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 07 30 00 38 69 b6 76 ca ce 7e",
        "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 10 22 0e 3a 0c 0a 04 22 02 08 05 12 04 22 02 08 05 30 00 38 69 22 2f b8 f7 7e",
    ),
    // 11
    (
        "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 0b 30 00 38 6b 9b fa 34 e5 7e",
        "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 58 01 30 00 38 6b 6a c2 de 24 7e",
    ),
    // 17
    (
        "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 11 30 00 38 6d 8d d0 07 26 7e",
        "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 05 22 03 88 01 0a 30 00 38 6d 30 2e bd 64 7e",
    ),
    // 19
    (
        "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 13 30 00 38 6f c1 e2 c9 b2 7e",
        "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 05 22 03 98 01 00 30 00 38 6f 73 cb dd a7 7e",
    ),
    // 21
    (
        "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 15 30 00 38 71 02 2a 86 c7 7e",
        "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 05 22 03 a8 01 01 30 00 38 71 f2 7a d1 c8 7e",
    ),
    // 22
    (
        "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 16 30 00 38 73 fe 31 28 6e 7e",
        "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 05 22 03 b0 01 01 30 00 38 73 77 c9 ee 72 7e",
    ),
    // 27
    (
        "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 1b 30 00 38 75 7a 50 db 7f 7e",
        "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 05 22 03 d8 01 01 30 00 38 75 c0 6e d4 23 7e",
    ),
    // 28
    (
        "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 1c 30 00 38 77 46 ed f5 23 7e",
        "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 05 22 03 e0 01 01 30 00 38 77 d9 e4 56 56 7e",
    ),
    // 29
    (
        "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 1d 30 00 38 79 f1 e9 2d f9 7e",
        "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 00 30 02 38 79 a4 20 07 3c 7e",
    ),
];

/// Touch controls off, call id 123.
const W_TOUCH_OFF: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 04 22 02 20 00 30 00 38 7b 32 23 9c c5 7e";
/// The answer: status OK.
const OK_123: &str =
    "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 00 30 00 38 7b cd a0 3c 8c 7e";
/// The read-back of touch controls, call id 124.
const RB_TOUCH: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 04 30 00 38 7c 8d e8 b7 e4 7e";
/// Touch controls are off.
const TOUCH_OFF: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 20 00 30 00 38 7c b1 e1 1c 7d 5d 7e";
/// The voice assistant on the right bud only, call id 123.
const W_HOLD_RIGHT: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 0a 22 08 3a 06 12 04 22 02 08 06 30 00 38 7b 32 48 ea 06 7e";
/// The same with the left bud named too.
const W_HOLD_BOTH: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 10 22 0e 3a 0c 0a 04 22 02 08 05 12 04 22 02 08 06 30 00 38 7b c7 61 f7 c5 7e";
/// The read-back of press and hold, call id 124.
const RB_HOLD: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 07 30 00 38 7c 5d 92 17 a3 7e";
/// Noise control on the left bud, the voice assistant on the right one.
const HOLD_RIGHT: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 10 22 0e 3a 0c 0a 04 22 02 08 05 12 04 22 02 08 06 30 00 38 7c 19 b1 c5 dd 7e";
/// A report that multipoint is off now.
const PUSH_MULTIPOINT_OFF: &str = "7e 00 2b 03 08 07 10 12 1d ea 71 de 7d 5e 25 f5 ad 21 28 2a 04 22 02 58 00 30 00 38 00 38 08 19 84 7e";

/// The init exchange, the reads beyond it from 241 ms on, and `tail`.
fn session(tail: &[(u64, Dir, &str)]) -> String {
    let mut lines = Vec::new();
    for ((ask, answer), at) in MORE.iter().zip((241_u64..).step_by(10)) {
        lines.push((at, Dir::Out, *ask));
        lines.push((at.saturating_add(9), Dir::In, *answer));
    }
    lines.extend_from_slice(tail);
    init(0, &[], &lines)
}

async fn settled(h: &mut Harness) -> DeviceSnapshot {
    h.until("the last read", |s| {
        matches!(pixel(s).head_gestures, Reading::Unsupported { .. })
    })
    .await
}

fn value_of<T: Clone>(r: &Reading<WriteState<T>>) -> T {
    r.value().unwrap().shown().clone()
}

const BOTH_NOISE: HoldActions = HoldActions {
    left: HoldAction::NoiseControl,
    right: HoldAction::NoiseControl,
};

#[tokio::test(start_paused = true)]
async fn an_identified_model_is_asked_for_more() {
    let mut h = start_on(
        model("Pixel Buds Pro 2"),
        &session(&[(400, Dir::In, PUSH_MULTIPOINT_OFF)]),
        None,
        |_| {},
    )
    .await;
    let s = settled(&mut h).await;
    let p = pixel(&s);
    for switch in [
        PixelSwitch::InEarDetection,
        PixelSwitch::TouchControls,
        PixelSwitch::Multipoint,
        PixelSwitch::VolumeNotifications,
        PixelSwitch::ConversationDetection,
        PixelSwitch::CaseAlerts,
        PixelSwitch::CaseReturnSound,
    ] {
        assert!(value_of(p.switch(switch)), "{switch:?}");
    }
    assert!(!value_of(&p.mono));
    assert_eq!(value_of(&p.balance), -5);
    assert_eq!(value_of(&p.hold_actions), BOTH_NOISE);
    let modes = GestureLoop {
        active: true,
        off: true,
        aware: true,
        adaptive: false,
    };
    assert_eq!(value_of(&p.hold_modes), modes);
    let Reading::Unsupported { reason } = &p.head_gestures else {
        panic!("{:?}", p.head_gestures);
    };
    assert_eq!(reason, "these earbuds do not report head gestures");

    // a report of a change is taken as it comes
    let s = h
        .until("the report", |s| !value_of(&pixel(s).multipoint))
        .await;
    assert!(matches!(
        pixel(&s).multipoint,
        Reading::Value {
            freshness: Freshness::Live { .. },
            ..
        }
    ));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn after_one_silent_read_the_rest_are_not_sent() {
    let text = init(0, &[], &[(241, Dir::Out, MORE[0].0)]);
    let mut h = start_on(model("Pixel Buds 2a"), &text, None, |_| {}).await;
    let s = h
        .until("the wait to end", |s| {
            pixel(s).head_gestures == Reading::Error(ReadError::NoReply)
        })
        .await;
    assert_eq!(
        pixel(&s).in_ear_detection,
        Reading::Error(ReadError::NoReply)
    );
    assert_eq!(pixel(&s).balance, Reading::Error(ReadError::NoReply));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn buds_of_no_known_model_are_asked_for_nothing_more() {
    let mut h = start(&init(0, &[], &[]), None).await;
    let s = h.init_done().await;
    let p = pixel(&s);
    assert!(p.hold_modes.value().is_some());
    for switch in PixelSwitch::ALL {
        let Reading::Unsupported { reason } = p.switch(switch) else {
            panic!("{switch:?}: {:?}", p.switch(switch));
        };
        assert!(reason.contains("which Pixel Buds model"), "{reason}");
    }
    h.at(300).await;
    let answer = h
        .set(PixelSetting::Switch(PixelSwitch::Multipoint, false))
        .await;
    assert!(matches!(
        answer.await.unwrap(),
        Err(ApiError::NotSupported { .. })
    ));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// Asks for `setting` at 1000 ms and returns the answer and the snapshot after it.
async fn change(
    name: &str,
    setting: PixelSetting,
    tail: &[(u64, Dir, &str)],
) -> (Result<WriteOutcome, ApiError>, DeviceSnapshot) {
    let mut h = start_on(model(name), &session(tail), None, |_| {}).await;
    settled(&mut h).await;
    h.at(1000).await;
    let answer = h.set(setting).await.await.unwrap();
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    let s = h.state.borrow().clone();
    (answer, s)
}

#[tokio::test(start_paused = true)]
async fn a_switch_is_confirmed_by_its_read_back() {
    let tail = [
        (1000, Dir::Out, W_TOUCH_OFF),
        (1040, Dir::In, OK_123),
        (1041, Dir::Out, RB_TOUCH),
        (1080, Dir::In, TOUCH_OFF),
    ];
    let off = PixelSetting::Switch(PixelSwitch::TouchControls, false);
    let (answer, s) = change("Pixel Buds Pro 2", off, &tail).await;
    assert_eq!(answer, Ok(WriteOutcome::Confirmed));
    assert!(!value_of(&pixel(&s).touch_controls));
}

#[tokio::test(start_paused = true)]
async fn press_and_hold_names_the_buds_the_model_was_seen_to_take() {
    let right = PixelSetting::HoldAction(PixelSide::Right, HoldAction::VoiceAssistant);
    for (name, write) in [
        ("Pixel Buds Pro 2", W_HOLD_RIGHT),
        ("Pixel Buds Pro", W_HOLD_BOTH),
    ] {
        let tail = [
            (1000, Dir::Out, write),
            (1040, Dir::In, OK_123),
            (1041, Dir::Out, RB_HOLD),
            (1080, Dir::In, HOLD_RIGHT),
        ];
        let (answer, s) = change(name, right, &tail).await;
        assert_eq!(answer, Ok(WriteOutcome::Confirmed), "{name}");
        let want = HoldActions {
            right: HoldAction::VoiceAssistant,
            ..BOTH_NOISE
        };
        assert_eq!(value_of(&pixel(&s).hold_actions), want, "{name}");
    }
}

// Nothing is sent: the replay has no line for it, and one would be a mismatch.
#[tokio::test(start_paused = true)]
async fn changes_without_evidence_are_refused_before_a_byte_is_sent() {
    let one_mode = GestureLoop {
        active: true,
        off: false,
        aware: false,
        adaptive: false,
    };
    let two_modes = GestureLoop {
        aware: true,
        ..one_mode
    };
    let switch = PixelSetting::Switch;
    let unsupported = |e: &ApiError| matches!(e, ApiError::NotSupported { .. });
    let invalid = |e: &ApiError| matches!(e, ApiError::InvalidValue { .. });
    for (name, setting) in [
        // these buds refused to report it: a 2a is changed only in what it answers
        ("Pixel Buds 2a", switch(PixelSwitch::HeadGestures, true)),
        (
            "Pixel Buds 2a",
            switch(PixelSwitch::VolumeNotifications, false),
        ),
        // its firmware does not know this one, or was not seen to take it
        ("Pixel Buds Pro", switch(PixelSwitch::HeadGestures, true)),
        ("Pixel Buds Pro", PixelSetting::HoldModes(two_modes)),
        // a hearing-safety notice, on any model
        (
            "Pixel Buds Pro 2",
            switch(PixelSwitch::VolumeNotifications, false),
        ),
        // these buds refused to report it
        ("Pixel Buds Pro 2", switch(PixelSwitch::HeadGestures, true)),
    ] {
        let (answer, _) = change(name, setting, &[]).await;
        let error = answer.unwrap_err();
        assert!(unsupported(&error), "{name} {setting:?}: {error:?}");
    }
    for setting in [
        PixelSetting::HoldModes(one_mode),
        PixelSetting::Balance(101),
        PixelSetting::HoldAction(PixelSide::Left, HoldAction::Unknown(2)),
    ] {
        let (answer, _) = change("Pixel Buds Pro 2", setting, &[]).await;
        let error = answer.unwrap_err();
        assert!(invalid(&error), "{setting:?}: {error:?}");
    }
}
