use dc_core::{DeviceClass, DeviceId};

use super::*;

// derived-upstream: redmiBuds/redmiBudsSocket.js `setGesture` :992-1009 and RedmiBuds6Play.js
// (tap actions 1-5 and 8 for none; hold 1-5), c7d169b
#[test]
fn gesture_actions_by_slot() {
    for kind in [
        GestureKind::Single,
        GestureKind::Double,
        GestureKind::Triple,
    ] {
        assert_eq!(GestureAction::of(kind, 8), GestureAction::NoAction);
        assert_eq!(GestureAction::NoAction.wire(kind), Some(8));
    }
    // For touch and hold BudsLink swaps 0 and 8: the sources disagree, so neither is named.
    assert_eq!(
        GestureAction::of(GestureKind::Hold, 8),
        GestureAction::Unknown(8)
    );
    assert_eq!(GestureAction::NoAction.wire(GestureKind::Hold), None);
    assert_eq!(GestureAction::Unknown(9).wire(GestureKind::Single), None);
    for (raw, action) in [
        (1, GestureAction::PlayPause),
        (2, GestureAction::Previous),
        (3, GestureAction::Next),
        (4, GestureAction::VolumeUp),
        (5, GestureAction::VolumeDown),
    ] {
        for kind in GestureKind::ALL {
            assert_eq!(GestureAction::of(kind, raw), action);
            assert_eq!(action.wire(kind), Some(raw));
        }
    }
}

// derived-upstream: RedmiBuds6Play.js `eqPreset` and RedmiBuds5Pro.js (10, Custom), c7d169b, and
// XiaomiOpenWearStereoPro.js (14, 15 and 21), 583a2a9
#[test]
fn presets_round_trip() {
    for raw in [0, 1, 5, 6, 7, 10, 0x0E, 0x0F, 0x15] {
        assert_eq!(EqPreset::of(raw).wire(), Some(raw));
    }
    assert_eq!(EqPreset::of(3), EqPreset::Unknown(3));
    assert_eq!(EqPreset::Unknown(3).wire(), None);
}

// derived-doc: thetriu/OpenXia docs/feature-capture-findings.md:58 (the values of config 0x000B),
// f2650cf, and creeperkafasi/redmi-buds-linux PROTOCOL.md:317-319 (the same in the target info),
// e8a9b48, read 2026-12-21
#[test]
fn noise_control_modes_round_trip() {
    for (raw, mode) in [
        (0, NoiseControl::Off),
        (1, NoiseControl::NoiseCancelling),
        (2, NoiseControl::Transparency),
    ] {
        assert_eq!(NoiseControl::of(raw), mode);
        assert_eq!(mode.wire(), Some(raw));
    }
    assert_eq!(NoiseControl::of(3).wire(), None);
}

#[test]
fn a_model_reads_only_what_it_has() {
    let six_play = XIAOMI_MODELS
        .iter()
        .find(|m| m.name == "Redmi Buds 6 Play")
        .unwrap();
    let x = XiaomiReadings::for_model(Some(six_play), &ReadError::NotConnected);
    assert!(matches!(x.noise_control, Reading::Unsupported { .. }));
    assert_eq!(x.eq_preset, Reading::Error(ReadError::NotConnected));
    let unknown = XiaomiReadings::for_model(None, &ReadError::NotConnected);
    assert_eq!(
        unknown.noise_control,
        Reading::Error(ReadError::NotConnected)
    );
}

#[test]
fn listed_earbuds_are_named_by_the_family_until_their_session_reads_the_model() {
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([1; 16]),
        None,
        Some(FAMILY_LABEL),
        Some(DeviceClass::Earbuds),
    );
    xiaomi_unreadable(&mut s, &ReadError::NotConnected);
    assert_eq!(model_of(&s), None);
    assert_eq!(s.parts, [Part::Left, Part::Right, Part::Case]);
    assert!(matches!(s.listening, Reading::Unsupported { .. }));
    s.model = Some("Redmi Buds 6 Play");
    assert_eq!(model_of(&s).map(|m| m.name), Some("Redmi Buds 6 Play"));
}

/// `dcx` reads the app's snapshots and sends it settings over the local connection, as JSON.
#[test]
fn readings_and_settings_survive_json() {
    let x = XiaomiReadings::unrecognised("not in the table");
    let json = serde_json::to_string(&x).unwrap();
    assert_eq!(serde_json::from_str::<XiaomiReadings>(&json).unwrap(), x);
    for setting in [
        XiaomiSetting::NoiseControl(NoiseControl::Transparency),
        XiaomiSetting::EqPreset(EqPreset::Treble),
        XiaomiSetting::LowLatency(false),
        XiaomiSetting::Gesture {
            kind: GestureKind::Hold,
            side: Side::Left,
            action: GestureAction::VolumeUp,
        },
    ] {
        let json = serde_json::to_string(&setting).unwrap();
        assert_eq!(
            serde_json::from_str::<XiaomiSetting>(&json).unwrap(),
            setting
        );
    }
}

