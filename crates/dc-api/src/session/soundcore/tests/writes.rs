//! Writes: refused before a byte is sent, or sent once and confirmed by asking for the state.

use dc_core::WriteState;
use dc_protocol::soundcore::eq::{EqPreset, EqState};
use dc_protocol::soundcore::messages::{
    AmbientMode, CycleSet, Gesture, GestureAction, SoundcoreAutoPowerOff,
};
use dc_protocol::soundcore::models::{Button, Flag, Press, Side};

use super::*;
use crate::soundcore::SoundcoreSetting;

// derived-upstream: soundcoreSocket.js setFlag :255-259 (touch-tone is command `01 83`, one body
// byte), buildPacket, c7d169b; the checksum is the sum of the other bytes, summed by hand: the
// frame of `encodes_flags_and_power_off` with the last body byte 0.
const SET_TOUCH_TONE_OFF: &str = "08 ee 00 00 00 01 83 0b 00 00 85";
// derived-upstream: soundcoreSocket.js setAutoPowerOff :261-266 (10 minutes is index 0), c7d169b,
// from upstream's buildPacket under node (the protocol crate's `encodes_flags_and_power_off`).
const SET_POWER_OFF_10: &str = "08 ee 00 00 00 01 86 0c 00 01 00 8a";
// derived-upstream: soundcoreSocket.js setGesture :291-306 (single press, left, next), c7d169b,
// from upstream's buildPacket under node (the protocol crate's `encodes_gestures_cycle_and_gets`).
const SET_GESTURE_NEXT: &str = "08 ee 00 00 00 04 81 0d 00 00 02 03 8d";
// the same, setAmbientCycle :308-310 with all three modes (mask 0x77)
const SET_CYCLE_ALL: &str = "08 ee 00 00 00 06 82 0b 00 77 00";
// derived-upstream: soundcoreConfig.js encodeSoundModes :102-113, c7d169b: the state's modes with
// the ambient mode set to transparency (the protocol crate's `encodes_sound_modes`).
const SET_TRANSPARENCY: &str = "08 ee 00 00 00 06 81 11 00 01 32 00 01 00 01 00 c3";
// derived-upstream: soundcoreConfig.js equalizerForMode/encodeEqualizer :334-404, c7d169b, from
// upstream's own functions under node: the state's equalizer block with the custom curve
// [3, 2, 1, 0, -1, -2, -3, 6] (the protocol crate's `custom_matches_upstream_bytes`).
const SET_EQ_CUSTOM: &str = "08 ee 00 00 00 03 87 67 00 fe fe 00 00 96 8c 82 78 6e 64 5a b4 78 00 ff ff ff ff ff ff ff ff ff ff 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 7b 79 78 78 77 78 70 82 78 00 7b 79 78 78 77 78 70 82 78 00 00 9f";
/// The channel bytes of that curve, as the earbuds report them.
const CUSTOM_CHANNEL: [u8; 10] = [0x96, 0x8c, 0x82, 0x78, 0x6e, 0x64, 0x5a, 0xb4, 0x78, 0x00];

/// The state frame of the init exchange with `edit` applied to its body.
fn state_with(edit: impl FnOnce(&mut Vec<u8>)) -> String {
    let mut body = state_body();
    edit(&mut body);
    frame_hex(0x0101, body)
}

/// The init exchange, then a write at 1000: its SET, the state request 250 ms later, and the
/// device's report at 1300.
fn write_fixture(set: &str, report: Option<&str>) -> String {
    let reply = report.map_or_else(String::new, |report| format!("1300 in {report}\n"));
    format!("{}1000 out {set}\n1250 out {OUT_STATE}\n{reply}", init())
}

fn body_write(index: usize, value: u8) -> impl FnOnce(&mut Vec<u8>) {
    move |body| body[index] = value
}

