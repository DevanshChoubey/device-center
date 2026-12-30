//! Pause when an earbud comes out (feature 3; design/mock/index.html `pageFEar`, `fRows`,
//! `TOASTS` paused/pausedleft/pausedboth; approved 2026-12-05, the left, both and nothing-playing
//! lines by the coordinator 2026-12-05).
//!
//! The earbuds are replayed (`galaxy_mock_ear_*_derived.txt`: an earbud out at 14:28:02, back in
//! at 14:28:05) and the desktop is a fake (`dc_api::desktop::fake`): no player of this machine is
//! paused or resumed, and no notification is shown. The test plays the desktop: it answers the
//! app's pause with what the players did.

#![expect(
    clippy::panic,
    reason = "test code: a command the app did not send must stop the test"
)]

mod rig;

use dc_api::desktop::DesktopError;
use dc_api::desktop::fake::Remote;
use dc_api::desktop::notify::Notice;
use dc_api::desktop::player::{PauseReport, PlayerToken};
use dc_api::desktop::service::{Command, Event, PlayerCommand};
use dc_api::testing::ReplayOptions;
use dc_app::route::SubPage;
use dc_app::view::galaxy::ear::{
    BOTH_IN, NOT_CONNECTED, NOT_ON_THIS_SYSTEM, NOTE_LIVE, NOTE_NOT_LIVE, PAUSE_TITLE, RESUME_SUB,
    RESUME_TITLE, UNKNOWN,
};
use dc_core::{LinkState, Reading};
use rig::{Rig, Screen, ThemeMode, painted_screen};

const RIGHT: &str = "galaxy_mock_ear_right_derived.txt";
const LEFT: &str = "galaxy_mock_ear_left_derived.txt";
const BOTH: &str = "galaxy_mock_ear_both_derived.txt";
const PODS: &str = "airpods_pro_2_ear_derived.txt";

/// The rig on the Ear Detection page at 14:28:01 (both earbuds in), over a fake desktop that has
/// said players can be paused. The probe the app sent is taken.
fn on_page(fixture: &str, theme: ThemeMode) -> (Rig, Remote) {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), theme);
    let remote = rig.use_desktop(vec![Event::Notifier(Ok(()))], true);
    rig.at("14:28:01");
    rig.show(Screen::Sub(SubPage::GalaxyEar));
    let probed = remote.commands();
    assert!(
        probed.contains(&Command::Players(PlayerCommand::Probe)),
        "{probed:?}"
    );
    rig.desktop_says(&remote, Event::Players(Ok(())));
    (rig, remote)
}

fn token(n: u64) -> PlayerToken {
    PlayerToken::from_number(n)
}

fn pause_request(commands: &[Command]) -> Option<u64> {
    commands.iter().find_map(|c| match c {
        Command::Players(PlayerCommand::Pause { request }) => Some(*request),
        Command::Players(
            PlayerCommand::Probe | PlayerCommand::Resume { .. } | PlayerCommand::Forget(_),
        )
        | Command::Notify(_)
        | Command::ShowTray(_)
        | Command::HideTray
        | Command::SetLogin(_)
        | Command::Mic(_)
        | Command::Codec(_)
        | Command::Shortcuts(_)
        | Command::Output { .. }
        | Command::SoundFix(_) => None,
    })
}

fn notices(commands: &[Command]) -> Vec<Notice> {
    commands
        .iter()
        .filter_map(|c| match c {
            Command::Notify(n) => Some(n.clone()),
            Command::Players(_)
            | Command::ShowTray(_)
            | Command::HideTray
            | Command::SetLogin(_)
            | Command::Mic(_)
            | Command::Codec(_)
            | Command::Shortcuts(_)
            | Command::Output { .. }
            | Command::SoundFix(_) => None,
        })
        .collect()
}

fn players(commands: &[Command]) -> Vec<PlayerCommand> {
    commands
        .iter()
        .filter_map(|c| match c {
            Command::Players(p) => Some(p.clone()),
            Command::Notify(_)
            | Command::ShowTray(_)
            | Command::HideTray
            | Command::SetLogin(_)
            | Command::Mic(_)
            | Command::Codec(_)
            | Command::Shortcuts(_)
            | Command::Output { .. }
            | Command::SoundFix(_) => None,
        })
        .collect()
}

