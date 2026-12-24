//! Music quality on a headset's page, its Home card and the tray (design/mock/music-quality.js,
//! scenes `mq-*`; NOTES.md "Music quality", approved 2026-12-24 by the coordinator, under the
//! owner's delegation).
//!
//! The headset is the XM4 replay and the desktop a fake: no sound system of this machine is read or
//! changed. The test plays the sound system.

mod rig;

use std::collections::BTreeMap;

use dc_api::desktop::DesktopError;
use dc_api::desktop::fake::Remote;
use dc_api::desktop::mic::{Headset, Keep, MicReading, Quality};
use dc_api::desktop::service::{Command, Event, MicCommand};
use dc_api::desktop::tray::{ActionId, TrayEvent, TrayItem};
use dc_app::route::Route;
use dc_app::view::microphone::{KEEP_TITLE, NO_OTHER_MIC, WAITING};
use dc_app::view::music::NOW;
use rig::{Rig, Screen, ThemeMode};

/// The banner's and the card's button.
const BUTTON: &str = "Keep music quality for Studio Cans";
const DIALOG: &str = "Keep music quality without a microphone?";

/// Whether a text with `part` in it is on screen.
fn has(rig: &Rig, part: &str) -> bool {
    !rig.rects_containing(part).is_empty()
}

fn theme_id(mode: ThemeMode) -> &'static str {
    match mode {
        ThemeMode::Dark => "dark",
        ThemeMode::Light => "light",
    }
}

fn reading(rig: &Rig, quality: Option<Quality>, keep: Keep, other_mic: bool) -> MicReading {
    let headsets = quality.map(|quality| {
        let headset = Headset {
            muted: false,
            quality,
        };
        (rig.device().id, headset)
    });
    MicReading {
        headsets: BTreeMap::from_iter(headsets),
        keep,
        other_mic,
    }
}

fn says(rig: &mut Rig, remote: &Remote, request: Option<u64>, r: Result<MicReading, DesktopError>) {
    let event = Event::Mic { request, result: r };
    rig.desktop_says(remote, event);
}

/// The XM4 on `screen`, with what the sound system reads.
fn on(mode: ThemeMode, screen: Screen, r: (Option<Quality>, Keep, bool)) -> (Rig, Remote) {
    let mut rig = Rig::state(&format!("home.{}", theme_id(mode)));
    let remote = rig.mock_desktop();
    rig.show(screen);
    let r = reading(&rig, r.0, r.1, r.2);
    says(&mut rig, &remote, None, Ok(r));
    (rig, remote)
}

const CALL: Option<Quality> = Some(Quality::Call);

/// The changes of Keep music quality the app asked for since the last look: number and value.
fn asked(commands: &[Command]) -> Vec<(u64, bool)> {
    commands
        .iter()
        .filter_map(|c| {
            if let Command::Mic(MicCommand::SetKeep { request, keep }) = c {
                Some((*request, *keep))
            } else {
                None
            }
        })
        .collect()
}

/// The tray's line on call quality, in the last menu sent.
fn tray_line(commands: &[Command]) -> Option<(String, ActionId, bool)> {
    let menu = commands.iter().rev().find_map(|c| {
        if let Command::ShowTray(model) = c {
            Some(model.items.clone())
        } else {
            None
        }
    })?;
    menu.into_iter().find_map(|i| match i {
        TrayItem::Action {
            label,
            action,
            enabled,
        } if label.starts_with("In call quality") => Some((label, action, enabled)),
        TrayItem::Action { .. } | TrayItem::Choice { .. } | TrayItem::Separator => None,
    })
}

// Scenes `mq-call`, `mq-wait`, `mq-kept`.
#[test]
fn the_page_says_call_quality_and_one_button_ends_it() {
    let (mut rig, remote) = on(ThemeMode::Dark, Screen::Device, (CALL, Keep::Off, true));
    assert!(has(&rig, NOW));
    assert!(!rig.switch_on(KEEP_TITLE));
    remote.commands();
    rig.click(BUTTON);
    let sent = asked(&remote.commands());
    assert_eq!(sent.iter().map(|s| s.1).collect::<Vec<_>>(), [true]);
    assert!(!rig.switch_on(KEEP_TITLE), "not before it reads back");
    assert!(has(&rig, WAITING));
    let kept = reading(&rig, None, Keep::On, true);
    says(&mut rig, &remote, Some(sent[0].0), Ok(kept));
    assert!(rig.switch_on(KEEP_TITLE));
    assert!(!has(&rig, NOW));
}

#[test]
fn nothing_nags_in_music_quality() {
    let music = (Some(Quality::Music), Keep::Off, true);
    let (rig, _remote) = on(ThemeMode::Dark, Screen::Device, music);
    assert!(!has(&rig, "call quality now"));
    assert!(!rig.switch_on(KEEP_TITLE), "the switch is there, off");
    let (rig, remote) = on(ThemeMode::Dark, Screen::Home, music);
    assert!(!has(&rig, "In call quality"));
    assert_eq!(tray_line(&remote.commands()), None);
}

// Scene `mq-call-home`.
#[test]
fn the_card_says_it_and_its_button_does_not_open_the_device() {
    let (mut rig, remote) = on(ThemeMode::Dark, Screen::Home, (CALL, Keep::Off, true));
    assert!(rig.has("In call quality: microphone in use"));
    remote.commands();
    rig.click(BUTTON);
    assert_eq!(asked(&remote.commands()).len(), 1);
    assert_eq!(rig.route(), Route::Home);
}

