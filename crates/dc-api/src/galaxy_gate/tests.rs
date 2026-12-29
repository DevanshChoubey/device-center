//! The gate answers what the protocol's own gate answers, per model.
//!
//! Provenance of the per-model modes: the task brief (the Buds and Buds+ take Ambient Sound and
//! Off, the Buds Live Noise Cancelling and Off), which is BudsLink `deviceConfigs/GalaxyBuds.js`,
//! `GalaxyBudsPlus.js` and `GalaxyBudsLive.js` `features` (`ambientSound` on the first two,
//! `noiseCancellation` on the last), commit c7d169b; the Buds Pro's three are its config's
//! `noiseControl`, `ambientSound` and `noiseCancellation`. The Buds3's ambient mode is a place
//! where BudsLink and GalaxyBudsClient disagree (`send_gate.rs`), so it is not offered.
//! derived-upstream: BudsLink c7d169b.

use dc_core::{DeviceClass, DeviceId};
use dc_protocol::galaxy::models::GALAXY_MODELS;

use super::*;

fn snapshot_of(name: Option<&'static str>) -> DeviceSnapshot {
    DeviceSnapshot::not_connected(
        DeviceId::from_bytes([1; 16]),
        None,
        name,
        Some(DeviceClass::Earbuds),
    )
}

fn modes(name: &'static str) -> Vec<NoiseControl> {
    galaxy_noise_modes(&snapshot_of(Some(name)))
}

#[test]
fn the_buds_pro_takes_three_modes_and_not_adaptive() {
    assert_eq!(
        modes("Galaxy Buds Pro"),
        [
            NoiseControl::Off,
            NoiseControl::NoiseReduction,
            NoiseControl::Ambient
        ]
    );
}

#[test]
fn the_buds_and_buds_plus_take_ambient_sound_and_off() {
    for name in ["Galaxy Buds", "Galaxy Buds+"] {
        assert_eq!(
            modes(name),
            [NoiseControl::Off, NoiseControl::Ambient],
            "{name}"
        );
    }
}

#[test]
fn the_buds_live_takes_noise_cancelling_and_off() {
    assert_eq!(
        modes("Galaxy Buds Live"),
        [NoiseControl::Off, NoiseControl::NoiseReduction]
    );
}

#[test]
fn a_mode_the_sources_disagree_on_is_not_offered() {
    // send_gate.rs: the Buds3's ambient and adaptive modes are disputed.
    assert_eq!(
        modes("Galaxy Buds3"),
        [NoiseControl::Off, NoiseControl::NoiseReduction]
    );
}

// provenance: derived-upstream: GalaxyBudsClient Buds4DeviceSpec.cs:19 and Buds4ProDeviceSpec.cs:19
// (`NoiseControlAdaptive`), 9896f5e; BudsLink GalaxyBuds4.js:9 and GalaxyBuds4Pro.js:9
// (`adaptiveNoiseControl`), a7fce99. derived-doc: the Buds3 Pro is BudsLink's and
// jcarmog/galaxybook-settings' (277defa, `PLAN.md:81`, a real one acknowledged it). Only BudsLink
// lists it for the Buds3 FE.
#[test]
fn adaptive_is_offered_on_the_buds4_family_and_the_buds3_pro_only() {
    for model in &GALAXY_MODELS {
        let takes = matches!(
            model.name,
            "Galaxy Buds3 Pro" | "Galaxy Buds4" | "Galaxy Buds4 Pro"
        );
        assert_eq!(
            modes(model.name).contains(&NoiseControl::Adaptive),
            takes,
            "{}",
            model.name
        );
        // A cycle with Adaptive is taken on the same three (send_gate.rs `writes_new_cycle`).
        let side = CycleSet {
            off: false,
            ambient: false,
            anc: true,
            adaptive: true,
        };
        let cycle = GalaxySetting::NoiseCycle(NoiseCycle {
            left: side,
            right: side,
        });
        let answer = galaxy_can_set(&snapshot_of(Some(model.name)), &cycle);
        assert_eq!(answer.is_ok(), takes, "{}", model.name);
    }
}

#[test]
fn every_mode_offered_is_one_the_protocol_frames_and_no_other_is() {
    for model in &GALAXY_MODELS {
        let s = snapshot_of(Some(model.name));
        let offered = galaxy_noise_modes(&s);
        for mode in MODES {
            let framed = Request::SetNoiseControl(mode).frame(model).is_ok();
            assert_eq!(offered.contains(&mode), framed, "{} {mode:?}", model.name);
        }
    }
}

#[test]
fn an_unknown_model_takes_no_mode_and_refuses_every_setting() {
    for s in [snapshot_of(None), snapshot_of(Some("Not A Galaxy"))] {
        assert_eq!(galaxy_noise_modes(&s), []);
        assert_eq!(
            galaxy_can_set_feature(&s, GalaxyFeature::TouchLock),
            Err(GalaxyRefusal::UnknownModel)
        );
        assert!(!galaxy_reports_charging(&s));
    }
}

