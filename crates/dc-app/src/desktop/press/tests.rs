use dc_api::ListeningMode;
use dc_core::{LinkState, Reading, WriteState};

use super::*;
use crate::view::fixtures::{gym_buds, lost, setting, studio_cans};
use crate::view::microphone::TrayMic;

const NO: &dyn Fn(DeviceId) -> bool = &|_| false;
const NONE: &dyn Fn(DeviceId) -> Option<LinkRequest> = &|_| None;
const NO_MIC: &dyn Fn(DeviceId) -> Option<TrayMic> = &|_| None;

fn facts(devices: &[DeviceSnapshot]) -> Facts<'_> {
    Facts {
        devices,
        write_pending: NO,
        link_request: NONE,
        mic: NO_MIC,
    }
}

fn plays_to(d: &DeviceSnapshot) -> Output {
    Output::Bluetooth(d.id)
}

/// Gym Buds connected, as headphones the system does not play to.
fn other_buds_up() -> DeviceSnapshot {
    let mut buds = gym_buds();
    buds.link = studio_cans(80).link;
    buds
}

fn summary(decision: &Decision) -> &str {
    match decision {
        Decision::Nothing(n) => &n.summary,
        Decision::Write(..)
        | Decision::Mute(..)
        | Decision::ReadMic(_)
        | Decision::Link(..)
        | Decision::Busy => "",
    }
}

// derived-doc: features plan §11 and the coordinator's rulings of 2026-12-06: the target is the
// headphones this computer plays to; the mode after the confirmed one, in the model's order.
#[test]
fn next_mode_asks_for_the_mode_after_the_confirmed_one_and_wraps() {
    let cans = studio_cans(80);
    let devices = [cans.clone()];
    assert_eq!(
        decide(
            Action::NextMode,
            &Ok(plays_to(&cans)),
            None,
            &facts(&devices)
        ),
        Decision::Write(cans.id, Setting::Listening(setting(ListeningMode::Wind)))
    );
    let mut off = cans.clone();
    off.listening = Reading::Value {
        value: WriteState::Confirmed(setting(ListeningMode::Off)),
        freshness: crate::view::fixtures::live_at("2026-11-25T14:32:00Z"),
    };
    let devices = [off.clone()];
    assert_eq!(
        decide(
            Action::NextMode,
            &Ok(plays_to(&off)),
            None,
            &facts(&devices)
        ),
        Decision::Write(
            off.id,
            Setting::Listening(setting(ListeningMode::NoiseCancelling))
        )
    );
}

#[test]
fn nothing_connected_or_sound_elsewhere_changes_nothing_and_says_so() {
    let cans = lost(studio_cans(80));
    let devices = [cans.clone()];
    for action in [Action::NextMode, Action::Mute] {
        assert_eq!(
            summary(&decide(
                action,
                &Ok(plays_to(&cans)),
                None,
                &facts(&devices)
            )),
            "No headphones connected"
        );
    }
    // Connected headphones, but the system plays to speakers, to nothing, to a device it does not
    // list, or did not answer.
    let devices = [studio_cans(80)];
    for output in [
        Ok(Output::NotBluetooth),
        Ok(Output::NoDefault),
        Ok(Output::Bluetooth(DeviceId::from_bytes([9; 16]))),
        Err(DesktopError::NoService),
    ] {
        assert_eq!(
            summary(&decide(Action::NextMode, &output, None, &facts(&devices))),
            "Not sure which headphones"
        );
    }
}

#[test]
fn a_mode_not_known_or_waiting_is_not_changed() {
    let mut cans = studio_cans(80);
    cans.listening = Reading::Unsupported {
        reason: "not read".to_owned(),
    };
    let devices = [cans.clone()];
    assert_eq!(
        summary(&decide(
            Action::NextMode,
            &Ok(plays_to(&cans)),
            None,
            &facts(&devices)
        )),
        "Studio Cans: listening mode not changed"
    );
    let cans = studio_cans(80);
    let devices = [cans.clone()];
    let pending: &dyn Fn(DeviceId) -> bool = &|_| true;
    let f = Facts {
        write_pending: pending,
        ..facts(&devices)
    };
    assert_eq!(
        decide(Action::NextMode, &Ok(plays_to(&cans)), None, &f),
        Decision::Busy
    );
}

#[test]
fn mute_asks_for_the_other_of_the_confirmed_reading_and_reads_one_first() {
    let cans = studio_cans(80);
    let devices = [cans.clone()];
    for (mic, wanted) in [
        (
            TrayMic {
                muted: false,
                enabled: true,
            },
            Decision::Mute(cans.id, true),
        ),
        (
            TrayMic {
                muted: true,
                enabled: true,
            },
            Decision::Mute(cans.id, false),
        ),
        // Not read yet (or a change waits): read first, never guess.
        (
            TrayMic {
                muted: false,
                enabled: false,
            },
            Decision::ReadMic(cans.id),
        ),
    ] {
        let line = move |_| Some(mic);
        let f = Facts {
            mic: &line,
            ..facts(&devices)
        };
        assert_eq!(decide(Action::Mute, &Ok(plays_to(&cans)), None, &f), wanted);
    }
    assert_eq!(
        summary(&decide(
            Action::Mute,
            &Ok(plays_to(&cans)),
            None,
            &facts(&devices)
        )),
        "Studio Cans: microphone not changed"
    );
}