/// Moves to 14:28:02, when the earbud is out, and returns the pause the app asked for.
fn earbud_out(rig: &mut Rig, remote: &Remote) -> u64 {
    rig.at("14:28:02");
    let commands = remote.commands();
    pause_request(&commands).unwrap_or_else(|| panic!("no pause asked: {commands:?}"))
}

fn paused(request: u64, paused: Vec<PlayerToken>, still_playing: usize) -> Event {
    Event::Paused {
        request,
        result: Ok(PauseReport {
            paused,
            still_playing,
        }),
    }
}

fn line(rig: &Rig) -> Option<String> {
    rig.sub_of(PAUSE_TITLE)
}

fn music_paused(body: &str) -> Notice {
    Notice {
        summary: "Music paused".to_owned(),
        body: body.to_owned(),
    }
}

// derived-doc: design/mock/index.html scenes ear, ear-out, ear-toast (approved 2026-12-05).
#[test]
fn the_right_earbud_out_pauses_says_so_and_back_in_resumes_what_was_paused() {
    let (mut rig, remote) = on_page(RIGHT, ThemeMode::Dark);
    assert_eq!(line(&rig).as_deref(), Some(BOTH_IN));
    assert!(rig.switch_on(PAUSE_TITLE) && rig.switch_on(RESUME_TITLE));
    assert!(rig.has(NOTE_LIVE));
    let request = earbud_out(&mut rig, &remote);
    // Asked, not answered: where the earbud is, and no claim about the music.
    assert_eq!(line(&rig).as_deref(), Some("Right earbud is out."));
    rig.desktop_says(&remote, paused(request, vec![token(1), token(2)], 0));
    assert_eq!(
        line(&rig).as_deref(),
        Some("Right earbud is out. Music was paused at 14:28.")
    );
    assert_eq!(
        notices(&remote.commands()),
        [music_paused(
            "The right earbud of Galaxy Buds Pro came out."
        )]
    );
    rig.at("14:28:05");
    assert_eq!(
        players(&remote.commands()),
        [PlayerCommand::Resume {
            request: request.wrapping_add(1),
            players: vec![token(1), token(2)],
        }]
    );
    assert_eq!(line(&rig).as_deref(), Some(BOTH_IN));
}

// derived-doc: design/mock/index.html scenes ear-out-left, ear-toast-left (approved by the
// coordinator 2026-12-05).
#[test]
fn the_left_earbud_into_the_case_is_out() {
    let (mut rig, remote) = on_page(LEFT, ThemeMode::Dark);
    let request = earbud_out(&mut rig, &remote);
    rig.desktop_says(&remote, paused(request, vec![token(1)], 0));
    assert_eq!(
        line(&rig).as_deref(),
        Some("Left earbud is out. Music was paused at 14:28.")
    );
    assert_eq!(
        notices(&remote.commands()),
        [music_paused("The left earbud of Galaxy Buds Pro came out.")]
    );
}

// derived-doc: design/mock/index.html scenes ear-out-both, ear-toast-both (approved by the
// coordinator 2026-12-05).
#[test]
fn both_earbuds_out_at_once_are_named_together() {
    let (mut rig, remote) = on_page(BOTH, ThemeMode::Dark);
    let request = earbud_out(&mut rig, &remote);
    rig.desktop_says(&remote, paused(request, vec![token(1)], 0));
    assert_eq!(
        line(&rig).as_deref(),
        Some("Both earbuds are out. Music was paused at 14:28.")
    );
    assert_eq!(
        notices(&remote.commands()),
        [music_paused("Both earbuds of Galaxy Buds Pro came out.")]
    );
}

// derived-doc: design/mock/index.html scene ear-idle (approved by the coordinator 2026-12-05):
// the out line alone, no error and no notification.
#[test]
fn nothing_playing_says_where_the_earbud_is_and_nothing_more() {
    let (mut rig, remote) = on_page(RIGHT, ThemeMode::Dark);
    let request = earbud_out(&mut rig, &remote);
    rig.desktop_says(&remote, paused(request, Vec::new(), 0));
    assert_eq!(line(&rig).as_deref(), Some("Right earbud is out."));
    assert!(!rig.has("The player did not pause"));
    assert_eq!(notices(&remote.commands()), []);
    // Nothing to resume: back in sends nothing.
    rig.at("14:28:05");
    assert_eq!(players(&remote.commands()), []);
}