#[tokio::test(start_paused = true)]
async fn a_flag_write_is_confirmed_by_the_state() {
    let report = state_with(body_write(144, 0));
    let mut h = start(&write_fixture(SET_TOUCH_TONE_OFF, Some(&report)), None).await;
    h.init_done().await;
    h.at(1_000).await;
    let answer = h
        .set(Setting::Soundcore(SoundcoreSetting::Flag(
            Flag::TouchTone,
            false,
        )))
        .await;
    // the reading is pending, showing the last confirmed value, until the device reports
    let s = h
        .until("pending", |s| {
            s.soundcore.as_ref().is_some_and(|r| {
                r.flags.iter().any(|f| {
                    f.flag == Flag::TouchTone
                        && matches!(f.reading.value(), Some(WriteState::Pending { .. }))
                })
            })
        })
        .await;
    drop(s);
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    let tone = s
        .soundcore
        .unwrap()
        .flags
        .into_iter()
        .find(|f| f.flag == Flag::TouchTone)
        .unwrap();
    assert_eq!(tone.reading, confirmed(false, snapshot_at(1_300)));
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_report_of_another_value_is_not_confirmed_and_shows_the_device_value() {
    // the state still says touch tone on
    let mut h = start(&write_fixture(SET_TOUCH_TONE_OFF, Some(STATE)), None).await;
    h.init_done().await;
    h.at(1_000).await;
    let answer = h
        .set(Setting::Soundcore(SoundcoreSetting::Flag(
            Flag::TouchTone,
            false,
        )))
        .await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let r = h.state.borrow().soundcore.clone().unwrap();
    let tone = r.flags.iter().find(|f| f.flag == Flag::TouchTone).unwrap();
    assert_eq!(tone.reading, confirmed(true, snapshot_at(1_300)));
}

#[tokio::test(start_paused = true)]
async fn no_report_is_not_confirmed_and_nothing_is_sent_again() {
    let mut h = start(&write_fixture(SET_TOUCH_TONE_OFF, None), None).await;
    h.init_done().await;
    h.at(1_000).await;
    let answer = h
        .set(Setting::Soundcore(SoundcoreSetting::Flag(
            Flag::TouchTone,
            false,
        )))
        .await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let r = h.state.borrow().soundcore.clone().unwrap();
    let tone = r.flags.iter().find(|f| f.flag == Flag::TouchTone).unwrap();
    let Some(WriteState::NotConfirmed {
        requested,
        last_confirmed,
    }) = tone.reading.value()
    else {
        panic!("not a not-confirmed write: {tone:?}");
    };
    assert_eq!((*requested, *last_confirmed), (false, true));
    // well past the reply wait: any re-send would be a write past the fixture's `out` lines
    h.at(20_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn auto_power_off_is_confirmed_by_the_report() {
    let report = state_with(|b| {
        b[154] = 1;
        b[155] = 0;
    });
    let mut h = start(&write_fixture(SET_POWER_OFF_10, Some(&report)), None).await;
    h.init_done().await;
    h.at(1_000).await;
    let answer = h
        .set(Setting::Soundcore(SoundcoreSetting::AutoPowerOff(
            SoundcoreAutoPowerOff::Minutes(10),
        )))
        .await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let r = h.state.borrow().soundcore.clone().unwrap();
    assert_eq!(
        r.auto_power_off,
        confirmed(SoundcoreAutoPowerOff::Minutes(10), snapshot_at(1_300))
    );
}

#[tokio::test(start_paused = true)]
async fn a_gesture_is_confirmed_by_the_report() {
    // single press on the left earbud does "next"; the byte keeps its high nibble
    let report = state_with(body_write(110, 0x03));
    let mut h = start(&write_fixture(SET_GESTURE_NEXT, Some(&report)), None).await;
    h.init_done().await;
    h.at(1_000).await;
    let button = Button {
        press: Press::Single,
        side: Side::Left,
    };
    let answer = h
        .set(Setting::Soundcore(SoundcoreSetting::Gesture {
            button,
            action: GestureAction::Next,
        }))
        .await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let r = h.state.borrow().soundcore.clone().unwrap();
    let g = r.gestures.iter().find(|g| g.button == button).unwrap();
    assert_eq!(
        g.reading,
        confirmed(
            Gesture {
                action: GestureAction::Next,
                raw: 0x03
            },
            snapshot_at(1_300)
        )
    );
}

#[tokio::test(start_paused = true)]
async fn a_noise_cycle_is_confirmed_by_the_report() {
    let report = state_with(body_write(125, 0x77));
    let mut h = start(&write_fixture(SET_CYCLE_ALL, Some(&report)), None).await;
    h.init_done().await;
    h.at(1_000).await;
    let all = CycleSet {
        noise_cancelling: true,
        transparency: true,
        normal: true,
    };
    let answer = h
        .set(Setting::Soundcore(SoundcoreSetting::NoiseCycle(all)))
        .await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let r = h.state.borrow().soundcore.clone().unwrap();
    assert_eq!(r.cycle, confirmed(all, snapshot_at(1_300)));
}

#[tokio::test(start_paused = true)]
async fn a_custom_equalizer_is_confirmed_by_the_report() {
    // the report carries the curve the SET carried
    let report = state_with(|b| {
        b[37] = 0xfe;
        b[38] = 0xfe;
        b[39..49].copy_from_slice(&CUSTOM_CHANNEL);
    });
    let mut h = start(&write_fixture(SET_EQ_CUSTOM, Some(&report)), None).await;
    h.init_done().await;
    h.at(1_000).await;
    let answer = h
        .set(Setting::Soundcore(SoundcoreSetting::EqCustom([
            3, 2, 1, 0, -1, -2, -3, 6,
        ])))
        .await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let r = h.state.borrow().soundcore.clone().unwrap();
    assert_eq!(
        r.equalizer,
        confirmed(
            EqState::Custom([30, 20, 10, 0, -10, -20, -30, 60]),
            snapshot_at(1_300)
        )
    );
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_sound_modes_push_confirms_a_sound_mode_write() {
    // the push (transparency, vocal, adaptive) arrives before our state request goes out; the
    // request is still sent once and its answer never comes
    let text = format!(
        "{}1000 out {SET_TRANSPARENCY}\n1100 in {MODES_PUSH}\n1250 out {OUT_STATE}\n",
        init()
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1_000).await;
    let answer = h
        .set(Setting::Soundcore(SoundcoreSetting::Ambient(
            AmbientMode::Transparency,
        )))
        .await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let r = h.state.borrow().soundcore.clone().unwrap();
    assert_eq!(
        r.ambient,
        confirmed(AmbientMode::Transparency, live_at(1_100))
    );
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn invalid_values_are_refused_and_send_nothing() {
    // the fixture ends with the init exchange: any write past it is a mismatch
    let mut h = start(&init(), None).await;
    h.init_done().await;
    h.at(1_000).await;
    let set = |setting: SoundcoreSetting| Setting::Soundcore(setting);
    // a manual level the earbuds do not take (plan: 0 is refused)
    assert_eq!(
        h.set(set(SoundcoreSetting::ManualLevel(0)))
            .await
            .await
            .unwrap(),
        Err(ApiError::InvalidValue {
            what: "manual noise cancelling level"
        })
    );
    // a cycle needs two modes
    assert_eq!(
        h.set(set(SoundcoreSetting::NoiseCycle(CycleSet {
            noise_cancelling: true,
            transparency: false,
            normal: false,
        })))
        .await
        .await
        .unwrap(),
        Err(ApiError::InvalidValue {
            what: "ambient cycle (needs two modes)"
        })
    );
    // a duration the model lacks
    assert_eq!(
        h.set(set(SoundcoreSetting::AutoPowerOff(
            SoundcoreAutoPowerOff::Minutes(45)
        )))
        .await
        .await
        .unwrap(),
        Err(ApiError::FeatureNotOnModel {
            feature: "this auto power off time",
            model: "Liberty 4 NC"
        })
    );
    // a band past the model's range
    assert_eq!(
        h.set(set(SoundcoreSetting::EqCustom([7, 0, 0, 0, 0, 0, 0, 0])))
            .await
            .await
            .unwrap(),
        Err(ApiError::InvalidValue {
            what: "equalizer band"
        })
    );
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn unnameable_requests_are_refused_and_send_nothing() {
    let mut h = start(&init(), None).await;
    h.init_done().await;
    h.at(1_000).await;
    let set = |setting: SoundcoreSetting| Setting::Soundcore(setting);
    // an action we cannot name
    assert_eq!(
        h.set(set(SoundcoreSetting::Gesture {
            button: Button {
                press: Press::Long,
                side: Side::Right
            },
            action: GestureAction::Unknown(9),
        }))
        .await
        .await
        .unwrap(),
        Err(ApiError::InvalidValue {
            what: "gesture action"
        })
    );
    // another brand's setting
    assert_eq!(
        h.set(Setting::Dsee(true)).await.await.unwrap(),
        Err(ApiError::FeatureNotOnModel {
            feature: "settings of another brand",
            model: "Liberty 4 NC"
        })
    );
    // an unknown preset is never sent
    assert_eq!(
        h.set(set(SoundcoreSetting::EqPreset(EqPreset::Unknown(999))))
            .await
            .await
            .unwrap(),
        Err(ApiError::InvalidValue {
            what: "equalizer preset"
        })
    );
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    // and no reading is left pending by a refusal
    let r = h.state.borrow().soundcore.clone().unwrap();
    assert!(matches!(
        r.manual_level.value(),
        Some(WriteState::Confirmed(3))
    ));
}

#[tokio::test(start_paused = true)]
async fn nothing_can_be_written_before_the_device_has_reported() {
    let text = format!("# provenance: derived-upstream\n100 out {OUT_STATE}\n");
    let h = start(&text, None).await;
    h.at(200).await;
    // the state request is unanswered: the write waits for its reply wait, then finds nothing
    // to build on
    let answer = h
        .set(Setting::Soundcore(SoundcoreSetting::Flag(
            Flag::TouchTone,
            false,
        )))
        .await;
    assert_eq!(
        answer.await.unwrap(),
        Err(ApiError::StateUnknown { feature: "setting" })
    );
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn another_layout_cannot_be_written() {
    let state = frame_hex(0x0101, vec![0; 158]);
    let text = format!(
        "# provenance: derived-upstream\n100 out {OUT_STATE}\n140 in {state}\n350 out {OUT_LDAC}\n"
    );
    let mut h = start(&text, None).await;
    h.until("the state", |s| {
        matches!(s.firmware, Reading::Unsupported { .. })
    })
    .await;
    h.at(1_000).await;
    let answer = h
        .set(Setting::Soundcore(SoundcoreSetting::Flag(
            Flag::TouchTone,
            false,
        )))
        .await;
    assert!(matches!(
        answer.await.unwrap(),
        Err(ApiError::NotSupported { .. })
    ));
}

#[tokio::test(start_paused = true)]
async fn a_second_setting_during_a_write_is_refused() {
    let mut h = start(&write_fixture(SET_TOUCH_TONE_OFF, None), None).await;
    h.init_done().await;
    h.at(1_000).await;
    let first = h
        .set(Setting::Soundcore(SoundcoreSetting::Flag(
            Flag::TouchTone,
            false,
        )))
        .await;
    let second = h
        .set(Setting::Soundcore(SoundcoreSetting::Flag(
            Flag::GamingMode,
            true,
        )))
        .await;
    assert_eq!(second.await.unwrap(), Err(ApiError::WritePending));
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
}

#[tokio::test(start_paused = true)]
async fn a_link_drop_during_a_write_is_not_confirmed() {
    let mut h = start(&write_fixture(SET_TOUCH_TONE_OFF, None), Some(1_400)).await;
    h.init_done().await;
    h.at(1_000).await;
    let answer = h
        .set(Setting::Soundcore(SoundcoreSetting::Flag(
            Flag::TouchTone,
            false,
        )))
        .await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let (s, _, _) = h.ended().await;
    let r = s.soundcore.unwrap();
    let tone = r.flags.iter().find(|f| f.flag == Flag::TouchTone).unwrap();
    assert!(matches!(
        tone.reading,
        Reading::Value {
            value: WriteState::NotConfirmed { .. },
            freshness: Freshness::Stale { .. }
        }
    ));
}
