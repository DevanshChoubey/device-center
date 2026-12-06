use dc_core::{DeviceClass, Timestamp};

use super::*;
use crate::ListeningMode;

const NO: &dyn Fn(DeviceId) -> bool = &|_| false;
const YES: &dyn Fn(DeviceId) -> bool = &|_| true;
const NO_MIC: &dyn Fn(DeviceId) -> Option<Mic> = &|_| None;

fn setting(mode: ListeningMode) -> NcAsmSetting {
    NcAsmSetting {
        mode,
        focus_on_voice: false,
        ambient_level: 2,
    }
}

/// Connected headphones with the WH-1000XM4's modes, noise cancelling confirmed and read live.
fn cans() -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([2; 16]),
        Some("Studio Cans".to_owned()),
        Some("WH-1000XM4"),
        Some(DeviceClass::Headphones),
    );
    s.link = LinkState::Connected {
        since: Timestamp::from_millis(1),
    };
    // derived-upstream: deviceConfigs/WH-1000XM4.js, c7d169b (ambientSoundControl and
    // windNoiseReduction), in the model's order.
    s.listening_modes = &[
        ListeningMode::NoiseCancelling,
        ListeningMode::Wind,
        ListeningMode::Ambient,
        ListeningMode::Off,
    ];
    s.listening = Reading::Value {
        value: WriteState::Confirmed(setting(ListeningMode::NoiseCancelling)),
        freshness: Freshness::Live {
            received_at: Timestamp::from_millis(2),
        },
    };
    s
}

fn facts(devices: &[DeviceSnapshot]) -> Facts<'_> {
    Facts {
        devices,
        write_pending: NO,
        link_waiting: NO,
        mic: NO_MIC,
    }
}

// derived-doc: features plan §11 and the coordinator's rulings of 2026-12-06 (the same cases as
// dc-app's `desktop::press` tests, which run through this module).
#[test]
fn next_mode_asks_for_the_mode_after_the_confirmed_one() {
    let c = cans();
    let devices = [c.clone()];
    let output = Ok(Output::Bluetooth(c.id));
    assert_eq!(
        decide(Action::NextMode, &output, None, &facts(&devices)),
        Decision::Write(c.id, Setting::Listening(setting(ListeningMode::Wind)))
    );
    let busy = Facts {
        write_pending: YES,
        ..facts(&devices)
    };
    assert_eq!(
        decide(Action::NextMode, &output, None, &busy),
        Decision::Busy(c.id)
    );
}

#[test]
fn an_unclear_target_changes_nothing() {
    let c = cans();
    let devices = [c.clone()];
    for output in [
        Ok(Output::NotBluetooth),
        Ok(Output::NoDefault),
        Err(DesktopError::NotOnThisSystem),
    ] {
        assert_eq!(
            decide(Action::Mute, &output, None, &facts(&devices)),
            Decision::Nothing(Nothing::Unclear)
        );
        assert_eq!(
            decide(Action::Connect, &output, None, &facts(&devices)),
            Decision::Nothing(Nothing::NoLast)
        );
    }
    assert_eq!(
        decide(Action::NextMode, &Ok(Output::NoDefault), None, &facts(&[])),
        Decision::Nothing(Nothing::NoHeadphones)
    );
}

#[test]
fn mute_asks_for_the_other_of_the_read_mute() {
    let c = cans();
    let devices = [c.clone()];
    let output = Ok(Output::Bluetooth(c.id));
    let muted = |ready| move |_| Some(Mic { muted: true, ready });
    let (read, unread) = (muted(true), muted(false));
    let f = Facts {
        mic: &read,
        ..facts(&devices)
    };
    assert_eq!(
        decide(Action::Mute, &output, None, &f),
        Decision::Mute(c.id, false)
    );
    let f = Facts {
        mic: &unread,
        ..facts(&devices)
    };
    assert_eq!(
        decide(Action::Mute, &output, None, &f),
        Decision::ReadMic(c.id)
    );
    assert_eq!(
        decide(Action::Mute, &output, None, &facts(&devices)),
        Decision::Nothing(Nothing::MicNotChanged(c.id))
    );
}

#[test]
fn connect_uses_the_last_headphones_when_sound_goes_nowhere_known() {
    let mut c = cans();
    c.link = LinkState::NotConnected { last_seen: None };
    let devices = [c.clone()];
    assert_eq!(
        decide(
            Action::Connect,
            &Ok(Output::NotBluetooth),
            Some(c.id),
            &facts(&devices)
        ),
        Decision::Link(c.id, true)
    );
    let waiting = Facts {
        link_waiting: YES,
        ..facts(&devices)
    };
    assert_eq!(
        decide(
            Action::Connect,
            &Ok(Output::NoDefault),
            Some(c.id),
            &waiting
        ),
        Decision::Busy(c.id)
    );
}
