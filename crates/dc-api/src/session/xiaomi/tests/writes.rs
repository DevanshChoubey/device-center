//! Writes: confirmed by the read-back, never re-sent (plan call 1).
//!
//! Every stream is the init of a fixture followed by hand-laid write exchanges. The frames follow
//! the upstream setters (`redmiBudsSocket.js` `_setConfig` :647-652 and the setters cited in
//! `write.rs`); the GET that reads a write back is ours (rule A5), laid out like the init's GETs.
//! The values are synthetic inputs. A frame's L counts its payload plus the sequence number (and
//! the status byte on a response), as `_encode` :134-147 does.

use super::run_xiaomi;
use crate::session::COMMAND_CAPACITY;
use crate::xiaomi_snapshot::xiaomi_unreadable;
use dc_core::{Clock, DeviceClass, DeviceId, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::xiaomi::models::{
    GestureAction as A, GestureKind as K, NcLevel, NoiseMode, SpatialScene, TransparencyLevel,
    XiaomiEq,
};
use dc_transport::{Dir, parse};
use tokio::sync::oneshot;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, timeout};

use super::*;
use crate::xiaomi_snapshot::{
    ModeStrength, Side, SidePair, Spatial, XiaomiNoise, XiaomiNoiseCycle, XiaomiReadings,
    XiaomiSetting,
};
use crate::{ApiError, Setting, WriteOutcome};

type Outcome = Result<WriteOutcome, ApiError>;

fn x(s: &DeviceSnapshot) -> &XiaomiReadings {
    s.xiaomi.as_ref().unwrap()
}

/// The six-Pro stream up to and including the custom EQ reply (190 ms), without the pushes.
fn six_pro_init() -> Vec<String> {
    let mut lines = body(SIX_PRO);
    let end = lines.iter().position(|l| l.starts_with("190 in")).unwrap();
    lines.truncate(end.saturating_add(1));
    lines
}

fn hex_len(payload: &str) -> usize {
    payload.split(' ').count()
}

/// One write exchange: the SET at `t` with sequence `seq`, its acknowledgement, the GET 250 ms
/// later (`seq + 1`) and the device's answer 10 ms after that.
fn exchange(t: u32, seq: u8, set: &str, reply: &str) -> Vec<String> {
    let config = set.split(' ').nth(2).unwrap();
    let get = seq.saturating_add(1);
    vec![
        format!(
            "{t} out fe dc ba c4 f2 00 {:02x} {seq:02x} {set} ef",
            hex_len(set).saturating_add(1)
        ),
        format!(
            "{} in fe dc ba 04 f2 00 02 00 {seq:02x} ef",
            t.saturating_add(10)
        ),
        format!(
            "{} out fe dc ba c4 f3 00 03 {get:02x} 00 {config} ef",
            t.saturating_add(250)
        ),
        format!(
            "{} in fe dc ba 04 f3 00 {:02x} 00 {get:02x} {reply} ef",
            t.saturating_add(260),
            hex_len(reply).saturating_add(2)
        ),
    ]
}

fn stream(mut lines: Vec<String>, more: Vec<String>) -> String {
    lines.extend(more);
    fixture_of(&lines)
}

fn ask(h: &Harness, setting: XiaomiSetting) -> oneshot::Receiver<Outcome> {
    let (tx, rx) = oneshot::channel();
    h.commands
        .try_send(SessionCommand::Set(Setting::Xiaomi(setting), tx))
        .unwrap();
    rx
}

fn nc(level: u8) -> XiaomiNoise {
    XiaomiNoise {
        mode: NoiseMode::NoiseCancelling,
        strength: ModeStrength::NcLevel(level),
    }
}

/// The 3 Pro's last init reply, the noise control at 110 ms, is applied.
fn three_pro_init_done(s: &DeviceSnapshot) -> bool {
    matches!(
        x(s).noise_control,
        Reading::Value {
            freshness: Freshness::Snapshot { read_at },
            ..
        } if read_at == ms(110)
    )
}

fn noise_set(mode: NoiseMode, strength: Option<ModeStrength>) -> XiaomiSetting {
    XiaomiSetting::NoiseControl { mode, strength }
}

