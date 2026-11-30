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
    AmbientCustom, ConversationTimeout, CycleSet, GalaxyEq, NoiseControl, NoiseCycle, Request,
    TouchAndHold,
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

// plan call 1: the link drops while a write waits for the device (its SET and 0x61 went out
// while a refresh was owed): it is answered not confirmed. This test used to expect NotConnected
// because the write was held behind the refresh and had not started; owed replies no longer hold
// a write (2026-12-01 amendment), so the write is in flight when the link drops.
#[tokio::test(start_paused = true)]
async fn link_lost_while_a_write_waits_is_not_confirmed() {
    let tail =
        format!("1000 out {OUT_STATUS}\n1100 out {SET_AMBIENT_LEVEL_3}\n1100 out {OUT_STATUS}\n");
    let mut h = start(&init_with(&status_payload(), &tail), Some(2_000)).await;
    h.init_done().await;
    h.at(1_000).await;
    h.refresh().await;
    h.at(1_100).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let (s, transport, _) = h.ended().await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
    assert!(!is_pending(&g(&s).ambient_level));
}

// Close while the write waits for the device: the write is in flight (the SET went out), so it
// is answered not confirmed. This test used to expect Shutdown because the write was held
// behind the refresh; owed replies no longer hold a write (2026-12-01 amendment).
#[tokio::test(start_paused = true)]
async fn close_while_a_write_waits_is_not_confirmed() {
    let tail =
        format!("1000 out {OUT_STATUS}\n1100 out {SET_AMBIENT_LEVEL_3}\n1100 out {OUT_STATUS}\n");
    let h = session(&tail).await;
    h.refresh().await;
    h.at(1_100).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    h.at(1_500).await;
    h.commands.send(SessionCommand::Close).await.unwrap();
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let (s, transport, _) = h.ended().await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
    assert!(!is_pending(&g(&s).ambient_level));
}

// derived-upstream: _parseExtendedStatusUpdate :630-642: a revision 4 status of 29 bytes carries
// no sidetone (needs revision 9), c7d169b. The refresh reply (1300) that takes the sidetone away
// pays off the owed 0x61 and is held while the write waits, so it neither refuses the write nor
// decides it: the SET and the 0x61 went out at 1100, no answer to them comes, and the write ends
// NotConfirmed. This test used to expect a refusal decided after a wait; the wait is gone (2026-12-01
// amendment), and a refusal is decided on the readings when the write is asked for.
#[tokio::test(start_paused = true)]
async fn a_refresh_reply_that_drops_a_field_does_not_decide_the_write() {
    let mut old_firmware = status_payload();
    old_firmware[0] = 4;
    old_firmware.truncate(29);
    let tail = format!(
        "1000 out {OUT_STATUS}\n1100 out {SET_AMBIENT_LEVEL_3}\n1100 out {OUT_STATUS}\n\
         1300 in {}\n",
        frame_hex(0x61, &old_firmware)
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(1_100).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let s = h.state.borrow().clone();
    assert!(!unsupported(&g(&s).sidetone));
    nothing_else_sent(&h, 20_000).await;
}

// derived-upstream: setAmbientVolume :715-719 and the ambient level at status byte 23 (:621),
// c7d169b. A refresh is never answered for 5 s (6000); the write asked for at 6100 is not held:
// the SET and its own 0x61 go out at once. The late refresh reply (6200, old level) pays off the
// owed 0x61 and does not settle the write; only the reply to the write's own 0x61 (6300) does.
// This test used to expect the SET to go out at 6000 after a wait; the wait is gone (2026-12-01
// amendment: owed replies never hold a write), the SET goes out when asked for.
#[tokio::test(start_paused = true)]
async fn an_expired_refresh_does_not_hold_the_set_and_its_late_reply_does_not_settle_it() {
    let mut new = status_payload();
    new[23] = 3;
    let tail = format!(
        "1000 out {OUT_STATUS}\n6100 out {SET_AMBIENT_LEVEL_3}\n6100 out {OUT_STATUS}\n\
         6200 in {}\n6300 in {}\n",
        frame_hex(0x61, &status_payload()),
        frame_hex(0x61, &new)
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(6_100).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    h.at(6_250).await;
    // the late reply is held: the write is still pending on the value shown before
    assert!(is_pending(&g(&h.state.borrow()).ambient_level));
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        g(&h.state.borrow()).ambient_level,
        confirmed(3, snapshot_at(6300))
    );
    nothing_else_sent(&h, 20_000).await;
}

// A dropped reply, then two writes. derived-upstream: setAmbientVolume :715-719, ambient level at
// status byte 23 (:621), c7d169b; the SET for level 2 (84 02) has its CRC from an independent
// script. The refresh at 1000 is never answered. Write 1 (1100) gets one reply, to its own 0x61
// (1300): it pays off the dropped refresh and is not the answer, so write 1 ends NotConfirmed
// at 6100. Write 2 (6200) works normally: its reply (6400) decides.
#[tokio::test(start_paused = true)]
async fn a_dropped_reply_costs_one_not_confirmed_then_writes_work() {
    const SET_AMBIENT_LEVEL_2: &str = "fd 04 00 84 02 1e f7 dd";
    let mut three = status_payload();
    three[23] = 3;
    let mut two_ = status_payload();
    two_[23] = 2;
    let tail = format!(
        "1000 out {OUT_STATUS}\n1100 out {SET_AMBIENT_LEVEL_3}\n1100 out {OUT_STATUS}\n\
         1300 in {}\n6200 out {SET_AMBIENT_LEVEL_2}\n6200 out {OUT_STATUS}\n6400 in {}\n",
        frame_hex(0x61, &three),
        frame_hex(0x61, &two_)
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(1_100).await;
    let first = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(6_200).await;
    let second = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(2))).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        g(&h.state.borrow()).ambient_level,
        confirmed(2, snapshot_at(6400))
    );
    nothing_else_sent(&h, 20_000).await;
}