#[test]
fn connect_disconnects_what_plays_or_connects_the_ones_used_last() {
    let cans = studio_cans(80);
    let buds = gym_buds();
    let devices = [cans.clone(), buds.clone()];
    // Sound plays to the cans: they are disconnected.
    assert_eq!(
        decide(
            Action::Connect,
            &Ok(plays_to(&cans)),
            Some(buds.id),
            &facts(&devices)
        ),
        Decision::Link(cans.id, false)
    );
    // Sound plays elsewhere: the buds, used last and not connected, are connected.
    assert_eq!(
        decide(
            Action::Connect,
            &Ok(Output::NotBluetooth),
            Some(buds.id),
            &facts(&devices)
        ),
        Decision::Link(buds.id, true)
    );
    // The ones used last are connected, but sound is not on them: they are disconnected.
    let devices = [cans.clone(), other_buds_up()];
    assert_eq!(
        decide(
            Action::Connect,
            &Ok(Output::NoDefault),
            Some(buds.id),
            &facts(&devices)
        ),
        Decision::Link(buds.id, false)
    );
}

#[test]
fn connect_with_none_used_before_or_one_no_longer_paired_changes_nothing() {
    let cans = lost(studio_cans(80));
    let devices = [cans.clone()];
    assert_eq!(
        summary(&decide(
            Action::Connect,
            &Ok(Output::NotBluetooth),
            None,
            &facts(&devices)
        )),
        "No headphones to connect"
    );
    let gone = DeviceId::from_bytes([7; 16]);
    assert_eq!(
        summary(&decide(
            Action::Connect,
            &Ok(Output::NotBluetooth),
            Some(gone),
            &facts(&devices)
        )),
        "No headphones to connect"
    );
    let waiting: &dyn Fn(DeviceId) -> Option<LinkRequest> = &|_| Some(LinkRequest::Connecting);
    let f = Facts {
        link_request: waiting,
        ..facts(&devices)
    };
    assert_eq!(
        decide(
            Action::Connect,
            &Ok(Output::NotBluetooth),
            Some(cans.id),
            &f
        ),
        Decision::Busy
    );
}

// derived-doc: design/mock/index.html `TOASTS` (`mode`, `modefail`, `nodev` approved; `muted`,
// `mutefail`, `connected`, `connectfail` proposed in G122).
#[test]
fn the_notifications_say_what_was_confirmed_and_by_whom() {
    let cans = studio_cans(80);
    let text = |n: Notice| format!("{} / {}", n.summary, n.body);
    assert_eq!(
        text(mode_done(&cans, ListeningMode::Ambient)),
        "Studio Cans: Ambient Sound / Confirmed by the headphones."
    );
    assert_eq!(
        text(mode_failed(&cans, Some(ListeningMode::NoiseCancelling))),
        "Studio Cans did not confirm the change / Still on Noise Cancelling."
    );
    assert_eq!(
        text(mute_done(&cans, true)),
        "Studio Cans: microphone muted / Confirmed by the sound system."
    );
    assert_eq!(
        text(mute_failed(&cans, true)),
        "The sound system did not confirm the change / The microphone of Studio Cans is still on."
    );
    assert_eq!(
        text(link_done(&cans, true)),
        "Studio Cans connected / Confirmed by the system."
    );
    assert_eq!(
        text(link_failed(&cans, true)),
        "Studio Cans did not connect / The system did not confirm it. Nothing changed."
    );
    assert_eq!(
        text(no_headphones()),
        "No headphones connected / The shortcut changed nothing."
    );
    assert!(matches!(cans.link, LinkState::Connected { .. }));
}

// derived-doc: the coordinator's rulings of 2026-12-06 (3) and G122(b): Connect uses the
// headphones last connected through the app; a watch or band connected since does not replace
// them, and with none recorded this run the kept id is used.
#[test]
fn only_headphones_become_the_ones_used_last() {
    let cans = studio_cans(80);
    let mut watch = studio_cans(80);
    watch.id = DeviceId::from_bytes([3; 16]);
    watch.class = Some(dc_core::DeviceClass::Watch);
    let kept = DeviceId::from_bytes([4; 16]);
    let devices = [cans.clone(), watch.clone()];
    assert_eq!(
        last_headphones(Some(cans.id), Some(kept), &devices),
        Some(cans.id)
    );
    assert_eq!(
        last_headphones(Some(watch.id), Some(kept), &devices),
        Some(kept)
    );
    assert_eq!(last_headphones(None, Some(kept), &devices), Some(kept));
    assert_eq!(last_headphones(None, None, &devices), None);
}
