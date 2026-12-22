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
use dc_app::route::SubPage;
use dc_app::view::soundfix::{
    CHANGE, CHOOSE_FILE, IMPORT_FIRST, LEVEL_SUB, NOT_CONFIRMED, SWITCH_TITLE, TURN_OFF, TURNING_ON,
};
use rig::{Rig, Screen};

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