// derived-doc: design/mock/index.html scene ear-failed; a backend that failed or refused reuses
// it (approved by the coordinator 2026-12-05).
#[test]
fn a_player_that_did_not_pause_or_a_refusal_shows_the_failed_line() {
    let failed = "The earbud came out at 14:28. The player did not pause, so the music may still be playing.";
    let (mut rig, remote) = on_page(RIGHT, ThemeMode::Dark);
    let request = earbud_out(&mut rig, &remote);
    rig.desktop_says(&remote, paused(request, Vec::new(), 1));
    assert!(rig.has(failed));
    assert_eq!(line(&rig).as_deref(), Some("Right earbud is out."));
    assert_eq!(notices(&remote.commands()), []);
    // Back in: the line goes with the pause.
    rig.at("14:28:05");
    assert!(!rig.has(failed));

    let (mut rig, remote) = on_page(RIGHT, ThemeMode::Dark);
    let request = earbud_out(&mut rig, &remote);
    rig.desktop_says(
        &remote,
        Event::Paused {
            request,
            result: Err(DesktopError::Refused(
                "the media sessions could not be reached".to_owned(),
            )),
        },
    );
    assert!(rig.has(failed));
}

// A player that paused and one that did not: the one paused is resumed, and the page says the
// music may still be playing.
#[test]
fn a_mixed_answer_resumes_the_paused_one_and_says_one_did_not_pause() {
    let (mut rig, remote) = on_page(RIGHT, ThemeMode::Dark);
    let request = earbud_out(&mut rig, &remote);
    rig.desktop_says(&remote, paused(request, vec![token(3)], 1));
    assert!(rig.has("The player did not pause"));
    assert_eq!(notices(&remote.commands()).len(), 1);
    rig.at("14:28:05");
    assert!(matches!(
        &players(&remote.commands())[..],
        [PlayerCommand::Resume { players, .. }] if players == &[token(3)]
    ));
}

#[test]
fn a_player_someone_used_meanwhile_is_not_resumed() {
    let (mut rig, remote) = on_page(RIGHT, ThemeMode::Dark);
    let request = earbud_out(&mut rig, &remote);
    rig.desktop_says(&remote, paused(request, vec![token(1), token(2)], 0));
    rig.desktop_says(&remote, Event::PlayerTouched(token(1)));
    remote.commands();
    rig.at("14:28:05");
    assert!(matches!(
        &players(&remote.commands())[..],
        [PlayerCommand::Resume { players, .. }] if players == &[token(2)]
    ));
}

// An answer after the earbud is back in is not used: its players are let go, never resumed, and
// no notification says music was paused.
#[test]
fn a_pause_answered_after_the_earbud_is_back_lets_its_players_go() {
    let (mut rig, remote) = on_page(RIGHT, ThemeMode::Dark);
    let request = earbud_out(&mut rig, &remote);
    rig.at("14:28:05");
    rig.desktop_says(&remote, paused(request, vec![token(1)], 0));
    let commands = remote.commands();
    assert_eq!(players(&commands), [PlayerCommand::Forget(vec![token(1)])]);
    assert_eq!(notices(&commands), []);
    assert_eq!(line(&rig).as_deref(), Some(BOTH_IN));
}

// derived-doc: design/mock/index.html `pageFEar` (the resume switch is off and disabled while
// pause is off).
#[test]
fn with_pause_off_nothing_is_asked_and_resume_is_off() {
    let (mut rig, remote) = on_page(RIGHT, ThemeMode::Dark);
    rig.click(PAUSE_TITLE);
    assert!(!rig.switch_on(PAUSE_TITLE));
    assert!(!rig.core().ear_prefs().pause);
    let resume = rig
        .drawn_switches()
        .into_iter()
        .find(|s| s.title == RESUME_TITLE)
        .unwrap_or_else(|| panic!("no resume switch"));
    assert!(!resume.on && !resume.enabled, "{resume:?}");
    rig.at("14:28:02");
    assert_eq!(pause_request(&remote.commands()), None);
    assert_eq!(line(&rig).as_deref(), Some("Right earbud is out."));
    // Turned on while the earbud is out: an earbud that came out before is not acted on.
    rig.click(PAUSE_TITLE);
    rig.at("14:28:03");
    assert_eq!(pause_request(&remote.commands()), None);
}

