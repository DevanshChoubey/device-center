//! The changes opened since 2026-12-25 (`dc_protocol::xiaomi::evidence`), with answers made here.
//!
//! provenance: derived-doc: the layouts are those of the frames above; the values and ids of each model
//! are the ones of the vendor's list its entry names, read 2026-12-25. The order and the numbers are ours.

use super::*;
use crate::xiaomi::{NoiseLevel, STRENGTH_IS_AUTOMATIC, STRENGTH_NEEDS_CANCELLING};

const SET_HARMAN: &str = "out fe dc ba c4 f2 00 05 04 03 00 07 0e ef";
const EQ_HARMAN: &str = "in fe dc ba 04 f3 00 06 00 05 03 00 07 0e ef";
const SET_BALANCED: &str = "out fe dc ba c4 f2 00 05 06 03 00 07 15 ef";
const EQ_BALANCED: &str = "in fe dc ba 04 f3 00 06 00 07 03 00 07 15 ef";
/// The ids of an `OpenWear` Pro (50D7) and a Redmi Buds 6 Active (5089).
const INFO_OPENWEAR_PRO: &str = "in fe dc ba 04 02 00 13 00 02 05 01 20 22 20 22 05 03 27 17 50 d7 \
                                 04 07 e4 ff 64 ef";
const INFO_6_ACTIVE: &str = "in fe dc ba 04 02 00 13 00 02 05 01 20 22 20 22 05 03 27 17 50 89 04 \
                             07 e4 ff 64 ef";
/// The settings read of a model without noise control and low latency.
const READ_TWO: &str = "out fe dc ba c4 f3 00 05 03 00 02 00 07 ef";
const SETTINGS_BALANCED: &str = "in fe dc ba 04 f3 00 15 00 03 0e 00 02 04 08 08 01 01 01 02 03 02 \
                                 03 04 05 03 00 07 15 ef";
/// The double tap of the left earbud takes a photo, and the preset is the earbuds' own curve.
const SETTINGS_NO_WAY_BACK: &str = "in fe dc ba 04 f3 00 15 00 03 0e 00 02 04 08 08 01 09 01 02 03 \
                                    02 03 04 05 03 00 07 0a ef";
const SET_DOUBLE_RIGHT_NEXT: &str = "out fe dc ba c4 f2 00 07 04 05 00 02 01 ff 03 ef";
const GESTURES_RIGHT_NEXT: &str = "in fe dc ba 04 f3 00 11 00 05 0e 00 02 04 08 08 01 09 03 02 03 \
                                   02 03 04 05 ef";

