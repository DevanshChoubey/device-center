//! Writes in the Galaxy session: refused before a byte is sent, or sent once and confirmed only
//! by what the device reports.
//!
//! Every fixture here is lockstep: an `in` line is delivered only after every `out` line before
//! it was written, so a reply that is acted on proves the SET and the 0x61 went out; a frame the
//! session writes beyond the `out` lines is a mismatch, so an empty mismatch list after the
//! settling time proves nothing was re-sent (and, for a refusal, that nothing was sent at all).
//!
//! Frames were laid out per the upstream setters (`galaxyBudsSocket.js:715-880`, c7d169b) and
//! their CRCs computed by an independent script. A device reply is the init status payload with
//! the bytes named in the test changed, at the offsets of `_parseExtendedStatusUpdate`
//! (`:526-690`). Every value written differs from what the init reports, so a confirmation is a
//! change.

use dc_protocol::galaxy::messages::{
    AmbientCustom, ConversationTimeout, CycleSet, GalaxyEq, MessageError, NoiseControl, NoiseCycle,
    Request, TouchAndHold,
};

use super::super::write::request_for;
use super::*;
use crate::galaxy_snapshot::GalaxyReadings;
use crate::{TouchAction, TouchHold};

// derived-upstream: setNCModes :727-731 ([mode], noise reduction = 1), setAmbientVolume :715-719,
// setTouchAndHoldLRModes :788-792, setEqPresets :739-749 (wire preset + 1), c7d169b; CRCs by an
// independent script.
const SET_NOISE_REDUCTION: &str = "fd 04 00 78 01 d1 91 dd";
const SET_AMBIENT_LEVEL_3: &str = "fd 04 00 84 03 3f e7 dd";
const SET_TOUCH_VOLUME_KEEP_RIGHT: &str = "fd 05 00 92 03 01 2b 53 dd";
const SET_EQ_BASS_BOOST: &str = "fd 04 00 56 01 38 b4 dd";
// derived-upstream: the device side: _parseUpdate for 0x77 (noise control), 0x92 (touch options)
// and the 0x42 ACK (processData :142-218, ignored upstream), c7d169b.
const PUSH_NOISE_REDUCTION: &str = "fd 04 00 77 01 ef 81 dd";
const PUSH_AMBIENT: &str = "fd 04 00 77 02 8c b1 dd";
const PUSH_TOUCH_VOLUME: &str = "fd 05 00 92 03 01 2b 53 dd";
const ACK_NOISE_CONTROL: &str = "fd 04 00 42 78 31 94 dd";
// The 0x60 battery and wear push of the init fixture (left bud 71): a push that is not about any
// setting, so it proves a frame went in while a write waits.
const BATTERY_PUSH: &str = "fd 0b 00 60 00 47 41 00 00 11 28 00 21 e8 dd";

fn g(s: &DeviceSnapshot) -> &GalaxyReadings {
    s.galaxy.as_ref().unwrap()
}

fn nc(mode: NoiseControl) -> Setting {
    Setting::Galaxy(GalaxySetting::NoiseControl(mode))
}

fn is_pending<T>(r: &Reading<WriteState<T>>) -> bool {
    matches!(
        r,
        Reading::Value {
            value: WriteState::Pending { .. },
            ..
        }
    )
}

/// An init exchange followed by `tail`, started and settled at 1 s.
async fn session(tail: &str) -> Harness {
    let mut h = start(&init_with(&status_payload(), tail), None).await;
    h.init_done().await;
    h.at(1_000).await;
    h
}

/// Waits until the left bud shows the level of [`BATTERY_PUSH`].
async fn battery_push_seen(h: &mut Harness) -> DeviceSnapshot {
    h.until("the battery push", |s| {
        part_battery(s, Part::Left).and_then(Reading::value) == Some(&battery(71))
    })
    .await
}

/// Lets the session settle, then checks it wrote nothing the fixture did not script.
async fn nothing_else_sent(h: &Harness, at: u64) {
    h.at(at).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: setNCModes :727-731 sends [1] for noise reduction, and the device answers a
// mode change with the 0x77 update (processData :142-218), c7d169b. Plan call 1.
#[tokio::test(start_paused = true)]
async fn noise_control_confirmed_by_update_push() {
    let tail = format!(
        "1000 out {SET_NOISE_REDUCTION}\n1000 out {OUT_STATUS}\n1100 in {PUSH_NOISE_REDUCTION}\n"
    );
    let mut h = session(&tail).await;
    assert_eq!(
        g(&h.state.borrow()).noise_control,
        confirmed(NoiseControl::Ambient, snapshot_at(40))
    );
    let answer = h.set(nc(NoiseControl::NoiseReduction)).await;
    // nothing is applied while the device has not said so: the old value is shown, pending
    let s = h
        .until("the write pending", |s| is_pending(&g(s).noise_control))
        .await;
    assert_eq!(
        g(&s).noise_control.value(),
        Some(&WriteState::Pending {
            requested: NoiseControl::NoiseReduction,
            last_confirmed: NoiseControl::Ambient,
            since: ms(1000),
        })
    );
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        g(&s).noise_control,
        confirmed(NoiseControl::NoiseReduction, live_at(1100))
    );
    nothing_else_sent(&h, 10_000).await;
}