#[test]
fn with_resume_off_the_paused_players_are_let_go() {
    let (mut rig, remote) = on_page(RIGHT, ThemeMode::Dark);
    rig.click(RESUME_TITLE);
    assert!(!rig.core().ear_prefs().resume && rig.core().ear_prefs().pause);
    let request = earbud_out(&mut rig, &remote);
    rig.desktop_says(&remote, paused(request, vec![token(1)], 0));
    remote.commands();
    rig.at("14:28:05");
    assert_eq!(
        players(&remote.commands()),
        [PlayerCommand::Forget(vec![token(1)])]
    );
}

// derived-doc: design/mock/index.html scene ear-os (approved 2026-12-05): macOS, where the system
// has no public way to pause other players.
#[test]
fn a_system_that_cannot_pause_players_says_so_and_asks_nothing() {
    let mut rig = Rig::new(RIGHT, ReplayOptions::default(), ThemeMode::Dark);
    let remote = rig.use_desktop(vec![Event::Notifier(Ok(()))], true);
    rig.at("14:28:01");
    rig.show(Screen::Sub(SubPage::GalaxyEar));
    rig.desktop_says(&remote, Event::Players(Err(DesktopError::NotOnThisSystem)));
    assert_eq!(line(&rig).as_deref(), Some(NOT_ON_THIS_SYSTEM));
    assert_eq!(
        rig.count_with_role(egui::accesskit::Role::CheckBox, PAUSE_TITLE),
        0
    );
    assert!(!rig.has(RESUME_TITLE));
    remote.commands();
    rig.at("14:28:02");
    assert_eq!(pause_request(&remote.commands()), None);
}

