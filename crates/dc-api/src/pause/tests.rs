use dc_core::{DeviceId, Freshness, LinkState, Part, PartReading, ReadError, Reading, Timestamp};
use dc_protocol::galaxy::models::{GALAXY_MODELS, GalaxyModelId};

use super::*;
use crate::galaxy_snapshot::galaxy_unreadable;
use crate::{Silence, WearState};

const BUDS: [u8; 16] = [1; 16];

fn id() -> DeviceId {
    DeviceId::from_bytes(BUDS)
}

fn at(ms: i64) -> Timestamp {
    Timestamp::from_millis(ms)
}

fn worn(state: WearState) -> Reading<WearState> {
    Reading::Value {
        value: state,
        freshness: Freshness::Live { received_at: at(5) },
    }
}

/// Galaxy Buds on a link that came up at `since`, whose earbuds read these.
fn buds_since(
    since: i64,
    left: Reading<WearState>,
    right: Reading<WearState>,
) -> Vec<DeviceSnapshot> {
    let model = GALAXY_MODELS
        .iter()
        .find(|m| m.id == GalaxyModelId::BudsPro)
        .unwrap();
    let mut s = DeviceSnapshot::not_connected(id(), None, Some(model.name), None);
    galaxy_unreadable(&mut s, model, &ReadError::NotReadYet);
    s.link = LinkState::Connected { since: at(since) };
    let galaxy = s.galaxy.as_mut().unwrap();
    galaxy.wear = vec![
        PartReading {
            part: Part::Left,
            reading: left,
        },
        PartReading {
            part: Part::Right,
            reading: right,
        },
    ];
    vec![s]
}

fn buds(left: WearState, right: WearState) -> Vec<DeviceSnapshot> {
    buds_since(0, worn(left), worn(right))
}

use WearState::{Case, ClosedCase, Disconnected, Idle, Wearing};

fn pause() -> Vec<PauseAction> {
    vec![PauseAction::Pause { device: id() }]
}

fn resume(players: &[&str]) -> Vec<PauseAction> {
    let players = players.iter().map(|p| PlayerId((*p).to_owned())).collect();
    vec![PauseAction::Resume {
        device: id(),
        players,
    }]
}

fn player(name: &str) -> PlayerId {
    PlayerId(name.to_owned())
}

#[test]
fn an_earbud_taken_out_pauses_and_putting_it_back_resumes() {
    let mut ears = EarPause::default();
    assert_eq!(ears.check(&buds(Wearing, Wearing)), []);
    assert_eq!(ears.check(&buds(Idle, Wearing)), pause());
    ears.paused(id(), vec![player("music")]);
    assert_eq!(ears.check(&buds(Idle, Wearing)), []);
    assert_eq!(ears.check(&buds(Wearing, Wearing)), resume(&["music"]));
    assert_eq!(ears.check(&buds(Wearing, Wearing)), []);
}

#[test]
fn an_earbud_put_in_the_case_is_taken_out() {
    for out in [Case, ClosedCase] {
        let mut ears = EarPause::default();
        assert_eq!(ears.check(&buds(Wearing, Wearing)), []);
        assert_eq!(ears.check(&buds(Wearing, out)), pause(), "{out:?}");
    }
}

#[test]
fn music_resumes_only_once_every_earbud_that_came_out_is_back() {
    let mut ears = EarPause::default();
    ears.check(&buds(Wearing, Wearing));
    assert_eq!(ears.check(&buds(Idle, Wearing)), pause());
    ears.paused(id(), vec![player("music")]);
    // The second one out pauses nothing more.
    assert_eq!(ears.check(&buds(Idle, Idle)), []);
    assert_eq!(ears.check(&buds(Wearing, Idle)), []);
    assert_eq!(ears.check(&buds(Wearing, Wearing)), resume(&["music"]));
}

#[test]
fn a_lost_link_is_not_taken_out() {
    let mut ears = EarPause::default();
    ears.check(&buds(Wearing, Wearing));
    let mut lost = buds(Wearing, Wearing);
    lost[0].link = LinkState::Reconnecting { lost_at: at(9) };
    lost[0].make_stale(at(9));
    assert_eq!(ears.check(&lost), []);
    // Back, with one earbud out meanwhile: the first reading of a link pauses nothing.
    assert_eq!(ears.check(&buds_since(20, worn(Idle), worn(Wearing))), []);
    // Also when the new link reports the same time as the old one (a coarse clock).
    let mut ears = EarPause::default();
    ears.check(&buds(Wearing, Wearing));
    assert_eq!(ears.check(&lost), []);
    assert_eq!(ears.check(&buds(Idle, Wearing)), []);
}

#[test]
fn the_first_reading_after_connecting_pauses_nothing() {
    let mut ears = EarPause::default();
    assert_eq!(ears.check(&buds(Idle, Wearing)), []);
    // Nor the first of a new link, even without a dropped link seen in between.
    let mut ears = EarPause::default();
    ears.check(&buds(Wearing, Wearing));
    assert_eq!(ears.check(&buds_since(20, worn(Idle), worn(Wearing))), []);
}