// derived-upstream: setAmbientVolume :715-719 sends [level]; the extended status carries the
// ambient level at byte 23 (:621, c7d169b), here 3 where the init has 2.
#[tokio::test(start_paused = true)]
async fn ambient_level_confirmed_by_extended_status() {
    let mut reply = status_payload();
    assert_eq!(reply[23], 2);
    reply[23] = 3;
    let tail = format!(
        "1000 out {SET_AMBIENT_LEVEL_3}\n1000 out {OUT_STATUS}\n1100 in {}\n",
        frame_hex(0x61, &reply)
    );
    let h = session(&tail).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    // our 0x61 was answered: a snapshot
    assert_eq!(g(&s).ambient_level, confirmed(3, snapshot_at(1100)));
    nothing_else_sent(&h, 10_000).await;
}

// derived-upstream: setTouchAndHoldLRModes :788-792 sends [left, right]; the Pro's touchOptions
// give volume 3 and voiceAssistant 1 (deviceConfigs/GalaxyBudsPro.js:36-43). The init has left
// noiseControl (2) and right voiceAssistant (1), so a left-only change keeps the right raw 1.
#[tokio::test(start_paused = true)]
async fn touch_confirmed_by_0x92() {
    let tail = format!(
        "1000 out {SET_TOUCH_VOLUME_KEEP_RIGHT}\n1000 out {OUT_STATUS}\n1100 in {PUSH_TOUCH_VOLUME}\n"
    );
    let h = session(&tail).await;
    assert_eq!(
        g(&h.state.borrow()).touch_and_hold,
        confirmed(
            TouchHold {
                left: TouchAction::NoiseControl,
                right: TouchAction::VoiceAssistant
            },
            snapshot_at(40)
        )
    );
    let answer = h
        .set(Setting::Galaxy(GalaxySetting::TouchAndHold {
            left: Some(TouchAction::Volume),
            right: None,
        }))
        .await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        g(&s).touch_and_hold,
        confirmed(
            TouchHold {
                left: TouchAction::Volume,
                right: TouchAction::VoiceAssistant
            },
            live_at(1100)
        )
    );
    nothing_else_sent(&h, 10_000).await;
}

// plan call 1 and risk 4: the reply still holds the old equalizer (byte 9 = 3, Dynamic): the
// write is not confirmed, the reply's value is what is shown, and exactly one 0x56 was sent.
#[tokio::test(start_paused = true)]
async fn old_value_in_reply_is_not_confirmed() {
    let tail = format!(
        "1000 out {SET_EQ_BASS_BOOST}\n1000 out {OUT_STATUS}\n1100 in {}\n",
        frame_hex(0x61, &status_payload())
    );
    let h = session(&tail).await;
    let answer = h
        .set(Setting::Galaxy(GalaxySetting::Eq(GalaxyEq::BassBoost)))
        .await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let s = h.state.borrow().clone();
    assert_eq!(g(&s).eq, confirmed(GalaxyEq::Dynamic, snapshot_at(1100)));
    // never re-sent: the one `out` 0x56 line of the fixture is the only one the session wrote
    nothing_else_sent(&h, 20_000).await;
}

// plan call 1 and risk 4: the device never answers: after 5 s the write is not confirmed, the
// old value stays shown, and one SET and one 0x61 went out and no more. A push about something
// else meanwhile does not settle it.
#[tokio::test(start_paused = true)]
async fn no_reply_is_not_confirmed_and_not_resent() {
    let tail =
        format!("1000 out {SET_NOISE_REDUCTION}\n1000 out {OUT_STATUS}\n1100 in {BATTERY_PUSH}\n");
    let mut h = session(&tail).await;
    let answer = h.set(nc(NoiseControl::NoiseReduction)).await;
    let s = battery_push_seen(&mut h).await;
    // both frames were written (the push is released only after them) and the write still waits
    assert!(is_pending(&g(&s).noise_control));
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        g(&s).noise_control.value(),
        Some(&WriteState::NotConfirmed {
            requested: NoiseControl::NoiseReduction,
            last_confirmed: NoiseControl::Ambient,
        })
    );
    assert_eq!(
        *g(&s).noise_control.value().unwrap().shown(),
        NoiseControl::Ambient
    );
    nothing_else_sent(&h, 20_000).await;
}

// plan call 1: the 0x42 ACK carries no value (processData :142-218 ignores it upstream), so it
// settles nothing and changes nothing.
#[tokio::test(start_paused = true)]
async fn ack_alone_is_not_confirmation() {
    let tail = format!(
        "1000 out {SET_NOISE_REDUCTION}\n1000 out {OUT_STATUS}\n1100 in {ACK_NOISE_CONTROL}\n\
         1200 in {BATTERY_PUSH}\n"
    );
    let mut h = session(&tail).await;
    let answer = h.set(nc(NoiseControl::NoiseReduction)).await;
    h.until("the write pending", |s| is_pending(&g(s).noise_control))
        .await;
    // the frame right after the ACK has been handled when its effect shows
    let after_ack = battery_push_seen(&mut h).await;
    assert!(is_pending(&g(&after_ack).noise_control));
    assert_eq!(
        g(&after_ack).noise_control.value().map(WriteState::shown),
        Some(&NoiseControl::Ambient)
    );
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    nothing_else_sent(&h, 20_000).await;
}

// plan call 1: a report that differs from the request settles the write as not confirmed, and
// the device's value is the one shown (it is the truth).
#[tokio::test(start_paused = true)]
async fn a_different_report_is_not_confirmed_and_shown() {
    let tail =
        format!("1000 out {SET_NOISE_REDUCTION}\n1000 out {OUT_STATUS}\n1100 in {PUSH_AMBIENT}\n");
    let h = session(&tail).await;
    let answer = h.set(nc(NoiseControl::NoiseReduction)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        g(&s).noise_control,
        confirmed(NoiseControl::Ambient, live_at(1100))
    );
    nothing_else_sent(&h, 10_000).await;
}