// A replay with no desktop at all is not "this system cannot": the switches are drawn.
#[test]
fn with_no_desktop_the_switches_are_drawn() {
    let mut rig = Rig::new(RIGHT, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:28:01");
    rig.show(Screen::Sub(SubPage::GalaxyEar));
    assert!(rig.switch_on(PAUSE_TITLE));
    assert!(!rig.has(NOT_ON_THIS_SYSTEM));
    rig.at("14:28:02");
    assert_eq!(line(&rig).as_deref(), Some("Right earbud is out."));
    assert!(!rig.has("The player did not pause"));
}

// derived-doc: design/mock/index.html `pageFEar`: not connected, and an earbud whose wear is not
// known (scenes ear-nc, ear-unknown).
#[test]
fn not_connected_and_unknown_wear_say_nothing_about_the_earbuds() {
    let (rig, _remote) = on_page(RIGHT, ThemeMode::Dark);
    let draw = |device: &dc_api::DeviceSnapshot| {
        painted_screen(ThemeMode::Dark, |ui, svgs, pal| {
            dc_app::screens::galaxy_sub::show(
                ui,
                rig.core(),
                device,
                SubPage::GalaxyEar,
                svgs,
                pal,
            );
        })
    };
    let mut lost = rig.device().clone();
    lost.link = LinkState::Lost { at: rig.now() };
    lost.make_stale(rig.now());
    let p = draw(&lost);
    assert!(
        p.has(NOT_CONNECTED) && p.has(NOTE_NOT_LIVE),
        "{:?}",
        p.texts
    );
    assert!(p.has(RESUME_SUB), "the switches are kept");
    let mut unknown = rig.device().clone();
    if let Some(g) = unknown.galaxy.as_mut() {
        for w in &mut g.wear {
            w.reading = Reading::Error(dc_core::ReadError::NotReadYet);
        }
    }
    let p = draw(&unknown);
    assert!(p.has(UNKNOWN), "{:?}", p.texts);
}

// derived-doc: design/mock/index.html `fRows` (the Ear Detection row of a Galaxy device).
#[test]
fn the_device_page_has_the_ear_detection_row_that_opens_the_page() {
    let mut rig = Rig::new(RIGHT, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:28:01");
    rig.show(Screen::Device);
    // The More rows are below the fold (design/mock/index.html scrolls to them).
    rig.scroll(500.0);
    assert_eq!(
        rig.description_of("Ear Detection").as_deref(),
        Some("Pause when an earbud comes out")
    );
    rig.click("Ear Detection");
    assert!(matches!(
        rig.route(),
        dc_app::route::Route::Sub(_, SubPage::GalaxyEar)
    ));
    assert!(rig.switch_on(PAUSE_TITLE));
}

// derived-doc: design/mock/brands/airpods.js scenes airpods-pause, -pause-out, -pause-both. AirPods
// do not say which earbud is which, so neither does the page.
#[test]
fn airpods_pause_when_one_comes_out_and_resume_once_both_are_back() {
    let (mut rig, remote) = on_page(PODS, ThemeMode::Dark);
    assert_eq!(line(&rig).as_deref(), Some(BOTH_IN));
    let request = earbud_out(&mut rig, &remote);
    rig.desktop_says(&remote, paused(request, vec![token(1)], 0));
    assert_eq!(
        line(&rig).as_deref(),
        Some("One earbud is out. Music was paused at 14:28.")
    );
    assert_eq!(
        notices(&remote.commands()),
        [music_paused("One earbud of AirPods Pro came out.")]
    );
    rig.at("14:28:04");
    assert_eq!(
        line(&rig).as_deref(),
        Some("Both earbuds are out. Music was paused at 14:28.")
    );
    assert_eq!(players(&remote.commands()), []);
    rig.at("14:28:06");
    assert!(matches!(
        &players(&remote.commands())[..],
        [PlayerCommand::Resume { players, .. }] if players == &[token(1)]
    ));
    assert_eq!(line(&rig).as_deref(), Some(BOTH_IN));
}

// Rule A1: the earbuds report only a change, so until then nothing is known and nothing paused.
#[test]
fn airpods_that_reported_nothing_yet_say_so() {
    let mut rig = Rig::new(
        "airpods_pro_2_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:01");
    rig.show(Screen::Device);
    rig.scroll(1000.0);
    assert_eq!(
        rig.description_of("Ear Detection").as_deref(),
        Some("Pause when an earbud comes out")
    );
    rig.click("Ear Detection");
    assert_eq!(line(&rig).as_deref(), Some(UNKNOWN));
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    /// The page in both themes after `steps`, against `tests/snapshots/<name>_<theme>.png`.
    fn pair(name: &str, fixture: &str, steps: impl Fn(&mut Rig, &Remote)) {
        let mut results = egui_kittest::SnapshotResults::new();
        for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
            let (mut rig, remote) = on_page(fixture, mode);
            steps(&mut rig, &remote);
            rig.snapshot(&format!("{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }

    #[test]
    fn worn() {
        pair("ear_worn", RIGHT, |_, _| {});
    }

    #[test]
    fn out_paused() {
        pair("ear_out", RIGHT, |rig, remote| {
            let request = earbud_out(rig, remote);
            rig.desktop_says(remote, paused(request, vec![token(1)], 0));
        });
    }

    #[test]
    fn one_of_airpods_out() {
        pair("ear_out_airpods", PODS, |rig, remote| {
            let request = earbud_out(rig, remote);
            rig.desktop_says(remote, paused(request, vec![token(1)], 0));
        });
    }

    #[test]
    fn out_left() {
        pair("ear_out_left", LEFT, |rig, remote| {
            let request = earbud_out(rig, remote);
            rig.desktop_says(remote, paused(request, vec![token(1)], 0));
        });
    }

    #[test]
    fn out_both() {
        pair("ear_out_both", BOTH, |rig, remote| {
            let request = earbud_out(rig, remote);
            rig.desktop_says(remote, paused(request, vec![token(1)], 0));
        });
    }

    #[test]
    fn nothing_playing() {
        pair("ear_idle", RIGHT, |rig, remote| {
            let request = earbud_out(rig, remote);
            rig.desktop_says(remote, paused(request, Vec::new(), 0));
        });
    }

    #[test]
    fn failed() {
        pair("ear_failed", RIGHT, |rig, remote| {
            let request = earbud_out(rig, remote);
            rig.desktop_says(remote, paused(request, Vec::new(), 1));
        });
    }

    #[test]
    fn pause_off() {
        pair("ear_off", RIGHT, |rig, _| rig.click(PAUSE_TITLE));
    }

    #[test]
    fn not_on_this_system() {
        pair("ear_os", RIGHT, |rig, remote| {
            rig.desktop_says(remote, Event::Players(Err(DesktopError::NotOnThisSystem)));
        });
    }
}
