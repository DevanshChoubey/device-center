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
    // LDAC does not answer, so the host list is asked for 1500 ms after the state
    // (soundcoreSocket.js :162-166, c7d169b)
    let text = format!(
        "# provenance: derived-upstream\n100 out {OUT_STATE}\n140 in {state}\n350 out {OUT_LDAC}\n1640 out {OUT_HOSTS}\n"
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
    // the write is in flight (its SET went out) once its reading is pending; a setting asked
    // for before that is held until the session is free instead
    h.until("pending", |s| {
        s.soundcore.as_ref().is_some_and(|r| {
            r.flags.iter().any(|f| {
                f.flag == Flag::TouchTone
                    && matches!(f.reading.value(), Some(WriteState::Pending { .. }))
            })
        })
    })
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

// derived-upstream: soundcoreConfig.js encodeSoundModes :102-113, c7d169b: the modes of
// `MODES_PUSH` (transparency mode vocal, adaptive level 2, manual level 3) with the ambient mode
// set to noise cancelling. Same byte sum as `SET_TRANSPARENCY` (one byte lower, one higher), so
// the same checksum.
const SET_NC_AFTER_PUSH: &str = "08 ee 00 00 00 06 81 11 00 00 32 01 01 00 01 00 c3";
// the same with the manual level the device reported as 0 (byte 1 is 0x02) and ambient
// transparency: checksum 0xc3 less the 0x30 of the level
const SET_TRANSPARENCY_LEVEL_0: &str = "08 ee 00 00 00 06 81 11 00 01 02 00 01 00 01 00 93";

fn touch_tone_off() -> Setting {
    Setting::Soundcore(SoundcoreSetting::Flag(Flag::TouchTone, false))
}

#[tokio::test(start_paused = true)]
async fn a_frame_before_the_set_cannot_confirm_it() {
    // review C1: init ends with the host list request at 600, so the SET waits until 850. A
    // state that shows the value arrives at 800, before the SET; the device sends nothing after
    // it, so the write is not confirmed.
    let report = state_with(body_write(144, 0));
    let text = format!(
        "{}800 in {report}\n850 out {SET_TOUCH_TONE_OFF}\n1100 out {OUT_STATE}\n",
        init()
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(700).await;
    let answer = h.set(touch_tone_off()).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_frame_before_the_set_cannot_end_the_write_early() {
    // review C1: a state of the old value arrives at 800; the answer must wait for the reply to
    // our own state request, which shows the value applied
    let report = state_with(body_write(144, 0));
    let text = format!(
        "{}800 in {STATE}\n850 out {SET_TOUCH_TONE_OFF}\n1100 out {OUT_STATE}\n1150 in {report}\n",
        init()
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(700).await;
    let answer = h.set(touch_tone_off()).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let r = h.state.borrow().soundcore.clone().unwrap();
    let tone = r.flags.iter().find(|f| f.flag == Flag::TouchTone).unwrap();
    assert_eq!(tone.reading, confirmed(false, snapshot_at(1_150)));
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_push_in_the_gap_is_carried_into_the_set() {
    // review C1: the push at 800 (transparency mode vocal) is newer than the readings the
    // write was asked on; the SET must carry it, not revert it
    let report = state_with(|body| body[126..133].copy_from_slice(&[0, 0x32, 1, 1, 0, 1, 0]));
    let text = format!(
        "{}800 in {MODES_PUSH}\n850 out {SET_NC_AFTER_PUSH}\n1100 out {OUT_STATE}\n1150 in {report}\n",
        init()
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(700).await;
    let answer = h
        .set(Setting::Soundcore(SoundcoreSetting::Ambient(
            AmbientMode::NoiseCancelling,
        )))
        .await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_reported_level_of_0_is_carried_back_as_reported() {
    // review I2: upstream sends its stored modes back unchanged (`_toggle1ButtonClicked`,
    // soundcoreDevice.js:325-334), so a level of 0 the device reported is not refused
    let level0 = |body: &mut Vec<u8>| body[127] = 0x02;
    let mut after = state_body();
    level0(&mut after);
    after[126] = 1;
    let report = frame_hex(0x0101, after);
    let text = format!(
        "{}1000 out {SET_TRANSPARENCY_LEVEL_0}\n1250 out {OUT_STATE}\n1300 in {report}\n",
        init().replace(STATE, &{
            let mut body = state_body();
            level0(&mut body);
            frame_hex(0x0101, body)
        })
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
    assert_eq!(r.manual_level, confirmed(0, snapshot_at(1_300)));
    // a level the user types is still 1 to 5
    let answer = h
        .set(Setting::Soundcore(SoundcoreSetting::ManualLevel(0)))
        .await;
    assert_eq!(
        answer.await.unwrap(),
        Err(ApiError::InvalidValue {
            what: "manual noise cancelling level"
        })
    );
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_sound_mode_write_is_refused_while_a_byte_of_the_block_is_invalid() {
    // review I3: wind noise 2 is an `InvalidValue`; the write would have to guess the byte
    let mut body = state_body();
    body[130] = 2;
    let text = init().replace(STATE, &frame_hex(0x0101, body));
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1_000).await;
    let answer = h
        .set(Setting::Soundcore(SoundcoreSetting::Ambient(
            AmbientMode::Transparency,
        )))
        .await;
    assert_eq!(
        answer.await.unwrap(),
        Err(ApiError::StateUnknown {
            feature: "noise control"
        })
    );
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// The fixture of two touch-tone writes: the first gets no reply and ends at 6250; the second
/// is asked for at 6300.
fn two_writes(rest: &str) -> String {
    format!(
        "{}1000 out {SET_TOUCH_TONE_OFF}\n1250 out {OUT_STATE}\n6300 out {SET_TOUCH_TONE_OFF}\n{rest}",
        init()
    )
}

#[tokio::test(start_paused = true)]
async fn a_late_reply_to_an_expired_request_does_not_confirm_a_later_write() {
    // review M1: the reply to the first write's state request (asked at 1250) comes at 6400,
    // after its wait, while the second write is in flight. It may predate the second SET, so it
    // cannot confirm it.
    let late = state_with(body_write(144, 0));
    let text = two_writes(&format!("6400 in {late}\n6550 out {OUT_STATE}\n"));
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1_000).await;
    let first = h.set(touch_tone_off()).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(6_300).await;
    let second = h.set(touch_tone_off()).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(20_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn the_reply_to_its_own_request_confirms_after_a_late_reply() {
    let late = state_with(body_write(144, 0));
    let text = two_writes(&format!(
        "6400 in {late}\n6550 out {OUT_STATE}\n6600 in {late}\n"
    ));
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1_000).await;
    let first = h.set(touch_tone_off()).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(6_300).await;
    let second = h.set(touch_tone_off()).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
    h.at(20_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: soundcoreSocket.js setFlag :255-259 (gaming mode is command `10 85`, one body
// byte), buildPacket, c7d169b; checksum summed by hand.
const SET_GAMING_ON: &str = "08 ee 00 00 00 10 85 0b 00 01 97";

#[tokio::test(start_paused = true)]
async fn a_reply_owed_to_a_refresh_does_not_confirm_a_write() {
    // re-review I-N1, probe A. The first write's read-back (1250) gets no reply in time. A
    // refresh at 6300 is answered at 6350 by the late reply to that read-back, so the reply to
    // the refresh itself is still owed when the second write's SET goes out (7050). It arrives
    // at 7100, composed before the SET, and nothing comes after it.
    let late = state_with(body_write(144, 0));
    let text = format!(
        "{}1000 out {SET_TOUCH_TONE_OFF}\n1250 out {OUT_STATE}\n6300 out {OUT_STATE}\n6350 in {late}\n\
         6550 out {OUT_LDAC}\n6600 in {LDAC_OFF}\n6800 out {OUT_HOSTS}\n6850 in {HOSTS}\n\
         7050 out {SET_TOUCH_TONE_OFF}\n7100 in {late}\n7300 out {OUT_STATE}\n",
        init()
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1_000).await;
    let first = h.set(touch_tone_off()).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(6_300).await;
    h.refresh().await;
    h.at(7_000).await;
    let second = h.set(touch_tone_off()).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(20_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn two_late_replies_do_not_confirm_a_third_write() {
    // re-review I-N1, probe B. The read-backs of the first two writes (1250, 6550) get no
    // reply in time; both replies arrive before the third write's own read-back request.
    let late = state_with(body_write(144, 0));
    let text = format!(
        "{}1000 out {SET_TOUCH_TONE_OFF}\n1250 out {OUT_STATE}\n6300 out {SET_TOUCH_TONE_OFF}\n\
         6550 out {OUT_STATE}\n11600 out {SET_TOUCH_TONE_OFF}\n11700 in {late}\n11750 in {late}\n\
         11850 out {OUT_STATE}\n",
        init()
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1_000).await;
    let first = h.set(touch_tone_off()).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(6_300).await;
    let second = h.set(touch_tone_off()).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(11_600).await;
    let third = h.set(touch_tone_off()).await;
    assert_eq!(third.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(30_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_dropped_read_back_is_forgotten_after_30_seconds() {
    // re-review I-N1 and N4, brief amendment 2 (2026-12-01): the first read-back (1250, wait
    // ends 6250) never comes. A write inside 30 s of that cannot tell its own reply from the
    // owed one and is not confirmed; its own read-back (6550, wait ends 11550) is owed in turn.
    // Both are forgotten 30 s after their wait ends (36250, 41550), so a write at 45000 is
    // confirmed by its own reply.
    let report = state_with(body_write(144, 0));
    let text = format!(
        "{}1000 out {SET_TOUCH_TONE_OFF}\n1250 out {OUT_STATE}\n6300 out {SET_TOUCH_TONE_OFF}\n\
         6550 out {OUT_STATE}\n6600 in {report}\n45000 out {SET_TOUCH_TONE_OFF}\n45250 out {OUT_STATE}\n\
         45300 in {report}\n",
        init()
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1_000).await;
    let first = h.set(touch_tone_off()).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(6_300).await;
    let second = h.set(touch_tone_off()).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(45_000).await;
    let third = h.set(touch_tone_off()).await;
    assert_eq!(third.await.unwrap(), Ok(WriteOutcome::Confirmed));
    h.at(60_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_setting_asked_during_the_gap_is_queued_and_runs_after_the_first_write() {
    // re-review N5: both settings arrive at 700, before the first SET (850). The second is held
    // until the first is answered, then built on the readings of the first's read-back.
    let text = format!(
        "{}850 out {SET_TOUCH_TONE_OFF}\n1100 out {OUT_STATE}\n1150 in {}\n\
         1350 out {SET_GAMING_ON}\n1600 out {OUT_STATE}\n1650 in {}\n",
        init(),
        state_with(body_write(144, 0)),
        {
            let mut b = state_body();
            b[144] = 0;
            b[143] = 1;
            frame_hex(0x0101, b)
        }
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(700).await;
    let first = h.set(touch_tone_off()).await;
    let second = h
        .set(Setting::Soundcore(SoundcoreSetting::Flag(
            Flag::GamingMode,
            true,
        )))
        .await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// The init exchange, then a write at 1000 whose read-back (1250) is dropped, then `rest`.
fn dropped_read_back(rest: &str) -> String {
    format!(
        "{}1000 out {SET_TOUCH_TONE_OFF}\n1250 out {OUT_STATE}\n{rest}",
        init()
    )
}

#[tokio::test(start_paused = true)]
async fn a_forgotten_debt_is_not_paid_off_by_the_reply_to_a_refresh() {
    // re-review 2 I-R1, case (a). The read-back at 1250 (wait ends 6250) never comes and is
    // forgotten at 36250. The refresh at 40000 is answered at once (40050); that reply is its
    // own, not the forgotten one's, so the write at 41000 is confirmed by its own reply.
    let on = state_with(body_write(144, 0));
    let text = dropped_read_back(&format!(
        "40000 out {OUT_STATE}\n40050 in {STATE}\n40300 out {OUT_LDAC}\n40350 in {LDAC_OFF}\n\
         40550 out {OUT_HOSTS}\n40600 in {HOSTS}\n41000 out {SET_TOUCH_TONE_OFF}\n\
         41250 out {OUT_STATE}\n41300 in {on}\n"
    ));
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1_000).await;
    let first = h.set(touch_tone_off()).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(40_000).await;
    h.refresh().await;
    h.at(41_000).await;
    let second = h.set(touch_tone_off()).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
    h.at(60_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn after_a_dropped_reply_the_third_write_at_52_seconds_is_confirmed() {
    // re-review 2 I-R1, case (b): writes at 10, 45 and 52 s, each answered 50 ms after its
    // read-back request. The entry of the write at 10 s is forgotten at 45250, before the reply
    // at 45300, which therefore belongs to the write at 45 s; the write at 52 s is confirmed.
    // The write at 45 s is inside the 30 s window of the 10 s entry and may stay not confirmed.
    let on = state_with(body_write(144, 0));
    let text = dropped_read_back(&format!(
        "10000 out {SET_TOUCH_TONE_OFF}\n10250 out {OUT_STATE}\n10300 in {on}\n\
         45000 out {SET_TOUCH_TONE_OFF}\n45250 out {OUT_STATE}\n45300 in {on}\n\
         52000 out {SET_TOUCH_TONE_OFF}\n52250 out {OUT_STATE}\n52300 in {on}\n"
    ));
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1_000).await;
    let first = h.set(touch_tone_off()).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let mut outcomes = Vec::new();
    for at in [10_000, 45_000, 52_000] {
        h.at(at).await;
        let answer = h.set(touch_tone_off()).await;
        outcomes.push(answer.await.unwrap());
    }
    assert_eq!(outcomes[2], Ok(WriteOutcome::Confirmed));
    h.at(70_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn refreshes_every_20_seconds_do_not_keep_a_dropped_reply_owed() {
    // brief amendment 3: one dropped read-back (1250, wait ends 6250, forgotten 36250), then
    // refreshes at 20 s and 40 s, each answered at once. A reply that pays off an owed entry
    // hands its forget time to the entry behind it, so the refresh at 20 s does not stay owed
    // past 36250 and the write at 41 s, answered at once, is confirmed.
    let on = state_with(body_write(144, 0));
    let refresh = |at: u32| {
        format!(
            "{at}000 out {OUT_STATE}\n{at}050 in {STATE}\n{at}300 out {OUT_LDAC}\n{at}350 in {LDAC_OFF}\n\
             {at}550 out {OUT_HOSTS}\n{at}600 in {HOSTS}\n"
        )
    };
    let text = dropped_read_back(&format!(
        "{}{}41000 out {SET_TOUCH_TONE_OFF}\n41250 out {OUT_STATE}\n41300 in {on}\n",
        refresh(20),
        refresh(40)
    ));
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1_000).await;
    let first = h.set(touch_tone_off()).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(20_000).await;
    h.refresh().await;
    h.at(40_000).await;
    h.refresh().await;
    h.at(41_000).await;
    let second = h.set(touch_tone_off()).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
    h.at(60_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