/// Asks for `setting` and checks the answer is `error`, that nothing was sent (lockstep: the
/// fixture has no `out` line after the init) and that nothing in the snapshot is pending.
async fn refused(h: &Harness, setting: Setting, error: ApiError) {
    let before = h.state.borrow().clone();
    let answer = h.set(setting).await;
    assert_eq!(answer.await.unwrap(), Err(error));
    nothing_else_sent(h, 20_000).await;
    let after = h.state.borrow().clone();
    assert_eq!(after.galaxy, before.galaxy);
    if let Some(galaxy) = &after.galaxy {
        assert!(!is_pending(&galaxy.noise_control));
        assert!(!is_pending(&galaxy.ambient_level));
        assert!(!is_pending(&galaxy.sidetone));
    }
}

// derived-upstream: galaxyBudsSocket.js:_parseExtendedStatusUpdate :630-642: a revision 4 status
// of 29 bytes carries no sidetone (needs revision 9), c7d169b. Plan call 8: such a field cannot
// be written, because the write could not be confirmed; nothing is sent.
#[tokio::test(start_paused = true)]
async fn field_not_in_revision_is_refused() {
    let mut payload = status_payload();
    payload[0] = 4;
    payload.truncate(29);
    let mut h = start(&init_with(&payload, ""), None).await;
    h.init_done().await;
    h.at(1_000).await;
    refused(
        &h,
        Setting::Galaxy(GalaxySetting::Sidetone(true)),
        ApiError::NotSupported {
            reason: "this firmware does not report this setting, so a change could not be confirmed",
        },
    )
    .await;
    let s = h.state.borrow().clone();
    assert!(unsupported(&g(&s).sidetone));
}

fn unsupported<T>(r: &Reading<T>) -> bool {
    matches!(r, Reading::Unsupported { reason } if reason == "not reported by this firmware")
}

// derived-upstream: deviceConfigs/GalaxyBudsPro.js has no adaptiveNoiseControl, c7d169b: the
// model lacks the feature, so the request is refused and nothing is sent.
#[tokio::test(start_paused = true)]
async fn feature_not_on_model_is_refused() {
    let h = session("").await;
    refused(
        &h,
        nc(NoiseControl::Adaptive),
        ApiError::FeatureNotOnModel {
            feature: "adaptive noise control",
            model: "Galaxy Buds Pro",
        },
    )
    .await;
}

// plan call 10: upstream sends 0x09 for a side with no mode (setNcCycle :815-835); we refuse.
#[tokio::test(start_paused = true)]
async fn all_off_cycle_is_refused() {
    let h = session("").await;
    let none = CycleSet {
        off: false,
        ambient: false,
        anc: false,
    };
    let some = CycleSet {
        off: true,
        ambient: false,
        anc: true,
    };
    for cycle in [
        NoiseCycle {
            left: none,
            right: some,
        },
        NoiseCycle {
            left: some,
            right: none,
        },
    ] {
        refused(
            &h,
            Setting::Galaxy(GalaxySetting::NoiseCycle(cycle)),
            ApiError::InvalidValue {
                what: "noise cycle with no mode on a side",
            },
        )
        .await;
    }
}

// derived-upstream: ranges from configureWindow.js (ambient 0..=ambientVolumeMax = 3 on the Pro,
// stereo balance [0, 32], custom tone [0, 4]) and GalaxyBudsPro.js noiseReductionLevels 1,
// c7d169b. A value outside is refused, never clamped, and nothing is sent.
#[tokio::test(start_paused = true)]
async fn out_of_range_is_refused() {
    let h = session("").await;
    let custom = |tone| {
        GalaxySetting::AmbientCustom(AmbientCustom {
            enabled: true,
            left: 3,
            right: 2,
            tone,
        })
    };
    let cases = [
        (GalaxySetting::AmbientLevel(4), "ambient level"),
        (GalaxySetting::AncLevel(2), "noise cancelling level"),
        (GalaxySetting::StereoBalance(33), "stereo balance"),
        (custom(5), "custom ambient tone"),
        // a value the table does not name is never written (rule A3)
        (GalaxySetting::Eq(GalaxyEq::Unknown(9)), "equalizer"),
        (
            GalaxySetting::ConversationTimeout(ConversationTimeout::Unknown(3)),
            "conversation timeout",
        ),
        (
            GalaxySetting::NoiseControl(NoiseControl::Unknown(9)),
            "noise control",
        ),
    ];
    for (setting, what) in cases {
        refused(
            &h,
            Setting::Galaxy(setting),
            ApiError::InvalidValue { what },
        )
        .await;
    }
}

// plan call 1: one write at a time; the second is refused, not queued, and only one SET and one
// 0x61 are ever sent.
#[tokio::test(start_paused = true)]
async fn second_write_while_pending_is_busy() {
    let tail = format!("1000 out {SET_NOISE_REDUCTION}\n1000 out {OUT_STATUS}\n");
    let mut h = session(&tail).await;
    let first = h.set(nc(NoiseControl::NoiseReduction)).await;
    h.until("the write pending", |s| is_pending(&g(s).noise_control))
        .await;
    h.at(1_500).await;
    for setting in [
        GalaxySetting::AmbientLevel(3),
        GalaxySetting::NoiseControl(NoiseControl::Off),
        GalaxySetting::NoiseControl(NoiseControl::NoiseReduction),
    ] {
        let second = h.set(Setting::Galaxy(setting)).await;
        assert_eq!(second.await.unwrap(), Err(ApiError::WritePending));
    }
    let s = h.state.borrow().clone();
    assert!(!is_pending(&g(&s).ambient_level));
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    nothing_else_sent(&h, 20_000).await;
}

