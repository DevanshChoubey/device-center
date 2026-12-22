//! The Microphone page (feature 4; design/mock/index.html `pageMicrophone` :1587-1600, its scenes
//! :1756 and the "More" row of `fRows` :1665; approved 2026-12-05, `mic-keep-os` by the
//! coordinator 2026-12-05). The lines of gap G117 (Reading, no answer, not listed) are not in the
//! mock.
//!
//! The headset is the XM4 replay (`xm4_mock_base_derived.txt`) and the desktop is a fake
//! (`dc_api::desktop::fake`): no sound system of this machine is read or changed. The test plays
//! the sound system: it answers the app's reads and writes with readings.

mod rig;

use std::collections::BTreeMap;

use dc_api::desktop::DesktopError;
use dc_api::desktop::fake::Remote;
use dc_api::desktop::mic::{Headset, Keep, MicReading, Quality};
use dc_api::desktop::service::{Command, Event, MicCommand};
use dc_app::route::{Route, SubPage};
use dc_app::view::microphone::{
    KEEP_NOT_ON_WINDOWS, KEEP_TITLE, MUTE_KEPT, MUTE_TITLE, NEEDS_WIREPLUMBER, NO_ANSWER,
    NO_OTHER_MIC, NOT_CONNECTED_NOTE, NOT_LISTED, NOT_ON_THIS_SYSTEM, READING, WAITING,
};
use rig::{Rig, Screen, ThemeMode};

fn theme_id(mode: ThemeMode) -> &'static str {
    match mode {
        ThemeMode::Dark => "dark",
        ThemeMode::Light => "light",
    }
}

/// The XM4 connected, over a fake desktop, on its Microphone page. The read the page asked for
/// is taken and not answered.
fn on_page(mode: ThemeMode) -> (Rig, Remote) {
    let mut rig = Rig::state(&format!("headphones.{}", theme_id(mode)));
    let remote = rig.use_desktop(Vec::new(), true);
    rig.show(Screen::Sub(SubPage::Microphone));
    let asked = remote.commands();
    assert!(asked.contains(&Command::Mic(MicCommand::Read)), "{asked:?}");
    (rig, remote)
}

fn reading(rig: &Rig, headset: Option<Headset>, keep: Keep, other_mic: bool) -> MicReading {
    let mut headsets = BTreeMap::new();
    if let Some(h) = headset {
        headsets.insert(rig.device().id, h);
    }
    MicReading {
        headsets,
        keep,
        other_mic,
    }
}

fn headset(muted: bool, quality: Quality) -> Headset {
    Headset { muted, quality }
}

fn read(rig: &mut Rig, remote: &Remote, result: Result<MicReading, DesktopError>) {
    rig.desktop_says(
        remote,
        Event::Mic {
            request: None,
            result,
        },
    );
}

/// The writes the app sent since the last look.
fn writes(remote: &Remote) -> Vec<MicCommand> {
    remote
        .commands()
        .into_iter()
        .filter_map(|c| match c {
            Command::Mic(m @ (MicCommand::SetMute { .. } | MicCommand::SetKeep { .. })) => Some(m),
            Command::Mic(MicCommand::Read)
            | Command::Notify(_)
            | Command::ShowTray(_)
            | Command::HideTray
            | Command::SetLogin(_)
            | Command::Players(_)
            | Command::Codec(_)
            | Command::Shortcuts(_)
            | Command::Output { .. }
            | Command::SoundFix(_) => None,
        })
        .collect()
}

fn request_of(command: MicCommand) -> u64 {
    match command {
        MicCommand::SetMute { request, .. } | MicCommand::SetKeep { request, .. } => request,
        MicCommand::Read => 0,
    }
}

