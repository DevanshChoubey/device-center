//! Find my earbuds on the Galaxy pages (gap G129): the row, the confirmation, the banner on every
//! page of the device and what is written to the earbuds.
//!
//! Provenance: every text is the approved mock's (`design/mock/index.html` `gxFindRow`, `gxBanner`,
//! `gxFindDialog`, scenes `galaxy-find*`), `derived-doc`; the sessions are the generated fixtures
//! `galaxy_mock_find*_derived.txt` (`derived-upstream`, `gen_galaxy.py`). Nothing here is output of
//! the code under test.

#![expect(
    clippy::expect_used,
    reason = "test code: a missing fixture or widget must stop the test"
)]

mod rig;

use dc_api::oppo::FindAction;
use dc_api::testing::ReplayOptions;
use dc_api::{ApiError, DeviceSnapshot, FindSound, WearState};
use dc_app::finds::FindAsk;
use dc_app::route::{Route, SubPage};
use dc_app::view::galaxy::find::{FindControl, find_banner, find_note, find_row, unsent_note};
use dc_app::view::galaxy::home::mode_line;
use dc_app::view::headphones::{BannerAction, BannerTone};
use dc_app::view::nav::NavSub;
use dc_app::view::time::Now;
use dc_core::{Freshness, LinkState, Reading, Timestamp};
use rig::{Rig, Screen, ThemeMode};

const ROW: &str = "Find My Buds\u{2026}";
const STOP: &str = "Stop the sound on Galaxy Buds Pro";
const RINGING: &str = "The earbuds should be ringing.";
const MAY_RING: &str = "The earbuds may still be ringing.";
// provenance: derived-upstream, BudsLink a7fce99 galaxyBudsSocket.js:889-899 (0xA0 start, 0xA1 stop,
// no payload), framed by `gen_galaxy.py`.
const START_FRAME: [u8; 7] = [0xfd, 0x03, 0x00, 0xa0, 0xea, 0xb5, 0xdd];
const STOP_FRAME: [u8; 7] = [0xfd, 0x03, 0x00, 0xa1, 0xcb, 0xa5, 0xdd];

fn state(variant: &str) -> Rig {
    Rig::state(&format!("galaxy-device.dark.{variant}"))
}

fn sent(rig: &Rig, frame: [u8; 7]) -> usize {
    rig.written_chunks()
        .iter()
        .filter(|chunk| chunk.as_slice() == frame)
        .count()
}

/// The device of the `find` fixture at 14:28:02: connected, both earbuds out.
fn device() -> DeviceSnapshot {
    state("find").device().clone()
}

fn with_sound(find: FindSound) -> DeviceSnapshot {
    let mut s = device();
    s.galaxy.as_mut().expect("galaxy readings").find = find;
    s
}

fn worn(left: WearState, right: WearState) -> DeviceSnapshot {
    let mut s = device();
    let wear = &mut s.galaxy.as_mut().expect("galaxy readings").wear;
    for (reading, value) in wear.iter_mut().zip([left, right]) {
        reading.reading = Reading::Value {
            value,
            freshness: Freshness::Live {
                received_at: Timestamp::from_millis(0),
            },
        };
    }
    s
}

fn now() -> Now {
    Now {
        at: at(),
        tz: jiff::tz::TimeZone::UTC,
    }
}

/// 1970-01-01 14:32, the time of the mock's "Sound sent at 14:32".
fn at() -> Timestamp {
    Timestamp::from_millis((14 * 60 + 32) * 60_000)
}

fn sub_and_control(s: &DeviceSnapshot, ask: &FindAsk) -> (String, FindControl) {
    let row = find_row(s, ask, false, &now()).expect("a Galaxy device has the row");
    (row.sub, row.control)
}

fn refused(action: FindAction, error: ApiError) -> FindAsk {
    FindAsk {
        refused: Some((action, error)),
        ..FindAsk::default()
    }
}

// ---- the page ----

