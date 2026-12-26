//! Tests of the Nothing session's write checks and the bytes each setting builds.

use dc_core::{ReadError, Timestamp};
use dc_protocol::nothing::frame::encode;
use dc_protocol::nothing::models::{NothingModel, model_by_id, model_by_name};

use super::*;
use crate::nothing::{
    NothingAction, NothingControl, NothingCurve, NothingFeature, NothingGesture, NothingNoise,
    NothingPress,
};

fn live() -> Freshness {
    Freshness::Live {
        received_at: Timestamp::from_millis(5),
    }
}

fn confirmed<T>(value: T) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Confirmed(value),
        freshness: live(),
    }
}

fn press(control: NothingControl, press: NothingPress, action: NothingAction) -> NothingGesture {
    NothingGesture {
        control,
        press,
        action,
    }
}

/// Readings of `model` as a finished init leaves them.
fn readings(model: &NothingModel) -> NothingReadings {
    let mut n = NothingReadings::for_model(Some(model), &dc_core::ReadError::NotReadYet);
    n.noise_control = confirmed(NothingNoise::Off);
    n.personalized_anc = confirmed(false);
    n.eq_preset = confirmed(EqPreset::Balanced);
    n.enhanced_bass = confirmed(EnhancedBass {
        enabled: true,
        level: Some(3),
    });
    n.low_latency = confirmed(false);
    n.in_ear_detection = confirmed(true);
    n.spatial_audio = confirmed(false);
    n.multipoint = confirmed(true);
    n.custom_eq = confirmed(NothingCurve {
        bass: 0,
        mid: 0,
        treble: 0,
    });
    // What a real Headphone (1) reports: nothing-toolbox `src/decode.rs` L606, commit eaa27f1.
    n.gestures = confirmed(vec![
        press(
            NothingControl::Wheel,
            NothingPress::Hold,
            NothingAction::None,
        ),
        press(
            NothingControl::Button,
            NothingPress::Single,
            NothingAction::NoiseAncTransparency,
        ),
        press(
            NothingControl::Button,
            NothingPress::Hold,
            NothingAction::Assistant,
        ),
    ]);
    n
}

/// The bytes of the SET a setting builds, with sequence number 13.
fn wire(model: &'static NothingModel, setting: NothingSetting) -> Result<String, ApiError> {
    let n = readings(model);
    let (_, set, _) = request_for(setting, model, &n)?;
    let bytes = encode(set.kind(), 13, &set.payload()).unwrap();
    Ok(bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" "))
}

// derived-upstream: the setters (nothingBudsSocket.js), c7d169b; frames from an independent
// script (plan task 8).
#[test]
fn latency_on_bytes() {
    let ear = model_by_id(0xB171).unwrap();
    assert_eq!(
        wire(ear, NothingSetting::LowLatency(true)).unwrap(),
        "55 60 01 40 f0 02 00 0d 01 00 b6 3f"
    );
}

#[test]
fn in_ear_off_bytes() {
    let ear = model_by_id(0xB171).unwrap();
    assert_eq!(
        wire(ear, NothingSetting::InEarDetection(false)).unwrap(),
        "55 60 01 04 f0 03 00 0d 01 01 00 bb 34"
    );
}

#[test]
fn multipoint_off_bytes() {
    let ear = model_by_id(0xB171).unwrap();
    assert_eq!(
        wire(ear, NothingSetting::Multipoint(false)).unwrap(),
        "55 60 01 1a f0 01 00 0d 00 98 08"
    );
}

// The EQ set follows the model: a listening-mode model uses F01D with its own byte for Rock.
#[test]
fn eq_write_uses_model_table() {
    let plus = model_by_name("CMF Buds 2 Plus").unwrap();
    assert_eq!(
        wire(plus, NothingSetting::EqPreset(EqPreset::Rock)).unwrap(),
        "55 60 01 1d f0 02 00 0d 01 00 3a fa"
    );
    // and the GET that follows asks the same message the parser reads
    let n = readings(plus);
    let (_, _, get) = request_for(NothingSetting::EqPreset(EqPreset::Rock), plus, &n).unwrap();
    assert_eq!(get.kind(), 0xC050);
}