// derived-upstream: setNoiseControl :684-687 sends `[mode, strength]` as config 0b (c7d169b); the
// 6 Pro's level is 0..=20; our read-back (rule A5): one SET, one GET 250 ms later, and the
// device's answer is the confirmation.
#[tokio::test(start_paused = true)]
async fn nc_level_write_confirmed() {
    // the frames are written out here, byte by byte: seq 10 is the SET, 11 the GET
    let more = vec![
        "190 out fe dc ba c4 f2 00 06 10 04 00 0b 01 05 ef".to_owned(),
        "200 in fe dc ba 04 f2 00 02 00 10 ef".to_owned(),
        "440 out fe dc ba c4 f3 00 03 11 00 0b ef".to_owned(),
        "450 in fe dc ba 04 f3 00 07 00 11 04 00 0b 01 05 ef".to_owned(),
    ];
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    let rx = ask(
        &h,
        noise_set(NoiseMode::NoiseCancelling, Some(ModeStrength::NcLevel(5))),
    );
    let s = h
        .until("pending", |s| {
            matches!(
                x(s).noise_control,
                Reading::Value {
                    value: WriteState::Pending { .. },
                    ..
                }
            )
        })
        .await;
    let Reading::Value { value, .. } = &x(&s).noise_control else {
        panic!("not a value");
    };
    // while it waits, the device's last value is what shows
    assert_eq!(*value.shown(), nc(10));
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        x(&h.state.borrow()).noise_control,
        confirmed(nc(5), snapshot_at(450))
    );
    h.at(5_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// plan call 6: a mode switch without a strength sends the last strength the device confirmed for
// that mode: off sends 00 00, and NC again sends the level 10 from the init.
#[tokio::test(start_paused = true)]
async fn mode_switch_uses_last_confirmed_strength() {
    let mut more = exchange(190, 0x10, "04 00 0b 00 00", "04 00 0b 00 00");
    more.extend(exchange(450, 0x12, "04 00 0b 01 0a", "04 00 0b 01 0a"));
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    let rx = ask(&h, noise_set(NoiseMode::Off, None));
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let rx = ask(&h, noise_set(NoiseMode::NoiseCancelling, None));
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        x(&h.state.borrow()).noise_control,
        confirmed(nc(10), snapshot_at(710))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// plan call 6: the init was in noise cancelling, so no transparency strength was ever confirmed:
// a write that needs one is refused and nothing is sent.
#[tokio::test(start_paused = true)]
async fn transparency_without_known_strength_is_refused() {
    let mut h = start(&stream(six_pro_init(), vec![]), None).await;
    h.init_done().await;
    let rx = ask(&h, noise_set(NoiseMode::Transparency, None));
    assert_eq!(
        rx.await.unwrap(),
        Err(ApiError::StateUnknown {
            feature: "transparency strength"
        })
    );
    h.at(5_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// a notify that shows the requested value after the GET went out, before its answer, confirms the
// write; the answer then arrives as any other.
#[tokio::test(start_paused = true)]
async fn notify_push_confirms_noise_write() {
    let more = vec![
        "190 out fe dc ba c4 f2 00 06 10 04 00 0b 02 01 ef".to_owned(),
        "200 in fe dc ba 04 f2 00 02 00 10 ef".to_owned(),
        "440 out fe dc ba c4 f3 00 03 11 00 0b ef".to_owned(),
        "445 in fe dc ba c7 f4 00 06 30 04 00 0b 02 01 ef".to_owned(),
        "445 out fe dc ba 04 f4 00 02 00 30 ef".to_owned(),
        "450 in fe dc ba 04 f3 00 07 00 11 04 00 0b 02 01 ef".to_owned(),
    ];
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    // the 6 Pro's transparency strength is a table value: 01 is Voice
    let want = XiaomiNoise {
        mode: NoiseMode::Transparency,
        strength: ModeStrength::Transparency(TransparencyLevel::Voice),
    };
    // the strength is never confirmed on this link, so it is asked for
    let rx = ask(
        &h,
        noise_set(
            NoiseMode::Transparency,
            Some(ModeStrength::Transparency(TransparencyLevel::Voice)),
        ),
    );
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::Confirmed));
    h.until("the answer", |s| {
        x(s).noise_control == confirmed(want, snapshot_at(450))
    })
    .await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// a push that already shows the requested value settles the write before the GET: the GET is not
// sent (the fixture holds none, so one would be a mismatch).
#[tokio::test(start_paused = true)]
async fn push_before_the_read_back_skips_the_get() {
    let more = vec![
        "190 out fe dc ba c4 f2 00 06 10 04 00 0b 01 05 ef".to_owned(),
        "300 in fe dc ba c7 f4 00 06 30 04 00 0b 01 05 ef".to_owned(),
        "300 out fe dc ba 04 f4 00 02 00 30 ef".to_owned(),
    ];
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    let rx = ask(
        &h,
        noise_set(NoiseMode::NoiseCancelling, Some(ModeStrength::NcLevel(5))),
    );
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        x(&h.state.borrow()).noise_control,
        confirmed(nc(5), live_at(300))
    );
    h.at(5_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// rule A5: the read-back still shows the old level 10: not confirmed, the old value shows, and the
// SET is not sent again.
#[tokio::test(start_paused = true)]
async fn old_value_in_read_back_is_not_confirmed() {
    let more = exchange(190, 0x10, "04 00 0b 01 05", "04 00 0b 01 0a");
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    let rx = ask(
        &h,
        noise_set(NoiseMode::NoiseCancelling, Some(ModeStrength::NcLevel(5))),
    );
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(
        x(&h.state.borrow()).noise_control,
        confirmed(nc(10), snapshot_at(450))
    );
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// rule A5: no answer to the GET within 3 s is not confirmed, and nothing is re-sent.
#[tokio::test(start_paused = true)]
async fn no_reply_is_not_confirmed_and_not_resent() {
    let mut more = exchange(190, 0x10, "04 00 0b 01 05", "04 00 0b 01 05");
    more.pop();
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    let rx = ask(
        &h,
        noise_set(NoiseMode::NoiseCancelling, Some(ModeStrength::NcLevel(5))),
    );
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    // the GET went out at 440, so the 3 s end at 3440
    let s = h.state.borrow().clone();
    assert_eq!(
        x(&s).noise_control,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: nc(5),
                last_confirmed: nc(10)
            },
            freshness: snapshot_at(130)
        }
    );
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// rule A5: the F2 response says only that the SET was received: the write waits for the answer
// to the GET.
#[tokio::test(start_paused = true)]
async fn set_ack_is_not_confirmation() {
    let more = exchange(190, 0x10, "04 00 0b 01 05", "04 00 0b 01 05");
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    let mut rx = ask(
        &h,
        noise_set(NoiseMode::NoiseCancelling, Some(ModeStrength::NcLevel(5))),
    );
    // the acknowledgement came at 200 ms
    h.at(300).await;
    assert!(matches!(
        x(&h.state.borrow()).noise_control,
        Reading::Value {
            value: WriteState::Pending { .. },
            ..
        }
    ));
    assert!(rx.try_recv().is_err());
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::Confirmed));
}

// derived-upstream: setAdaptiveNC :702-705, setLowLatency :866-869, setDualConn :830-833,
// setAutoAnswer :848-851, setAdaptiveSound :812-815 each send `[value]` as their config
// (25, 2f, 04, 03, 29), c7d169b.
#[tokio::test(start_paused = true)]
async fn bool_writes() {
    let mut more = exchange(190, 0x10, "03 00 25 01", "03 00 25 01");
    more.extend(exchange(450, 0x12, "03 00 2f 01", "03 00 2f 01"));
    more.extend(exchange(710, 0x14, "03 00 04 01", "03 00 04 01"));
    more.extend(exchange(970, 0x16, "03 00 03 00", "03 00 03 00"));
    more.extend(exchange(1230, 0x18, "03 00 29 00", "03 00 29 00"));
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    for setting in [
        XiaomiSetting::AdaptiveNc(true),
        XiaomiSetting::LowLatency(true),
        XiaomiSetting::DualConnection(true),
        XiaomiSetting::AutoAnswer(false),
        XiaomiSetting::AdaptiveSound(false),
    ] {
        assert_eq!(
            ask(&h, setting).await.unwrap(),
            Ok(WriteOutcome::Confirmed),
            "{setting:?}"
        );
    }
    let s = h.state.borrow().clone();
    assert_eq!(x(&s).adaptive_nc, confirmed(true, snapshot_at(450)));
    assert_eq!(x(&s).low_latency, confirmed(true, snapshot_at(710)));
    assert_eq!(x(&s).dual_connection, confirmed(true, snapshot_at(970)));
    assert_eq!(x(&s).auto_answer, confirmed(false, snapshot_at(1230)));
    assert_eq!(x(&s).adaptive_sound, confirmed(false, snapshot_at(1490)));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: setEqPreset :727-730 sends `[mode]`; the 6 Pro's table has treble at 06 and
// no Harman preset (RedmiBuds6Pro.js eqPreset), c7d169b.
#[tokio::test(start_paused = true)]
async fn eq_preset_write() {
    let more = exchange(190, 0x10, "03 00 07 06", "03 00 07 06");
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    assert_eq!(
        ask(&h, XiaomiSetting::EqPreset(XiaomiEq::Treble))
            .await
            .unwrap(),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(
        x(&h.state.borrow()).eq_preset,
        confirmed(XiaomiEq::Treble, snapshot_at(450))
    );
    assert_eq!(
        ask(&h, XiaomiSetting::EqPreset(XiaomiEq::Harman))
            .await
            .unwrap(),
        Err(ApiError::InvalidValue {
            what: "equalizer preset"
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: setCustomEq :762-785 sends `05 01 01 0a` and then `[freq hi, freq lo, gain]`
// per band, a negative gain g as 128 - g (c7d169b); the range is -6..=6 (configureWindow.js:320).
#[tokio::test(start_paused = true)]
async fn custom_eq_write() {
    let gains =
        "00 3e 00 00 7d 01 00 fa 02 01 f4 03 03 e8 81 07 d0 82 0f a0 83 1f 40 06 2e e0 86 3e 80 00";
    let set = format!("24 00 37 05 01 01 0a {gains}");
    // the answer carries the three-byte prefix the init's does
    let reply = format!("2a 00 37 00 00 00 05 01 01 0a {gains}");
    let more = exchange(190, 0x10, &set, &reply);
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    let curve = [0, 1, 2, 3, -1, -2, -3, 6, -6, 0];
    assert_eq!(
        ask(&h, XiaomiSetting::CustomEq(curve)).await.unwrap(),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(
        x(&h.state.borrow()).custom_eq,
        confirmed(curve, snapshot_at(450))
    );
    assert_eq!(
        ask(&h, XiaomiSetting::CustomEq([7, 0, 0, 0, 0, 0, 0, 0, 0, 0]))
            .await
            .unwrap(),
        Err(ApiError::InvalidValue {
            what: "custom equalizer gain"
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: setGesture :992-1009 sends `[kind, left, right]` with `ff` for the side that
// is not set; the 6 Pro's hold table has voice assistant at 08 and its double table no
// "no action" (RedmiBuds6Pro.js), c7d169b.
#[tokio::test(start_paused = true)]
async fn gesture_write_sends_ff_for_other_side() {
    // the answer is the init's gesture reply with hold left changed from 06 to 08
    let reply = "0f 00 02 04 08 01 01 01 01 02 03 03 03 08 08 05 0b 00";
    let more = exchange(190, 0x10, "05 00 02 03 08 ff", reply);
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    let rx = ask(
        &h,
        XiaomiSetting::Gesture {
            kind: K::Hold,
            side: Side::Left,
            action: A::VoiceAssistant,
        },
    );
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let shown = x(&h.state.borrow()).gestures.clone();
    let Reading::Value { value, .. } = shown else {
        panic!("no gestures");
    };
    assert_eq!(
        value
            .shown()
            .iter()
            .find(|(k, _)| *k == K::Hold)
            .map(|(_, v)| *v),
        Some(SidePair {
            left: A::VoiceAssistant,
            right: A::VoiceAssistant
        })
    );
    let rx = ask(
        &h,
        XiaomiSetting::Gesture {
            kind: K::Double,
            side: Side::Left,
            action: A::NoAction,
        },
    );
    assert_eq!(
        rx.await.unwrap(),
        Err(ApiError::InvalidValue {
            what: "gesture action"
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: setLongPressMode :1025-1034 sends `[left, right]` with `ff` for the side that
// is not set, bit 0 off, bit 1 transparency, bit 2 noise cancelling (c7d169b).
#[tokio::test(start_paused = true)]
async fn noise_cycle_write() {
    let more = exchange(190, 0x10, "04 00 0a ff 05", "04 00 0a 07 05");
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    let cycle = XiaomiNoiseCycle {
        off: true,
        transparency: false,
        noise_cancelling: true,
    };
    assert_eq!(
        ask(
            &h,
            XiaomiSetting::NoiseCycle {
                side: Side::Right,
                cycle
            }
        )
        .await
        .unwrap(),
        Ok(WriteOutcome::Confirmed)
    );
    // fewer than two modes would leave nothing to cycle through
    let one = XiaomiNoiseCycle {
        off: true,
        transparency: false,
        noise_cancelling: false,
    };
    assert_eq!(
        ask(
            &h,
            XiaomiSetting::NoiseCycle {
                side: Side::Left,
                cycle: one
            }
        )
        .await
        .unwrap(),
        Err(ApiError::InvalidValue {
            what: "noise cycle"
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: setImmersiveSound :907-919 sends 02 (off), 03 (on) or 0b (on, head tracking)
// as config 1d on a head-tracking model; setSpatialAudioScene :921-924 sends `[01, scene]` as
// config 36 (c7d169b).
#[tokio::test(start_paused = true)]
async fn spatial_writes() {
    let mut more = exchange(190, 0x10, "03 00 1d 03", "03 00 1d 03");
    more.extend(exchange(450, 0x12, "03 00 1d 02", "03 00 1d 02"));
    more.extend(exchange(710, 0x14, "04 00 36 01 04", "04 00 36 01 04"));
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    for setting in [
        XiaomiSetting::Immersive(Spatial::On),
        XiaomiSetting::Immersive(Spatial::Off),
        XiaomiSetting::SpatialScene(SpatialScene::Game),
    ] {
        assert_eq!(
            ask(&h, setting).await.unwrap(),
            Ok(WriteOutcome::Confirmed),
            "{setting:?}"
        );
    }
    let s = h.state.borrow().clone();
    assert_eq!(x(&s).immersive, confirmed(Spatial::Off, snapshot_at(710)));
    assert_eq!(
        x(&s).spatial_scene,
        confirmed(SpatialScene::Game, snapshot_at(970))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// plan call 6: before the earbuds are identified nothing is known to build a write on.
#[tokio::test(start_paused = true)]
async fn write_before_identification_is_refused() {
    let lines: Vec<String> = body(SIX_PRO).into_iter().take(9).collect();
    let h = start(&fixture_of(&lines), None).await;
    let rx = ask(&h, XiaomiSetting::AutoAnswer(true));
    assert_eq!(
        rx.await.unwrap(),
        Err(ApiError::StateUnknown {
            feature: "settings"
        })
    );
}

// a model that has no such feature refuses before any byte: the 3 Pro has no custom EQ.
#[tokio::test(start_paused = true)]
async fn feature_not_on_model_is_refused() {
    let mut h = start(THREE_PRO, None).await;
    h.until("the init", three_pro_init_done).await;
    let rx = ask(&h, XiaomiSetting::CustomEq([0; 10]));
    assert_eq!(
        rx.await.unwrap(),
        Err(ApiError::FeatureNotOnModel {
            feature: "custom equalizer",
            model: "Redmi Buds 3 Pro"
        })
    );
}

// derived-upstream: the 3 Pro's noise-cancelling strength is a named level (RedmiBuds3Pro.js
// noiseCancellationStrength: adaptive 03), setNoiseControl :684-687 (c7d169b).
#[tokio::test(start_paused = true)]
async fn named_strength_write() {
    let more = exchange(120, 0x09, "04 00 0b 01 03", "04 00 0b 01 03");
    let mut lines = body(THREE_PRO);
    lines.extend(more);
    let mut h = start(&fixture_of(&lines), None).await;
    h.until("the init", three_pro_init_done).await;
    let rx = ask(
        &h,
        noise_set(
            NoiseMode::NoiseCancelling,
            Some(ModeStrength::Nc(NcLevel::Adaptive)),
        ),
    );
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// our rule (review I2, plan call 6): a mode switch sends the strength the device confirmed on THIS
// link. The seed holds noise cancelling level 10 from an earlier link; this link's init finds the
// earbuds in transparency (`0b 02 01`), so no NC strength was ever confirmed on it, and
// "noise cancelling, no strength" is refused with nothing sent.
#[tokio::test(start_paused = true)]
async fn mode_switch_ignores_a_strength_from_an_earlier_link() {
    let lines: Vec<String> = six_pro_init()
        .into_iter()
        .map(|l| {
            l.replace("04 00 0b 01 0a", "04 00 0b 02 01")
                .replace("03 03 09 01 0a", "03 03 09 02 01")
        })
        .collect();
    let mut h = start_seeded(&fixture_of(&lines), None, |s| {
        s.model = Some("Redmi Buds 6 Pro");
        if let Some(x) = s.xiaomi.as_mut() {
            x.noise_control = confirmed(nc(10), snapshot_at(0));
        }
    })
    .await;
    h.init_done().await;
    let rx = ask(&h, noise_set(NoiseMode::NoiseCancelling, None));
    assert_eq!(
        rx.await.unwrap(),
        Err(ApiError::StateUnknown {
            feature: "noise-cancelling strength"
        })
    );
    h.at(5_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// our rule (review I3, plan call 1): a push that does not show the requested value does not end
// the write: the read-back GET still goes out and its answer decides. The push is a notify with
// the old level 10 at 300 ms, before the GET at 440 ms; the GET shows level 5, so it confirms.
#[tokio::test(start_paused = true)]
async fn non_matching_push_does_not_end_the_write() {
    let more = vec![
        "190 out fe dc ba c4 f2 00 06 10 04 00 0b 01 05 ef".to_owned(),
        "200 in fe dc ba 04 f2 00 02 00 10 ef".to_owned(),
        "300 in fe dc ba c7 f4 00 06 30 04 00 0b 01 0a ef".to_owned(),
        "300 out fe dc ba 04 f4 00 02 00 30 ef".to_owned(),
        "440 out fe dc ba c4 f3 00 03 11 00 0b ef".to_owned(),
        "450 in fe dc ba 04 f3 00 07 00 11 04 00 0b 01 05 ef".to_owned(),
    ];
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    let rx = ask(
        &h,
        noise_set(NoiseMode::NoiseCancelling, Some(ModeStrength::NcLevel(5))),
    );
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        x(&h.state.borrow()).noise_control,
        confirmed(nc(5), snapshot_at(450))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// the same, when the read-back also shows the old value: the write is then not confirmed, and
// only after the answer.
#[tokio::test(start_paused = true)]
async fn read_back_with_the_old_value_is_not_confirmed() {
    let more = vec![
        "190 out fe dc ba c4 f2 00 06 10 04 00 0b 01 05 ef".to_owned(),
        "200 in fe dc ba 04 f2 00 02 00 10 ef".to_owned(),
        "300 in fe dc ba c7 f4 00 06 30 04 00 0b 01 0a ef".to_owned(),
        "300 out fe dc ba 04 f4 00 02 00 30 ef".to_owned(),
        "440 out fe dc ba c4 f3 00 03 11 00 0b ef".to_owned(),
        "450 in fe dc ba 04 f3 00 07 00 11 04 00 0b 01 0a ef".to_owned(),
    ];
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    let rx = ask(
        &h,
        noise_set(NoiseMode::NoiseCancelling, Some(ModeStrength::NcLevel(5))),
    );
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    assert_eq!(
        h.state
            .borrow()
            .xiaomi
            .as_ref()
            .map(|x| x.noise_control.clone()),
        Some(confirmed(nc(10), snapshot_at(450)))
    );
}

// derived-upstream: the 6 Pro frames are laid out as above (redmiBudsSocket.js `_setConfig`
// :647-652, c7d169b). Audit scenario R (write-ordering-audit.md, Xiaomi, via Cambridge Important
// 2): a notify push that changed the NC level is still unread in `rx` when the command is taken.
// The SET for "noise cancelling, no strength" must carry the level of that push (07), not the
// 10 of the init, so the push is read and acknowledged first. Deterministic: the session takes
// commands before frames (biased select), and the transport's delivery at 300 ms is woken before
// the test's own wait for 300 ms, so the push is queued in `rx` before the command is sent.
#[tokio::test(start_paused = true)]
async fn waiting_push_is_read_before_the_set_is_built() {
    let mut more = vec![
        "300 in fe dc ba c7 f4 00 06 30 04 00 0b 01 07 ef".to_owned(),
        "300 out fe dc ba 04 f4 00 02 00 30 ef".to_owned(),
    ];
    more.extend(exchange(300, 0x10, "04 00 0b 01 07", "04 00 0b 01 07"));
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    h.at(300).await;
    let rx = ask(&h, noise_set(NoiseMode::NoiseCancelling, None));
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: as above. Audit scenario X2 (an earlier request's late reply decides a later
// write). Write 1 gets no answer to its read-back GET (seq 11) and ends not confirmed at 3440.
// Write 2 (SET seq 12, GET seq 13) is then decided by the reply to GET 11, which comes late at
// 3760 and shows the old level 10: that reply is dropped, and the reply to GET 13 confirms.
#[tokio::test(start_paused = true)]
async fn late_reply_of_an_expired_read_back_does_not_decide_the_next_write() {
    let mut more = exchange(190, 0x10, "04 00 0b 01 05", "04 00 0b 01 05");
    more.pop();
    more.extend([
        "3500 out fe dc ba c4 f2 00 06 12 04 00 0b 01 06 ef".to_owned(),
        "3510 in fe dc ba 04 f2 00 02 00 12 ef".to_owned(),
        "3750 out fe dc ba c4 f3 00 03 13 00 0b ef".to_owned(),
        "3760 in fe dc ba 04 f3 00 07 00 11 04 00 0b 01 0a ef".to_owned(),
        "3770 in fe dc ba 04 f3 00 07 00 13 04 00 0b 01 06 ef".to_owned(),
    ]);
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    let rx = ask(
        &h,
        noise_set(NoiseMode::NoiseCancelling, Some(ModeStrength::NcLevel(5))),
    );
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(3_500).await;
    let rx = ask(
        &h,
        noise_set(NoiseMode::NoiseCancelling, Some(ModeStrength::NcLevel(6))),
    );
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        x(&h.state.borrow()).noise_control,
        confirmed(nc(6), snapshot_at(3_770))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: the 3 Pro init (fixture) and its GET frames; a refresh asks for the device
// info (seq 09), the run info (0a) and the five GETs (0b..0f; the noise control is 0f) again.
// Amendment 2026-12-01: an unanswered read never refuses or blocks a write. The refresh's reads
// of the noise control are unanswered when the write goes out (SET seq 10, read-back GET seq 11).
// The late read reply (seq 0f) shows the target value `0b 01 03` and does not decide the write:
// only the reply to its own read-back (seq 11, still the old `0b 02 01`) does, so it is not
// confirmed.
#[tokio::test(start_paused = true)]
async fn unanswered_read_does_not_block_or_decide_a_write() {
    let mut lines = body(THREE_PRO);
    lines.extend(
        [
            "110 out fe dc ba c4 02 00 05 09 ff ff ff ff ef",
            "110 out fe dc ba c4 09 00 05 0a ff ff ff ff ef",
            "110 out fe dc ba c4 f3 00 03 0b 00 02 ef",
            "110 out fe dc ba c4 f3 00 03 0c 00 03 ef",
            "110 out fe dc ba c4 f3 00 03 0d 00 04 ef",
            "110 out fe dc ba c4 f3 00 03 0e 00 0a ef",
            "110 out fe dc ba c4 f3 00 03 0f 00 0b ef",
            "150 out fe dc ba c4 f2 00 06 10 04 00 0b 01 03 ef",
            "160 in fe dc ba 04 f2 00 02 00 10 ef",
            "170 in fe dc ba 04 f3 00 07 00 0f 04 00 0b 01 03 ef",
            "400 out fe dc ba c4 f3 00 03 11 00 0b ef",
            "410 in fe dc ba 04 f3 00 07 00 11 04 00 0b 02 01 ef",
        ]
        .map(str::to_owned),
    );
    let mut h = start(&fixture_of(&lines), None).await;
    h.until("the init", three_pro_init_done).await;
    h.commands.try_send(SessionCommand::Refresh).unwrap();
    h.at(150).await;
    let rx = ask(
        &h,
        noise_set(
            NoiseMode::NoiseCancelling,
            Some(ModeStrength::Nc(NcLevel::Adaptive)),
        ),
    );
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: the 6 Pro read-back GET (seq 11) is answered with a frame cut to its config
// type, as the undecodable-reply test above lays it out (redmiBudsSocket.js config replies
// :566-640, c7d169b). Re-review N1: an undecodable read-back ends the write not confirmed at
// once (the reading says the reply was invalid), and nothing is sent again.
#[tokio::test(start_paused = true)]
async fn undecodable_read_back_is_not_confirmed() {
    let more = vec![
        "190 out fe dc ba c4 f2 00 06 10 04 00 0b 01 05 ef".to_owned(),
        "200 in fe dc ba 04 f2 00 02 00 10 ef".to_owned(),
        "440 out fe dc ba c4 f3 00 03 11 00 0b ef".to_owned(),
        "450 in fe dc ba 04 f3 00 05 00 11 03 00 0b ef".to_owned(),
    ];
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    let rx = ask(
        &h,
        noise_set(NoiseMode::NoiseCancelling, Some(ModeStrength::NcLevel(5))),
    );
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(
        x(&h.state.borrow()).noise_control,
        Reading::Error(ReadError::InvalidValue {
            what: "noise control reply",
            raw: 0
        })
    );
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: the 3 Pro init and its GET frames as in the test above (redmiBudsSocket.js
// c7d169b); the in-ear notify is the 6 Pro fixture's push at 1390 (`03 00 0c 0c`, no noise
// field). Review I1: a push settles a write only if it carried the write's field. Here the late
// read reply (seq 0f) shows the target; a notify that carries only the in-ear state arrives next
// and must not confirm the write; the write's own read-back (seq 11) shows the old value, so the
// write is not confirmed.
#[tokio::test(start_paused = true)]
async fn push_without_the_write_field_does_not_confirm_a_write() {
    let mut lines = body(THREE_PRO);
    lines.extend(
        [
            "110 out fe dc ba c4 02 00 05 09 ff ff ff ff ef",
            "110 out fe dc ba c4 09 00 05 0a ff ff ff ff ef",
            "110 out fe dc ba c4 f3 00 03 0b 00 02 ef",
            "110 out fe dc ba c4 f3 00 03 0c 00 03 ef",
            "110 out fe dc ba c4 f3 00 03 0d 00 04 ef",
            "110 out fe dc ba c4 f3 00 03 0e 00 0a ef",
            "110 out fe dc ba c4 f3 00 03 0f 00 0b ef",
            "150 out fe dc ba c4 f2 00 06 10 04 00 0b 01 03 ef",
            "160 in fe dc ba 04 f2 00 02 00 10 ef",
            "170 in fe dc ba 04 f3 00 07 00 0f 04 00 0b 01 03 ef",
            "200 in fe dc ba c7 f4 00 05 31 03 00 0c 0c ef",
            "200 out fe dc ba 04 f4 00 02 00 31 ef",
            "400 out fe dc ba c4 f3 00 03 11 00 0b ef",
            "410 in fe dc ba 04 f3 00 07 00 11 04 00 0b 02 01 ef",
        ]
        .map(str::to_owned),
    );
    let mut h = start(&fixture_of(&lines), None).await;
    h.until("the init", three_pro_init_done).await;
    h.commands.try_send(SessionCommand::Refresh).unwrap();
    h.at(150).await;
    let rx = ask(
        &h,
        noise_set(
            NoiseMode::NoiseCancelling,
            Some(ModeStrength::Nc(NcLevel::Adaptive)),
        ),
    );
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: the 6 Pro frames as in the late-reply test above. Review M1: a late reply to
// the read-back of an earlier write (seq 11, 3760 ms, level 10) arrives while write 2 is in
// flight. It is dropped: it does not touch the write's reading, which stays pending until the
// reply to write 2's own read-back (seq 13, 3770 ms) confirms it.
#[tokio::test(start_paused = true)]
async fn late_reply_is_dropped_and_leaves_the_pending_write_alone() {
    let mut more = exchange(190, 0x10, "04 00 0b 01 05", "04 00 0b 01 05");
    more.pop();
    more.extend([
        "3500 out fe dc ba c4 f2 00 06 12 04 00 0b 01 06 ef".to_owned(),
        "3510 in fe dc ba 04 f2 00 02 00 12 ef".to_owned(),
        "3750 out fe dc ba c4 f3 00 03 13 00 0b ef".to_owned(),
        "3760 in fe dc ba 04 f3 00 07 00 11 04 00 0b 01 0a ef".to_owned(),
        "3770 in fe dc ba 04 f3 00 07 00 13 04 00 0b 01 06 ef".to_owned(),
    ]);
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    let rx = ask(
        &h,
        noise_set(NoiseMode::NoiseCancelling, Some(ModeStrength::NcLevel(5))),
    );
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(3_500).await;
    let rx = ask(
        &h,
        noise_set(NoiseMode::NoiseCancelling, Some(ModeStrength::NcLevel(6))),
    );
    h.at(3_765).await;
    assert!(matches!(
        x(&h.state.borrow()).noise_control,
        Reading::Value {
            value: WriteState::Pending { .. },
            ..
        }
    ));
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: the 6 Pro frames as above. Review M4: a frame the earbuds start themselves
// (kind c7, not a response) that carries the config GET's opcode and the read-back's sequence
// number (11) is not the read-back: the SET of 5 is decided by the real reply at 450 ms, which
// shows level 10, so it is not confirmed.
#[tokio::test(start_paused = true)]
async fn earbuds_initiated_frame_with_the_read_back_seq_does_not_decide_a_write() {
    let more = vec![
        "190 out fe dc ba c4 f2 00 06 10 04 00 0b 01 05 ef".to_owned(),
        "200 in fe dc ba 04 f2 00 02 00 10 ef".to_owned(),
        "440 out fe dc ba c4 f3 00 03 11 00 0b ef".to_owned(),
        "445 in fe dc ba c7 f3 00 06 11 04 00 0b 01 05 ef".to_owned(),
        "450 in fe dc ba 04 f3 00 07 00 11 04 00 0b 01 0a ef".to_owned(),
    ];
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    let rx = ask(
        &h,
        noise_set(NoiseMode::NoiseCancelling, Some(ModeStrength::NcLevel(5))),
    );
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: the 6 Pro frames as above. Review M2: write 1's read-back (GET seq 11 at 440
// ms) is never answered, so its window closes at 3440 ms. A second write asked for at that very
// instant finds the first one over (not confirmed) and goes out, instead of being refused as
// pending: an expired timer fires before a command is taken.
#[tokio::test(start_paused = true)]
async fn write_asked_at_the_deadline_of_the_previous_one_is_not_refused() {
    let mut more = exchange(190, 0x10, "04 00 0b 01 05", "04 00 0b 01 05");
    more.pop();
    more.extend(exchange(3_440, 0x12, "04 00 0b 01 06", "04 00 0b 01 06"));
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    let first = ask(
        &h,
        noise_set(NoiseMode::NoiseCancelling, Some(ModeStrength::NcLevel(5))),
    );
    h.at(3_440).await;
    let second = ask(
        &h,
        noise_set(NoiseMode::NoiseCancelling, Some(ModeStrength::NcLevel(6))),
    );
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: the 6 Pro frames as above. Review M1-r2: the reply to the read-back (GET seq
// 11, sent at 440 ms) arrives at 3440 ms, exactly when the write's window closes. It is received
// in time, so it decides the write: confirmed.
#[tokio::test(start_paused = true)]
async fn reply_at_the_settle_deadline_confirms() {
    let more = vec![
        "190 out fe dc ba c4 f2 00 06 10 04 00 0b 01 05 ef".to_owned(),
        "200 in fe dc ba 04 f2 00 02 00 10 ef".to_owned(),
        "440 out fe dc ba c4 f3 00 03 11 00 0b ef".to_owned(),
        "3440 in fe dc ba 04 f3 00 07 00 11 04 00 0b 01 05 ef".to_owned(),
    ];
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    let rx = ask(
        &h,
        noise_set(NoiseMode::NoiseCancelling, Some(ModeStrength::NcLevel(5))),
    );
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: the 6 Pro init (fixture) and its notify frames as above (redmiBudsSocket.js
// c7d169b). Review M3-r2 (H): the session's send side holds one frame, so the acknowledgement of
// the first push (level 07, seq 30) waits for room. The test lets a second push (level 08, seq
// 31) reach the session while that acknowledgement is waiting, so a drain that looks once misses
// it. The SET with no strength must carry the level of the second push. The link is driven by
// hand, not by the recorded transport, because the transport cannot deliver during a send.
#[tokio::test(start_paused = true)]
async fn push_that_arrives_while_a_push_is_acknowledged_is_read_before_the_set() {
    let lines = parse(&fixture_of(&six_pro_init())).unwrap().lines;
    let last_out = lines.iter().rposition(|l| l.dir == Dir::Out).unwrap();
    let (to_session, rx) = mpsc::channel::<Vec<u8>>(64);
    let (tx, mut from_session) = mpsc::channel::<Vec<u8>>(1);
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let mut seed = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        Some("Studio Buds".to_owned()),
        None,
        Some(DeviceClass::Earbuds),
    );
    xiaomi_unreadable(&mut seed, None, &ReadError::NotConnected);
    let (state_tx, mut state) = watch::channel(seed);
    let (commands, command_rx) = mpsc::channel(COMMAND_CAPACITY);
    let _session = tokio::spawn(run_xiaomi(
        dc_transport::Link { rx, tx },
        clock,
        state_tx,
        command_rx,
        challenge(),
    ));
    // The init, played by hand; the last request is left unread, so the send side is full.
    for (i, line) in lines.iter().enumerate() {
        match line.dir {
            Dir::In => to_session.send(line.bytes.clone()).await.unwrap(),
            Dir::Out if i == last_out => {}
            Dir::Out => {
                from_session.recv().await.unwrap();
            }
        }
    }
    timeout(
        Duration::from_secs(60),
        state.wait_for(|s| {
            s.xiaomi
                .as_ref()
                .is_some_and(|x| x.custom_eq.value().is_some())
        }),
    )
    .await
    .unwrap()
    .unwrap();
    let (reply, _answer) = oneshot::channel();
    to_session
        .try_send(parse_hex("fe dc ba c7 f4 00 06 30 04 00 0b 01 07 ef"))
        .unwrap();
    commands
        .try_send(SessionCommand::Set(
            Setting::Xiaomi(noise_set(NoiseMode::NoiseCancelling, None)),
            reply,
        ))
        .unwrap();
    // The session takes the command, drains, and waits to acknowledge the first push.
    for _ in 0..5 {
        tokio::task::yield_now().await;
    }
    to_session
        .try_send(parse_hex("fe dc ba c7 f4 00 06 31 04 00 0b 01 08 ef"))
        .unwrap();
    let mut sent = Vec::new();
    while sent.len() < 4 {
        match timeout(Duration::from_secs(1), from_session.recv()).await {
            Ok(Some(frame)) => sent.push(frame),
            Ok(None) | Err(_) => break,
        }
    }
    assert_eq!(
        sent.last(),
        Some(&parse_hex("fe dc ba c4 f2 00 06 10 04 00 0b 01 08 ef")),
        "{sent:x?}"
    );
}

fn parse_hex(text: &str) -> Vec<u8> {
    text.split(' ')
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

// derived-upstream: the 6 Pro frames as above. Review M3-r2 (F): a truncated config reply of
// kind 05 (neither a request nor a response kind) with the read-back's sequence number (11) is
// not the read-back, so it does not end the write; the real reply at 450 ms (kind 04) shows
// level 5 and confirms.
#[tokio::test(start_paused = true)]
async fn undecodable_frame_of_a_non_response_kind_does_not_end_the_write() {
    let more = vec![
        "190 out fe dc ba c4 f2 00 06 10 04 00 0b 01 05 ef".to_owned(),
        "200 in fe dc ba 04 f2 00 02 00 10 ef".to_owned(),
        "440 out fe dc ba c4 f3 00 03 11 00 0b ef".to_owned(),
        "445 in fe dc ba 05 f3 00 05 00 11 03 00 0b ef".to_owned(),
        "450 in fe dc ba 04 f3 00 07 00 11 04 00 0b 01 05 ef".to_owned(),
    ];
    let mut h = start(&stream(six_pro_init(), more), None).await;
    h.init_done().await;
    let rx = ask(
        &h,
        noise_set(NoiseMode::NoiseCancelling, Some(ModeStrength::NcLevel(5))),
    );
    assert_eq!(rx.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