#[test]
fn the_row_is_above_disconnect_and_asks_first() {
    let mut rig = state("find");
    assert_eq!(
        rig.description_of(ROW).as_deref(),
        Some("Plays a loud sound from the buds")
    );
    assert!(rig.top_of(ROW) < rig.top_of("Disconnect Galaxy Buds Pro from this computer"));
    rig.click(ROW);
    for text in [
        "Play a sound on Galaxy Buds Pro?",
        "Device Galaxy Buds Pro",
        "Plays on Left and right bud",
        "Effect Loud sound until you press Stop",
        "Play Sound",
    ] {
        assert!(rig.has(text), "the dialog does not say {text:?}");
    }
    rig.click("Cancel");
    rig.advance_ms(1_000);
    assert_eq!(sent(&rig, START_FRAME), 0, "Cancel sends nothing");
}

#[test]
fn a_start_is_sent_once_and_stop_is_on_every_page() {
    let mut rig = state("find-sent");
    assert_eq!(sent(&rig, START_FRAME), 1);
    assert!(rig.has(RINGING));
    assert_eq!(
        rig.description_of(ROW).as_deref(),
        Some("Sound sent at 14:28")
    );
    let id = rig.device().id;
    for page in [
        SubPage::GalaxyNoise,
        SubPage::GalaxySound,
        SubPage::GalaxyAmbient,
        SubPage::GalaxyControls,
        SubPage::GalaxyEar,
        SubPage::About,
        SubPage::Microphone,
        SubPage::Connection,
    ] {
        rig.go(Route::Sub(id, page));
        assert!(rig.has(RINGING), "{page:?}");
        assert_eq!(rig.count(STOP), 1, "{page:?} has no Stop");
        assert_eq!(rig.count("Stop"), 0, "its name says what it stops");
    }
    rig.click(STOP);
    rig.advance_ms(1_000);
    assert_eq!(sent(&rig, STOP_FRAME), 1);
    assert!(!rig.has(RINGING), "the earbuds said they stopped");
    assert_eq!(sent(&rig, START_FRAME), 1, "nothing starts again");
}

// provenance: the coordinator's ruling of 2026-12-21: Stop can be pressed again at any time. Only a
// press sends another.
#[test]
fn a_stop_is_sent_again_only_when_it_is_pressed_again() {
    let mut rig = state("find-stopping");
    assert!(rig.has("Stopping the sound\u{2026}"));
    assert_eq!(rig.count(STOP), 1, "on the banner; the row has its spinner");
    assert_eq!(sent(&rig, STOP_FRAME), 1);
    rig.click(STOP);
    rig.advance_ms(500);
    // The fixture has one stop: the second is written, and is the one it does not expect.
    assert_eq!(sent(&rig, STOP_FRAME), 2);
    let mut rig = state("find-unconfirmed");
    assert!(rig.has("Galaxy Buds Pro did not confirm the stop."));
    assert_eq!(rig.count(STOP), 2, "on the banner and on the row");
    rig.advance_ms(60_000);
    assert_eq!(sent(&rig, STOP_FRAME), 1);
}

#[test]
fn an_earbud_put_in_under_the_dialog_plays_nothing() {
    let rig = state("find-put-in");
    assert_eq!(sent(&rig, START_FRAME), 0);
    assert!(rig.has("No sound was played. An earbud was put in your ear before it started."));
    assert_eq!(
        rig.description_of(ROW).as_deref(),
        Some("The left earbud is in your ear. Take both earbuds out first.")
    );
}

#[test]
fn a_lost_link_says_they_may_still_ring() {
    let rig = state("find-lost");
    assert!(rig.has(MAY_RING));
    assert!(!rig.has(STOP), "a stop cannot reach them");
    assert_eq!(
        rig.description_of(ROW).as_deref(),
        Some("Connect first to play a sound")
    );
}