fn model(name: &str) -> &'static XiaomiModel {
    XIAOMI_MODELS.iter().find(|m| m.name == name).unwrap()
}

// provenance: derived-doc docs/xiaomi-id-audit.md "Changes per model" (2026-12-21), which names
// the two sources of each: the fourteen models, and what each takes (six opened 2026-12-25, whose two
// sources are in dc_protocol::xiaomi::evidence)
#[test]
fn a_front_end_is_told_what_each_model_takes() {
    use GestureKind::{Double, Hold, Single, Triple};
    let taps = &[Single, Double, Triple][..];
    let mut changed = Vec::new();
    for (name, noise, eq, latency, gestures) in [
        ("Redmi Buds 3 Pro", true, false, false, &[][..]),
        ("Redmi Buds 5 Pro", true, true, false, taps),
        ("Redmi Buds 5", true, true, false, &[]),
        ("Redmi Buds 6", true, true, false, taps),
        ("Redmi Buds 6 Active", false, true, false, taps),
        ("Redmi Buds 6 Lite", true, true, false, taps),
        (
            "Redmi Buds 6 Play",
            false,
            true,
            true,
            &[Single, Double, Triple, Hold],
        ),
        ("Redmi Buds 6 Pro", true, true, false, taps),
        ("Redmi Buds 8", true, false, false, taps),
        ("Redmi Buds 8 Active", false, false, false, taps),
        ("Redmi Buds 8 Lite", true, false, false, taps),
        ("Redmi Buds 8 Pro", true, true, false, taps),
        ("Xiaomi OpenWear", false, true, false, taps),
        ("Xiaomi OpenWear Pro", false, true, false, taps),
    ] {
        let m = model(name);
        let takes = |f| read_only_reason(m, f).is_none();
        assert_eq!(takes(XiaomiFeature::NoiseControl), noise, "{name}");
        assert_eq!(takes(XiaomiFeature::EqPreset), eq, "{name}");
        assert_eq!(!presets(m).is_empty(), eq, "{name}");
        assert_eq!(takes(XiaomiFeature::LowLatency), latency, "{name}");
        for kind in GestureKind::ALL {
            let listed = gestures.contains(&kind);
            assert_eq!(takes(XiaomiFeature::Gesture(kind)), listed, "{name}");
            assert_eq!(!gesture_actions(m, kind).is_empty(), listed, "{name}");
        }
        changed.push(name);
    }
    for m in &XIAOMI_MODELS {
        assert_eq!(reads_only(m), !changed.contains(&m.name), "{}", m.name);
        if reads_only(m) {
            assert!(read_only_reason(m, XiaomiFeature::EqPreset).is_some());
            assert!(read_only_reason(m, XiaomiFeature::Gesture(Single)).is_some());
        }
    }
}

// provenance: derived-doc docs/xiaomi-id-audit.md "Changes per model": the 6 Play's presets `00 01
// 05 06 07`; the 5 Pro's double tap without `08`
#[test]
fn the_choices_are_those_the_session_accepts() {
    assert_eq!(
        presets(model("Redmi Buds 6 Play")),
        [
            EqPreset::Standard,
            EqPreset::Treble,
            EqPreset::Bass,
            EqPreset::Voice,
            EqPreset::BoostVolume,
        ]
    );
    let double = gesture_actions(model("Redmi Buds 5 Pro"), GestureKind::Double);
    assert_eq!(
        double,
        [
            GestureAction::PlayPause,
            GestureAction::Previous,
            GestureAction::Next,
            GestureAction::VolumeUp,
            GestureAction::VolumeDown,
        ]
    );
    // No option is a number this app has no name for: a front end never offers one.
    for m in &XIAOMI_MODELS {
        assert!(
            presets(m)
                .iter()
                .all(|p| !matches!(p, EqPreset::Unknown(_)))
        );
        for kind in GestureKind::ALL {
            let actions = gesture_actions(m, kind);
            assert!(actions.iter().all(|a| a.wire(kind).is_some()), "{}", m.name);
        }
    }
}

// provenance: derived-doc docs/xiaomi-id-audit.md "Opened by two separate sources": the changes no
// project says it made on a real pair
#[test]
fn what_nobody_tried_is_said() {
    let said: Vec<(&str, String)> = XIAOMI_MODELS
        .iter()
        .filter_map(|m| Some((m.name, settings_not_tried(m)?)))
        .collect();
    let text = |what: &str| {
        format!(
            "As far as we know, nobody has tried these changes on this model yet: {what}. A change \
             counts only when the earbuds confirm it."
        )
    };
    let taps = "single, double and triple tap";
    assert_eq!(
        said,
        [
            (
                "Redmi Buds 6 Active",
                text("EQ preset, single, double and triple tap")
            ),
            ("Redmi Buds 6 Lite", text(taps)),
            ("Redmi Buds 8", text(taps)),
        ]
    );
}
