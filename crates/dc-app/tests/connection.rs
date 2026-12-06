//! The Connection page's "Sound codec" group and the Connection row (feature 5;
//! design/mock/index.html `pageFConn`, `codecSub` and the Codec scenes, New features 6,
//! approved 2026-12-05; G121 `codec-reading`, `codec-noanswer`, `codec-notlisted` and
//! `codec-best` approved by the coordinator 2026-12-06).
//!
//! The headset is the XM4 replay (`xm4_mock_base_derived.txt`) and the desktop is a fake
//! (`dc_api::desktop::fake`): no sound system of this machine is read or changed. The test plays
//! the sound system: it answers the app's reads and switches with readings.

mod rig;

use std::collections::BTreeMap;

use dc_api::desktop::DesktopError;
use dc_api::desktop::codec::{Codec, CodecReading, HeadsetCodec, Link, Offer};
use dc_api::desktop::fake::Remote;
use dc_api::desktop::service::{CodecCommand, Command, Event};
use dc_app::route::{Route, SubPage};
use dc_app::view::connection::{
    CHOOSE, CODEC, IN_CALL, NO_ANSWER, NOT_LISTED, NOT_ON_THIS_SYSTEM, NOTE, READING, ROW_TITLE,
};
use dc_core::DeviceId;
use rig::{Rig, Screen, ThemeMode};

fn theme_id(mode: ThemeMode) -> &'static str {
    match mode {
        ThemeMode::Dark => "dark",
        ThemeMode::Light => "light",
    }
}

/// The XM4 connected, over a fake desktop, on its Connection page. The read the page asked for
/// is taken and not answered.
fn on_page(mode: ThemeMode) -> (Rig, Remote) {
    let mut rig = Rig::state(&format!("headphones.{}", theme_id(mode)));
    let remote = rig.use_desktop(Vec::new(), true);
    rig.show(Screen::Sub(SubPage::Connection));
    let asked = remote.commands();
    assert!(
        asked.contains(&Command::Codec(CodecCommand::Read)),
        "{asked:?}"
    );
    (rig, remote)
}

/// The mock's XM4 (`pageFConn`): LDAC, AAC and SBC offered.
fn xm4(device: DeviceId, link: Link) -> CodecReading {
    reading(
        device,
        link,
        vec![
            Offer::Named(Codec::Ldac),
            Offer::Named(Codec::Aac),
            Offer::Named(Codec::Sbc),
        ],
    )
}

fn reading(device: DeviceId, link: Link, offered: Vec<Offer>) -> CodecReading {
    CodecReading {
        headsets: BTreeMap::from([(device, HeadsetCodec { link, offered })]),
    }
}

fn read(rig: &mut Rig, remote: &Remote, result: Result<CodecReading, DesktopError>) {
    rig.desktop_says(
        remote,
        Event::Codec {
            request: None,
            result,
        },
    );
}

/// The switches the app sent since the last look.
fn switches(remote: &Remote) -> Vec<(u64, DeviceId, Offer)> {
    remote
        .commands()
        .into_iter()
        .filter_map(|c| match c {
            Command::Codec(CodecCommand::Switch {
                request,
                device,
                to,
            }) => Some((request, device, to)),
            Command::Codec(CodecCommand::Read)
            | Command::Mic(_)
            | Command::Notify(_)
            | Command::ShowTray(_)
            | Command::HideTray
            | Command::SetLogin(_)
            | Command::Players(_)
            | Command::Shortcuts(_)
            | Command::Output { .. } => None,
        })
        .collect()
}

// derived-doc: scene `codec`.
#[test]
fn codec_reads_the_sound_system_and_shows_its_chips() {
    let (mut rig, remote) = on_page(ThemeMode::Dark);
    let id = rig.device().id;
    read(&mut rig, &remote, Ok(xm4(id, Link::Music(Codec::Ldac))));
    assert!(rig.has("Sound codec"));
    assert_eq!(rig.sub_of(CODEC).as_deref(), Some(CHOOSE));
    assert_eq!(rig.selected("LDAC"), Some(true));
    assert_eq!(rig.selected("AAC"), Some(false));
    assert_eq!(rig.selected("SBC"), Some(false));
    assert!(rig.has(NOTE));
}

// derived-doc: scenes `codec-wait` and `codec-done`: the chips keep the codec in use until the
// sound system reads the switch back (rule A5).
#[test]
fn a_switch_waits_for_the_sound_system_then_shows_it() {
    let (mut rig, remote) = on_page(ThemeMode::Dark);
    let id = rig.device().id;
    read(&mut rig, &remote, Ok(xm4(id, Link::Music(Codec::Ldac))));
    rig.click("AAC");
    let sent = switches(&remote);
    assert_eq!(sent, [(sent[0].0, id, Offer::Named(Codec::Aac))]);
    assert_eq!(
        rig.selected("LDAC"),
        Some(true),
        "not before the sound system says so"
    );
    assert_eq!(rig.selected("AAC"), Some(false));
    assert!(rig.has("Waiting for the sound system to switch to AAC\u{2026}"));
    rig.click("SBC");
    assert_eq!(switches(&remote), [], "one switch at a time");
    rig.desktop_says(
        &remote,
        Event::Codec {
            request: Some(sent[0].0),
            result: Ok(xm4(id, Link::Music(Codec::Aac))),
        },
    );
    assert_eq!(rig.selected("AAC"), Some(true));
    assert!(!rig.has("Waiting for the sound system to switch to AAC\u{2026}"));
}