// derived-doc: scene `mic` (approved 2026-12-05).
#[test]
fn mic_reads_the_sound_system_and_shows_its_switches() {
    let (mut rig, remote) = on_page(ThemeMode::Dark);
    let r = reading(&rig, Some(headset(false, Quality::Music)), Keep::Off, true);
    read(&mut rig, &remote, Ok(r));
    assert!(rig.has("Music quality"));
    assert_eq!(
        rig.description_of("Sound now").as_deref(),
        Some("No app is using the headset microphone.")
    );
    assert_eq!(
        rig.sub_of(MUTE_TITLE).as_deref(),
        Some("Apps on this computer hear silence from this headset.")
    );
    assert!(!rig.switch_on(MUTE_TITLE));
    assert!(!rig.switch_on(KEEP_TITLE));
    assert!(rig.has("When an app wants the microphone"));
    assert!(
        rig.has(
            "This changes this computer only. Phones connected to the headset are not affected."
        )
    );
}

// derived-doc: scenes `mic-wait` and `mic-muted`: the switch keeps its value until the sound
// system reads the change back (rule A5).
#[test]
fn mute_waits_for_the_sound_system_then_shows_it() {
    let (mut rig, remote) = on_page(ThemeMode::Dark);
    let r = reading(&rig, Some(headset(false, Quality::Call)), Keep::Off, true);
    read(&mut rig, &remote, Ok(r));
    rig.click(MUTE_TITLE);
    let sent = writes(&remote);
    assert_eq!(
        sent,
        [MicCommand::SetMute {
            request: request_of(sent[0]),
            device: rig.device().id,
            mute: true,
        }]
    );
    assert!(
        !rig.switch_on(MUTE_TITLE),
        "not before the sound system says so"
    );
    assert!(rig.has(WAITING));
    rig.click(KEEP_TITLE);
    assert_eq!(writes(&remote), [], "one change at a time");
    let r = reading(&rig, Some(headset(true, Quality::Call)), Keep::Off, true);
    rig.desktop_says(
        &remote,
        Event::Mic {
            request: Some(request_of(sent[0])),
            result: Ok(r),
        },
    );
    assert!(rig.switch_on(MUTE_TITLE));
    assert!(!rig.has(WAITING));
}

// derived-doc: scene `mic-failed`: the old value stays, the line says so, and "Try again" asks
// for the same value again.
#[test]
fn a_mute_not_confirmed_says_so_and_try_again_asks_again() {
    let (mut rig, remote) = on_page(ThemeMode::Dark);
    let r = reading(&rig, Some(headset(false, Quality::Call)), Keep::Off, true);
    read(&mut rig, &remote, Ok(r));
    rig.click(MUTE_TITLE);
    let first = writes(&remote)[0];
    rig.desktop_says(
        &remote,
        Event::Mic {
            request: Some(request_of(first)),
            result: Err(DesktopError::Refused(
                "the mute did not read back".to_owned(),
            )),
        },
    );
    assert!(!rig.switch_on(MUTE_TITLE));
    assert!(rig.has("The sound system did not mute the microphone. It is still on."));
    rig.click("Try again");
    let again = writes(&remote);
    assert_eq!(
        again,
        [MicCommand::SetMute {
            request: request_of(first).wrapping_add(1),
            device: rig.device().id,
            mute: true,
        }]
    );
    assert!(rig.has(WAITING));
}

// derived-doc: scenes `mic-keep-wait` and `mic-keep`: Keep music quality turns the mute row into
// a dash once the sound system reads it.
#[test]
fn keep_music_quality_waits_then_turns_mute_off() {
    let (mut rig, remote) = on_page(ThemeMode::Dark);
    let r = reading(&rig, Some(headset(false, Quality::Music)), Keep::Off, true);
    read(&mut rig, &remote, Ok(r));
    rig.click(KEEP_TITLE);
    let sent = writes(&remote);
    assert_eq!(
        sent,
        [MicCommand::SetKeep {
            request: request_of(sent[0]),
            keep: true,
        }]
    );
    assert!(!rig.switch_on(KEEP_TITLE));
    assert!(rig.has(WAITING));
    let r = reading(&rig, None, Keep::On, true);
    rig.desktop_says(
        &remote,
        Event::Mic {
            request: Some(request_of(sent[0])),
            result: Ok(r),
        },
    );
    assert!(rig.switch_on(KEEP_TITLE));
    assert_eq!(rig.description_of(MUTE_TITLE).as_deref(), Some(MUTE_KEPT));
    assert_eq!(
        rig.count_with_role(egui::accesskit::Role::CheckBox, MUTE_TITLE),
        0
    );
    assert_eq!(
        rig.description_of("Sound now").as_deref(),
        Some("The headset microphone is off.")
    );
}

