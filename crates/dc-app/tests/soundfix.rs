//! The Sound correction page drawn and clicked (design/mock/index.html `pageSound`, approved
//! 2026-12-22 by the coordinator under the owner's delegation). The words of every scene are
//! checked in `view::soundfix::tests`; here the page asks, waits and shows the answer.
//!
//! The headset is the XM4 replay and the desktop is a fake (`dc_api::desktop::fake`): no sound
//! system of this machine is read or changed, and no file chooser opens.

mod rig;

use dc_api::desktop::fake::Remote;
use dc_api::desktop::service::{Command, Event};
use dc_api::desktop::soundfix::service::{Answer, Ask, Chosen, Failure, Reading, Running, What};
use dc_api::testing::ReplayOptions;
use dc_app::route::{Route, SubPage};
use dc_app::view::soundfix::{
    CHANGE, CHOOSE_FILE, IMPORT_FIRST, LEVEL_SUB, NOT_CONFIRMED, SWITCH_TITLE, TITLE, TURN_OFF,
    TURNING_ON,
};
use rig::{Rig, Screen, ThemeMode};

/// The XM4 on its Sound correction page over a fake desktop. The read the page asked for is
/// taken and not answered.
fn on_page() -> (Rig, Remote) {
    let mut rig = Rig::state("headphones.dark");
    let remote = rig.use_desktop(Vec::new(), true);
    rig.show(Screen::Sub(SubPage::SoundCorrection));
    let asked = asks(&remote);
    assert!(asked.iter().any(|a| a.what == What::Read), "{asked:?}");
    (rig, remote)
}

fn asks(remote: &Remote) -> Vec<Ask> {
    remote
        .commands()
        .into_iter()
        .filter_map(|c| match c {
            Command::SoundFix(ask) => Some(ask),
            Command::Notify(_)
            | Command::ShowTray(_)
            | Command::HideTray
            | Command::SetLogin(_)
            | Command::Players(_)
            | Command::Mic(_)
            | Command::Shortcuts(_)
            | Command::Output { .. }
            | Command::Codec(_) => None,
        })
        .collect()
}

/// The changes the app asked for since the last look.
fn changes(remote: &Remote) -> Vec<Ask> {
    asks(remote)
        .into_iter()
        .filter(|a| a.what != What::Read)
        .collect()
}

fn chosen(name: &str) -> Chosen {
    Chosen {
        name: name.to_owned(),
        filters: 10,
    }
}

fn reading(running: Running) -> Reading {
    Reading {
        smart_filters: true,
        easy_effects: false,
        connected: true,
        chosen: Some(chosen("Studio Cans")),
        profiles: vec!["Other Cans".to_owned(), "Studio Cans".to_owned()],
        running,
    }
}

fn say(rig: &mut Rig, remote: &Remote, request: Option<u64>, reading: Reading) {
    answer(rig, remote, request, reading, None, None);
}

fn answer(
    rig: &mut Rig,
    remote: &Remote,
    request: Option<u64>,
    reading: Reading,
    failure: Option<Failure>,
    imported: Option<Chosen>,
) {
    let answer = Answer {
        device: rig.device().id,
        request,
        reading: Ok(reading),
        failure,
        imported,
    };
    rig.desktop_says(remote, Event::SoundFix(Box::new(answer)));
}

#[test]
fn the_switch_waits_for_the_answer_then_shows_it_and_the_warning() {
    let (mut rig, remote) = on_page();
    say(&mut rig, &remote, None, reading(Running::Off));
    assert!(!rig.switch_on(SWITCH_TITLE));
    rig.click(SWITCH_TITLE);
    let sent = changes(&remote);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].what, What::Set(true));
    assert_eq!(sent[0].device, rig.device().id);
    assert!(!rig.switch_on(SWITCH_TITLE), "not before the answer");
    assert!(rig.has(TURNING_ON));
    say(
        &mut rig,
        &remote,
        sent[0].request,
        reading(Running::On { preamp: -6_500 }),
    );
    assert!(rig.switch_on(SWITCH_TITLE));
    assert!(!rig.has(TURNING_ON));
    assert!(rig.has("6.5 dB quieter"));
    assert_eq!(
        rig.sub_of("Level").as_deref(),
        Some(LEVEL_SUB),
        "the warning is shown before turning off"
    );
    rig.click(SWITCH_TITLE);
    let sent = changes(&remote);
    assert_eq!(sent[0].what, What::Set(false));
}