#[test]
fn a_feature_the_model_lacks_is_not_on_the_model() {
    // The Galaxy Buds has no noise cancelling level (BudsLink GalaxyBuds.js features).
    let s = snapshot_of(Some("Galaxy Buds"));
    let refused = galaxy_can_set_feature(&s, GalaxyFeature::AncLevel);
    assert!(
        matches!(
            refused,
            Err(GalaxyRefusal::NotOnModel {
                model: "Galaxy Buds",
                ..
            })
        ),
        "{refused:?}"
    );
    let text = refused.map_err(|r| r.reason()).unwrap_err();
    assert!(text.ends_with("is not available on Galaxy Buds."), "{text}");
}

#[test]
fn a_disputed_setting_is_refused_as_not_supported_yet() {
    // send_gate.rs: the sources disagree on the Buds3's ambient level.
    let s = snapshot_of(Some("Galaxy Buds3"));
    assert_eq!(
        galaxy_can_set_feature(&s, GalaxyFeature::AmbientLevel),
        Err(GalaxyRefusal::NotSupportedYet {
            model: "Galaxy Buds3"
        })
    );
}

// provenance: derived-upstream: GalaxyBudsClient Buds4Pro/DeviceSpecTests.cs:12-18 (9896f5e), the Buds4
// firmware has no handler for 0x95; its Buds4 Pro does not list the feature either (`:27`).
#[test]
fn double_tap_for_volume_is_not_offered_on_the_buds4_family() {
    for model in ["Galaxy Buds4", "Galaxy Buds4 Pro"] {
        assert_eq!(
            galaxy_can_set_feature(&snapshot_of(Some(model)), GalaxyFeature::OutsideDoubleTap),
            Err(GalaxyRefusal::NotSupportedYet { model })
        );
    }
}

// provenance: observed for the Buds2 and Buds4 Pro (dc-protocol galaxy/captures/*_equalizer.txt),
// derived-doc for the others (docs/galaxy-id-audit.md, "0x86"). The Buds Pro, Buds Live and Buds+ since 2026-12-25.
#[test]
fn the_equalizer_is_off_except_on_the_models_it_is_shown_to_work_on() {
    for model in &GALAXY_MODELS {
        let expected = match model.name {
            "Galaxy Buds2" | "Galaxy Buds2 Pro" | "Galaxy Buds3 Pro" | "Galaxy Buds4"
            | "Galaxy Buds4 Pro" | "Galaxy Buds Core" | "Galaxy Buds3" | "Galaxy Buds FE"
            | "Galaxy Buds Pro" | "Galaxy Buds Live" | "Galaxy Buds+" | "Samsung T1" => Ok(()),
            _ => Err(GalaxyRefusal::EqualizerOff),
        };
        let s = snapshot_of(Some(model.name));
        assert_eq!(
            galaxy_can_set_feature(&s, GalaxyFeature::Eq),
            expected,
            "{}",
            model.name
        );
    }
    assert_eq!(
        GalaxyRefusal::EqualizerOff.reason(),
        "Equalizer changes are turned off in this version while a safety fix is checked."
    );
}

#[test]
fn the_buds_pro_settings_are_unchanged() {
    // The Buds Pro has no dispute in send_gate.rs since 2026-12-25: every feature its table lists is allowed.
    let s = snapshot_of(Some("Galaxy Buds Pro"));
    for feature in [
        GalaxyFeature::NoiseControl,
        GalaxyFeature::AmbientLevel,
        GalaxyFeature::AncLevel,
        GalaxyFeature::NoiseCycle,
        GalaxyFeature::DetectConversations,
        GalaxyFeature::ConversationTimeout,
        GalaxyFeature::StereoBalance,
        GalaxyFeature::TouchLock,
        GalaxyFeature::TouchAndHold,
        GalaxyFeature::Sidetone,
        GalaxyFeature::OneEarbud,
        GalaxyFeature::OutsideDoubleTap,
        GalaxyFeature::AmbientCustom,
        GalaxyFeature::Eq,
        GalaxyFeature::LowLatency,
    ] {
        assert_eq!(galaxy_can_set_feature(&s, feature), Ok(()), "{feature:?}");
    }
}

// send_gate.rs `Disputes::low_latency`, from GalaxyBudsClient (9896f5e) or Gadgetbridge (a0948ee, the Buds Pro) and
// PairFree's reading of Samsung's apps (0ebba78): two have it for the Buds2 and Buds Pro; Samsung's app alone for the
// Buds FE, which is enough since 2026-12-26; only another client for the Buds4; none for the first Buds.
#[test]
fn low_latency_is_taken_only_where_samsungs_app_has_it() {
    let ask = |name| galaxy_can_set_feature(&snapshot_of(Some(name)), GalaxyFeature::LowLatency);
    assert_eq!(ask("Galaxy Buds2"), Ok(()));
    assert_eq!(ask("Galaxy Buds Pro"), Ok(()));
    assert_eq!(ask("Galaxy Buds FE"), Ok(()));
    for model in ["Galaxy Buds4", "Galaxy Buds4 Pro"] {
        assert_eq!(
            ask(model),
            Err(GalaxyRefusal::NotSupportedYet { model }),
            "{model}"
        );
    }
    assert_eq!(
        ask("Galaxy Buds"),
        Err(GalaxyRefusal::NotOnModel {
            model: "Galaxy Buds",
            feature: "low latency"
        })
    );
}