// derived-doc: scene `mic-keep-nomic`.
#[test]
fn keep_with_no_other_microphone_warns() {
    let (mut rig, remote) = on_page(ThemeMode::Dark);
    let r = reading(&rig, Some(headset(false, Quality::Music)), Keep::On, false);
    read(&mut rig, &remote, Ok(r));
    assert!(rig.has(NO_OTHER_MIC));
}

// derived-doc: scene `mic-keep-os` (Windows, approved by the coordinator 2026-12-05).
#[test]
fn windows_mutes_but_cannot_keep_music_quality() {
    let (mut rig, remote) = on_page(ThemeMode::Dark);
    let r = reading(
        &rig,
        Some(headset(false, Quality::Music)),
        Keep::NotOnThisSystem,
        true,
    );
    read(&mut rig, &remote, Ok(r));
    assert_eq!(
        rig.description_of(KEEP_TITLE).as_deref(),
        Some(KEEP_NOT_ON_WINDOWS)
    );
    assert_eq!(
        rig.count_with_role(egui::accesskit::Role::CheckBox, KEEP_TITLE),
        0
    );
    assert!(!rig.switch_on(MUTE_TITLE), "mute still works");
}

// derived-doc: scene `mic-os` (Linux without WirePlumber).
#[test]
fn without_wireplumber_nothing_can_be_changed() {
    let (mut rig, remote) = on_page(ThemeMode::Dark);
    read(&mut rig, &remote, Err(DesktopError::NoService));
    assert_eq!(
        rig.description_of(MUTE_TITLE).as_deref(),
        Some(NOT_ON_THIS_SYSTEM)
    );
    assert_eq!(
        rig.description_of(KEEP_TITLE).as_deref(),
        Some(NEEDS_WIREPLUMBER)
    );
    assert_eq!(
        rig.count_with_role(egui::accesskit::Role::CheckBox, MUTE_TITLE),
        0
    );
}

// G117: before the first answer, after one that failed, and for a headset the sound system does
// not list.
#[test]
fn reading_no_answer_and_not_listed() {
    let (mut rig, remote) = on_page(ThemeMode::Dark);
    assert_eq!(rig.description_of(MUTE_TITLE).as_deref(), Some(READING));
    read(
        &mut rig,
        &remote,
        Err(DesktopError::Refused(
            "pw-dump did not answer in time".to_owned(),
        )),
    );
    assert_eq!(rig.description_of(MUTE_TITLE).as_deref(), Some(NO_ANSWER));
    let r = reading(&rig, None, Keep::Off, true);
    read(&mut rig, &remote, Ok(r));
    assert_eq!(rig.description_of(KEEP_TITLE).as_deref(), Some(NOT_LISTED));
}

// A replay with no desktop: both rows say this computer cannot (G117).
#[test]
fn with_no_desktop_the_page_says_not_on_this_system() {
    let mut rig = Rig::state("headphones.dark");
    rig.show(Screen::Sub(SubPage::Microphone));
    assert_eq!(
        rig.description_of(MUTE_TITLE).as_deref(),
        Some(NOT_ON_THIS_SYSTEM)
    );
    assert_eq!(
        rig.description_of(KEEP_TITLE).as_deref(),
        Some(NOT_ON_THIS_SYSTEM)
    );
}

// derived-doc: `pageMicrophone`'s first line: a device that is not connected shows no reading,
// and the sound system is not asked.
#[test]
fn not_connected_shows_no_reading_and_asks_nothing() {
    let mut rig = Rig::state("headphones.dark.reconnecting");
    let remote = rig.use_desktop(Vec::new(), true);
    rig.show(Screen::Sub(SubPage::Microphone));
    assert!(rig.has(NOT_CONNECTED_NOTE));
    assert_eq!(
        rig.description_of(MUTE_TITLE).as_deref(),
        Some("Not connected")
    );
    assert!(
        !remote.commands().contains(&Command::Mic(MicCommand::Read)),
        "nothing is read for a device that is not connected"
    );
}