// plan call 1 (a missing touch side is the device's last report): a side left `None` keeps what
// the device last reported on this link, never a stale value.
#[tokio::test(start_paused = true)]
async fn touch_side_from_stale_value_is_refused() {
    let h = session("").await;
    let fresh = h.state.borrow().clone();
    let setting = GalaxySetting::TouchAndHold {
        left: Some(TouchAction::Volume),
        right: None,
    };
    // a live reading gives the missing side: the right earbud's raw 1 (voiceAssistant)
    assert_eq!(
        request_for(&setting, g(&fresh), pro()),
        Ok(Request::SetTouch(TouchAndHold { left: 3, right: 1 }))
    );
    // the same readings after the link dropped are stale: refused
    h.commands.send(SessionCommand::Close).await.unwrap();
    let (stale, _, _) = h.ended().await;
    assert_eq!(
        request_for(&setting, g(&stale), pro()),
        Err(ApiError::StateUnknown {
            feature: "touch and hold"
        })
    );
}

// our rule A1: the device never answered the status request, so there is no current touch value
// to keep a side from: refused, nothing sent.
#[tokio::test(start_paused = true)]
async fn touch_side_with_no_reading_is_refused() {
    let fixture = format!("# provenance: derived-upstream\n0 out {OUT_STATUS}\n");
    let mut h = start(&fixture, None).await;
    h.until("no reply", |s| {
        s.firmware == Reading::Error(ReadError::NoReply)
    })
    .await;
    refused(
        &h,
        Setting::Galaxy(GalaxySetting::TouchAndHold {
            left: Some(TouchAction::Volume),
            right: None,
        }),
        ApiError::StateUnknown {
            feature: "touch and hold",
        },
    )
    .await;
}

// our rule A3: a touch action the model's table does not list is not written
#[tokio::test(start_paused = true)]
async fn unknown_touch_action_is_refused() {
    let h = session("").await;
    refused(
        &h,
        Setting::Galaxy(GalaxySetting::TouchAndHold {
            left: Some(TouchAction::Unknown(9)),
            right: None,
        }),
        ApiError::InvalidValue {
            what: "touch and hold action",
        },
    )
    .await;
}

// plan call 11 and the session's own rule: a Galaxy session has no Sony settings; refused with
// nothing sent
#[tokio::test(start_paused = true)]
async fn a_sony_setting_is_refused() {
    let h = session("").await;
    for setting in [
        Setting::Dsee(true),
        Setting::PauseWhenTakenOff(true),
        Setting::SpeakToChat(true),
        Setting::VoiceNotifications(true),
    ] {
        refused(
            &h,
            setting,
            ApiError::FeatureNotOnModel {
                feature: "Sony headphone settings",
                model: "Galaxy Buds Pro",
            },
        )
        .await;
    }
}

// plan call 1: a setting asked for while the init still waits for the first status is held, then
// done on the status it was waiting for (the manager info goes out first).
#[tokio::test(start_paused = true)]
async fn a_setting_asked_during_init_waits_for_the_first_status() {
    let tail = format!(
        "1000 out {SET_NOISE_REDUCTION}\n1000 out {OUT_STATUS}\n1100 in {PUSH_NOISE_REDUCTION}\n"
    );
    let h = start(&init_with(&status_payload(), &tail), None).await;
    let answer = h.set(nc(NoiseControl::NoiseReduction)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        g(&s).noise_control,
        confirmed(NoiseControl::NoiseReduction, live_at(1100))
    );
    nothing_else_sent(&h, 10_000).await;
}

// plan call 1: the link drops while a write waits: it is answered not confirmed, shows the old
// value (stale now), and queued writes are refused
#[tokio::test(start_paused = true)]
async fn link_lost_while_pending_is_not_confirmed() {
    let tail = format!("1000 out {SET_NOISE_REDUCTION}\n1000 out {OUT_STATUS}\n");
    let mut h = start(&init_with(&status_payload(), &tail), Some(3_000)).await;
    h.init_done().await;
    h.at(1_000).await;
    let answer = h.set(nc(NoiseControl::NoiseReduction)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let (s, transport, _) = h.ended().await;
    assert_eq!(
        g(&s).noise_control,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: NoiseControl::NoiseReduction,
                last_confirmed: NoiseControl::Ambient,
            },
            freshness: Freshness::Stale { since: ms(3000) },
        }
    );
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