// Turning bass off sends the level the device reported, as it sent it.
#[test]
fn bass_off_carries_the_reported_level() {
    let ear = model_by_id(0xB171).unwrap();
    let off = NothingSetting::EnhancedBass(EnhancedBass {
        enabled: false,
        level: None,
    });
    assert_eq!(wire(ear, off).unwrap(), {
        let bytes = encode(0xF051, 13, &[0, 6]).unwrap();
        bytes
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join(" ")
    });
}

#[test]
fn refusals_are_typed_and_build_nothing() {
    let ear = model_by_id(0xB171).unwrap();
    let buds_pro = model_by_id(0xB163).unwrap();
    let cmf_pro2 = model_by_id(0xB172).unwrap();
    let headphone = model_by_id(0xB198).unwrap();
    // a noise mode the model does not have
    assert_eq!(
        wire(
            buds_pro,
            NothingSetting::NoiseControl(NothingNoise::AncAdaptive)
        ),
        Err(ApiError::InvalidValue {
            what: "noise control mode"
        })
    );
    // a feature the model lacks
    assert_eq!(
        wire(ear, NothingSetting::SpatialAudio(true)),
        Err(ApiError::FeatureNotOnModel {
            feature: "spatial audio",
            model: "Nothing Ear"
        })
    );
    // multipoint on a model that restarts when it changes
    assert!(matches!(
        wire(cmf_pro2, NothingSetting::Multipoint(false)),
        Err(ApiError::NotSupported { .. })
    ));
    // a bass level above the model's cap, and level 0
    let bass = |level| {
        NothingSetting::EnhancedBass(EnhancedBass {
            enabled: true,
            level: Some(level),
        })
    };
    // (enhanced bass is turned off on this model, so its range check is asked directly)
    assert_eq!(
        set_request(bass(4), headphone, &readings(headphone)).unwrap_err(),
        ApiError::InvalidValue {
            what: "enhanced bass level"
        }
    );
    assert_eq!(
        wire(ear, bass(0)),
        Err(ApiError::InvalidValue {
            what: "enhanced bass level"
        })
    );
    assert!(wire(ear, bass(5)).is_ok());
    assert_eq!(
        wire(ear, bass(6)),
        Err(ApiError::InvalidValue {
            what: "enhanced bass level"
        })
    );
    // Advanced is never written
    assert_eq!(
        wire(headphone, NothingSetting::EqPreset(EqPreset::Advanced)),
        Err(ApiError::InvalidValue {
            what: "equalizer preset"
        })
    );
}