// A frame received before the owed reply is paid does not decide the write (G1). derived-upstream:
// processData :142-218 (0x61 and 0x77 handled in arrival order), c7d169b. A refresh 0x61 is in
// flight when the SET is asked for. Its reply (1300) pays that request off: it neither changes
// the reading nor ends the write, which is still pending at 1400; the 0x77 push that follows
// (1500) confirms it.
#[tokio::test(start_paused = true)]
async fn frames_before_the_owed_reply_is_paid_do_not_decide_the_write() {
    let tail = format!(
        "1000 out {OUT_STATUS}\n1100 out {SET_NOISE_REDUCTION}\n1100 out {OUT_STATUS}\n\
         1300 in {}\n1500 in {PUSH_NOISE_REDUCTION}\n",
        frame_hex(0x61, &status_payload()),
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(1_100).await;
    let answer = h.set(nc(NoiseControl::NoiseReduction)).await;
    h.at(1_400).await;
    assert!(is_pending(&g(&h.state.borrow()).noise_control));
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

// Two 0x61 owed, then a write whose replies equal its target. derived-upstream: setAmbientVolume
// :715-719, ambient level at status byte 23 (:621), c7d169b. Two refreshes (1000, 6100) are
// unanswered; the write asked for at 6300 goes out at once. Three statuses all show level 3: the
// first two pay off the owed requests and are not the answer (the write is still pending at
// 7100), the third (7200) decides.
#[tokio::test(start_paused = true)]
async fn two_owed_replies_equal_to_the_target_are_not_the_answer() {
    let mut three = status_payload();
    three[23] = 3;
    let reply = frame_hex(0x61, &three);
    let tail = format!(
        "1000 out {OUT_STATUS}\n6100 out {OUT_STATUS}\n6300 out {SET_AMBIENT_LEVEL_3}\n\
         6300 out {OUT_STATUS}\n6400 in {reply}\n7000 in {reply}\n7200 in {reply}\n"
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(6_050).await;
    h.refresh().await;
    h.at(6_300).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    h.at(7_100).await;
    assert!(is_pending(&g(&h.state.borrow()).ambient_level));
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        g(&h.state.borrow()).ambient_level,
        confirmed(3, snapshot_at(7200))
    );
    nothing_else_sent(&h, 20_000).await;
}

// Owed counts reset at link start (amendment). A new session is made for every link, so a reply
// owed on a link that ended is not owed on the next. Link 1: a refresh (1000) is never answered
// and the link closes; link 2 is a fresh link whose one write is decided by its one reply, which
// would only be NotConfirmed if the count had followed the device across the reconnect. This test
// cannot fail first: the count lives in the session, which is new for every link, and the test
// guards that it stays so.
#[tokio::test(start_paused = true)]
async fn owed_replies_do_not_survive_a_reconnect() {
    let first = session(&format!("1000 out {OUT_STATUS}\n")).await;
    first.refresh().await;
    first.at(1_500).await;
    first.commands.send(SessionCommand::Close).await.unwrap();
    first.ended().await;

    let mut reply = status_payload();
    reply[23] = 3;
    let tail = format!(
        "1000 out {SET_AMBIENT_LEVEL_3}\n1000 out {OUT_STATUS}\n1100 in {}\n",
        frame_hex(0x61, &reply)
    );
    let second = session(&tail).await;
    let answer = second
        .set(Setting::Galaxy(GalaxySetting::AmbientLevel(3)))
        .await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
}

// Amendment 2: an owed reply is forgotten 30 s after its request expired. A refresh at 1000 is
// dropped (expired 6000, forgotten 36000). A write at 40000 is decided by its one reply, so it is
// Confirmed at once; inside the 30 s it would have been NotConfirmed (see
// `a_dropped_reply_costs_one_not_confirmed_then_writes_work`).
#[tokio::test(start_paused = true)]
async fn an_owed_reply_is_forgotten_30_s_after_it_expired() {
    let mut reply = status_payload();
    reply[23] = 3;
    let tail = format!(
        "1000 out {OUT_STATUS}\n40000 out {SET_AMBIENT_LEVEL_3}\n40000 out {OUT_STATUS}\n\
         40100 in {}\n",
        frame_hex(0x61, &reply)
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(40_000).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    nothing_else_sent(&h, 60_000).await;
}
