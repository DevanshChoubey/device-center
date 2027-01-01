//! Writes: refused before a byte is sent, or sent once and confirmed by asking for the state.

use dc_core::WriteState;
use dc_protocol::soundcore::eq::{EqPreset, EqState};
use dc_protocol::soundcore::messages::{
    AmbientMode, CycleSet, Gesture, GestureAction, SoundcoreAutoPowerOff,
};
use dc_protocol::soundcore::models::{Button, Flag, Press, Side};

use std::fmt::Write as _;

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
// the same, setAmbientCycle :308-310 with all three modes; the half for one earbud alone stays as the
// fixture state reported it (0x33), see the protocol crate's `the_cycle_for_one_earbud_is_kept`
const SET_CYCLE_ALL: &str = "08 ee 00 00 00 06 82 0b 00 37 c0";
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
    // the state is read again while it has the old value (`read_back.rs`), and it keeps it
    let mut text = write_fixture(SET_TOUCH_TONE_OFF, Some(STATE));
    for asked in [1_800, 2_850, 4_900] {
        let at = asked + 50;
        let _ = writeln!(text, "{asked} out {OUT_STATE}\n{at} in {STATE}");
    }
    let mut h = start(&text, None).await;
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
    assert_eq!(
        tone.reading,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: false,
                last_confirmed: true,
            },
            freshness: snapshot_at(4_950),
        }
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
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
                raw: 0x03,
                alone: false
            },
            snapshot_at(1_300)
        )
    );
}

