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

// The equalizer of the Buds Pro, off from the RF test incident until 2026-12-25 (docs/galaxy-id-audit.md, "0x86"). A preset is
// one 0x86 frame with one byte, sent once, and the acknowledgement that names it confirms it. BudsLink's id (0x56), Samsung's
// RF test command, is in no frame. provenance: derived-doc, the sources at dc-protocol
// `the_buds_pro_equalizer_is_what_its_sources_send`; the answer is made up in the form pygalaxybuds waits for (`device.py`
// L122-L131).
#[tokio::test(start_paused = true)]
async fn an_equalizer_preset_is_confirmed_by_its_acknowledgement() {
    let tail = format!(
        "1000 out fd 04 00 86 01 1f a1 dd\n1000 out {OUT_STATUS}\n1040 in {}\n",
        frame_hex(0x42, &[0x86, 1])
    );
    let h = session(&tail).await;
    let before = h.state.borrow().clone();
    assert_eq!(g(&before).eq, confirmed(GalaxyEq::Dynamic, snapshot_at(40)));
    let answer = h
        .set(Setting::Galaxy(GalaxySetting::Eq(GalaxyEq::BassBoost)))
        .await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let after = h.state.borrow().clone();
    assert_eq!(
        g(&after).eq.value(),
        Some(&WriteState::Confirmed(GalaxyEq::BassBoost))
    );
    nothing_else_sent(&h, 10_000).await;
}

// The three models nobody is known to have tried it on: no preset goes out before the earbuds' own status has said which one
// is on, nor while that reading is of a link that is gone.
#[tokio::test(start_paused = true)]
async fn an_untried_equalizer_waits_for_the_preset_in_the_status() {
    use dc_protocol::galaxy::models::{GALAXY_MODELS, GalaxyModelId};
    let h = session("").await;
    let read = g(&h.state.borrow().clone()).clone();
    let setting = GalaxySetting::Eq(GalaxyEq::BassBoost);
    let unknown = Err(ApiError::StateUnknown {
        feature: "equalizer",
    });
    for id in [
        GalaxyModelId::BudsPro,
        GalaxyModelId::BudsLive,
        GalaxyModelId::BudsPlus,
    ] {
        let model = GALAXY_MODELS.iter().find(|m| m.id == id).unwrap();
        let mut now = read.clone();
        assert!(request_for(&setting, &now, model).is_ok(), "{id:?}");
        for why in [
            ReadError::NotReadYet,
            ReadError::NoReply,
            ReadError::NotReported,
        ] {
            now.eq = Reading::Error(why);
            assert_eq!(request_for(&setting, &now, model), unknown, "{id:?}");
        }
        now.eq = Reading::Value {
            value: WriteState::Confirmed(GalaxyEq::Dynamic),
            freshness: Freshness::Stale { since: ms(40) },
        };
        assert_eq!(request_for(&setting, &now, model), unknown, "{id:?}");
    }
}

// The same frame with no answer, and with an answer that names another preset: never shown as applied, never sent again.
#[tokio::test(start_paused = true)]
async fn an_equalizer_preset_without_its_acknowledgement_is_not_confirmed() {
    for answer in [None, Some([0x86, 3])] {
        let heard = answer.map_or(String::new(), |a| {
            format!("1040 in {}\n", frame_hex(0x42, &a))
        });
        let tail = format!("1000 out fd 04 00 86 01 1f a1 dd\n1000 out {OUT_STATUS}\n{heard}");
        let h = session(&tail).await;
        let outcome = h
            .set(Setting::Galaxy(GalaxySetting::Eq(GalaxyEq::BassBoost)))
            .await;
        assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
        let s = h.state.borrow().clone();
        assert_eq!(
            g(&s).eq.value(),
            Some(&WriteState::NotConfirmed {
                requested: GalaxyEq::BassBoost,
                last_confirmed: GalaxyEq::Dynamic,
            })
        );
        nothing_else_sent(&h, 10_000).await;
    }
}

// A preset nobody names is refused before a byte is sent, and the reading stays.
#[tokio::test(start_paused = true)]
async fn an_unknown_equalizer_preset_is_refused_and_nothing_is_sent() {
    let h = session("").await;
    refused(
        &h,
        Setting::Galaxy(GalaxySetting::Eq(GalaxyEq::Unknown(9))),
        ApiError::InvalidValue { what: "equalizer" },
    )
    .await;
    let s = h.state.borrow().clone();
    assert_eq!(g(&s).eq, confirmed(GalaxyEq::Dynamic, snapshot_at(40)));
}

