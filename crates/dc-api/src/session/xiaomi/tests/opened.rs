//! The changes two separate sources agree on (`dc_protocol::xiaomi::evidence`), with answers made here.
//!
//! provenance: derived-doc: the layouts are those of the frames above; the values and ids of each model
//! are the ones both sources of its entry give, read 2026-12-25. The order and the numbers are ours.

use super::*;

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
/// The double tap of the left earbud does nothing, and the preset is the earbuds' own curve.
const SETTINGS_NO_WAY_BACK: &str = "in fe dc ba 04 f3 00 15 00 03 0e 00 02 04 08 08 01 08 01 02 03 \
                                    02 03 04 05 03 00 07 0a ef";
const SET_DOUBLE_RIGHT_NEXT: &str = "out fe dc ba c4 f2 00 07 04 05 00 02 01 ff 03 ef";
const GESTURES_RIGHT_NEXT: &str = "in fe dc ba 04 f3 00 11 00 05 0e 00 02 04 08 08 01 08 03 02 03 \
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
async fn a_redmi_buds_5_takes_the_mode_and_not_the_gestures() {
    let e = connect(&lines(&[
        (10, INFO_5),
        (10, READ_NOISE),
        (20, SETTINGS_NOISE),
        (60, SET_TRANSPARENCY),
        (80, NOISE_ACK),
        (80, ASK_NOISE),
        (90, NOISE_TRANSPARENCY),
    ]))
    .await;
    assert_eq!(e.state.borrow().model, Some("Redmi Buds 5"));
    assert_eq!(e.set(TRANSPARENCY).await, CONFIRMED);
    assert_eq!(noise(&e), Some(NoiseControl::Transparency));
    assert!(matches!(
        e.set(double(Side::Left)).await,
        Err(ApiError::NotSupported { .. })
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

// The two sources agree on neither value as one to send to a Redmi Buds 6 Active, so once replaced it
// could not be put back.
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