// Scenes `mq-nomic`, `mq-nomic-ask`, `mq-nomic-kept`: nobody is left silent without being told.
#[test]
fn with_no_other_microphone_it_asks_before_it_changes_anything() {
    let (mut rig, remote) = on(ThemeMode::Dark, Screen::Device, (CALL, Keep::Off, false));
    remote.commands();
    rig.click("Keep music quality\u{2026} for Studio Cans");
    assert!(rig.has(DIALOG));
    assert_eq!(asked(&remote.commands()), []);
    rig.click("Cancel");
    assert!(!rig.has(DIALOG));
    assert_eq!(asked(&remote.commands()), []);
    // The switch asks too.
    rig.click(KEEP_TITLE);
    assert!(rig.has(DIALOG));
    // The dialog's button: the page's is named with the headset.
    rig.click_first(KEEP_TITLE);
    let sent = asked(&remote.commands());
    assert_eq!(sent.iter().map(|s| s.1).collect::<Vec<_>>(), [true]);
    let kept = reading(&rig, None, Keep::On, false);
    says(&mut rig, &remote, Some(sent[0].0), Ok(kept));
    assert!(has(&rig, NO_OTHER_MIC));
}

// Scenes `mq-call-tray`, `mq-windows-tray`, `mq-nomic-tray`.
#[test]
fn the_tray_has_one_line_for_it() {
    let (mut rig, remote) = on(ThemeMode::Dark, Screen::Home, (CALL, Keep::Off, true));
    let (label, action, enabled) = tray_line(&remote.commands()).unwrap();
    assert_eq!(
        (label.as_str(), enabled),
        ("In call quality: keep music quality", true)
    );
    rig.desktop_says(&remote, Event::TrayEvent(TrayEvent::Action(action)));
    assert_eq!(asked(&remote.commands()).len(), 1);

    let windows = (CALL, Keep::NotOnThisSystem, true);
    let (mut rig, remote) = on(ThemeMode::Dark, Screen::Home, windows);
    let (label, action, enabled) = tray_line(&remote.commands()).unwrap();
    assert_eq!((label.as_str(), enabled), ("In call quality", false));
    rig.desktop_says(&remote, Event::TrayEvent(TrayEvent::Action(action)));
    assert_eq!(asked(&remote.commands()), []);

    let (mut rig, remote) = on(ThemeMode::Dark, Screen::Home, (CALL, Keep::Off, false));
    let (_, action, _) = tray_line(&remote.commands()).unwrap();
    rig.desktop_says(&remote, Event::TrayEvent(TrayEvent::Action(action)));
    assert_eq!(asked(&remote.commands()), [], "the window asks first");
    assert_eq!(rig.route(), Route::Device(rig.device().id));
    assert!(rig.has(DIALOG));
}

// Home's cards need a reading with no tray too.
#[test]
fn home_has_the_sound_system_read_with_no_tray() {
    use dc_app::desktop::mic::TRAY_READ_EVERY;
    let mut rig = Rig::state("home.dark");
    let remote = rig.use_desktop(Vec::new(), false);
    assert_eq!(rig.core().sound_read_every(), Some(TRAY_READ_EVERY));
    assert!(remote.commands().contains(&Command::Mic(MicCommand::Read)));
    let mut lost = Rig::state("home.dark.stale");
    let _remote = lost.use_desktop(Vec::new(), false);
    assert_eq!(lost.core().sound_read_every(), None);
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    fn pair(
        name: &str,
        screen: Screen,
        r: (Option<Quality>, Keep, bool),
        act: fn(&mut Rig, &Remote),
    ) {
        let mut results = egui_kittest::SnapshotResults::new();
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let (mut rig, remote) = on(mode, screen.clone(), r);
            remote.commands();
            act(&mut rig, &remote);
            rig.snapshot(&format!("{name}_{}", theme_id(mode)));
            results.extend(rig.take_snapshot_results());
        }
    }

    const NOTHING: fn(&mut Rig, &Remote) = |_, _| {};

    #[test]
    fn mq_music() {
        let r = (Some(Quality::Music), Keep::Off, true);
        pair("mq_music", Screen::Device, r, NOTHING);
    }

    #[test]
    fn mq_call() {
        pair("mq_call", Screen::Device, (CALL, Keep::Off, true), NOTHING);
    }

    #[test]
    fn mq_wait() {
        pair(
            "mq_wait",
            Screen::Device,
            (CALL, Keep::Off, true),
            |rig, _| {
                rig.click(BUTTON);
            },
        );
    }

    #[test]
    fn mq_failed() {
        pair(
            "mq_failed",
            Screen::Device,
            (CALL, Keep::Off, true),
            |rig, remote| {
                rig.click(BUTTON);
                let request = asked(&remote.commands())[0].0;
                says(
                    rig,
                    remote,
                    Some(request),
                    Err(DesktopError::Refused("no".to_owned())),
                );
            },
        );
    }

    #[test]
    fn mq_nomic_ask() {
        pair(
            "mq_nomic_ask",
            Screen::Device,
            (CALL, Keep::Off, false),
            |rig, _| {
                rig.click("Keep music quality\u{2026} for Studio Cans");
            },
        );
    }

    #[test]
    fn mq_nomic_kept() {
        pair(
            "mq_nomic_kept",
            Screen::Device,
            (None, Keep::On, false),
            NOTHING,
        );
    }

    #[test]
    fn mq_back() {
        pair("mq_back", Screen::Device, (CALL, Keep::On, true), NOTHING);
    }

    #[test]
    fn mq_windows() {
        let r = (CALL, Keep::NotOnThisSystem, true);
        pair("mq_windows", Screen::Device, r, NOTHING);
    }

    #[test]
    fn mq_call_home() {
        pair(
            "mq_call_home",
            Screen::Home,
            (CALL, Keep::Off, true),
            NOTHING,
        );
    }
}