// plan call 1 and risk 4: the reply still holds the old ambient level (byte 23 = 2): the write is
// not confirmed, the reply's value is what is shown, and the SET went out exactly once.
#[tokio::test(start_paused = true)]
async fn old_value_in_reply_is_not_confirmed() {
    let tail = format!(
        "1000 out {SET_AMBIENT_LEVEL_3}\n1000 out {OUT_STATUS}\n1100 in {}\n",
        frame_hex(0x61, &status_payload())
    );
    let h = session(&tail).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let s = h.state.borrow().clone();
    assert_eq!(
        g(&s).ambient_level,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: 3,
                last_confirmed: 2,
            },
            freshness: snapshot_at(1100),
        }
    );
    // never re-sent: the one `out` SET line of the fixture is the only one the session wrote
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

// plan call 1: a 0x42 with no value says nothing about the setting, so it settles nothing and
// changes nothing (one that names the value confirms the write: see `acks`).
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
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: NoiseControl::NoiseReduction,
                last_confirmed: NoiseControl::Ambient,
            },
            freshness: live_at(1100),
        }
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

// Nothing settings belong to a Nothing session; a Galaxy session refuses them and sends nothing.
#[tokio::test(start_paused = true)]
async fn galaxy_refuses_a_nothing_setting() {
    let h = session("").await;
    refused(
        &h,
        Setting::Nothing(crate::nothing::NothingSetting::LowLatency(true)),
        ApiError::FeatureNotOnModel {
            feature: "Nothing settings",
            model: "Galaxy Buds Pro",
        },
    )
    .await;
}
// Our rule (a session writes its own family's settings only): an OPPO-family setting is refused
// on a Galaxy session and nothing is sent.
#[tokio::test(start_paused = true)]
async fn galaxy_refuses_oppo_settings() {
    let h = session("").await;
    refused(
        &h,
        Setting::Oppo(crate::oppo::OppoSetting::Switch(
            crate::oppo::Feature::GameMode,
            true,
        )),
        ApiError::FeatureNotOnModel {
            feature: "OPPO-family settings",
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
        adaptive: false,
    };
    let some = CycleSet {
        off: true,
        ambient: false,
        anc: true,
        adaptive: false,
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

// our rule A3: a Galaxy session has no Fast Pair settings; refused with nothing sent
#[tokio::test(start_paused = true)]
async fn gfps_setting_is_not_on_galaxy() {
    let h = session("").await;
    refused(
        &h,
        Setting::Gfps(crate::GfpsSetting::NoiseControl(crate::AncState::Off)),
        ApiError::FeatureNotOnModel {
            feature: "Fast Pair settings",
            model: "Galaxy Buds Pro",
        },
    )
    .await;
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
    let h = Box::pin(session(&tail)).await;
    let before = h.state.borrow().clone();
    let answer = h.set(Setting::Galaxy(setting)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    nothing_else_sent(&h, 10_000).await;
    let after = h.state.borrow().clone();
    (before, after)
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

// derived-upstream: three bytes a side, left first (0x79), each side noise cancelling, ambient, off (the sources are at
// dc-protocol mode_tests.rs `noise_cycle_per_model`). Byte 21 (BudsLink :619, bits 4-6 left, 0-2 right, :382-406, c7d169b) is
// then 0x35 (left off and ambient, right off and noise cancelling).
#[tokio::test(start_paused = true)]
async fn noise_cycle_confirmed_by_extended_status() {
    let cycle = NoiseCycle {
        left: cycle_set(true, true, false),
        right: cycle_set(true, false, true),
    };
    let (before, after) = confirmed_by_status(
        GalaxySetting::NoiseCycle(cycle),
        "fd 09 00 79 00 01 01 01 00 01 59 54 dd",
        &[(21, 0x35)],
    )
    .await;
    assert_ne!(
        g(&before).noise_cycle.value().map(WriteState::shown),
        Some(&cycle)
    );
    assert_eq!(g(&after).noise_cycle, confirmed(cycle, snapshot_at(1100)));
}

fn cycle_set(off: bool, ambient: bool, anc: bool) -> CycleSet {
    CycleSet {
        off,
        ambient,
        anc,
        adaptive: false,
    }
}

// Byte 21 after a change decides it, not the bytes that went out: earbuds that took the three flags of a side the other way
// round (BudsLink's order) report off where noise cancelling was asked, and the change is "not confirmed" with what they report.
#[tokio::test(start_paused = true)]
async fn a_cycle_the_earbuds_took_the_other_way_round_is_not_confirmed() {
    let cycle = NoiseCycle {
        left: cycle_set(true, true, false),
        right: cycle_set(true, true, false),
    };
    let reported = NoiseCycle {
        left: cycle_set(false, true, true),
        right: cycle_set(false, true, true),
    };
    let mut reply = status_payload();
    reply[21] = 0x66;
    let tail = format!(
        "1000 out fd 09 00 79 00 01 01 00 01 01 58 50 dd\n1000 out {OUT_STATUS}\n1100 in {}\n",
        frame_hex(0x61, &reply)
    );
    let h = session(&tail).await;
    let answer = h
        .set(Setting::Galaxy(GalaxySetting::NoiseCycle(cycle)))
        .await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let shown = h.state.borrow().clone();
    assert_eq!(
        g(&shown).noise_cycle.value(),
        Some(&WriteState::NotConfirmed {
            requested: cycle,
            last_confirmed: reported,
        })
    );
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
// A refresh 0x61 is in flight when the SET is asked for. Under the 2026-12-01 amendment the write
// is not held behind it (this test used to expect the write to wait for the refresh reply): the
// SET and its own 0x61 go out at 1100, the refresh reply (1300, old value) pays the owed 0x61 and
// does not decide the write, and only the reply to the write's own 0x61 (1500) does. Frames, in
// order: refresh 0x61, SET, 0x61.
#[tokio::test(start_paused = true)]
async fn a_refresh_in_flight_does_not_hold_or_decide_the_write() {
    let old = status_payload();
    let mut new = status_payload();
    new[23] = 3;
    let tail = format!(
        "1000 out {OUT_STATUS}\n1100 out {SET_AMBIENT_LEVEL_3}\n1100 out {OUT_STATUS}\n\
         1300 in {}\n1500 in {}\n",
        frame_hex(0x61, &old),
        frame_hex(0x61, &new)
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(1_100).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    // the write is pending at once, on the value shown before
    h.at(1_200).await;
    assert!(is_pending(&g(&h.state.borrow()).ambient_level));
    // the refresh reply (1300, level 2) pays the owed 0x61: the write is still pending
    h.at(1_400).await;
    assert!(is_pending(&g(&h.state.borrow()).ambient_level));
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
         3001 out {OUT_MANAGER_INFO}\n3001 out {OUT_ALL_DATA}\n"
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
fn decoding_errors_are_named_apart() {
    use super::super::write::refusal;
    let model = "Galaxy Buds Pro";
    assert_ne!(
        refusal(&MessageError::NotAscii, model),
        refusal(&MessageError::TooShort { id: 0x61, len: 0 }, model)
    );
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
    assert_eq!(
        g(&s).ambient_level,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: 3,
                last_confirmed: 2,
            },
            freshness: Freshness::Stale { since: ms(2000) },
        }
    );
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
    assert_eq!(
        g(&s).ambient_level,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: 3,
                last_confirmed: 2,
            },
            freshness: Freshness::Stale { since: ms(1500) },
        }
    );
}

// derived-upstream: _parseExtendedStatusUpdate :630-642: a revision 4 status of 29 bytes carries
// no sidetone (needs revision 9), c7d169b. The refresh reply (1300) that takes the sidetone away
// pays off the owed 0x61: it is applied to every reading but the write's own (sidetone becomes
// unsupported), and it neither refuses the write nor decides it: the SET and the 0x61 went out at 1100, no answer to them comes, and the write ends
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
    // the refresh reply is applied to every reading but the write's own: the device says this
    // firmware has no sidetone
    assert!(unsupported(&g(&s).sidetone));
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
// at 6100; the forgiven entry of write 1 is forgotten 5 s later (11100) and leaves a ghost until
// its natural time (36100, Amendment 3b). Write 2 (11200) is inside it: NotConfirmed. Write 3
// (36500) works normally: its reply (36600) decides.
#[tokio::test(start_paused = true)]
async fn a_dropped_reply_costs_one_not_confirmed_then_writes_work() {
    const SET_AMBIENT_LEVEL_2: &str = "fd 04 00 84 02 1e f7 dd";
    let mut three = status_payload();
    three[23] = 3;
    let mut two_ = status_payload();
    two_[23] = 2;
    let tail = format!(
        "1000 out {OUT_STATUS}\n1100 out {SET_AMBIENT_LEVEL_3}\n1100 out {OUT_STATUS}\n\
         1300 in {}\n11200 out {SET_AMBIENT_LEVEL_2}\n11200 out {OUT_STATUS}\n11400 in {}\n\
         36500 out {SET_AMBIENT_LEVEL_2}\n36500 out {OUT_STATUS}\n36600 in {}\n",
        frame_hex(0x61, &three),
        frame_hex(0x61, &two_),
        frame_hex(0x61, &two_)
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(1_100).await;
    let first = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(11_200).await;
    let second = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(2))).await;
    // inside the ghost that forgiving write 1 left (its 0x61 sent at 1100 has its natural time at
    // 36100, Amendment 3b): no reply confirms, so NotConfirmed (stricter than before 3b)
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(36_500).await;
    let third = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(2))).await;
    assert_eq!(third.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        g(&h.state.borrow()).ambient_level,
        confirmed(2, snapshot_at(36600))
    );
    nothing_else_sent(&h, 60_000).await;
}

// A frame received before the owed reply is paid does not decide the write (G1). derived-upstream:
// processData :142-218 (0x61 and 0x77 handled in arrival order), c7d169b. A refresh 0x61 is in
// flight when the SET is asked for. A 0x77 push (Off) arrives at 1200, before the owed reply
// (1300) is paid: it predates the device handling our SET, so it does not decide the write (the
// reading it would settle stays pending, at 1250 and at 1400). The reply pays the owed 0x61 and
// is not the answer either; the 0x77 that follows (1500) confirms it.
#[tokio::test(start_paused = true)]
async fn frames_before_the_owed_reply_is_paid_do_not_decide_the_write() {
    let tail = format!(
        "1000 out {OUT_STATUS}\n1100 out {SET_NOISE_REDUCTION}\n1100 out {OUT_STATUS}\n\
         1200 in {}\n1300 in {}\n1500 in {PUSH_NOISE_REDUCTION}\n",
        frame_hex(0x77, &[0]),
        frame_hex(0x61, &status_payload()),
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(1_100).await;
    let answer = h.set(nc(NoiseControl::NoiseReduction)).await;
    h.at(1_250).await;
    assert!(is_pending(&g(&h.state.borrow()).noise_control));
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
         41 out {OUT_MANAGER_INFO}\n41 out {OUT_ALL_DATA}\n41 out {SET_TOUCH_BOTH_VOLUME}\n41 out {OUT_STATUS}\n\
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

// I1 of the review (probe P1), and Amendment 2(a): a dropped refresh, then a write of ambient level
// 3 (gate 1). A bud change (0x77 NR at 1200) and the status that pays the debt (1300, which shows
// noise control NR and level 3) predate the write's own reply, which never comes. Neither is
// thrown away: both change every reading but the write's own, so the other fields show what the
// device reported; the write itself ends NotConfirmed. derived-upstream: processData :142-218,
// c7d169b; status byte 12 is the noise control (1 = NR), byte 23 the ambient level.
#[tokio::test(start_paused = true)]
async fn reports_before_the_gate_is_paid_update_every_reading_but_the_writes_own() {
    let mut own = status_payload();
    own[23] = 3;
    own[12] = 1;
    let tail = format!(
        "1000 out {OUT_STATUS}\n1100 out {SET_AMBIENT_LEVEL_3}\n1100 out {OUT_STATUS}\n\
         1200 in {PUSH_NOISE_REDUCTION}\n1300 in {}\n",
        frame_hex(0x61, &own)
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(1_100).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    h.at(1_250).await;
    assert_eq!(
        g(&h.state.borrow()).noise_control,
        confirmed(NoiseControl::NoiseReduction, live_at(1200))
    );
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(20_000).await;
    let s = h.state.borrow().clone();
    // the debt-paying status (1300) is a reply to our request: Snapshot
    assert_eq!(
        g(&s).noise_control,
        confirmed(NoiseControl::NoiseReduction, snapshot_at(1300))
    );
    assert!(matches!(
        g(&s).ambient_level,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: 3,
                last_confirmed: 2
            },
            ..
        }
    ));
}

// I1 of the review (probe P4): the user moves the right touch-and-hold side to Volume while a
// write of ambient level 3 waits behind a dropped refresh. The 0x92 push (1200) and the status
// that pays the debt (1300, touch byte 0x?3) are applied to the touch reading, so a later
// touch-and-hold write keeps the side the device holds now (03 03), not the old one (03 01):
// the user's change is not reverted. derived-upstream: setTouchAndHoldLRModes :788-792 and the
// 0x92 touch update, c7d169b; the SET frame is that of the R test below.
#[tokio::test(start_paused = true)]
async fn a_change_reported_before_the_gate_is_paid_is_not_reverted_by_the_next_write() {
    const SET_TOUCH_BOTH_VOLUME: &str = "fd 05 00 92 03 03 69 73 dd";
    let left = status_payload()[11] >> 4;
    let mut own = status_payload();
    own[23] = 3;
    own[11] = (left << 4) | 3;
    let mut then = own.clone();
    then[11] = 0x33;
    let tail = format!(
        "1000 out {OUT_STATUS}\n1100 out {SET_AMBIENT_LEVEL_3}\n1100 out {OUT_STATUS}\n\
         1200 in {}\n1300 in {}\n\
         11200 out {SET_TOUCH_BOTH_VOLUME}\n11200 out {OUT_STATUS}\n11400 in {}\n",
        frame_hex(0x92, &[left, 3]),
        frame_hex(0x61, &own),
        frame_hex(0x61, &then),
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(1_100).await;
    let first = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(11_200).await;
    let second = h
        .set(Setting::Galaxy(GalaxySetting::TouchAndHold {
            left: Some(TouchAction::Volume),
            right: None,
        }))
        .await;
    // inside the ghost the forgiveness left (3b) the write is NotConfirmed (stricter than before);
    // what the test pins is the SET frame it sent: the side the device holds now, 03 03
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// M1 of the review (probe P2): a slow device. A refresh (1000) is late, and so is the write's own
// reply. W1 (6100) is paid by the late refresh reply (6200) and ends NotConfirmed (11100); its
// own 0x61 stays owed for 5 s more. W2 (11150) is inside that: W1's late reply (11200) pays that
// entry and does not decide W2, which ends NotConfirmed. It is never Confirmed on a reply that
// was read before W2's SET. derived-upstream: setAmbientVolume :715-719, c7d169b.
#[tokio::test(start_paused = true)]
async fn a_late_own_reply_after_forgiveness_does_not_settle_the_next_write() {
    let mut three = status_payload();
    three[23] = 3;
    let tail = format!(
        "1000 out {OUT_STATUS}\n6100 out {SET_AMBIENT_LEVEL_3}\n6100 out {OUT_STATUS}\n\
         6200 in {}\n11150 out {SET_AMBIENT_LEVEL_3}\n11150 out {OUT_STATUS}\n11200 in {}\n",
        frame_hex(0x61, &status_payload()),
        frame_hex(0x61, &three)
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(6_100).await;
    let first = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(11_150).await;
    let second = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
}

// M7 of the review: with an older 0x61 still owed (dropped at 1000), a refresh (6100 after the
// first expired) is answered at 6200: the reply stamps its readings Snapshot, and a refresh
// asked for at 6300 is not skipped as still in flight: it goes out and its reply (6350, ambient
// level 3) is read. A reply that is delivered only after the 6300 frame was written is shown only
// when the refresh was sent. derived-upstream: the 0x61 reply window (5 s), our rule A2.
#[tokio::test(start_paused = true)]
async fn an_answered_refresh_is_not_in_flight_while_an_old_one_is_owed() {
    let mut three = status_payload();
    three[23] = 3;
    let tail = format!(
        "1000 out {OUT_STATUS}\n6100 out {OUT_STATUS}\n6200 in {}\n6300 out {OUT_STATUS}\n\
         6350 in {}\n",
        frame_hex(0x61, &status_payload()),
        frame_hex(0x61, &three),
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(6_100).await;
    h.refresh().await;
    h.at(6_250).await;
    assert_eq!(
        g(&h.state.borrow()).ambient_level,
        confirmed(2, snapshot_at(6200))
    );
    h.at(6_300).await;
    h.refresh().await;
    h.at(6_400).await;
    assert_eq!(
        g(&h.state.borrow()).ambient_level,
        confirmed(3, snapshot_at(6350))
    );
    nothing_else_sent(&h, 20_000).await;
}

// Amendment 3 (the debt clock does not roll forward) with Amendment 3b (ghost quarantine): a
// refresh at 1000 is dropped (forgotten at 36000). A refresh at 21000 is answered at 21100: the
// reply pays the dropped one, and the 21000 request's own entry takes the earlier forget time
// (36000, not 56000). Without that the entry would stay owed and every write under steady polling
// would end NotConfirmed. The early forgetting leaves a ghost until 56000 (its natural time), so
// a write inside it (40000), answered at once, ends NotConfirmed: its reply could be the 21000
// read's. A write after the ghost lapses (56500) is decided by its own reply: Confirmed. The
// 56500 write is the moved one; before 3b the write at 40000 expected Confirmed.
#[tokio::test(start_paused = true)]
async fn polling_does_not_keep_a_dropped_reply_owed() {
    let mut three = status_payload();
    three[23] = 3;
    let tail = format!(
        "1000 out {OUT_STATUS}\n21000 out {OUT_STATUS}\n21100 in {}\n\
         40000 out {SET_AMBIENT_LEVEL_3}\n40000 out {OUT_STATUS}\n40100 in {}\n\
         56500 out {SET_AMBIENT_LEVEL_3}\n56500 out {OUT_STATUS}\n56600 in {}\n",
        frame_hex(0x61, &status_payload()),
        frame_hex(0x61, &three),
        frame_hex(0x61, &three)
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(21_000).await;
    h.refresh().await;
    h.at(40_000).await;
    let inside = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(inside.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(56_500).await;
    let after = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(after.await.unwrap(), Ok(WriteOutcome::Confirmed));
    nothing_else_sent(&h, 80_000).await;
}

// Amendment 3b, G4 and G5. Refreshes at 1000 and 12000 owe one 0x61 each. The first one's reply
// is late, not dropped (30000, level 2): it pays the first entry, and the second takes its forget
// time (36000, its natural time is 47000). The write at 36500 (level 3) finds the second
// forgotten: a ghost lives until 47000, and the write owes its own.
// derived-doc: the controller's brief, exec-brief.md Amendment 3b (2026-12-01); frames as the
// rest of this file.
async fn forgotten_read_then_write(write_at: u64, late: Option<u8>, own_level: u8) -> WriteOutcome {
    let mut own = status_payload();
    own[23] = own_level;
    let mut tail = format!(
        "1000 out {OUT_STATUS}\n12000 out {OUT_STATUS}\n30000 in {}\n\
         {write_at} out {SET_AMBIENT_LEVEL_3}\n{write_at} out {OUT_STATUS}\n",
        frame_hex(0x61, &status_payload()),
    );
    if let Some(level) = late {
        let mut late = status_payload();
        late[23] = level;
        tail = format!(
            "{tail}{} in {}\n",
            write_at.saturating_add(100),
            frame_hex(0x61, &late)
        );
    }
    tail = format!(
        "{tail}{} in {}\n",
        write_at.saturating_add(200),
        frame_hex(0x61, &own)
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(12_000).await;
    h.refresh().await;
    h.at(write_at).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    let outcome = answer.await.unwrap().unwrap();
    nothing_else_sent(&h, write_at.saturating_add(25_000)).await;
    outcome
}

// G4: the forgotten read's late reply says level 3 (the target); the device then refuses the SET
// and reports level 2 to the write's own 0x61. Expected: NotConfirmed.
#[tokio::test(start_paused = true)]
async fn g4_a_forgotten_reads_late_reply_equal_to_the_target_does_not_confirm_a_refused_write() {
    assert_eq!(
        forgotten_read_then_write(36_500, Some(3), 2).await,
        WriteOutcome::NotConfirmed
    );
}

// G5 inside the live ghost: the late reply says level 2 and the device applies the SET (own 0x61:
// level 3). The ghost is live, so no reply confirms: NotConfirmed (the cost of 3b, safe side).
#[tokio::test(start_paused = true)]
async fn g5_inside_a_live_ghost_is_not_confirmed() {
    assert_eq!(
        forgotten_read_then_write(36_500, Some(2), 3).await,
        WriteOutcome::NotConfirmed
    );
}

// G5 after the ghost lapsed (47000): the same write at 47500, answered by the device at once,
// is Confirmed.
#[tokio::test(start_paused = true)]
async fn g5_after_the_ghosts_lapse_is_confirmed() {
    assert_eq!(
        forgotten_read_then_write(47_500, None, 3).await,
        WriteOutcome::Confirmed
    );
}

// I-A (re-review probe GM1): forgiving a write that got no reply in time forgets its own 0x61
// early, and that leaves a ghost until its natural time (Amendment 3b). A refresh at 1000 is late;
// W1 (level 3, 6100) is paid its debt by the late reply (6200) and gets no reply of its own, so it
// ends NotConfirmed and is forgiven (forgotten at 11100 + 5 s). W2 (level 3, 16500) runs inside
// the ghost: W1's late reply (level 3, 16600) pays W1's entry and must not confirm W2, whose own
// reply (16700) says level 2: the device refused.
// derived-doc: the re-review's probe GM1 (wo-main-rereview.md), Amendment 3b.
#[tokio::test(start_paused = true)]
async fn forgiving_a_write_leaves_a_ghost_so_its_late_reply_does_not_confirm_the_next() {
    let mut three = status_payload();
    three[23] = 3;
    let tail = format!(
        "1000 out {OUT_STATUS}\n6100 out {SET_AMBIENT_LEVEL_3}\n6100 out {OUT_STATUS}\n\
         6200 in {}\n16500 out {SET_AMBIENT_LEVEL_3}\n16500 out {OUT_STATUS}\n16600 in {}\n\
         16700 in {}\n",
        frame_hex(0x61, &status_payload()),
        frame_hex(0x61, &three),
        frame_hex(0x61, &status_payload()),
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(6_100).await;
    let first = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(16_500).await;
    let second = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    nothing_else_sent(&h, 30_000).await;
}

// I-B (re-review): Amendment 3 for Galaxy under steady polling, which the single-refresh test
// above does not pin (it passes without the hand-over). A refresh at 1000 is dropped (forgotten
// at 36000). Refreshes every 20 s are each answered at once (21100, 41100, 61100): the 21100
// reply pays the dropped one, and the 21000 entry takes the earlier forget time (36000, natural
// 56000), leaving a ghost until 56000. Nothing else is owed from then on, so a write at 62000,
// after the ghost, answered at once, is decided by its own reply: Confirmed. Without the hand-over
// the 21000 entry stays owed, each reply pays the one before it, and the write at 62000 is gated
// behind the 61000 refresh: NotConfirmed.
// derived-doc: the re-review's suggested replacement (wo-main-rereview.md I-B), Amendment 3.
#[tokio::test(start_paused = true)]
async fn polling_every_20_s_after_a_dropped_reply_heals_once_the_ghost_lapses() {
    let mut three = status_payload();
    three[23] = 3;
    let plain = frame_hex(0x61, &status_payload());
    let tail = format!(
        "1000 out {OUT_STATUS}\n21000 out {OUT_STATUS}\n21100 in {plain}\n\
         41000 out {OUT_STATUS}\n41100 in {plain}\n61000 out {OUT_STATUS}\n61100 in {plain}\n\
         62000 out {SET_AMBIENT_LEVEL_3}\n62000 out {OUT_STATUS}\n62100 in {}\n",
        frame_hex(0x61, &three)
    );
    let h = session(&tail).await;
    h.refresh().await;
    for t in [21_000, 41_000, 61_000] {
        h.at(t).await;
        h.refresh().await;
    }
    h.at(62_000).await;
    let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    nothing_else_sent(&h, 80_000).await;
}

// Ruling 3b-c (I-D): the quarantine blocks deciding, never accounting. One reply is dropped (a
// refresh at 1000), then writes every 15 s from 35 s are each answered at once with the target.
// W(35 s) is paid the dropped refresh's debt first, so its own reply is the second one: not
// confirmed; its own entry is forgiven early and leaves a ghost until its natural time (70000).
// W(50 s) and W(65 s) are inside it (NotConfirmed); W(80 s) and W(95 s) are Confirmed. The heal
// bound the code gives is up to about 70 s after the drop.
// derived-doc: the controller's brief, exec-brief.md Ruling 3b-c (2026-12-01).
#[tokio::test(start_paused = true)]
async fn writes_every_15_s_after_a_dropped_reply_heal_after_the_ghost() {
    let mut three = status_payload();
    three[23] = 3;
    let reply = frame_hex(0x61, &three);
    let times = [35_000u64, 50_000, 65_000, 80_000, 95_000];
    let mut tail = format!("1000 out {OUT_STATUS}\n");
    for t in times {
        tail = format!(
            "{tail}{t} out {SET_AMBIENT_LEVEL_3}\n{t} out {OUT_STATUS}\n{} in {reply}\n",
            t.saturating_add(100)
        );
    }
    let h = session(&tail).await;
    h.refresh().await;
    let mut outcomes = Vec::new();
    for t in times {
        h.at(t).await;
        let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
        outcomes.push(answer.await.unwrap().unwrap());
    }
    assert_eq!(
        outcomes,
        vec![
            WriteOutcome::NotConfirmed,
            WriteOutcome::NotConfirmed,
            WriteOutcome::NotConfirmed,
            WriteOutcome::Confirmed,
            WriteOutcome::Confirmed,
        ]
    );
    nothing_else_sent(&h, 120_000).await;
}

// Ruling (PR #105 re-review, 2): the quarantine covers replies only. A push (an unsolicited 0x77,
// never a reply to a request of ours) inside a live ghost still decides a noise-control write
// under the push rule. Ghost as in G4: refreshes at 1000 and 12000, the first one's late reply at
// 30000, the write at 36500.
// derived-doc: the re-review's probe Gpush and its ruling (exec-brief.md), c7d169b for the 0x77.
#[tokio::test(start_paused = true)]
async fn a_push_inside_a_live_ghost_still_decides_a_write_under_the_push_rule() {
    let tail = format!(
        "1000 out {OUT_STATUS}\n12000 out {OUT_STATUS}\n30000 in {}\n\
         36500 out {SET_NOISE_REDUCTION}\n36500 out {OUT_STATUS}\n36600 in {PUSH_NOISE_REDUCTION}\n",
        frame_hex(0x61, &status_payload()),
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(12_000).await;
    h.refresh().await;
    h.at(36_500).await;
    let answer = h.set(nc(NoiseControl::NoiseReduction)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    nothing_else_sent(&h, 60_000).await;
}

// Ruling 3b-d: a write whose reply was quarantined owes no debt (3b-c), and leaves a short ghost
// of its own until its window end + 5 s, so its own slightly late reply cannot confirm the next
// write. Ghost as in G4 (refreshes at 1000 and 12000, the first one's late reply at 30000, ghost
// until 47000). W (level 3, 44000) is inside it: the ghost's late reply (44100, level 3) pays W's
// own entry and is quarantined; W times out at 49000. A same-mode retry W2 (49100) runs after the
// ghost lapsed: W's own late reply (51000, 2 s past its window, level 3) lands in W2's window and
// would pay W2's entry and confirm it, but the short ghost (until 54000) quarantines it; the
// device refuses W2 (its own reply at 53200 says level 2): NotConfirmed.
// Residual (accepted, documented): W's own reply later than the short ghost, behind a late ghost
// reply (two late replies in a row), is not told apart.
// derived-doc: the controller's brief, exec-brief.md Ruling 3b-d (2026-12-01).
#[tokio::test(start_paused = true)]
async fn a_quarantined_writes_own_late_reply_does_not_confirm_the_next_write() {
    let mut three = status_payload();
    three[23] = 3;
    let plain = frame_hex(0x61, &status_payload());
    let target = frame_hex(0x61, &three);
    let tail = format!(
        "1000 out {OUT_STATUS}\n12000 out {OUT_STATUS}\n30000 in {plain}\n\
         44000 out {SET_AMBIENT_LEVEL_3}\n44000 out {OUT_STATUS}\n44100 in {target}\n\
         49100 out {SET_AMBIENT_LEVEL_3}\n49100 out {OUT_STATUS}\n51000 in {target}\n\
         53200 in {plain}\n"
    );
    let h = session(&tail).await;
    h.refresh().await;
    h.at(12_000).await;
    h.refresh().await;
    h.at(44_000).await;
    let first = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(49_100).await;
    let retry = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
    assert_eq!(retry.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    nothing_else_sent(&h, 70_000).await;
}

// Ruling 3b-e: short ghosts never chain. One reply is dropped (a refresh at 1000), then writes every
// `step` ms from 35 s are each applied by the device and read back as the target at once. W(35 s)
// is paid the dropped refresh's debt and its forgiven entry leaves a ghost until 70000, which
// quarantines every write inside it; each of those leaves a short ghost (3b-d). A write held only
// by another write's short ghost ends NotConfirmed and leaves none, so the first write after
// both is Confirmed: `first_confirmed` ms after the start, within about 85 s of the drop.
// derived-doc: the controller's brief, exec-brief.md Ruling 3b-e (2026-12-01).
async fn writes_every(step: u64) -> Vec<(u64, WriteOutcome)> {
    let mut three = status_payload();
    three[23] = 3;
    let reply = frame_hex(0x61, &three);
    let times: Vec<u64> = (0..9)
        .map(|i: u64| i.saturating_mul(step).saturating_add(35_000))
        .collect();
    let mut tail = format!("1000 out {OUT_STATUS}\n");
    for t in &times {
        tail = format!(
            "{tail}{t} out {SET_AMBIENT_LEVEL_3}\n{t} out {OUT_STATUS}\n{} in {reply}\n",
            t.saturating_add(100)
        );
    }
    let h = session(&tail).await;
    h.refresh().await;
    let mut outcomes = Vec::new();
    for t in times {
        h.at(t).await;
        let answer = h.set(Setting::Galaxy(GalaxySetting::AmbientLevel(3))).await;
        outcomes.push((t, answer.await.unwrap().unwrap()));
    }
    outcomes
}

fn first_confirmed(outcomes: &[(u64, WriteOutcome)]) -> Option<u64> {
    let first = outcomes
        .iter()
        .find(|(_, outcome)| *outcome == WriteOutcome::Confirmed)?;
    Some(first.0)
}

#[tokio::test(start_paused = true)]
async fn writes_every_8_s_after_a_dropped_reply_heal_within_85_s() {
    let outcomes = writes_every(8_000).await;
    let first = first_confirmed(&outcomes);
    assert_eq!(first, Some(83_000), "{outcomes:?}");
    assert!(
        outcomes
            .iter()
            .filter(|(t, _)| *t >= 83_000)
            .all(|(_, o)| *o == WriteOutcome::Confirmed),
        "{outcomes:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn writes_every_6_s_after_a_dropped_reply_heal_within_85_s() {
    let outcomes = writes_every(6_000).await;
    let first = first_confirmed(&outcomes);
    assert_eq!(first, Some(77_000), "{outcomes:?}");
    assert!(
        outcomes
            .iter()
            .filter(|(t, _)| *t >= 77_000)
            .all(|(_, o)| *o == WriteOutcome::Confirmed),
        "{outcomes:?}"
    );
}

// Pixel Buds settings belong to the Pixel session: a Galaxy session refuses one, nothing sent.
#[tokio::test(start_paused = true)]
async fn a_pixel_setting_is_refused() {
    let h = session("").await;
    refused(
        &h,
        Setting::Pixel(crate::pixel::PixelSetting::VolumeEq(true)),
        ApiError::FeatureNotOnModel {
            feature: "Pixel Buds settings",
            model: "Galaxy Buds Pro",
        },
    )
    .await;
}