/// Writes `setting` (its SET frame is `set_hex`) on a session whose device answers the 0x61 with
/// the init status with `patches` (payload index, byte) applied. Returns the snapshot before the
/// write and the one after the confirmed answer.
async fn confirmed_by_status(
    setting: GalaxySetting,
    set_hex: &str,
    patches: &[(usize, u8)],
) -> (DeviceSnapshot, DeviceSnapshot) {
    let mut reply = status_payload();
    for (index, byte) in patches {
        assert_ne!(reply[*index], *byte, "the write must change byte {index}");
        reply[*index] = *byte;
    }
    let tail = format!(
        "1000 out {set_hex}\n1000 out {OUT_STATUS}\n1100 in {}\n",
        frame_hex(0x61, &reply)
    );
    let h = session(&tail).await;
    let before = h.state.borrow().clone();
    let answer = h.set(Setting::Galaxy(setting)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    nothing_else_sent(&h, 10_000).await;
    let after = h.state.borrow().clone();
    (before, after)
}

// derived-upstream: setEqPresets :739-749 sends [preset + 1] (bass boost = 1), the status carries
// the preset at byte 9 (:582; the init has 3 = dynamic), c7d169b.
#[tokio::test(start_paused = true)]
async fn eq_confirmed_by_extended_status() {
    let (before, after) = confirmed_by_status(
        GalaxySetting::Eq(GalaxyEq::BassBoost),
        SET_EQ_BASS_BOOST,
        &[(9, 1)],
    )
    .await;
    assert_eq!(g(&before).eq, confirmed(GalaxyEq::Dynamic, snapshot_at(40)));
    assert_eq!(
        g(&after).eq,
        confirmed(GalaxyEq::BassBoost, snapshot_at(1100))
    );
}

// derived-upstream: setNoiseCancellationLevel :733-737 sends [level] (0x83); byte 24 (:622) is
// 1 in the init.
#[tokio::test(start_paused = true)]
async fn anc_level_confirmed_by_extended_status() {
    let (before, after) = confirmed_by_status(
        GalaxySetting::AncLevel(0),
        "fd 04 00 83 00 cb 4e dd",
        &[(24, 0)],
    )
    .await;
    assert_eq!(g(&before).anc_level, confirmed(1, snapshot_at(40)));
    assert_eq!(g(&after).anc_level, confirmed(0, snapshot_at(1100)));
}

// derived-upstream: setNcCycleLegacy :794-813 sends [off, ambient, anc] for the left side, then
// the right (Pro: noiseControlModeDualSide), 0x79; byte 21 (:619, bits 4-6 left, 0-2 right,
// :382-406) is 0x56 in the init (left off + anc, right ambient + anc) and 0x36 for left off +
// ambient with the right unchanged, c7d169b.
#[tokio::test(start_paused = true)]
async fn noise_cycle_confirmed_by_extended_status() {
    let cycle = NoiseCycle {
        left: CycleSet {
            off: true,
            ambient: true,
            anc: false,
        },
        right: CycleSet {
            off: false,
            ambient: true,
            anc: true,
        },
    };
    let (before, after) = confirmed_by_status(
        GalaxySetting::NoiseCycle(cycle),
        "fd 09 00 79 01 01 00 00 01 01 4c 63 dd",
        &[(21, 0x36)],
    )
    .await;
    assert_ne!(
        g(&before).noise_cycle.value().map(WriteState::shown),
        Some(&cycle)
    );
    assert_eq!(g(&after).noise_cycle, confirmed(cycle, snapshot_at(1100)));
}

// derived-upstream: setDetectConversations :850-854 sends [enabled] (0x7A); byte 26 (:625) is 1.
#[tokio::test(start_paused = true)]
async fn detect_conversations_confirmed_by_extended_status() {
    let (before, after) = confirmed_by_status(
        GalaxySetting::DetectConversations(false),
        "fd 04 00 7a 00 92 e7 dd",
        &[(26, 0)],
    )
    .await;
    assert_eq!(
        g(&before).detect_conversations,
        confirmed(true, snapshot_at(40))
    );
    assert_eq!(
        g(&after).detect_conversations,
        confirmed(false, snapshot_at(1100))
    );
}

// derived-upstream: setDetectConversationsDuration :856-860 sends [duration] (0x7B, 2 = 15 s,
// configureWindow.js:249-250); byte 27 (:626) is 1 (10 s) in the init.
#[tokio::test(start_paused = true)]
async fn conversation_timeout_confirmed_by_extended_status() {
    let (before, after) = confirmed_by_status(
        GalaxySetting::ConversationTimeout(ConversationTimeout::Seconds15),
        "fd 04 00 7b 02 e1 f4 dd",
        &[(27, 2)],
    )
    .await;
    assert_eq!(
        g(&before).conversation_timeout,
        confirmed(ConversationTimeout::Seconds10, snapshot_at(40))
    );
    assert_eq!(
        g(&after).conversation_timeout,
        confirmed(ConversationTimeout::Seconds15, snapshot_at(1100))
    );
}

// derived-upstream: setStereoBalance :751-755 sends [bal] (0x8F); byte 29 (:631) is 16.
#[tokio::test(start_paused = true)]
async fn stereo_balance_confirmed_by_extended_status() {
    let (before, after) = confirmed_by_status(
        GalaxySetting::StereoBalance(8),
        "fd 04 00 8f 08 ae 8a dd",
        &[(29, 8)],
    )
    .await;
    assert_eq!(g(&before).stereo_balance, confirmed(16, snapshot_at(40)));
    assert_eq!(g(&after).stereo_balance, confirmed(8, snapshot_at(1100)));
}

// derived-upstream: setTouchPadLock :757-761 sends [enabled] (0x90); byte 10 (:603) is 0.
#[tokio::test(start_paused = true)]
async fn touch_lock_confirmed_by_extended_status() {
    let (before, after) = confirmed_by_status(
        GalaxySetting::TouchLock(true),
        "fd 04 00 90 01 ca 08 dd",
        &[(10, 1)],
    )
    .await;
    assert_eq!(g(&before).touch_lock, confirmed(false, snapshot_at(40)));
    assert_eq!(g(&after).touch_lock, confirmed(true, snapshot_at(1100)));
}

// derived-upstream: setSideTone :862-866 sends [enabled] (0x8B); byte 36 (:642) is 0.
#[tokio::test(start_paused = true)]
async fn sidetone_confirmed_by_extended_status() {
    let (before, after) = confirmed_by_status(
        GalaxySetting::Sidetone(true),
        "fd 04 00 8b 01 43 d7 dd",
        &[(36, 1)],
    )
    .await;
    assert_eq!(g(&before).sidetone, confirmed(false, snapshot_at(40)));
    assert_eq!(g(&after).sidetone, confirmed(true, snapshot_at(1100)));
}

// derived-upstream: setNoiseControlsWithOneEarbud :868-872 sends [enabled] (0x6F); byte 32 (:637)
// is 0.
#[tokio::test(start_paused = true)]
async fn one_earbud_confirmed_by_extended_status() {
    let (before, after) = confirmed_by_status(
        GalaxySetting::OneEarbud(true),
        "fd 04 00 6f 01 35 0b dd",
        &[(32, 1)],
    )
    .await;
    assert_eq!(g(&before).one_earbud, confirmed(false, snapshot_at(40)));
    assert_eq!(g(&after).one_earbud, confirmed(true, snapshot_at(1100)));
}

// derived-upstream: setOutsideDoubleTap :874-878 sends [enabled] (0x95); byte 31 (:634) is 1.
#[tokio::test(start_paused = true)]
async fn outside_double_tap_confirmed_by_extended_status() {
    let (before, after) = confirmed_by_status(
        GalaxySetting::OutsideDoubleTap(false),
        "fd 04 00 95 00 1e e7 dd",
        &[(31, 0)],
    )
    .await;
    assert_eq!(
        g(&before).outside_double_tap,
        confirmed(true, snapshot_at(40))
    );
    assert_eq!(
        g(&after).outside_double_tap,
        confirmed(false, snapshot_at(1100))
    );
}

// derived-upstream: setCustomizeAmbientSound :880-889 sends [enable, left, right, tone] (0x82);
// bytes 33-35 (:638; left = high nibble, right = low nibble of byte 34, :474-481) are 01 32 02
// in the init, 01 41 03 for left 4, right 1, tone 3.
#[tokio::test(start_paused = true)]
async fn ambient_custom_confirmed_by_extended_status() {
    let custom = AmbientCustom {
        enabled: true,
        left: 4,
        right: 1,
        tone: 3,
    };
    let (before, after) = confirmed_by_status(
        GalaxySetting::AmbientCustom(custom),
        "fd 07 00 82 01 04 01 03 75 cf dd",
        &[(34, 0x41), (35, 3)],
    )
    .await;
    assert_eq!(
        g(&before).ambient_custom,
        confirmed(
            AmbientCustom {
                enabled: true,
                left: 3,
                right: 2,
                tone: 2
            },
            snapshot_at(40)
        )
    );
    assert_eq!(
        g(&after).ambient_custom,
        confirmed(custom, snapshot_at(1100))
    );
}

// derived-upstream: the Pro's extended status carries the ambient level at byte 23 (:621, c7d169b).
// A refresh 0x61 is in flight when the SET is asked for: its reply may predate the SET, so the
// session holds the write until that reply (or its 5 s) has passed, then sends the SET and its
// own 0x61, and only the reply to that one decides. Frames, in order: refresh 0x61, SET, 0x61.
#[tokio::test(start_paused = true)]
async fn a_refresh_in_flight_is_waited_for_and_does_not_decide_the_write() {
    let old = status_payload();
    let mut new = status_payload();
    new[23] = 3;
    let tail = format!(
        "1000 out {OUT_STATUS}\n1300 in {}\n1300 out {SET_AMBIENT_LEVEL_3}\n1300 out {OUT_STATUS}\n\
         1500 in {}\n",
        frame_hex(0x61, &old),
        frame_hex(0x61, &new)
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(1_100).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    // the write waits: nothing is pending and the old value stands
    h.at(1_200).await;
    assert_eq!(
        g(&h.state.borrow()).ambient_level,
        confirmed(2, snapshot_at(40))
    );
    // the earlier reply (1300) is read as a refresh reply, not as the answer to the write: the
    // write is then pending on top of the value that reply showed
    h.at(1_400).await;
    let s = h.state.borrow().clone();
    assert_eq!(
        g(&s).ambient_level,
        Reading::Value {
            value: WriteState::Pending {
                requested: 3,
                last_confirmed: 2,
                since: ms(1300),
            },
            freshness: snapshot_at(1300),
        }
    );
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(g(&s).ambient_level, confirmed(3, snapshot_at(1500)));
    nothing_else_sent(&h, 20_000).await;
}

// the held queue is bounded (rule D2): with the init still waiting, the ninth setting is turned
// away at once and the eight held ones are answered when the status arrives; none sends a byte
// (each is out of range).
#[tokio::test(start_paused = true)]
async fn the_held_queue_is_bounded() {
    let fixture = format!(
        "# provenance: derived-upstream\n0 out {OUT_STATUS}\n3000 in {PRO_STATUS}\n\
         3001 out {OUT_MANAGER_INFO}\n"
    );
    let h = start(&fixture, None).await;
    let mut answers = Vec::new();
    for _ in 0..=crate::session::COMMAND_CAPACITY {
        answers.push(h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(9))).await);
    }
    let ninth = answers.pop().unwrap();
    assert_eq!(ninth.await.unwrap(), Err(ApiError::TooManyRequests));
    for held in answers {
        assert_eq!(
            held.await.unwrap(),
            Err(ApiError::InvalidValue {
                what: "ambient level"
            })
        );
    }
    nothing_else_sent(&h, 10_000).await;
}