// derived-doc: `fRows` :1665: the row, its line from the reading, and the page it opens.
#[test]
fn the_device_page_row_shows_the_reading_and_opens_the_page() {
    let mut rig = Rig::state("headphones.dark");
    let remote = rig.use_desktop(Vec::new(), true);
    rig.show(Screen::Device);
    rig.scroll(2000.0);
    assert!(remote.commands().contains(&Command::Mic(MicCommand::Read)));
    assert_eq!(rig.description_of("Microphone").as_deref(), Some(READING));
    let r = reading(&rig, Some(headset(false, Quality::Call)), Keep::Off, true);
    read(&mut rig, &remote, Ok(r));
    assert_eq!(
        rig.description_of("Microphone").as_deref(),
        Some("In use \u{b7} call quality")
    );
    let r = reading(&rig, Some(headset(true, Quality::Call)), Keep::Off, true);
    read(&mut rig, &remote, Ok(r));
    assert_eq!(rig.description_of("Microphone").as_deref(), Some("Muted"));
    let r = reading(&rig, None, Keep::On, true);
    read(&mut rig, &remote, Ok(r));
    assert_eq!(
        rig.description_of("Microphone").as_deref(),
        Some("Off \u{b7} keeps music quality")
    );
    rig.click("Microphone");
    let id = rig.device().id;
    assert_eq!(rig.route(), Route::Sub(id, SubPage::Microphone));
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    /// The page in both themes after `steps`, against `tests/snapshots/<name>_<theme>.png`.
    /// `steps` ends with the reading the page shows, answered just before the picture so it is
    /// current however slow the machine is.
    fn pair(name: &str, steps: impl Fn(&mut Rig, &Remote)) {
        let mut results = egui_kittest::SnapshotResults::new();
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let (mut rig, remote) = on_page(mode);
            steps(&mut rig, &remote);
            rig.snapshot(&format!("{name}_{}", theme_id(mode)));
            results.extend(rig.take_snapshot_results());
        }
    }

    fn shows(headset: Option<Headset>, keep: Keep, other_mic: bool) -> impl Fn(&mut Rig, &Remote) {
        move |rig, remote| {
            let r = reading(rig, headset, keep, other_mic);
            read(rig, remote, Ok(r));
        }
    }

    /// Reads `before`, clicks `control`, and answers the write with `after` (`None`: left
    /// waiting).
    fn write(
        before: MicReading,
        control: &'static str,
        after: Option<Result<MicReading, DesktopError>>,
    ) -> impl Fn(&mut Rig, &Remote) {
        move |rig, remote| {
            let mut fix = before.clone();
            fix.headsets = fix
                .headsets
                .values()
                .map(|h| (rig.device().id, *h))
                .collect();
            read(rig, remote, Ok(fix.clone()));
            rig.click(control);
            let sent = writes(remote).first().copied().map_or(0, request_of);
            if !matches!(after, Some(Ok(_))) {
                // The page's reading again, just before the picture, so it is current however
                // slow the machine is (a reading is drawn for 6 s); it leaves the write as it is.
                read(rig, remote, Ok(fix.clone()));
            }
            if let Some(after) = after.clone() {
                let after = after.map(|mut a| {
                    a.headsets = a.headsets.values().map(|h| (rig.device().id, *h)).collect();
                    a
                });
                rig.desktop_says(
                    remote,
                    Event::Mic {
                        request: Some(sent),
                        result: after,
                    },
                );
            }
        }
    }

    /// A reading for the snapshots; the headset is put under the rig's device by `write`.
    fn r(headset: Option<Headset>, keep: Keep) -> MicReading {
        let mut headsets = BTreeMap::new();
        if let Some(h) = headset {
            headsets.insert(dc_core::DeviceId::from_bytes([0; 16]), h);
        }
        MicReading {
            headsets,
            keep,
            other_mic: true,
        }
    }

    fn refused() -> Result<MicReading, DesktopError> {
        Err(DesktopError::Refused("did not read back".to_owned()))
    }

    #[test]
    fn mic() {
        pair(
            "mic",
            shows(Some(headset(false, Quality::Music)), Keep::Off, true),
        );
    }

    #[test]
    fn mic_call() {
        pair(
            "mic_call",
            shows(Some(headset(false, Quality::Call)), Keep::Off, true),
        );
    }

    #[test]
    fn mic_muted() {
        pair(
            "mic_muted",
            shows(Some(headset(true, Quality::Call)), Keep::Off, true),
        );
    }

    #[test]
    fn mic_wait() {
        pair(
            "mic_wait",
            write(
                r(Some(headset(false, Quality::Call)), Keep::Off),
                MUTE_TITLE,
                None,
            ),
        );
    }

    #[test]
    fn mic_failed() {
        pair(
            "mic_failed",
            write(
                r(Some(headset(false, Quality::Call)), Keep::Off),
                MUTE_TITLE,
                Some(refused()),
            ),
        );
    }

    #[test]
    fn mic_unmute_wait() {
        pair(
            "mic_unmute_wait",
            write(
                r(Some(headset(true, Quality::Call)), Keep::Off),
                MUTE_TITLE,
                None,
            ),
        );
    }

    #[test]
    fn mic_unmute_failed() {
        pair(
            "mic_unmute_failed",
            write(
                r(Some(headset(true, Quality::Call)), Keep::Off),
                MUTE_TITLE,
                Some(refused()),
            ),
        );
    }

    #[test]
    fn mic_keep() {
        pair("mic_keep", shows(None, Keep::On, true));
    }

    #[test]
    fn mic_keep_nomic() {
        pair("mic_keep_nomic", shows(None, Keep::On, false));
    }

    #[test]
    fn mic_keep_wait() {
        pair(
            "mic_keep_wait",
            write(
                r(Some(headset(false, Quality::Music)), Keep::Off),
                KEEP_TITLE,
                None,
            ),
        );
    }

    #[test]
    fn mic_keep_failed() {
        pair(
            "mic_keep_failed",
            write(
                r(Some(headset(false, Quality::Music)), Keep::Off),
                KEEP_TITLE,
                Some(refused()),
            ),
        );
    }

    #[test]
    fn mic_os() {
        pair("mic_os", |rig, remote| {
            read(rig, remote, Err(DesktopError::NoService));
        });
    }

    #[test]
    fn mic_keep_os() {
        pair(
            "mic_keep_os",
            shows(
                Some(headset(false, Quality::Music)),
                Keep::NotOnThisSystem,
                true,
            ),
        );
    }

    #[test]
    fn mic_reading() {
        pair("mic_reading", |_, _| {});
    }

    // G117 `mic-noanswer` (proposed).
    #[test]
    fn mic_noanswer() {
        pair("mic_noanswer", |rig, remote| {
            read(
                rig,
                remote,
                Err(DesktopError::Refused(
                    "pw-dump did not answer in time".to_owned(),
                )),
            );
        });
    }

    // G117 `mic-nobackend` (proposed): a run with no desktop.
    #[test]
    fn mic_nobackend() {
        let mut results = egui_kittest::SnapshotResults::new();
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let mut rig = Rig::state(&format!("headphones.{}", theme_id(mode)));
            rig.show(Screen::Sub(SubPage::Microphone));
            rig.snapshot(&format!("mic_nobackend_{}", theme_id(mode)));
            results.extend(rig.take_snapshot_results());
        }
    }

    // `mic-keep-failed` turning it off: music quality is still kept.
    #[test]
    fn mic_keep_off_failed() {
        pair(
            "mic_keep_off_failed",
            write(r(None, Keep::On), KEEP_TITLE, Some(refused())),
        );
    }

    #[test]
    fn mic_not_listed() {
        pair("mic_not_listed", shows(None, Keep::Off, true));
    }

    #[test]
    fn mic_off() {
        let mut results = egui_kittest::SnapshotResults::new();
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let mut rig = Rig::state(&format!("headphones.{}.reconnecting", theme_id(mode)));
            rig.show(Screen::Sub(SubPage::Microphone));
            rig.snapshot(&format!("mic_off_{}", theme_id(mode)));
            results.extend(rig.take_snapshot_results());
        }
    }
}