#[test]
fn a_link_lost_while_paused_resumes_nothing() {
    let mut ears = EarPause::default();
    ears.check(&buds(Wearing, Wearing));
    assert_eq!(ears.check(&buds(Idle, Wearing)), pause());
    ears.paused(id(), vec![player("music")]);
    let mut lost = buds(Idle, Wearing);
    lost[0].link = LinkState::Reconnecting { lost_at: at(9) };
    assert_eq!(ears.check(&lost), []);
    assert_eq!(
        ears.check(&buds_since(20, worn(Wearing), worn(Wearing))),
        []
    );
}

#[test]
fn an_unknown_wear_value_pauses_nothing() {
    let unknown = [WearState::Unknown(9), Disconnected];
    for value in unknown {
        let mut ears = EarPause::default();
        ears.check(&buds(Wearing, Wearing));
        assert_eq!(ears.check(&buds(value, Wearing)), [], "{value:?}");
        // Nor what follows it: nobody knows where the earbud was.
        assert_eq!(ears.check(&buds(Idle, Wearing)), [], "{value:?}");
    }
    let mut ears = EarPause::default();
    ears.check(&buds(Wearing, Wearing));
    let error = Reading::Error(ReadError::NoReply);
    assert_eq!(ears.check(&buds_since(0, error, worn(Wearing))), []);
    assert_eq!(ears.check(&buds(Idle, Wearing)), []);
}

#[test]
fn only_a_current_reading_counts() {
    let mut ears = EarPause::default();
    ears.check(&buds(Wearing, Wearing));
    let stale = Reading::Value {
        value: Idle,
        freshness: Freshness::Stale { since: at(9) },
    };
    assert_eq!(ears.check(&buds_since(0, stale, worn(Wearing))), []);
    let mut ears = EarPause::default();
    ears.check(&buds(Wearing, Wearing));
    let mut silent = buds(Idle, Wearing);
    silent[0].silence = Silence::Silent { last_frame: at(9) };
    assert_eq!(ears.check(&silent), []);
}

#[test]
fn only_players_this_paused_and_nobody_touched_are_resumed() {
    let mut ears = EarPause::default();
    ears.check(&buds(Wearing, Wearing));
    assert_eq!(ears.check(&buds(Idle, Wearing)), pause());
    ears.paused(id(), vec![player("music"), player("video")]);
    ears.touched(&player("video"));
    assert_eq!(ears.check(&buds(Wearing, Wearing)), resume(&["music"]));

    // Nothing was playing: nothing to resume.
    assert_eq!(ears.check(&buds(Idle, Wearing)), pause());
    ears.paused(id(), Vec::new());
    assert_eq!(ears.check(&buds(Wearing, Wearing)), []);

    // The pause was never reported: nothing to resume either.
    assert_eq!(ears.check(&buds(Idle, Wearing)), pause());
    assert_eq!(ears.check(&buds(Wearing, Wearing)), []);

    // Every player touched.
    assert_eq!(ears.check(&buds(Idle, Wearing)), pause());
    ears.paused(id(), vec![player("music")]);
    ears.touched(&player("music"));
    assert_eq!(ears.check(&buds(Wearing, Wearing)), []);
}

#[test]
fn a_report_for_no_pause_is_ignored() {
    let mut ears = EarPause::default();
    ears.check(&buds(Wearing, Wearing));
    ears.paused(id(), vec![player("music")]);
    assert_eq!(ears.check(&buds(Idle, Wearing)), pause());
    assert_eq!(ears.check(&buds(Wearing, Wearing)), []);
}

#[test]
fn a_device_without_wear_readings_leads_to_nothing() {
    let mut ears = EarPause::default();
    let mut cans = DeviceSnapshot::not_connected(id(), None, None, None);
    cans.link = LinkState::Connected { since: at(0) };
    assert_eq!(ears.check(&[cans]), []);
}

#[test]
fn a_device_that_is_no_longer_listed_is_forgotten() {
    let mut ears = EarPause::default();
    ears.check(&buds(Wearing, Wearing));
    assert_eq!(ears.check(&[]), []);
    assert_eq!(ears.check(&buds(Idle, Wearing)), []);
}

#[test]
fn the_earbuds_that_came_out_are_the_ones_that_caused_the_pause() {
    let mut ears = EarPause::default();
    assert_eq!(ears.came_out(id()), []);
    ears.check(&buds(Wearing, Wearing));
    assert_eq!(ears.check(&buds(Wearing, Idle)), pause());
    assert_eq!(ears.came_out(id()), [Part::Right]);
    // The second one out joins them.
    assert_eq!(ears.check(&buds(Case, Idle)), []);
    assert_eq!(ears.came_out(id()), [Part::Left, Part::Right]);
    // Both back: no pause, nothing out.
    ears.check(&buds(Wearing, Wearing));
    assert_eq!(ears.came_out(id()), []);
}

#[test]
fn an_earbud_out_when_the_link_opened_did_not_come_out() {
    let mut ears = EarPause::default();
    // The left one is out from the first reading; then the right one comes out.
    assert_eq!(ears.check(&buds(Idle, Wearing)), []);
    assert_eq!(ears.check(&buds(Idle, Idle)), pause());
    assert_eq!(ears.came_out(id()), [Part::Right]);
}

#[test]
fn both_out_in_one_reading_came_out_together() {
    let mut ears = EarPause::default();
    ears.check(&buds(Wearing, Wearing));
    assert_eq!(ears.check(&buds(Idle, ClosedCase)), pause());
    assert_eq!(ears.came_out(id()), [Part::Left, Part::Right]);
}