// Rule H3: a feature or preset that is turned off on the model is refused with its reason, before
// a byte is sent and whatever the reading says. The rows are `guard::OFF_ON_MODEL`.
#[test]
fn a_turned_off_feature_is_refused_with_its_reason() {
    let off = |id: u16, setting| {
        let model = model_by_id(id).unwrap();
        match wire(model, setting) {
            Err(ApiError::NotSupported { reason }) => reason,
            other => panic!("{}: {other:?}", model.name),
        }
    };
    let bass_off = NothingSetting::EnhancedBass(EnhancedBass {
        enabled: false,
        level: None,
    });
    assert!(
        off(0xB186, bass_off)
            .contains("not confirmed on this model yet, so Device Center does not show it")
    );
    let anc = NothingSetting::NoiseControl(NothingNoise::NoiseCancelling);
    // An Ear (Stick). (A CMF Buds 2a stood here until real ones settled its byte: abhinavbahadursingh/
    // cmfBuds2 `CLAUDE.md` L91-92, commit 9772e36; a CMF Buds until 2026-12-25: `guard::OFF_ON_MODEL`.)
    assert!(
        off(0xB157, anc)
            .contains("not confirmed on this model yet, so Device Center does not show it")
    );
    for id in [0xB185, 0xB168] {
        assert!(wire(model_by_id(id).unwrap(), anc).is_ok(), "{id:04X}");
    }
    // A CMF Buds Neo. The 2a's bass was here until its level byte was settled (`guard::WRITES_OFF`).
    for enabled in [true, false] {
        let bass = NothingSetting::EnhancedBass(EnhancedBass {
            enabled,
            level: Some(1),
        });
        assert!(
            off(0xB193, bass)
                .contains("not confirmed on this model yet, so Device Center only shows it")
        );
    }
    let personal = NothingSetting::PersonalizedAnc(true);
    assert!(
        off(0xB171, personal)
            .contains("not confirmed on this model yet, so Device Center does not show it")
    );
    let dirac = NothingSetting::EqPreset(EqPreset::Dirac);
    assert!(
        off(0xB193, dirac)
            .contains("not confirmed on this model yet, so Device Center does not set it")
    );
    let latency = NothingSetting::LowLatency(true);
    // The own curve of a CMF Buds 2 Plus: `guard::WRITES_BY_MODEL`. (Low latency stood here, on a B170, a B162 and a B172, until
    // a source was found for every model: `guard::RESTS_ON`.)
    let curve = NothingSetting::CustomEq(NothingCurve {
        bass: 1,
        mid: 0,
        treble: 0,
    });
    assert!(
        off(0xB184, curve)
            .contains("not confirmed on this model yet, so Device Center only shows it")
    );
    assert!(wire(model_by_id(0xB172).unwrap(), latency).is_ok());
    let balanced = NothingSetting::EqPreset(EqPreset::Balanced);
    assert!(
        off(0xB190, balanced)
            .contains("not confirmed on this model yet, so Device Center only shows it")
    );
    assert!(wire(model_by_id(0xB170).unwrap(), latency).is_ok());
    assert!(wire(model_by_id(0xB170).unwrap(), balanced).is_ok());
    let voice = NothingSetting::EqPreset(EqPreset::Voice);
    // and it is written where the sources agree (Voice on an Ear since 2026-12-25)
    for (id, setting) in [
        (0xB162, latency),
        (0xB162, balanced),
        (0xB171, voice),
        (0xB179, dirac),
    ] {
        assert!(wire(model_by_id(id).unwrap(), setting).is_ok(), "{id:04X}");
    }
    assert!(wire(model_by_id(0xB155).unwrap(), voice).is_ok());
    assert!(wire(model_by_id(0xB171).unwrap(), balanced).is_ok());
    assert!(wire(model_by_id(0xB155).unwrap(), personal).is_ok());
    assert!(wire(model_by_id(0xB172).unwrap(), dirac).is_ok());
}

// A front end shows a control by `change_refusal` and `choices`: on every model
// they say what the session does (rules A10 and H3). The expected side is the session's own
// refusal, so this pins agreement, not values.
#[test]
fn what_a_front_end_is_told_is_what_the_session_refuses() {
    use crate::nothing::NothingFeature as F;
    use dc_protocol::nothing::models::NOTHING_MODELS;
    let reason = |model, setting| match wire(model, setting) {
        Ok(_) => None,
        Err(ApiError::NotSupported { reason }) => Some(reason),
        Err(other) => panic!("{}: {setting:?}: {other:?}", model.name),
    };
    let lacks = |model, setting| {
        matches!(
            wire(model, setting),
            Err(ApiError::FeatureNotOnModel { .. })
        )
    };
    for model in &NOTHING_MODELS {
        let n = readings(model);
        let bass = NothingSetting::EnhancedBass(EnhancedBass {
            enabled: true,
            level: Some(1),
        });
        for (feature, setting) in [
            (F::PersonalizedAnc, NothingSetting::PersonalizedAnc(true)),
            (F::Bass, bass),
            (F::Latency, NothingSetting::LowLatency(true)),
            (F::InEar, NothingSetting::InEarDetection(true)),
            (F::Spatial, NothingSetting::SpatialAudio(true)),
            (F::Multipoint, NothingSetting::Multipoint(true)),
        ] {
            if !lacks(model, setting) {
                let told = n.change_refusal(feature);
                assert_eq!(told, reason(model, setting), "{} {feature:?}", model.name);
            }
        }
        // Read on some models only; the others say so in the reading.
        let unread = NothingReadings::for_model(Some(model), &dc_core::ReadError::NotReadYet);
        if !matches!(unread.custom_eq, Reading::Unsupported { .. }) {
            let curve = crate::nothing::NothingCurve {
                bass: 1,
                mid: 0,
                treble: -1,
            };
            let refused = reason(model, NothingSetting::CustomEq(curve));
            assert_eq!(n.change_refusal(F::CustomEq), refused, "{}", model.name);
            assert_eq!(n.choices.custom_eq, refused.is_none(), "{}", model.name);
        }
        if !matches!(unread.gestures, Reading::Unsupported { .. }) {
            let settable = n.change_refusal(F::Gestures).is_none();
            assert_eq!(settable, !n.choices.gestures.is_empty(), "{}", model.name);
        }
        for (_, mode) in model.noise.0 {
            let setting = NothingSetting::NoiseControl(*mode);
            let told = n.change_refusal(F::Noise);
            assert_eq!(told, reason(model, setting), "{} {mode:?}", model.name);
        }
        for (_, preset) in model.eq.0 {
            if *preset == EqPreset::Advanced {
                continue; // never asked for: the device sets it itself
            }
            let refused = reason(model, NothingSetting::EqPreset(*preset));
            if let Some(told) = n.change_refusal(F::Eq) {
                assert_eq!(Some(told), refused, "{} {preset:?}", model.name);
            } else {
                let offered = n.choices.eq.contains(preset);
                assert_eq!(offered, refused.is_none(), "{} {preset:?}", model.name);
                assert_eq!(n.choices.eq_off.contains(preset), !offered);
            }
        }
    }
}