// The OS takes the link from under the session, so the stop goes first.
#[test]
fn disconnect_stops_the_sound_first() {
    let mut rig = state("find-sent");
    assert_eq!(sent(&rig, STOP_FRAME), 0);
    rig.scroll(3_000.0);
    rig.click("Disconnect Galaxy Buds Pro from this computer");
    rig.advance_ms(3_000);
    assert_eq!(sent(&rig, STOP_FRAME), 1);
    assert!(!matches!(rig.device().link, LinkState::Connected { .. }));
    assert!(!rig.has(MAY_RING), "the earbuds said they stopped");
}

#[test]
fn worn_earbuds_do_not_open_the_dialog() {
    let mut rig = Rig::new(
        "galaxy_mock_base_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig.show(Screen::Device);
    assert_eq!(
        rig.description_of(ROW).as_deref(),
        Some("Both earbuds are in your ears. Take them out first.")
    );
    rig.click(ROW);
    assert!(!rig.has("Play Sound"));
}

// ---- the view ----

#[test]
fn the_row_says_why_no_sound_can_be_played() {
    use WearState::{Case, Disconnected, Idle, Unknown, Wearing};
    let none = FindAsk::default();
    for (left, right, sub) in [
        (
            Wearing,
            Wearing,
            "Both earbuds are in your ears. Take them out first.",
        ),
        (
            Wearing,
            Idle,
            "The left earbud is in your ear. Take both earbuds out first.",
        ),
        // One that is worn decides, whatever the other says.
        (
            Disconnected,
            Wearing,
            "The right earbud is in your ear. Take both earbuds out first.",
        ),
        (
            Unknown(9),
            Idle,
            "The earbuds have not said whether they are worn, so no sound can be played.",
        ),
        (
            Disconnected,
            Idle,
            "The left earbud is not connected, so it is not known whether it is worn. No sound can be played.",
        ),
        (
            Case,
            Disconnected,
            "The right earbud is not connected, so it is not known whether it is worn. No sound can be played.",
        ),
        (
            Disconnected,
            Disconnected,
            "The earbuds are not connected, so it is not known whether they are worn. No sound can be played.",
        ),
    ] {
        assert_eq!(
            sub_and_control(&worn(left, right), &none),
            (sub.to_owned(), FindControl::None)
        );
    }
    assert_eq!(sub_and_control(&device(), &none).1, FindControl::Open);
    let mut off = device();
    off.link = LinkState::NotConnected { last_seen: None };
    assert_eq!(
        sub_and_control(&off, &none),
        (
            "Connect first to play a sound".to_owned(),
            FindControl::None
        )
    );
}

// The model's answer is dc-api's sentence, and stands before "Connect first".
#[test]
fn a_model_that_is_not_rung_says_so() {
    let mut s = device();
    s.model = Some("Galaxy Buds3 Pro");
    let why = dc_api::galaxy_can_set_feature(&s, dc_api::GalaxyFeature::Find)
        .expect_err("dc-api refuses this model")
        .reason();
    let none = FindAsk::default();
    assert_eq!(sub_and_control(&s, &none), (why.clone(), FindControl::None));
    s.link = LinkState::NotConnected { last_seen: None };
    assert_eq!(sub_and_control(&s, &none), (why, FindControl::None));
}

#[test]
fn a_waiting_change_holds_a_start_and_never_a_stop() {
    let ask = FindAsk::default();
    let row = find_row(&device(), &ask, true, &now()).expect("a row");
    assert_eq!(row.control, FindControl::None);
    let row = find_row(
        &with_sound(FindSound::Sent { at: at() }),
        &ask,
        true,
        &now(),
    );
    let row = row.expect("a row");
    assert_eq!(row.control, FindControl::Stop);
    assert_eq!(row.sub, "Sound sent at 14:32");
}

#[test]
fn each_state_that_may_ring_has_its_banner_and_note() {
    let none = FindAsk::default();
    let stop = vec![BannerAction::StopSound];
    let sent_at = at();
    for (find, tone, bold, actions, note) in [
        (
            FindSound::Sent { at: at() },
            BannerTone::Info,
            RINGING,
            stop.clone(),
            "Find sound sent",
        ),
        (
            FindSound::Stopping {
                sent_at,
                accepted: false,
            },
            BannerTone::Info,
            "Stopping the sound\u{2026}",
            stop.clone(),
            "Stopping the sound",
        ),
        (
            FindSound::StopNotConfirmed { sent_at },
            BannerTone::Err,
            "Galaxy Buds Pro did not confirm the stop.",
            stop.clone(),
            "May still be ringing",
        ),
        (
            FindSound::LinkEnded { sent_at },
            BannerTone::Err,
            MAY_RING,
            stop,
            "May still be ringing",
        ),
    ] {
        let mut s = with_sound(find);
        let banner = find_banner(&s, &none).expect("a banner");
        assert_eq!(
            (banner.tone, banner.bold.as_str()),
            (tone, bold),
            "{find:?}"
        );
        assert_eq!(banner.actions, actions, "{find:?}");
        assert_eq!(find_note(&s), Some(note));
        assert_eq!(mode_line(&s), note);
        // With the link gone every one of them says so, with no button that cannot act.
        s.link = LinkState::Lost { at: at() };
        let banner = find_banner(&s, &none).expect("a banner");
        assert_eq!(banner.bold, MAY_RING);
        assert!(banner.actions.is_empty());
        assert_eq!(find_note(&s), None);
    }
    assert_eq!(find_banner(&device(), &none), None);
}

#[test]
fn what_was_not_sent_is_told_apart() {
    let start = refused(FindAction::Start, ApiError::NotConnected);
    let banner = find_banner(&device(), &start).expect("a banner");
    assert_eq!(banner.bold, "The sound could not be sent.");
    assert!(banner.actions.is_empty());

    let ringing = with_sound(FindSound::Sent { at: at() });
    let stop = refused(FindAction::Stop, ApiError::TooManyRequests);
    let banner = find_banner(&ringing, &stop).expect("a banner");
    assert_eq!(banner.bold, "The stop could not be sent.");
    assert_eq!(banner.actions, [BannerAction::StopSound]);
    assert_eq!(
        sub_and_control(&ringing, &stop),
        ("They may still be ringing".to_owned(), FindControl::Stop)
    );

    // provenance: the mock's `navNote` for `gx.find` `stopunsent`. The sidebar and the card say it,
    // where the snapshot alone would say that the sound was sent.
    let note = unsent_note(&ringing, &stop);
    assert_eq!(note, Some("May still be ringing"));
    let nav = dc_app::view::nav::nav(std::slice::from_ref(&ringing), &now());
    let NavSub::Status { what, .. } = &nav.connected[0].sub else {
        panic!("a connected device has a status line");
    };
    assert_eq!(what, "Find sound sent");
    let nav = nav.with_find_notes(|id| note.filter(|_| id == ringing.id));
    let NavSub::Status { what, .. } = &nav.connected[0].sub else {
        panic!("a connected device has a status line");
    };
    assert_eq!(what, "May still be ringing");
    let home =
        dc_app::view::home::home(std::slice::from_ref(&ringing), &now()).with_find_notes(|_| note);
    assert_eq!(home.connected[0].mode_line, "May still be ringing");
    assert_eq!(unsent_note(&ringing, &FindAsk::default()), None);
    assert_eq!(unsent_note(&device(), &stop), None, "nothing rings");

    // dc-api refused it: under the row, not as a link that failed.
    let unknown = refused(
        FindAction::Start,
        ApiError::NotSupported {
            reason: dc_api::GALAXY_FIND_WEAR_NOT_KNOWN,
        },
    );
    assert_eq!(find_banner(&device(), &unknown), None);
    let row = find_row(&device(), &unknown, false, &now()).expect("a row");
    assert_eq!(
        row.refused.as_deref(),
        Some("No sound was played. It was not known whether both earbuds were out of your ears.")
    );
}