#[tokio::test(start_paused = true)]
async fn a_noise_cycle_is_confirmed_by_the_report() {
    let report = state_with(body_write(125, 0x37));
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
    // the two repeats: see `repeats.rs`
    let text = format!(
        "# provenance: derived-upstream\n100 out {OUT_STATE}\n1600 out {OUT_STATE}\n3100 out {OUT_STATE}\n"
    );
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

// The late reply to the first write's read-back still shows the old value. It is not the answer to
// the second write, which waits on, whatever that reply shows. The frames are those of the tests above.
#[tokio::test(start_paused = true)]
async fn a_late_reply_with_the_old_value_leaves_the_write_waiting() {
    let own = state_with(body_write(144, 0));
    let text = two_writes(&format!(
        "6400 in {STATE}\n6550 out {OUT_STATE}\n6600 in {own}\n"
    ));
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1_000).await;
    let first = h.set(touch_tone_off()).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(6_300).await;
    let second = h.set(touch_tone_off()).await;
    h.at(6_450).await;
    let r = h.state.borrow().soundcore.clone().unwrap();
    let tone = r.flags.iter().find(|f| f.flag == Flag::TouchTone).unwrap();
    assert!(
        matches!(tone.reading.value(), Some(WriteState::Pending { .. })),
        "{tone:?}"
    );
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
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
    // The entry of the 10 s write inherits the forget time of the dropped one (36250) and is
    // pruned before the write at 45 s, which its own reply confirms.
    assert_eq!(
        outcomes,
        [
            Ok(WriteOutcome::NotConfirmed),
            Ok(WriteOutcome::Confirmed),
            Ok(WriteOutcome::Confirmed)
        ]
    );
    h.at(70_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn refreshes_every_20_seconds_do_not_keep_a_dropped_reply_owed() {
    // brief amendment 3: one dropped read-back (1250, wait ends 6250, forgotten 36250), then
    // refreshes at 20 s and 40 s, each answered at once. A reply that pays off an owed entry
    // hands its forget time to the entry behind it, so the refresh at 20 s does not stay owed
    // past 36250. Under amendment 3b that refresh entry is a ghost until 55000 (its natural
    // forget time), so the write at 41 s, answered at once, is `NotConfirmed` (was `Confirmed`
    // under amendment 3 alone); the write at 56 s is `Confirmed`.
    let on = state_with(body_write(144, 0));
    let refresh = |at: u32| {
        format!(
            "{at}000 out {OUT_STATE}\n{at}050 in {STATE}\n{at}300 out {OUT_LDAC}\n{at}350 in {LDAC_OFF}\n\
             {at}550 out {OUT_HOSTS}\n{at}600 in {HOSTS}\n"
        )
    };
    let text = dropped_read_back(&format!(
        "{}{}41000 out {SET_TOUCH_TONE_OFF}\n41250 out {OUT_STATE}\n41300 in {on}\n\
         56000 out {SET_TOUCH_TONE_OFF}\n56250 out {OUT_STATE}\n56300 in {on}\n",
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
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(56_000).await;
    let third = h.set(touch_tone_off()).await;
    assert_eq!(third.await.unwrap(), Ok(WriteOutcome::Confirmed));
    h.at(70_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// Brief amendment 3: writes at the given times after a dropped read-back at 1250, each
/// answered 50 ms after its read-back request. Returns the outcomes.
async fn writes_after_a_drop(times: &[u64]) -> Vec<Result<WriteOutcome, ApiError>> {
    let on = state_with(body_write(144, 0));
    let mut rest = String::new();
    for t in times {
        let _ = write!(
            rest,
            "{t} out {SET_TOUCH_TONE_OFF}\n{} out {OUT_STATE}\n{} in {on}\n",
            t.saturating_add(250),
            t.saturating_add(300)
        );
    }
    let mut h = start(&dropped_read_back(&rest), None).await;
    h.init_done().await;
    h.at(1_000).await;
    let first = h.set(touch_tone_off()).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let mut outcomes = Vec::new();
    for at in times {
        h.at(*at).await;
        let answer = h.set(touch_tone_off()).await;
        outcomes.push(answer.await.unwrap());
    }
    h.at(times.last().copied().unwrap_or(0).saturating_add(20_000))
        .await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    outcomes
}

#[tokio::test(start_paused = true)]
async fn writes_at_10_and_40_seconds_after_a_drop_are_quarantined_until_the_ghost_lapses() {
    // brief amendment 3 pin (re-review 3 N-1), in the stricter form of amendment 3b: the entry
    // of the 10 s write inherits 36250 and is a ghost until 45250, so the 40 s write is
    // `NotConfirmed` (was `Confirmed` under amendment 3 alone). The quarantined 40 s write
    // leaves a short ghost until 50250 (its window end plus one reply wait, ruling 3b-d), so
    // the write at 50 s is `NotConfirmed` too (was `Confirmed`) and the write at 60 s is
    // `Confirmed`.
    assert_eq!(
        writes_after_a_drop(&[10_000, 40_000, 50_000, 60_000]).await,
        [
            Ok(WriteOutcome::NotConfirmed),
            Ok(WriteOutcome::NotConfirmed),
            Ok(WriteOutcome::NotConfirmed),
            Ok(WriteOutcome::Confirmed)
        ]
    );
}

/// A refresh answered on the way: three frames, as `init` does.
fn refresh_script(at: u32) -> String {
    format!(
        "{at}000 out {OUT_STATE}\n{at}050 in {STATE}\n{at}300 out {OUT_LDAC}\n{at}350 in {LDAC_OFF}\n\
         {at}550 out {OUT_HOSTS}\n{at}600 in {HOSTS}\n"
    )
}

/// G4 and G5 (re-review 3 C-1, brief amendments 3a and 3b): the read-back of the write at 1 s
/// (GET at 1250) is answered late at 21 s and the refresh at 20 s (entry handed 36250, a ghost
/// until 55000) is answered late, `late`, either after the SET and before the write's own GET
/// (`after_get` false: it pays off nothing) or after the GET (it pays off the write's own
/// entry, and the wire cannot tell them apart). The write at `at` is then answered by `own`.
async fn late_refresh_reply(
    at: u64,
    after_get: bool,
    late: &str,
    own: &str,
) -> Result<WriteOutcome, ApiError> {
    let (late_at, get_at, own_at) = if after_get {
        (
            at.saturating_add(280),
            at.saturating_add(250),
            at.saturating_add(300),
        )
    } else {
        (
            at.saturating_add(100),
            at.saturating_add(250),
            at.saturating_add(300),
        )
    };
    let (first, second) = if after_get {
        (
            format!("{get_at} out {OUT_STATE}\n{late_at} in {late}\n"),
            "",
        )
    } else {
        (
            format!("{late_at} in {late}\n{get_at} out {OUT_STATE}\n"),
            "",
        )
    };
    let text = dropped_read_back(&format!(
        "20000 out {OUT_STATE}\n21000 in {STATE}\n21250 out {OUT_LDAC}\n21300 in {LDAC_OFF}\n\
         21500 out {OUT_HOSTS}\n21550 in {HOSTS}\n\
         {at} out {SET_TOUCH_TONE_OFF}\n{first}{own_at} in {own}\n{second}"
    ));
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1_000).await;
    let write = h.set(touch_tone_off()).await;
    assert_eq!(write.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(20_000).await;
    h.refresh().await;
    h.at(at).await;
    let write = h.set(touch_tone_off()).await;
    let outcome = write.await.unwrap();
    h.at(at.saturating_add(20_000)).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    outcome
}

#[tokio::test(start_paused = true)]
async fn a_late_reply_showing_the_target_does_not_confirm_a_refused_write() {
    // G4: the late reply shows touch tone off, the device refused the SET (its own read-back
    // shows on).
    let off = state_with(body_write(144, 0));
    assert_eq!(
        late_refresh_reply(37_000, false, &off, STATE).await,
        Ok(WriteOutcome::NotConfirmed)
    );
}

#[tokio::test(start_paused = true)]
async fn a_late_reply_after_the_read_back_request_does_not_confirm_a_refused_write() {
    // G4 variant (brief amendment 3b): the late reply lands after the write's own GET, so it
    // pays off the write's own entry. The ghost of the refresh is live until 55000: no
    // confirmation.
    let off = state_with(body_write(144, 0));
    assert_eq!(
        late_refresh_reply(37_000, true, &off, STATE).await,
        Ok(WriteOutcome::NotConfirmed)
    );
}

#[tokio::test(start_paused = true)]
async fn a_late_reply_showing_the_old_value_does_not_decide_an_applied_write_inside_a_ghost() {
    // G5 inside a live ghost (brief amendment 3b): not confirmed although the device applied it.
    let off = state_with(body_write(144, 0));
    assert_eq!(
        late_refresh_reply(37_000, false, STATE, &off).await,
        Ok(WriteOutcome::NotConfirmed)
    );
}

#[tokio::test(start_paused = true)]
async fn the_same_applied_write_is_confirmed_after_the_ghost_lapses() {
    // G5 after the ghost lapsed (55000): the late reply pays off nothing, the write's own reply
    // decides, and it is confirmed.
    let off = state_with(body_write(144, 0));
    assert_eq!(
        late_refresh_reply(56_000, false, STATE, &off).await,
        Ok(WriteOutcome::Confirmed)
    );
}

#[tokio::test(start_paused = true)]
async fn a_refresh_reply_after_the_set_does_not_confirm_when_the_own_reply_never_comes() {
    // probe X: refresh at 32 s (due 37000, entry inherits 36250 from the paid dropped entry),
    // write at 36300, the refresh's reply (target value, composed before the SET) at 36400, the
    // write's own read-back at 36550 is never answered.
    let off = state_with(body_write(144, 0));
    let text = dropped_read_back(&format!(
        "{}36300 out {SET_TOUCH_TONE_OFF}\n36400 in {off}\n36550 out {OUT_STATE}\n",
        refresh_script(32)
    ));
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1_000).await;
    let first = h.set(touch_tone_off()).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(32_000).await;
    h.refresh().await;
    h.at(36_300).await;
    let second = h.set(touch_tone_off()).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(50_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn two_dropped_replies_then_a_late_one_do_not_confirm_a_write() {
    // re-review 3, two drops: the read-back at 1250 (due 6250) and the one of the write at 10 s
    // (GET 10250, due 15250) get no reply in their waits; the first answers late at 20 s; the
    // write at 37 s sees the second one's reply (target value, 21.85 s late) at 37100 and no
    // reply of its own.
    let off = state_with(body_write(144, 0));
    let text = dropped_read_back(&format!(
        "10000 out {SET_TOUCH_TONE_OFF}\n10250 out {OUT_STATE}\n20000 in {off}\n\
         37000 out {SET_TOUCH_TONE_OFF}\n37100 in {off}\n37250 out {OUT_STATE}\n"
    ));
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1_000).await;
    let first = h.set(touch_tone_off()).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(10_000).await;
    let second = h.set(touch_tone_off()).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(37_000).await;
    let third = h.set(touch_tone_off()).await;
    assert_eq!(third.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(60_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn the_prune_before_a_pay_off_keeps_a_forgotten_entry_from_hiding_a_live_one() {
    // re-review 3 I-1 (M2): the dropped read-back is forgotten at 36250; a refresh at 37 s gets
    // no reply (forgotten 72 s); a refresh at 43 s is answered. Its reply must pay off the 37 s
    // entry, not the forgotten one, or the 43 s entry would stay owed to 78 s and the write at
    // 79 s (after the ghost of the 43 s entry lapsed at 78000) would not be confirmed: its own
    // reply would pay off a forgotten entry instead.
    let on = state_with(body_write(144, 0));
    let text = dropped_read_back(&format!(
        "37000 out {OUT_STATE}\n{}79000 out {SET_TOUCH_TONE_OFF}\n79250 out {OUT_STATE}\n79300 in {on}\n",
        refresh_script(43)
    ));
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1_000).await;
    let first = h.set(touch_tone_off()).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(37_000).await;
    h.refresh().await;
    h.at(43_000).await;
    h.refresh().await;
    h.at(79_000).await;
    let write = h.set(touch_tone_off()).await;
    assert_eq!(write.await.unwrap(), Ok(WriteOutcome::Confirmed));
    h.at(95_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn writes_every_15_seconds_after_a_drop_heal_by_80_seconds() {
    // brief ruling 3b-c: one read-back dropped at 1250, then writes every 15 s from 35 s, each
    // answered at once. The write's own entry inherits the drop's forget time and is a ghost
    // until its natural forget time, so the writes at 35, 50 and 65 s are `NotConfirmed` (the
    // last ghost lapses at 70250) and the write at 80 s is `Confirmed`: a heal bound of up to
    // about 70 s after the drop.
    assert_eq!(
        writes_after_a_drop(&[35_000, 50_000, 65_000, 80_000]).await,
        [
            Ok(WriteOutcome::NotConfirmed),
            Ok(WriteOutcome::NotConfirmed),
            Ok(WriteOutcome::NotConfirmed),
            Ok(WriteOutcome::Confirmed)
        ]
    );
}

/// A push of the modes of `MODES_PUSH` with the ambient mode set to noise cancelling, so it does
/// not show the target of `SET_TRANSPARENCY`. derived-upstream: the bytes of `MODES_PUSH`
/// (soundcoreConfig.js decode of `06 01`, c7d169b) with byte 0 of the body 0x00 and the checksum
/// one lower.
const MODES_PUSH_NC: &str = "09 ff 00 00 01 06 01 11 00 00 32 01 01 00 01 00 56";

/// A sound-modes write at 37 s while the refresh at 20 s is a ghost (until 55000): the push
/// arrives at 37100. Returns the outcome and the ambient reading afterwards.
async fn push_inside_a_ghost(
    push: &str,
) -> (
    Result<WriteOutcome, ApiError>,
    Reading<WriteState<AmbientMode>>,
) {
    let text = dropped_read_back(&format!(
        "20000 out {OUT_STATE}\n21000 in {STATE}\n21250 out {OUT_LDAC}\n21300 in {LDAC_OFF}\n\
         21500 out {OUT_HOSTS}\n21550 in {HOSTS}\n\
         37000 out {SET_TRANSPARENCY}\n37100 in {push}\n37250 out {OUT_STATE}\n"
    ));
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1_000).await;
    let first = h.set(touch_tone_off()).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(20_000).await;
    h.refresh().await;
    h.at(37_000).await;
    let write = h
        .set(Setting::Soundcore(SoundcoreSetting::Ambient(
            AmbientMode::Transparency,
        )))
        .await;
    let outcome = write.await.unwrap();
    h.at(60_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    let ambient = h.state.borrow().soundcore.clone().unwrap().ambient;
    (outcome, ambient)
}

#[tokio::test(start_paused = true)]
async fn a_push_equal_to_the_target_confirms_a_write_inside_a_ghost() {
    // PR #105 re-review ruling 2: the quarantine covers replies only; a push is never a reply.
    assert_eq!(
        push_inside_a_ghost(MODES_PUSH).await,
        (
            Ok(WriteOutcome::Confirmed),
            confirmed(AmbientMode::Transparency, live_at(37_100))
        )
    );
}

#[tokio::test(start_paused = true)]
async fn a_push_of_another_value_does_not_confirm_a_write_inside_a_ghost() {
    // The mirror: the push shows noise cancelling, so the write ends `NotConfirmed` and the
    // reading shows what the device reported.
    assert_eq!(
        push_inside_a_ghost(MODES_PUSH_NC).await,
        (
            Ok(WriteOutcome::NotConfirmed),
            Reading::Value {
                value: WriteState::NotConfirmed {
                    requested: AmbientMode::Transparency,
                    last_confirmed: AmbientMode::NoiseCancelling,
                },
                freshness: live_at(37_100),
            }
        )
    );
}

#[tokio::test(start_paused = true)]
async fn a_late_own_reply_does_not_confirm_a_retry_after_a_quarantined_write() {
    // brief ruling 3b-d. The refresh at 20 s is a ghost until 55000. The write at 50 s (GET
    // 50250, window ends 55250) gets the ghost's late reply at 50300; it pays off the write's
    // entry and is quarantined. The write's own reply, 6 s past its window (61250), arrives
    // during a same-mode retry at 58 s (GET 58250) that the device refused: it shows the target,
    // which the old write had applied, and must not confirm the retry.
    let off = state_with(body_write(144, 0));
    let text = dropped_read_back(&format!(
        "20000 out {OUT_STATE}\n21000 in {STATE}\n21250 out {OUT_LDAC}\n21300 in {LDAC_OFF}\n\
         21500 out {OUT_HOSTS}\n21550 in {HOSTS}\n\
         50000 out {SET_TOUCH_TONE_OFF}\n50250 out {OUT_STATE}\n50300 in {STATE}\n\
         58000 out {SET_TOUCH_TONE_OFF}\n58250 out {OUT_STATE}\n61250 in {off}\n"
    ));
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1_000).await;
    let first = h.set(touch_tone_off()).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(20_000).await;
    h.refresh().await;
    h.at(50_000).await;
    let write = h.set(touch_tone_off()).await;
    assert_eq!(write.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(58_000).await;
    let retry = h.set(touch_tone_off()).await;
    assert_eq!(retry.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(80_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// Ruling 3b-e: one dropped read-back, then a write every `step` ms from 35 s up to 100 s. The
/// time of the first `Confirmed`, and whether every write before it was `NotConfirmed`.
async fn first_confirmed_with_a_write_every(step: u64) -> Option<u64> {
    let times: Vec<u64> = (0..64)
        .map(|i: u64| 35_000_u64.saturating_add(i.saturating_mul(step)))
        .take_while(|t| *t <= 100_000)
        .collect();
    let outcomes = writes_after_a_drop(&times).await;
    let first = outcomes
        .iter()
        .position(|outcome| *outcome == Ok(WriteOutcome::Confirmed))?;
    assert!(
        outcomes
            .iter()
            .take(first)
            .all(|outcome| *outcome == Ok(WriteOutcome::NotConfirmed))
    );
    times.get(first).copied()
}

#[tokio::test(start_paused = true)]
async fn writes_every_8_seconds_after_a_drop_heal_at_83_seconds() {
    // brief ruling 3b-e: short ghosts never chain, so a write held only by another write's
    // short ghost leaves none. Every quarantined write leaving one would never heal.
    assert_eq!(
        first_confirmed_with_a_write_every(8_000).await,
        Some(83_000)
    );
}

#[tokio::test(start_paused = true)]
async fn writes_every_6_seconds_after_a_drop_heal_at_77_seconds() {
    // brief ruling 3b-e, as above: within the bound of about 80 s after the drop.
    assert_eq!(
        first_confirmed_with_a_write_every(6_000).await,
        Some(77_000)
    );
}