// a setting held during init, then another asked for behind it: the first runs on the first
// status, the second after it has settled (and after its 0x61 was answered), each confirmed by
// its own report.
#[tokio::test(start_paused = true)]
async fn a_held_setting_is_followed_by_the_next() {
    let mut first_reply = status_payload();
    first_reply[12] = 1;
    let mut second_reply = first_reply.clone();
    second_reply[23] = 3;
    let tail = format!(
        "1000 out {SET_NOISE_REDUCTION}\n1000 out {OUT_STATUS}\n1100 in {PUSH_NOISE_REDUCTION}\n\
         1200 in {}\n1200 out {SET_AMBIENT_LEVEL_3}\n1200 out {OUT_STATUS}\n1400 in {}\n",
        frame_hex(0x61, &first_reply),
        frame_hex(0x61, &second_reply)
    );
    let h = start(&init_with(&status_payload(), &tail), None).await;
    let first = h.set(nc(NoiseControl::NoiseReduction)).await;
    let second = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(g(&s).ambient_level, confirmed(3, snapshot_at(1400)));
    assert_eq!(
        g(&s).noise_control,
        confirmed(NoiseControl::NoiseReduction, snapshot_at(1400))
    );
    nothing_else_sent(&h, 10_000).await;
}

// the protocol's other errors never come from a request; each still says what it is
#[test]
fn a_not_ported_layout_is_not_supported() {
    use super::super::write::refusal;
    use dc_protocol::galaxy::models::Layout;
    let model = "Galaxy Buds Pro";
    assert_eq!(
        refusal(
            &MessageError::LayoutNotPorted {
                layout: Layout::Live
            },
            model
        ),
        ApiError::NotSupported {
            reason: "this model's status layout is not ported yet"
        }
    );
    assert_ne!(
        refusal(&MessageError::NotAscii, model),
        refusal(&MessageError::TooShort { id: 0x61, len: 0 }, model)
    );
}