// derived-doc: scene `codec-refused`: the codec read after the failure stays, the line says so,
// and "Try again" asks for the same codec again.
#[test]
fn a_switch_not_confirmed_says_so_and_try_again_asks_again() {
    let (mut rig, remote) = on_page(ThemeMode::Dark);
    let id = rig.device().id;
    read(&mut rig, &remote, Ok(xm4(id, Link::Music(Codec::Ldac))));
    rig.click("AAC");
    let first = switches(&remote)[0].0;
    rig.desktop_says(
        &remote,
        Event::Codec {
            request: Some(first),
            result: Err(DesktopError::Refused(
                "the codec did not read back".to_owned(),
            )),
        },
    );
    // Nothing is said to be in use until the reading the desktop takes after a failure.
    assert_eq!(rig.sub_of(CODEC).as_deref(), Some(READING));
    read(&mut rig, &remote, Ok(xm4(id, Link::Music(Codec::Ldac))));
    assert_eq!(rig.selected("LDAC"), Some(true));
    assert!(rig.has("The sound system did not switch. Still on LDAC."));
    rig.click("Try again");
    assert_eq!(
        switches(&remote),
        [(first.wrapping_add(1), id, Offer::Named(Codec::Aac))]
    );
}

// derived-doc: scene `codec-call`.
#[test]
fn during_a_call_the_codec_is_shown_and_cannot_be_changed() {
    let (mut rig, remote) = on_page(ThemeMode::Dark);
    let id = rig.device().id;
    read(&mut rig, &remote, Ok(xm4(id, Link::Call(Codec::Msbc))));
    assert_eq!(rig.sub_of(CODEC).as_deref(), Some(IN_CALL));
    assert!(rig.has("mSBC"));
    assert!(!rig.has("AAC"), "no chips");
}

// derived-doc: scene `codec-os`: a run with no desktop (a replay), as on Windows and macOS.
#[test]
fn with_no_desktop_the_codec_is_not_available() {
    let mut rig = Rig::state("headphones.dark");
    rig.show(Screen::Sub(SubPage::Connection));
    assert_eq!(rig.sub_of(CODEC).as_deref(), Some(NOT_ON_THIS_SYSTEM));
    assert!(!rig.has(NOTE));
}

// derived-doc: G121 `codec-reading`, `codec-noanswer`, `codec-notlisted`.
#[test]
fn reading_no_answer_and_not_listed_are_said() {
    let (mut rig, remote) = on_page(ThemeMode::Dark);
    assert_eq!(rig.sub_of(CODEC).as_deref(), Some(READING));
    read(
        &mut rig,
        &remote,
        Err(DesktopError::Refused(
            "pw-dump did not answer in time".into(),
        )),
    );
    assert_eq!(rig.sub_of(CODEC).as_deref(), Some(NO_ANSWER));
    read(&mut rig, &remote, Ok(CodecReading::default()));
    assert_eq!(rig.sub_of(CODEC).as_deref(), Some(NOT_LISTED));
}

// derived-doc: the XM4 page's "Connection" row (`codecSub`): the codec in use.
#[test]
fn the_device_page_row_says_the_codec_and_opens_the_page() {
    let mut rig = Rig::state("headphones.dark");
    let remote = rig.use_desktop(Vec::new(), true);
    rig.show(Screen::Device);
    rig.scroll(2000.0);
    assert!(
        remote
            .commands()
            .contains(&Command::Codec(CodecCommand::Read)),
        "the device page shows the codec, so it is read"
    );
    assert_eq!(rig.description_of(ROW_TITLE).as_deref(), Some(READING));
    let id = rig.device().id;
    read(&mut rig, &remote, Ok(xm4(id, Link::Music(Codec::Ldac))));
    assert_eq!(rig.description_of(ROW_TITLE).as_deref(), Some("LDAC"));
    rig.click(ROW_TITLE);
    assert_eq!(rig.route(), Route::Sub(id, SubPage::Connection));
}