// A reading that is stale, unread or pending cannot be written on.
#[test]
fn unusable_readings_refuse() {
    let ear = model_by_id(0xB171).unwrap();
    let setting = NothingSetting::LowLatency(true);
    let state = ApiError::StateUnknown {
        feature: "low latency mode",
    };
    let mut n = readings(ear);
    n.low_latency = Reading::Value {
        value: WriteState::Confirmed(false),
        freshness: Freshness::Stale {
            since: Timestamp::from_millis(9),
        },
    };
    assert_eq!(request_for(setting, ear, &n).unwrap_err(), state);
    n.low_latency = Reading::Error(dc_core::ReadError::NoReply);
    assert_eq!(request_for(setting, ear, &n).unwrap_err(), state);
    n.low_latency = Reading::Value {
        value: WriteState::Pending {
            requested: true,
            last_confirmed: false,
            since: Timestamp::from_millis(9),
        },
        freshness: live(),
    };
    assert_eq!(
        request_for(setting, ear, &n).unwrap_err(),
        ApiError::WritePending
    );
    // an unanswered read elsewhere never refuses a write: nothing here knows of one
    let n = readings(ear);
    assert!(request_for(setting, ear, &n).is_ok());
}

// Fix round 1 M1. derived-upstream: nothingBudsSocket.js:218-225, c7d169b (0x401F only
// without eqListeningModeType, 0x4050 only with it); models from the table (CMFBuds2Plus.js).
#[test]
fn eq_replies_are_gated_by_the_models_type() {
    let ear = model_by_id(0xB171).unwrap();
    let plus = model_by_name("CMF Buds 2 Plus").unwrap();
    assert!(!eq_reply_unused(Some(ear), kind::EQ_RET));
    assert!(eq_reply_unused(Some(ear), kind::LISTENING_MODE_RET));
    assert!(eq_reply_unused(Some(plus), kind::EQ_RET));
    assert!(!eq_reply_unused(Some(plus), kind::LISTENING_MODE_RET));
    assert!(!eq_reply_unused(None, kind::EQ_RET));
    assert!(!eq_reply_unused(Some(ear), kind::BATTERY_RET));
}

// provenance: derived-doc: the payload is the table of `readings` with one action changed, the
// form nothing-toolbox writes (`src/main.rs` L1149-1157, commit eaa27f1).
#[test]
fn a_headphone_gesture_sends_the_reported_table_with_the_change() {
    let headphone = model_by_id(0xB170).unwrap();
    let change = NothingSetting::Gesture(press(
        NothingControl::Button,
        NothingPress::Hold,
        NothingAction::NextEqPreset,
    ));
    let (_, set, get) = request_for(change, headphone, &readings(headphone)).unwrap();
    assert_eq!(
        set.payload(),
        [3, 6, 1, 7, 1, 6, 0x0A, 1, 0x16, 6, 0x0A, 7, 0x22]
    );
    assert_eq!(get.kind(), 0xC018);
}