// Writes held behind an earlier 0x61 (the wait in `Session::set`). The refresh 0x61 goes out at
// 1000 and the setting is asked for at 1100, so the write waits until 6000 at the latest.

// plan call 1 and rule A1: "link dropped" and "shutting down" are distinct results. The link
// drops at 2000 while the write waits: the caller is told the device is not connected, and no
// SET is ever sent (lockstep: the fixture has only the refresh 0x61).
#[tokio::test(start_paused = true)]
async fn link_lost_while_a_write_waits_is_not_connected() {
    let tail = format!("1000 out {OUT_STATUS}\n");
    let mut h = start(&init_with(&status_payload(), &tail), Some(2_000)).await;
    h.init_done().await;
    h.at(1_000).await;
    h.refresh().await;
    h.at(1_100).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(answer.await.unwrap(), Err(ApiError::NotConnected));
    let (s, transport, _) = h.ended().await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
    assert!(!is_pending(&g(&s).ambient_level));
}

// Close is the one case that answers Shutdown: the owner asked the session to end while the
// write waited. Nothing is sent.
#[tokio::test(start_paused = true)]
async fn close_while_a_write_waits_is_shutdown() {
    let tail = format!("1000 out {OUT_STATUS}\n");
    let h = session(&tail).await;
    h.refresh().await;
    h.at(1_100).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    h.at(1_500).await;
    h.commands.send(SessionCommand::Close).await.unwrap();
    assert_eq!(answer.await.unwrap(), Err(ApiError::Shutdown));
    let (s, transport, _) = h.ended().await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
    assert!(!is_pending(&g(&s).ambient_level));
}

// derived-upstream: _parseExtendedStatusUpdate :630-642: a revision 4 status of 29 bytes carries
// no sidetone (needs revision 9), c7d169b. The refresh reply arrives while the write waits and
// takes the sidetone away, so the refusal is decided on what the reply showed, after the wait:
// no SET and no second 0x61 go out.
#[tokio::test(start_paused = true)]
async fn a_refusal_is_decided_after_the_wait() {
    let mut old_firmware = status_payload();
    old_firmware[0] = 4;
    old_firmware.truncate(29);
    let tail = format!(
        "1000 out {OUT_STATUS}\n1300 in {}\n",
        frame_hex(0x61, &old_firmware)
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(1_100).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::Sidetone(true))).await;
    assert_eq!(
        answer.await.unwrap(),
        Err(ApiError::NotSupported {
            reason: "this firmware does not report this setting, so a change could not be confirmed",
        })
    );
    let s = h.state.borrow().clone();
    assert!(unsupported(&g(&s).sidetone));
    nothing_else_sent(&h, 20_000).await;
}

// derived-upstream: setAmbientVolume :715-719 and the ambient level at status byte 23 (:621),
// c7d169b. The refresh is never answered. Its 5 s end at 6000 with the 0x61 still owed (a late
// reply may yet come and could not be told from the answer to a later one), so the write is
// refused with nothing sent. This test used to expect the SET to go out at 6000; that encoded
// the G2 ordering bug of the write-ordering audit (an expired request's late reply could settle
// the write), so only the expectation changed.
#[tokio::test(start_paused = true)]
async fn the_wait_expires_and_the_write_is_refused_while_the_status_is_owed() {
    let tail = format!("1000 out {OUT_STATUS}\n");
    let h = session(&tail).await;
    h.refresh().await;
    h.at(1_100).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    // still waiting: nothing is pending and the old value stands
    h.at(5_900).await;
    assert_eq!(
        g(&h.state.borrow()).ambient_level,
        confirmed(2, snapshot_at(40))
    );
    assert_eq!(
        answer.await.unwrap(),
        Err(ApiError::StateUnknown {
            feature: "settings"
        })
    );
    nothing_else_sent(&h, 20_000).await;
}

