//! Expected words: derived-doc, design/mock/music-quality.js `STATES` (approved 2026-12-24 by the
//! coordinator, under the owner's delegation); each test names its scene.

use std::collections::BTreeMap;

use dc_api::desktop::mic::Headset;

use super::*;
use crate::view::fixtures::{gym_buds, lost, studio_cans};
use crate::view::microphone::{NotConfirmed, Waiting};

const LINUX: System = System {
    ends_call: true,
    held_by_app: false,
};
const MAC: System = System {
    ends_call: false,
    held_by_app: true,
};

#[expect(
    clippy::unnecessary_wraps,
    reason = "a reading is a result: the page takes it so"
)]
fn reading(quality: Option<Quality>, keep: Keep, other_mic: bool) -> Reading {
    Ok(MicReading {
        headsets: quality.map_or_else(BTreeMap::new, |quality| {
            let headset = Headset {
                muted: false,
                quality,
            };
            BTreeMap::from([(studio_cans(72).id, headset)])
        }),
        keep,
        other_mic,
    })
}

type Reading = Result<MicReading, DesktopError>;

fn state(r: &Reading) -> MicState<'_> {
    MicState {
        reading: Some(r),
        waiting: None,
        not_confirmed: None,
    }
}

const CALL: Option<Quality> = Some(Quality::Call);

/// The button of a headset that is in call quality.
fn fix(r: &Reading, system: System) -> Option<Fix> {
    call(&studio_cans(72), state(r), system).unwrap().fix
}

#[test]
fn nothing_is_said_unless_the_sound_system_reads_call_quality_now() {
    for r in [
        reading(Some(Quality::Music), Keep::Off, true),
        reading(None, Keep::Off, true),
        reading(None, Keep::On, true),
        Err(DesktopError::NoService),
    ] {
        assert_eq!(call(&studio_cans(72), state(&r), LINUX), None, "{r:?}");
    }
    let none = MicState {
        reading: None,
        waiting: None,
        not_confirmed: None,
    };
    assert_eq!(call(&studio_cans(72), none, LINUX), None);
    // A headset that is away is not "in call quality now", nor is another one.
    let r = reading(CALL, Keep::Off, true);
    assert_eq!(call(&lost(studio_cans(72)), state(&r), LINUX), None);
    assert_eq!(call(&gym_buds(), state(&r), LINUX), None);
}

// Scenes `mq-call`, `mq-nomic`, `mq-back`, `mq-mac-app`, `mq-mac-nomic`, `mq-windows`.
#[test]
fn the_button_is_there_only_when_it_can_help() {
    let off = reading(CALL, Keep::Off, true);
    assert_eq!(fix(&off, LINUX), Some(Fix::Keep));
    let alone = reading(CALL, Keep::Off, false);
    assert_eq!(fix(&alone, LINUX), Some(Fix::Ask));
    let kept = reading(CALL, Keep::On, true);
    assert_eq!(fix(&kept, LINUX), Some(Fix::Back));
    assert_eq!(fix(&kept, MAC), None);
    assert_eq!(fix(&reading(CALL, Keep::NoOtherMic, false), MAC), None);
    let windows = reading(CALL, Keep::NotOnThisSystem, true);
    assert_eq!(fix(&windows, MAC), None);
    let said = call(&studio_cans(72), state(&windows), MAC).unwrap();
    assert!(said.rest.contains("Windows does not let Device Center"));
    assert_eq!(said.tray, "In call quality");
}

// Scenes `mq-wait` and `mq-failed` (rule A5).
#[test]
fn a_change_waits_and_a_failed_one_offers_to_try_again() {
    let r = reading(CALL, Keep::Off, true);
    let waiting = MicState {
        waiting: Some(Waiting {
            control: Control::Keep,
            to: true,
        }),
        ..state(&r)
    };
    let said = call(&studio_cans(72), waiting, LINUX).unwrap();
    assert_eq!((said.bold, said.rest, said.fix), (NOW, WAITING, None));
    let on = switch(&studio_cans(72), waiting, LINUX).unwrap().on;
    assert_eq!(on, Some((false, true)), "the confirmed value stays");
    let failed = MicState {
        not_confirmed: Some(NotConfirmed {
            control: Control::Keep,
            still: false,
        }),
        ..state(&r)
    };
    let said = call(&studio_cans(72), failed, LINUX).unwrap();
    assert!(said.failed);
    assert_eq!(said.fix, Some(Fix::Again));
    let line = switch(&studio_cans(72), failed, LINUX).unwrap().line;
    assert_eq!(line.unwrap().again, Some(true));
}

// Scenes `mq-music`, `mq-kept`, `mq-nomic-kept`, `mq-reading`, `mq-mac-nomic`.
#[test]
fn the_switch_shows_what_the_sound_system_reads() {
    let of = |r: &Reading, system| switch(&studio_cans(72), state(r), system);
    let music = Some(Quality::Music);
    let off = of(&reading(music, Keep::Off, true), LINUX).unwrap();
    assert_eq!(
        (off.on, off.silent, off.note),
        (Some((false, false)), false, None)
    );
    // Kept, WirePlumber lists no microphone for the headset.
    let on = of(&reading(None, Keep::On, true), LINUX).unwrap();
    assert_eq!((on.on, on.silent), (Some((true, false)), false));
    assert!(of(&reading(None, Keep::On, false), LINUX).unwrap().silent);
    let mac = of(&reading(music, Keep::NoOtherMic, false), MAC).unwrap();
    assert_eq!(
        (mac.on, mac.sub, mac.note),
        (None, MAC_NO_OTHER, Some(MAC_NOTE))
    );
    let gone = of(&Err(DesktopError::Refused("x".to_owned())), LINUX).unwrap();
    assert_eq!((gone.on, gone.sub), (None, NO_ANSWER));
}

#[test]
fn there_is_no_switch_where_it_can_do_nothing() {
    let of = |r: &Reading| switch(&studio_cans(72), state(r), LINUX);
    // Windows, no WirePlumber, and headphones the sound system lists no microphone for.
    assert_eq!(of(&reading(CALL, Keep::NotOnThisSystem, true)), None);
    assert_eq!(of(&Err(DesktopError::NoService)), None);
    assert_eq!(of(&reading(None, Keep::Off, true)), None);
    let r = reading(CALL, Keep::Off, true);
    assert_eq!(switch(&lost(studio_cans(72)), state(&r), LINUX), None);
}

#[test]
fn only_leaving_apps_without_a_microphone_is_asked_about() {
    assert!(must_ask(Some(&reading(CALL, Keep::Off, false))));
    assert!(!must_ask(Some(&reading(CALL, Keep::Off, true))));
    assert!(!must_ask(Some(&reading(CALL, Keep::On, false))));
    assert!(!must_ask(None));
}