fn lines(more: &[(u32, &'static str)]) -> Lines {
    let mut lines: Lines = HANDSHAKE.iter().map(|l| (0, *l)).collect();
    lines.extend_from_slice(more);
    lines
}

const fn eq(preset: EqPreset) -> Setting {
    Setting::Xiaomi(XiaomiSetting::EqPreset(preset))
}

const fn double(side: Side) -> Setting {
    Setting::Xiaomi(XiaomiSetting::Gesture {
        kind: GestureKind::Double,
        side,
        action: GestureAction::Next,
    })
}

#[tokio::test(start_paused = true)]
async fn a_redmi_buds_5_takes_the_mode_and_only_its_own_actions() {
    let e = connect(&lines(&[
        (10, INFO_5),
        (10, READ_5),
        (20, SETTINGS_5),
        (60, SET_TRANSPARENCY),
        (80, NOISE_ACK),
        (80, ASK_NOISE),
        (90, NOISE_TRANSPARENCY),
    ]))
    .await;
    assert_eq!(e.state.borrow().model, Some("Redmi Buds 5"));
    assert_eq!(e.set(TRANSPARENCY).await, CONFIRMED);
    assert_eq!(noise(&e), Some(NoiseControl::Transparency));
    let volume_up = Setting::Xiaomi(XiaomiSetting::Gesture {
        kind: GestureKind::Double,
        side: Side::Left,
        action: GestureAction::VolumeUp,
    });
    assert!(matches!(
        e.set(volume_up).await,
        Err(ApiError::InvalidValue { .. })
    ));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn an_openwear_pro_goes_to_harman_and_back_to_the_preset_it_had() {
    let e = connect(&lines(&[
        (10, INFO_OPENWEAR_PRO),
        (10, READ_TWO),
        (20, SETTINGS_BALANCED),
        (60, SET_HARMAN),
        (70, ACK),
        (70, ASK_EQ),
        (80, EQ_HARMAN),
        (80, SET_BALANCED),
        (90, ACK_6),
        (90, ASK_EQ_7),
        (100, EQ_BALANCED),
    ]))
    .await;
    assert_eq!(confirmed(&e.eq()), Some(&EqPreset::Balanced));
    assert_eq!(e.set(eq(EqPreset::Harman)).await, CONFIRMED);
    assert_eq!(e.set(eq(EqPreset::Balanced)).await, CONFIRMED);
    assert_eq!(confirmed(&e.eq()), Some(&EqPreset::Balanced));
    // The standard preset of the other models is not this one's.
    assert!(matches!(
        e.set(eq(EqPreset::Standard)).await,
        Err(ApiError::InvalidValue { .. })
    ));
    e.check();
}

// This app sends neither value to a Redmi Buds 6 Active, so once replaced it could not be put back.
#[tokio::test(start_paused = true)]
async fn a_value_that_could_not_be_put_back_is_not_replaced() {
    let e = connect(&lines(&[
        (10, INFO_6_ACTIVE),
        (10, READ_TWO),
        (20, SETTINGS_NO_WAY_BACK),
        (60, SET_DOUBLE_RIGHT_NEXT),
        (70, ACK),
        (70, ASK_GESTURES),
        (80, GESTURES_RIGHT_NEXT),
    ]))
    .await;
    assert_eq!(e.state.borrow().model, Some("Redmi Buds 6 Active"));
    for setting in [eq(EqPreset::Bass), double(Side::Left)] {
        let refused = e.set(setting).await;
        assert!(
            matches!(refused, Err(ApiError::Refused { .. })),
            "{refused:?}"
        );
    }
    // The right earbud holds a value that can be set again.
    assert_eq!(e.set(double(Side::Right)).await, CONFIRMED);
    e.check();
}

/// A Xiaomi Buds 6 (50EB) with noise cancelling on, the preset Harman and the voice assistant on touch
/// and hold.
const INFO_BUDS_6: &str = "in fe dc ba 04 02 00 13 00 02 05 01 20 22 20 22 05 03 27 17 50 eb 04 07 \
                           e4 ff 64 ef";
const SETTINGS_BUDS_6: &str = "in fe dc ba 04 f3 00 22 00 03 0e 00 02 04 08 08 01 01 01 02 03 02 03 \
                               00 00 03 00 03 00 03 00 07 0e 04 00 0b 01 02 03 00 25 01 ef";
const SET_HOLD_LEFT_NOISE: &str = "out fe dc ba c4 f2 00 07 04 05 00 02 03 06 ff ef";
const HOLD_LEFT_NOISE: &str = "in fe dc ba 04 f3 00 11 00 05 0e 00 02 04 08 08 01 01 01 02 03 02 03 \
                               06 00 ef";
const SET_LESS_BASS: &str = "out fe dc ba c4 f2 00 05 06 03 00 07 0d ef";
const EQ_LESS_BASS: &str = "in fe dc ba 04 f3 00 06 00 07 03 00 07 0d ef";

#[tokio::test(start_paused = true)]
async fn a_xiaomi_buds_6_takes_touch_and_hold_and_no_transparency() {
    let e = connect(&lines(&[
        (10, INFO_BUDS_6),
        (10, READ_5),
        (20, SETTINGS_BUDS_6),
        (60, SET_HOLD_LEFT_NOISE),
        (70, ACK),
        (70, ASK_GESTURES),
        (80, HOLD_LEFT_NOISE),
        (80, SET_LESS_BASS),
        (90, ACK_6),
        (90, ASK_EQ_7),
        (100, EQ_LESS_BASS),
    ]))
    .await;
    assert_eq!(e.state.borrow().model, Some("Xiaomi Buds 6"));
    assert!(matches!(
        e.set(TRANSPARENCY).await,
        Err(ApiError::InvalidValue { .. })
    ));
    let hold = Setting::Xiaomi(XiaomiSetting::Gesture {
        kind: GestureKind::Hold,
        side: Side::Left,
        action: GestureAction::NoiseControl,
    });
    assert_eq!(e.set(hold).await, CONFIRMED);
    assert_eq!(e.set(eq(EqPreset::LessBass)).await, CONFIRMED);
    e.check();
}

/// A Redmi Buds 4 Active (505F) has low latency and nothing else.
const INFO_4_ACTIVE: &str = "in fe dc ba 04 02 00 13 00 02 05 01 20 22 20 22 05 03 27 17 50 5f 04 \
                             07 e4 ff 64 ef";
const READ_LATENCY: &str = "out fe dc ba c4 f3 00 03 03 00 2f ef";
const LATENCY_OFF: &str = "in fe dc ba 04 f3 00 06 00 03 03 00 2f 00 ef";
const SET_LATENCY_ON: &str = "out fe dc ba c4 f2 00 05 04 03 00 2f 01 ef";
const ASK_LATENCY: &str = "out fe dc ba c4 f3 00 03 05 00 2f ef";
const LATENCY_ON: &str = "in fe dc ba 04 f3 00 06 00 05 03 00 2f 01 ef";

#[tokio::test(start_paused = true)]
async fn a_redmi_buds_4_active_takes_low_latency() {
    let e = connect(&lines(&[
        (10, INFO_4_ACTIVE),
        (10, READ_LATENCY),
        (20, LATENCY_OFF),
        (60, SET_LATENCY_ON),
        (70, ACK),
        (70, ASK_LATENCY),
        (80, LATENCY_ON),
    ]))
    .await;
    let on = Setting::Xiaomi(XiaomiSetting::LowLatency(true));
    assert_eq!(e.set(on).await, CONFIRMED);
    e.check();
}

// Auto answer and automatic noise cancelling. provenance: the change of the first is the official app's frame with a real Redmi Buds 8
// Pro (`FEDCBAC4F200053403000301EF`, Sam11112222/xiaomi-buds-watch-control ProtocolSelfTest.java:42, 9bd4865) with our number; the second
// is laid out alike (PairFree docs/xiaomi/PROTOCOL.md:59, 629c134). The answers are made here.
const SET_ANSWER_ON: &str = "out fe dc ba c4 f2 00 05 04 03 00 03 01 ef";
const ASK_ANSWER: &str = "out fe dc ba c4 f3 00 03 05 00 03 ef";
const ANSWER_ON: &str = "in fe dc ba 04 f3 00 06 00 05 03 00 03 01 ef";
const ANSWER_OFF: &str = "in fe dc ba 04 f3 00 06 00 05 03 00 03 00 ef";
const SET_AUTO_ON: &str = "out fe dc ba c4 f2 00 05 06 03 00 25 01 ef";
const ASK_AUTO: &str = "out fe dc ba c4 f3 00 03 07 00 25 ef";
const AUTO_ON: &str = "in fe dc ba 04 f3 00 06 00 07 03 00 25 01 ef";
const ANSWER: Setting = Setting::Xiaomi(XiaomiSetting::AutoAnswer(true));
const AUTO: Setting = Setting::Xiaomi(XiaomiSetting::AutoNoise(true));

#[tokio::test(start_paused = true)]
async fn the_two_switches_are_changed_and_read_back() {
    let e = connect(&lines(&[
        (10, INFO_5),
        (10, READ_5),
        (20, SETTINGS_5),
        (60, SET_ANSWER_ON),
        (70, ACK),
        (70, ASK_ANSWER),
        (80, ANSWER_ON),
        (80, SET_AUTO_ON),
        (90, ACK_6),
        (90, ASK_AUTO),
        (100, AUTO_ON),
    ]))
    .await;
    assert_eq!(confirmed(&e.readings().auto_answer), Some(&false));
    assert_eq!(confirmed(&e.readings().auto_noise), Some(&false));
    assert_eq!(e.set(ANSWER).await, CONFIRMED);
    assert_eq!(e.set(AUTO).await, CONFIRMED);
    assert_eq!(confirmed(&e.readings().auto_answer), Some(&true));
    assert_eq!(confirmed(&e.readings().auto_noise), Some(&true));
    e.check();
}

// The earbuds take the change and go on reporting it off, or refuse it: it is never shown as on.
#[tokio::test(start_paused = true)]
async fn auto_answer_that_is_only_acknowledged_is_not_on() {
    let start = [
        (10, INFO_5),
        (10, READ_5),
        (20, SETTINGS_5),
        (60, SET_ANSWER_ON),
    ];
    let mut only_taken = lines(&start);
    only_taken.extend([(70, ACK), (70, ASK_ANSWER), (80, ANSWER_OFF)]);
    let e = connect(&only_taken).await;
    assert_ne!(e.set(ANSWER).await, CONFIRMED);
    assert_ne!(confirmed(&e.readings().auto_answer), Some(&true));

    let mut refused = lines(&start);
    refused.push((70, REFUSED));
    let e = connect(&refused).await;
    assert!(matches!(e.set(ANSWER).await, Err(ApiError::Refused { .. })));
    assert_eq!(confirmed(&e.readings().auto_answer), Some(&false));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_model_without_the_two_switches_is_not_asked_and_not_changed() {
    let e = connect(&initialised(&[])).await;
    let x = e.readings();
    assert!(matches!(x.auto_answer, Reading::Unsupported { .. }));
    assert!(matches!(x.auto_noise, Reading::Unsupported { .. }));
    assert!(matches!(x.noise_level, Reading::Unsupported { .. }));
    for setting in [ANSWER, AUTO, DEEP] {
        let refused = e.set(setting).await;
        assert!(matches!(refused, Err(ApiError::NotSupported { .. })));
    }
    e.check();
}

/// The level the page shows now.
fn level(e: &Earbuds) -> Option<NoiseLevel> {
    e.readings().noise_level.value().map(|w| *w.shown())
}

// The level comes with the mode, in the read and in a report, and belongs to that mode.
#[tokio::test(start_paused = true)]
async fn the_level_is_that_of_the_mode_in_the_same_report() {
    let transparency = "in fe dc ba c7 f4 00 06 0a 04 00 0b 02 01 ef";
    let off = "in fe dc ba c7 f4 00 06 0b 04 00 0b 00 00 ef";
    let odd = "in fe dc ba c7 f4 00 06 0c 04 00 0b 01 03 ef";
    let taken = |n: &str| format!("out fe dc ba 04 f4 00 02 00 {n} ef");
    let (a, b, c) = (taken("0a"), taken("0b"), taken("0c"));
    let mut all: Vec<(u32, &str)> = HANDSHAKE.iter().map(|l| (0, *l)).collect();
    all.extend([(10, INFO_5), (10, READ_5), (20, SETTINGS_5)]);
    all.extend([(100, transparency), (100, a.as_str())]);
    all.extend([(200, off), (200, b.as_str())]);
    all.extend([(300, odd), (300, c.as_str())]);
    let e = connect(&all).await;
    assert_eq!(level(&e), Some(NoiseLevel::Balanced));
    sleep(Duration::from_millis(100)).await;
    assert_eq!(level(&e), Some(NoiseLevel::Voices));
    sleep(Duration::from_millis(100)).await;
    assert!(matches!(
        e.readings().noise_level,
        Reading::Unsupported { .. }
    ));
    sleep(Duration::from_millis(100)).await;
    assert_eq!(level(&e), Some(NoiseLevel::Unknown(3)));
    e.check();
}

// How strong noise cancelling is. provenance: the change is `[mode, level]` of setting 000B (PairFree docs/xiaomi/PROTOCOL.md:56, 629c134); the
// frames, their numbers and answers are laid out here. The mode in use and automatic noise cancelling are asked right before it.
const DEEP: Setting = Setting::Xiaomi(XiaomiSetting::Strength(NoiseLevel::Deep));
const ASK_FIRST: &str = "out fe dc ba c4 f3 00 05 04 00 0b 00 25 ef";
const CANCELLING_NOW: &str = "in fe dc ba 04 f3 00 0b 00 04 04 00 0b 01 01 03 00 25 00 ef";
const SET_DEEP: &str = "out fe dc ba c4 f2 00 06 05 04 00 0b 01 02 ef";
const ACK_5: &str = "in fe dc ba 04 f2 00 02 00 05 ef";
const DEEP_NOW: &str = "in fe dc ba 04 f3 00 07 00 06 04 00 0b 01 02 ef";
const LIGHT_STILL: &str = "in fe dc ba 04 f3 00 07 00 06 04 00 0b 01 01 ef";

fn buds_5(more: &[(u32, &'static str)]) -> Lines {
    let mut all = lines(&[(10, INFO_5), (10, READ_5), (20, SETTINGS_5)]);
    all.extend_from_slice(more);
    all
}

#[tokio::test(start_paused = true)]
async fn the_strength_is_changed_with_the_mode_read_right_before() {
    let e = connect(&buds_5(&[
        (60, ASK_FIRST),
        (70, CANCELLING_NOW),
        (70, SET_DEEP),
        (80, ACK_5),
        (80, ASK_NOISE_AGAIN),
        (90, DEEP_NOW),
    ]))
    .await;
    assert_eq!(e.set(DEEP).await, CONFIRMED);
    let x = e.readings();
    assert_eq!(confirmed(&x.noise_level), Some(&NoiseLevel::Deep));
    assert_eq!(
        confirmed(&x.noise_control),
        Some(&NoiseControl::NoiseCancelling)
    );
    e.check();
}

// The earbuds take it and go on reporting the old level: not confirmed, and the level they reported stays shown.
#[tokio::test(start_paused = true)]
async fn a_strength_that_is_only_acknowledged_is_not_confirmed() {
    let e = connect(&buds_5(&[
        (60, ASK_FIRST),
        (70, CANCELLING_NOW),
        (70, SET_DEEP),
        (80, ACK_5),
        (80, ASK_NOISE_AGAIN),
        (90, LIGHT_STILL),
    ]))
    .await;
    assert_ne!(e.set(DEEP).await, CONFIRMED);
    assert_eq!(level(&e), Some(NoiseLevel::Light));
}

// Another mode, automatic noise cancelling, or a level this app could not set again, found by the question right before: nothing goes
// out, and the page shows what the earbuds said.
#[tokio::test(start_paused = true)]
async fn a_strength_is_not_sent_when_the_question_before_it_says_no() {
    for (said, why) in [
        (
            "in fe dc ba 04 f3 00 0b 00 04 04 00 0b 02 01 03 00 25 00 ef",
            Some(STRENGTH_NEEDS_CANCELLING),
        ),
        (
            "in fe dc ba 04 f3 00 0b 00 04 04 00 0b 00 00 03 00 25 00 ef",
            Some(STRENGTH_NEEDS_CANCELLING),
        ),
        (
            "in fe dc ba 04 f3 00 0b 00 04 04 00 0b 01 01 03 00 25 01 ef",
            Some(STRENGTH_IS_AUTOMATIC),
        ),
        // The level is 3, which no list has.
        (
            "in fe dc ba 04 f3 00 0b 00 04 04 00 0b 01 03 03 00 25 00 ef",
            None,
        ),
        // The answer leaves automatic noise cancelling out, or is a refusal.
        ("in fe dc ba 04 f3 00 07 00 04 04 00 0b 01 01 ef", None),
        ("in fe dc ba 04 f3 00 02 01 04 ef", None),
    ] {
        let e = connect(&buds_5(&[(60, ASK_FIRST), (70, said)])).await;
        let refused = e.set(DEEP).await;
        match why {
            Some(reason) => assert_eq!(refused, Err(ApiError::NotSupported { reason })),
            None => assert!(refused.is_err(), "{said}: {refused:?}"),
        }
        let pending = matches!(
            e.readings().noise_level,
            Reading::Value {
                value: WriteState::Pending { .. },
                ..
            }
        );
        assert!(!pending, "{said}");
        e.check();
    }
}

#[tokio::test(start_paused = true)]
async fn a_strength_is_not_sent_when_the_mode_is_not_answered() {
    let e = connect(&buds_5(&[(60, ASK_FIRST)])).await;
    let refused = e.set(DEEP).await;
    assert!(matches!(refused, Err(ApiError::StateUnknown { .. })));
    assert_eq!(level(&e), Some(NoiseLevel::Balanced));
    e.check();
}

// No answer to the change at all: it is sent once and not confirmed.
#[tokio::test(start_paused = true)]
async fn a_strength_without_an_answer_is_not_confirmed() {
    let e = connect(&buds_5(&[
        (60, ASK_FIRST),
        (70, CANCELLING_NOW),
        (70, SET_DEEP),
    ]))
    .await;
    assert_eq!(e.set(DEEP).await, NOT_CONFIRMED);
    assert_eq!(level(&e), Some(NoiseLevel::Light));
    e.check();
}

// The Redmi Buds 6 Lite, by name: a real one stored a level and its sound stayed. Its page shows none, and nothing is asked.
#[tokio::test(start_paused = true)]
async fn the_strength_of_a_redmi_buds_6_lite_is_never_sent() {
    let e = connect(&lines(&[
        (10, INFO_6_LITE),
        (10, READ_NOISE),
        (20, SETTINGS_NOISE),
    ]))
    .await;
    assert_eq!(e.state.borrow().model, Some("Redmi Buds 6 Lite"));
    for level in [NoiseLevel::Light, NoiseLevel::Balanced, NoiseLevel::Deep] {
        let setting = Setting::Xiaomi(XiaomiSetting::Strength(level));
        let refused = e.set(setting).await;
        assert!(matches!(refused, Err(ApiError::NotSupported { .. })));
    }
    e.check();
}

// Derived from PairFree's Xiaomi Earbuds 1.39.0 product list (629c134, function 1005) and
// its documented config 000B layout. The packet sequence and responses are constructed here.
const SETTINGS_5_TRANSPARENCY: &str = "in fe dc ba 04 f3 00 22 00 03 0e 00 02 04 08 08 01 01 01 02 03 02 03 04 05 \
    03 00 03 00 03 00 07 00 04 00 0b 02 00 03 00 25 00 ef";
const ASK_TYPE_FIRST: &str = "out fe dc ba c4 f3 00 03 04 00 0b ef";
const TYPE_REGULAR: &str = "in fe dc ba 04 f3 00 07 00 04 04 00 0b 02 00 ef";
const SET_TYPE_VOICES: &str = "out fe dc ba c4 f2 00 06 05 04 00 0b 02 01 ef";
const TYPE_VOICES: &str = "in fe dc ba 04 f3 00 07 00 06 04 00 0b 02 01 ef";
const VOICES: Setting = Setting::Xiaomi(XiaomiSetting::Strength(NoiseLevel::Voices));

fn buds_5_transparency(more: &[(u32, &'static str)]) -> Lines {
    let mut all = lines(&[(10, INFO_5), (10, READ_5), (20, SETTINGS_5_TRANSPARENCY)]);
    all.extend_from_slice(more);
    all
}

#[tokio::test(start_paused = true)]
async fn transparency_type_is_read_before_and_confirmed_after_the_write() {
    let e = connect(&buds_5_transparency(&[
        (60, ASK_TYPE_FIRST),
        (70, TYPE_REGULAR),
        (70, SET_TYPE_VOICES),
        (80, ACK_5),
        (80, ASK_NOISE_AGAIN),
        (90, TYPE_VOICES),
    ]))
    .await;
    assert_eq!(e.set(VOICES).await, CONFIRMED);
    assert_eq!(
        confirmed(&e.readings().noise_level),
        Some(&NoiseLevel::Voices)
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn transparency_type_is_not_sent_when_the_fresh_read_is_not_restorable() {
    for said in [
        "in fe dc ba 04 f3 00 07 00 04 04 00 0b 02 03 ef",
        "in fe dc ba 04 f3 00 07 00 04 04 00 0b 01 00 ef",
    ] {
        let e = connect(&buds_5_transparency(&[(60, ASK_TYPE_FIRST), (70, said)])).await;
        assert!(e.set(VOICES).await.is_err());
        e.check();
    }
}

#[tokio::test(start_paused = true)]
async fn transparency_acknowledgement_alone_does_not_confirm() {
    let e = connect(&buds_5_transparency(&[
        (60, ASK_TYPE_FIRST),
        (70, TYPE_REGULAR),
        (70, SET_TYPE_VOICES),
        (80, ACK_5),
        (80, ASK_NOISE_AGAIN),
        (90, "in fe dc ba 04 f3 00 07 00 06 04 00 0b 02 00 ef"),
    ]))
    .await;
    assert_ne!(e.set(VOICES).await, CONFIRMED);
    assert_eq!(level(&e), Some(NoiseLevel::Regular));
}