#[test]
fn a_gesture_or_curve_that_is_not_checked_is_refused() {
    let button =
        |action| NothingSetting::Gesture(press(NothingControl::Button, NothingPress::Hold, action));
    let headphone = model_by_id(0xB170).unwrap();
    // For a Nothing phone, and not on a button at all.
    for action in [NothingAction::ChannelHop, NothingAction::VolumeUp] {
        assert_eq!(
            wire(headphone, button(action)),
            Err(ApiError::InvalidValue {
                what: "gesture action"
            })
        );
    }
    let reason = |id: u16, setting| match wire(model_by_id(id).unwrap(), setting) {
        Err(ApiError::NotSupported { reason }) => reason,
        other => panic!("{id:#06x}: {other:?}"),
    };
    let left = NothingSetting::Gesture(press(
        NothingControl::Left,
        NothingPress::Double,
        NothingAction::Next,
    ));
    // A B190 keeps the change and does not act on it. (A B155 stood here until 2026-12-25: `guard::RESTS_ON`.)
    assert!(reason(0xB190, left).contains("not confirmed on this model yet"));
    assert!(
        reason(0xB171, left)
            .contains("not confirmed on this model yet, so Device Center does not show it")
    );
    let curve = |treble| {
        NothingSetting::CustomEq(NothingCurve {
            bass: 0,
            mid: 0,
            treble,
        })
    };
    assert!(
        reason(0xB170, curve(1))
            .contains("not confirmed on this model yet, so Device Center only shows it")
    );
    assert!(wire(model_by_id(0xB172).unwrap(), curve(1)).is_ok());
    assert_eq!(
        wire(model_by_id(0xB172).unwrap(), curve(7)),
        Err(ApiError::InvalidValue {
            what: "equalizer gain"
        })
    );
    // A press the device did not report cannot be changed.
    assert_eq!(
        wire(model_by_id(0xB172).unwrap(), left),
        Err(ApiError::StateUnknown {
            feature: "gestures"
        })
    );
}

// A gesture write waits for a table that shows the change, and for that alone.
#[test]
fn a_gesture_is_confirmed_by_the_table_that_shows_it() {
    let headphone = model_by_id(0xB170).unwrap();
    let change = press(
        NothingControl::Wheel,
        NothingPress::Hold,
        NothingAction::NoiseCycle,
    );
    let setting = NothingSetting::Gesture(change);
    let mut n = readings(headphone);
    let before = n.gestures.value().unwrap().shown().clone();
    assert!(on_slot(
        &mut n,
        setting,
        Op::Start(Timestamp::from_millis(9))
    ));
    assert!(on_slot(&mut n, setting, Op::Pending));
    assert!(!on_slot(&mut n, setting, Op::Confirmed));
    let mut refused = n.clone();
    crate::session::reading::observe(&mut refused.gestures, before.clone(), live());
    assert!(!on_slot(&mut refused, setting, Op::Confirmed));
    let after = dc_protocol::nothing::gesture::changed(false, &before, change);
    crate::session::reading::observe(&mut n.gestures, after, live());
    assert!(on_slot(&mut n, setting, Op::Confirmed));
}

// Rows: `guard::WRITES_OFF` and `models::NC_BUDS_2A`. Until 2026-12-24 the bass of the Buds 2a was the one that is only shown.
#[test]
fn a_buds_2a_offers_noise_control_and_bass_and_a_neo_only_shows_its_bass() {
    let n = NothingReadings::for_model(model_by_id(0xB185), &ReadError::NotReadYet);
    assert_eq!(n.change_refusal(NothingFeature::Noise), None);
    let mut noise = n.choices.noise.clone();
    noise.sort_by_key(|mode| format!("{mode:?}"));
    assert_eq!(
        noise,
        [
            NothingNoise::NoiseCancelling,
            NothingNoise::Off,
            NothingNoise::Transparency
        ]
    );
    assert_eq!(n.choices.bass_max, Some(5));
    assert_eq!(n.read_only_reason(NothingFeature::Bass), None);
    let n = NothingReadings::for_model(model_by_id(0xB193), &ReadError::NotReadYet);
    // It is read.
    assert_eq!(n.enhanced_bass, Reading::Error(ReadError::NotReadYet));
    assert_eq!(n.choices.bass_max, None);
    assert!(n.read_only_reason(NothingFeature::Bass).is_some());
}
