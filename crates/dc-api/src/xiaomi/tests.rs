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

// derived-upstream: RedmiBuds6Play.js `eqPreset` and RedmiBuds5Pro.js (10, Custom), c7d169b
#[test]
fn presets_round_trip() {
    for raw in [0, 1, 5, 6, 7, 10] {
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