// derived-doc: `pageFConn` and `codecSub` while not connected: a dash, and nothing is read.
#[test]
fn not_connected_is_a_dash_and_nothing_is_read() {
    let mut rig = Rig::state("headphones.dark.reconnecting");
    let remote = rig.use_desktop(Vec::new(), true);
    rig.show(Screen::Sub(SubPage::Connection));
    assert_eq!(rig.sub_of(CODEC).as_deref(), Some("Not connected"));
    assert!(
        !remote
            .commands()
            .contains(&Command::Codec(CodecCommand::Read)),
        "nothing is read for a device that is not connected"
    );
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    /// The page in both themes after `steps`, against `tests/snapshots/<name>_<theme>.png`.
    fn pair(name: &str, steps: impl Fn(&mut Rig, &Remote)) {
        let mut results = egui_kittest::SnapshotResults::new();
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let (mut rig, remote) = on_page(mode);
            steps(&mut rig, &remote);
            rig.snapshot(&format!("{name}_{}", theme_id(mode)));
            results.extend(rig.take_snapshot_results());
        }
    }

    fn shows(link: Link) -> impl Fn(&mut Rig, &Remote) {
        move |rig, remote| {
            let id = rig.device().id;
            read(rig, remote, Ok(xm4(id, link.clone())));
        }
    }

    /// Reads LDAC, clicks AAC, and answers the switch with `after` (`None`: left waiting).
    fn switch(after: Option<Result<Link, DesktopError>>) -> impl Fn(&mut Rig, &Remote) {
        move |rig, remote| {
            let id = rig.device().id;
            read(rig, remote, Ok(xm4(id, Link::Music(Codec::Ldac))));
            rig.click("AAC");
            let sent = switches(remote).first().map_or(0, |s| s.0);
            if let Some(after) = after.clone() {
                rig.desktop_says(
                    remote,
                    Event::Codec {
                        request: Some(sent),
                        result: after.map(|link| xm4(id, link)),
                    },
                );
            }
            // The page's reading again, just before the picture, so it is current however slow
            // the machine is (a reading is drawn for 6 s); it leaves the switch as it is.
            if !matches!(after, Some(Ok(_))) {
                read(rig, remote, Ok(xm4(id, Link::Music(Codec::Ldac))));
            }
        }
    }

    #[test]
    fn codec() {
        pair("codec", shows(Link::Music(Codec::Ldac)));
    }

    #[test]
    fn codec_wait() {
        pair("codec_wait", switch(None));
    }

    #[test]
    fn codec_done() {
        pair("codec_done", switch(Some(Ok(Link::Music(Codec::Aac)))));
    }

    #[test]
    fn codec_refused() {
        pair(
            "codec_refused",
            switch(Some(Err(DesktopError::Refused("did not read back".into())))),
        );
    }

    #[test]
    fn codec_call() {
        pair("codec_call", shows(Link::Call(Codec::Msbc)));
    }

    #[test]
    fn codec_os() {
        let mut results = egui_kittest::SnapshotResults::new();
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let mut rig = Rig::state(&format!("headphones.{}", theme_id(mode)));
            rig.show(Screen::Sub(SubPage::Connection));
            rig.snapshot(&format!("codec_os_{}", theme_id(mode)));
            results.extend(rig.take_snapshot_results());
        }
    }

    #[test]
    fn codec_reading() {
        pair("codec_reading", |_, _| {});
    }

    #[test]
    fn codec_noanswer() {
        pair("codec_noanswer", |rig, remote| {
            read(
                rig,
                remote,
                Err(DesktopError::Refused(
                    "pw-dump did not answer in time".into(),
                )),
            );
        });
    }

    #[test]
    fn codec_notlisted() {
        pair("codec_notlisted", |rig, remote| {
            read(rig, remote, Ok(CodecReading::default()));
        });
    }

    #[test]
    fn codec_best() {
        pair("codec_best", |rig, remote| {
            let id = rig.device().id;
            let r = reading(
                id,
                Link::Music(Codec::Aac),
                vec![
                    Offer::Best,
                    Offer::Named(Codec::Aac),
                    Offer::Named(Codec::Sbc),
                ],
            );
            read(rig, remote, Ok(r));
        });
    }

    // G121 (d) `codec-off`: the sound system's profile Off, no chip ticked.
    #[test]
    fn codec_profile_off() {
        pair("codec_profile_off", shows(Link::Off));
    }

    // G121 (d) `codec-off-refused`.
    #[test]
    fn codec_profile_off_refused() {
        pair("codec_profile_off_refused", |rig, remote| {
            let id = rig.device().id;
            read(rig, remote, Ok(xm4(id, Link::Off)));
            rig.click("AAC");
            let sent = switches(remote).first().map_or(0, |s| s.0);
            rig.desktop_says(
                remote,
                Event::Codec {
                    request: Some(sent),
                    result: Err(DesktopError::Refused("did not read back".into())),
                },
            );
            read(rig, remote, Ok(xm4(id, Link::Off)));
        });
    }

    #[test]
    fn codec_off() {
        let mut results = egui_kittest::SnapshotResults::new();
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let mut rig = Rig::state(&format!("headphones.{}.reconnecting", theme_id(mode)));
            rig.show(Screen::Sub(SubPage::Connection));
            rig.snapshot(&format!("codec_off_{}", theme_id(mode)));
            results.extend(rig.take_snapshot_results());
        }
    }
}