#[test]
fn a_change_not_confirmed_is_said_and_can_be_tried_again() {
    let (mut rig, remote) = on_page();
    say(&mut rig, &remote, None, reading(Running::Off));
    rig.click(SWITCH_TITLE);
    let request = changes(&remote)[0].request;
    answer(
        &mut rig,
        &remote,
        request,
        reading(Running::Off),
        Some(Failure::NotConfirmed),
        None,
    );
    assert!(rig.has(NOT_CONFIRMED));
    rig.click("Try again");
    assert_eq!(changes(&remote)[0].what, What::Set(true));
}

#[test]
fn choosing_a_file_asks_once_and_says_what_was_imported() {
    let (mut rig, remote) = on_page();
    let mut none = reading(Running::Off);
    none.chosen = None;
    none.profiles.clear();
    say(&mut rig, &remote, None, none);
    assert_eq!(rig.sub_of(SWITCH_TITLE).as_deref(), Some(IMPORT_FIRST));
    rig.click(CHOOSE_FILE);
    let sent = changes(&remote);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].what, What::Choose);
    rig.click(CHOOSE_FILE);
    assert_eq!(changes(&remote), [], "one chooser at a time");
    answer(
        &mut rig,
        &remote,
        sent[0].request,
        reading(Running::Off),
        None,
        Some(chosen("Studio Cans")),
    );
    assert!(rig.has("Imported \u{201c}Studio Cans\u{201d}."));
    assert!(rig.has("10 filters"));
}

#[test]
fn change_offers_the_other_imported_profiles() {
    let (mut rig, remote) = on_page();
    say(&mut rig, &remote, None, reading(Running::Off));
    assert!(!rig.has("Other Cans"));
    rig.click(CHANGE);
    rig.click("Other Cans");
    assert_eq!(changes(&remote)[0].what, What::Use("Other Cans".to_owned()));
}

#[test]
fn turn_off_is_offered_while_the_headphones_are_away() {
    let (mut rig, remote) = on_page();
    let mut away = reading(Running::Waiting);
    away.connected = false;
    say(&mut rig, &remote, None, away);
    assert!(rig.has("Waiting for the headphones"));
    rig.click(TURN_OFF);
    assert_eq!(changes(&remote)[0].what, What::Set(false));
}

#[test]
fn a_replay_says_it_is_not_available() {
    let mut rig = Rig::state("headphones.dark");
    rig.show(Screen::Sub(SubPage::SoundCorrection));
    assert_eq!(
        rig.description_of(SWITCH_TITLE).as_deref(),
        Some("Not available on this system yet.")
    );
}

/// A replayed device of `fixture` on its device page.
fn device_page(fixture: &str) -> Rig {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:28:02");
    rig.advance_ms(3000);
    rig.show(Screen::Device);
    rig
}

// The coordinator's ruling of 2026-12-22 (docs/m2-mock-gaps.md G153): the row is on every device
// page of headphones and earbuds, and opens the page whatever the app knows of the device's own
// settings. One fixture per way a page is drawn: the Sony v1 pages, a page kit brand, the OPPO
// family and the Galaxy page.
#[test]
fn every_kind_of_device_page_has_the_row_and_it_opens_the_page() {
    for fixture in [
        "xm4_mock_base_derived.txt",
        "jbl_live_770nc_derived.txt",
        "oppo_air7_init_derived.txt",
        "galaxy_buds_pro_init_derived.txt",
    ] {
        let mut rig = device_page(fixture);
        // "More" can be below the fold.
        rig.scroll(3_000.0);
        rig.click(TITLE);
        assert_eq!(
            *rig.core().route(),
            Route::Sub(rig.device().id, SubPage::SoundCorrection),
            "{fixture}"
        );
        assert!(rig.has("Correct the sound"), "{fixture}");
    }
}

/// One picture per scene of the mock's "Sound correction" group, dark and light, against
/// `tests/snapshots/sound_<scene>_<theme>.png`.
#[cfg(feature = "snapshots")]
mod snapshots {
    use dc_api::desktop::DesktopError;
    use dc_api::desktop::soundfix::{ProfileError, SoundFixError};

    use super::*;

    fn first_request(remote: &Remote) -> Option<u64> {
        changes(remote).first().and_then(|a| a.request)
    }