// The three answers the app tells apart for Adaptive. Taken: two sources each (send_gate.rs; the
// Buds3 Pro's are in docs/galaxy-id-audit.md). Refused though a source lists it: `NotSupportedYet`, not
// "not on this model" (`Disputes::adaptive_mode`). No source lists it for the others.
#[test]
fn adaptive_is_taken_not_checked_or_not_on_the_model() {
    let ask = |name| {
        galaxy_can_set(
            &snapshot_of(Some(name)),
            &GalaxySetting::NoiseControl(NoiseControl::Adaptive),
        )
    };
    for model in ["Galaxy Buds3 Pro", "Galaxy Buds4", "Galaxy Buds4 Pro"] {
        assert_eq!(ask(model), Ok(()), "{model}");
    }
    for model in ["Galaxy Buds3", "Galaxy Buds3 FE"] {
        assert_eq!(
            ask(model),
            Err(GalaxyRefusal::NotSupportedYet { model }),
            "{model}"
        );
    }
    for model in ["Galaxy Buds", "Galaxy Buds Pro", "Galaxy Buds2 Pro"] {
        assert!(
            matches!(ask(model), Err(GalaxyRefusal::NotOnModel { .. })),
            "{model}: {:?}",
            ask(model)
        );
    }
}

#[test]
fn touch_options_follow_the_model_table() {
    // GalaxyBuds.js touchOptions: no noiseControl option on the original Buds; the Buds Pro
    // lists it (deviceConfigs/GalaxyBudsPro.js).
    let ask = |name, action| {
        galaxy_can_set(
            &snapshot_of(Some(name)),
            &GalaxySetting::TouchAndHold {
                left: Some(action),
                right: None,
            },
        )
    };
    assert_eq!(ask("Galaxy Buds Pro", TouchAction::NoiseControl), Ok(()));
    assert!(matches!(
        ask("Galaxy Buds", TouchAction::NoiseControl),
        Err(GalaxyRefusal::NoSuchValue { .. })
    ));
}

#[test]
fn a_level_above_the_models_highest_is_refused() {
    // The Buds Pro's ambient volume tops at 3 (GalaxyBudsPro.js ambientVolumeMax).
    let s = snapshot_of(Some("Galaxy Buds Pro"));
    assert_eq!(galaxy_can_set(&s, &GalaxySetting::AmbientLevel(3)), Ok(()));
    assert!(matches!(
        galaxy_can_set(&s, &GalaxySetting::AmbientLevel(4)),
        Err(GalaxyRefusal::NoSuchValue { .. })
    ));
}

#[test]
fn charging_follows_the_capability_table() {
    // The Buds Pro has no chargingState (GalaxyBudsPro.js); the Buds2 has.
    assert!(!galaxy_reports_charging(&snapshot_of(Some(
        "Galaxy Buds Pro"
    ))));
    assert!(galaxy_reports_charging(&snapshot_of(Some("Galaxy Buds2"))));
}

// provenance: `dc-protocol` `galaxy/messages/find.rs`: 0xA0 on these five (BudsLink a7fce99,
// GalaxyBudsClient 9896f5e, Gadgetbridge a0948ee), the Buds+ has no
// source shown to be independent, 0xA6 only on the others. A stop goes to all.
#[test]
fn find_starts_on_five_models_and_stops_on_every_model() {
    use dc_protocol::galaxy::messages::{FIND_NOT_INDEPENDENT, FIND_ONLY_WHILE_WORN};

    let ringable = [
        "Galaxy Buds",
        "Galaxy Buds Live",
        "Galaxy Buds Pro",
        "Galaxy Buds2",
        "Galaxy Buds2 Pro",
    ];
    for model in &GALAXY_MODELS {
        let s = snapshot_of(Some(model.name));
        let expected = if ringable.contains(&model.name) {
            Ok(())
        } else {
            let reason = if model.name == "Galaxy Buds+" {
                FIND_NOT_INDEPENDENT
            } else {
                FIND_ONLY_WHILE_WORN
            };
            Err(GalaxyRefusal::Unproven { reason })
        };
        assert_eq!(
            galaxy_can_set_feature(&s, GalaxyFeature::Find),
            expected,
            "{}",
            model.name
        );
        let stop = GalaxySetting::Find(FindAction::Stop);
        assert_eq!(galaxy_can_set(&s, &stop), Ok(()), "{}", model.name);
    }
}