// G2 of the write-ordering audit. derived-upstream: setAmbientVolume :715-719, ambient level at
// status byte 23 (:621), c7d169b. A refresh 0x61 goes unanswered for 5 s and the write is
// refused. The late reply (level 2) then arrives and clears what was owed; the retry sends the
// SET and its own 0x61 and the reply to that one decides.
#[tokio::test(start_paused = true)]
async fn a_late_status_reply_does_not_decide_the_next_write() {
    let mut new = status_payload();
    new[23] = 3;
    let tail = format!(
        "1000 out {OUT_STATUS}\n6500 in {}\n7000 out {SET_AMBIENT_LEVEL_3}\n7000 out {OUT_STATUS}\n\
         7200 in {}\n",
        frame_hex(0x61, &status_payload()),
        frame_hex(0x61, &new)
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(6_100).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(
        answer.await.unwrap(),
        Err(ApiError::StateUnknown {
            feature: "settings"
        })
    );
    h.at(6_600).await;
    // the late reply is read as the refresh reply it is
    assert_eq!(
        g(&h.state.borrow()).ambient_level,
        confirmed(2, live_at(6500))
    );
    h.at(7_000).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(g(&s).ambient_level, confirmed(3, snapshot_at(7200)));
    nothing_else_sent(&h, 20_000).await;
}

// G1 of the write-ordering audit. derived-upstream: processData :142-218 (0x61 and 0x77 handled
// in arrival order), c7d169b. A refresh 0x61 is in flight when the SET is asked for. One read
// brings its reply and a 0x77 push (Off, the user touched the bud). The wait ends on the reply;
// the push, received before the SET, must be handled before the write is marked pending, so it
// neither ends the write nor stands in for the device's answer. The write is confirmed by the
// 0x77 that follows the SET.
#[tokio::test(start_paused = true)]
async fn a_frame_left_behind_the_prewait_does_not_decide_the_write() {
    let tail = format!(
        "1000 out {OUT_STATUS}\n1300 in {} {}\n1300 out {SET_NOISE_REDUCTION}\n1300 out {OUT_STATUS}\n\
         1500 in {PUSH_NOISE_REDUCTION}\n",
        frame_hex(0x61, &status_payload()),
        frame_hex(0x77, &[0]),
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(1_100).await;
    let answer = h.set(nc(NoiseControl::NoiseReduction)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        g(&s).noise_control,
        confirmed(NoiseControl::NoiseReduction, live_at(1500))
    );
    nothing_else_sent(&h, 20_000).await;
}

// R of the write-ordering audit. derived-upstream: setTouchAndHoldLRModes :788-792 ([left,
// right]) and the 0x92 touch update, c7d169b. The write is held while the init waits; when the
// status arrives, a 0x92 push (the right side is now volume, 3) sits unread in the channel. The
// SET keeps the right side the device holds now (03 03), not the one it held at init (03 01). The
// frame's CRC was computed by an independent script.
#[tokio::test(start_paused = true)]
async fn a_push_unread_in_the_channel_is_applied_before_the_set_is_built() {
    const SET_TOUCH_BOTH_VOLUME: &str = "fd 05 00 92 03 03 69 73 dd";
    let text = format!(
        "# provenance: derived-upstream\n0 out {OUT_STATUS}\n40 in {PRO_STATUS}\n40 in {}\n\
         41 out {OUT_MANAGER_INFO}\n41 out {SET_TOUCH_BOTH_VOLUME}\n41 out {OUT_STATUS}\n\
         200 in {}\n",
        frame_hex(0x92, &[2, 3]),
        frame_hex(0x92, &[3, 3])
    );
    let h = start(&text, None).await;
    let answer = h
        .set(Setting::Galaxy(GalaxySetting::TouchAndHold {
            left: Some(TouchAction::Volume),
            right: None,
        }))
        .await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    nothing_else_sent(&h, 10_000).await;
}

// Two 0x61 owed, then a write. derived-upstream: setAmbientVolume :715-719, ambient level at
// status byte 23 (:621), c7d169b. A refresh (1000) is unanswered; a second one (6100) is too.
// One late reply (6200) pays off one request: the write asked for at 6300 still waits, and goes
// out only when the second reply (7000) pays off the other; its own 0x61 is answered at 7200.
#[tokio::test(start_paused = true)]
async fn one_late_status_does_not_pay_off_two_owed_requests() {
    let mut new = status_payload();
    new[23] = 3;
    let old = frame_hex(0x61, &status_payload());
    let tail = format!(
        "1000 out {OUT_STATUS}\n6100 out {OUT_STATUS}\n6200 in {old}\n7000 in {old}\n\
         7000 out {SET_AMBIENT_LEVEL_3}\n7000 out {OUT_STATUS}\n7200 in {}\n",
        frame_hex(0x61, &new)
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(6_050).await;
    h.refresh().await;
    h.at(6_300).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    h.at(6_900).await;
    // still waiting: the first late reply did not release the write
    assert!(!is_pending(&g(&h.state.borrow()).ambient_level));
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        g(&h.state.borrow()).ambient_level,
        confirmed(3, snapshot_at(7200))
    );
    nothing_else_sent(&h, 20_000).await;
}