    fn pictures(name: &str, state: &str, steps: impl Fn(&mut Rig, &Remote)) {
        let mut results = egui_kittest::SnapshotResults::new();
        for theme in ["dark", "light"] {
            let mut rig = Rig::state(&state.replace("{}", theme));
            let remote = rig.use_desktop(Vec::new(), true);
            rig.show(Screen::Sub(SubPage::SoundCorrection));
            steps(&mut rig, &remote);
            rig.snapshot(&format!("sound_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }

    fn scene(name: &str, steps: impl Fn(&mut Rig, &Remote)) {
        pictures(name, "headphones.{}", steps);
    }

    fn shows(change: impl Fn(&mut Reading)) -> impl Fn(&mut Rig, &Remote) {
        move |rig, remote| {
            let mut r = reading(Running::Off);
            change(&mut r);
            say(rig, remote, None, r);
        }
    }

    fn running(running: Running) -> impl Fn(&mut Rig, &Remote) {
        shows(move |r| r.running = running.clone())
    }

    const ON: Running = Running::On { preamp: -6_500 };

    /// Reads `before`, clicks the switch and, with an `after`, answers the change with it.
    fn switched(before: Running, after: Option<(Running, Failure)>) -> impl Fn(&mut Rig, &Remote) {
        move |rig, remote| {
            say(rig, remote, None, reading(before.clone()));
            rig.click(SWITCH_TITLE);
            let request = first_request(remote);
            if let Some((running, failure)) = after.clone() {
                let failed = Some(failure);
                answer(rig, remote, request, reading(running), failed, None);
            }
        }
    }

    #[test]
    fn off() {
        scene("off", running(Running::Off));
    }

    #[test]
    fn none() {
        scene(
            "none",
            shows(|r| {
                r.chosen = None;
                r.profiles.clear();
            }),
        );
    }

    #[test]
    fn imported() {
        scene("imported", |rig, remote| {
            say(rig, remote, None, reading(Running::Off));
            rig.click(CHOOSE_FILE);
            let request = first_request(remote);
            let chosen = Some(chosen("Studio Cans"));
            answer(rig, remote, request, reading(Running::Off), None, chosen);
        });
    }

    #[test]
    fn badfile() {
        scene("badfile", |rig, remote| {
            say(rig, remote, None, reading(Running::Off));
            rig.click(CHOOSE_FILE);
            let request = first_request(remote);
            let why = SoundFixError::Profile(ProfileError::Range(4));
            let failed = Some(Failure::Import(why));
            answer(rig, remote, request, reading(Running::Off), failed, None);
        });
    }

    #[test]
    fn starting() {
        scene("starting", switched(Running::Off, None));
    }

    #[test]
    fn on() {
        scene("on", running(ON));
    }

    #[test]
    fn failed() {
        let after = Some((Running::Off, Failure::NotConfirmed));
        scene("failed", switched(Running::Off, after));
    }

    #[test]
    fn stopping() {
        scene("stopping", switched(ON, None));
    }

    #[test]
    fn offfailed() {
        scene("offfailed", switched(ON, Some((ON, Failure::TurnOff))));
    }

    #[test]
    fn waiting() {
        scene(
            "waiting",
            shows(|r| {
                r.running = Running::Waiting;
                r.connected = false;
            }),
        );
    }

    #[test]
    fn notrunning() {
        scene("notrunning", running(Running::NotRunning));
    }

    #[test]
    fn stopped() {
        scene("stopped", running(Running::Stopped));
    }

    #[test]
    fn elsewhere() {
        let other = Some("Commute Buds".to_owned());
        scene("elsewhere", running(Running::Elsewhere(other)));
    }

    #[test]
    fn easyeffects() {
        scene("easyeffects", shows(|r| r.easy_effects = true));
    }

    #[test]
    fn twice() {
        scene(
            "twice",
            shows(|r| {
                r.running = ON;
                r.easy_effects = true;
            }),
        );
    }

    #[test]
    fn wireplumber() {
        scene("wireplumber", shows(|r| r.smart_filters = false));
    }

    #[test]
    fn os() {
        scene("os", |rig, remote| {
            let ask = Ask {
                device: rig.device().id,
                request: None,
                what: What::Read,
            };
            let answer = Answer::unread(&ask, DesktopError::NotOnThisSystem);
            rig.desktop_says(remote, Event::SoundFix(Box::new(answer)));
        });
    }

    #[test]
    fn reading_the_sound_system() {
        scene("reading", |_, _| {});
    }

    #[test]
    fn noanswer() {
        scene("noanswer", |rig, remote| {
            let ask = Ask {
                device: rig.device().id,
                request: None,
                what: What::Read,
            };
            let answer = Answer::unread(&ask, DesktopError::Blocked);
            rig.desktop_says(remote, Event::SoundFix(Box::new(answer)));
        });
    }

    #[test]
    fn not_connected() {
        pictures(
            "nc",
            "headphones.{}.reconnecting",
            shows(|r| r.connected = false),
        );
    }
}
