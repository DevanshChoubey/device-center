//! Earbuds that say where two of them are without saying which is which (`AirPods`).

use dc_core::{DeviceId, Freshness, LinkState, ReadError, Reading, Timestamp};

use super::*;
use crate::Silence;
use crate::airpods::{AIRPODS_MODELS, Placement, airpods_unreadable};

use Placement::{InCase, InEar, NotConnected, OutOfEar};

fn id() -> DeviceId {
    DeviceId::from_bytes([2; 16])
}

fn at(ms: i64) -> Timestamp {
    Timestamp::from_millis(ms)
}

fn live(places: [Placement; 2]) -> Reading<[Placement; 2]> {
    Reading::Value {
        value: places,
        freshness: Freshness::Live { received_at: at(5) },
    }
}

fn pods_on(since: i64, ears: Reading<[Placement; 2]>) -> Vec<DeviceSnapshot> {
    let model = AIRPODS_MODELS
        .iter()
        .find(|m| m.name == "AirPods Pro 2nd Gen")
        .unwrap();
    let mut s = DeviceSnapshot::not_connected(id(), None, Some(model.name), None);
    airpods_unreadable(&mut s, model, &ReadError::NotReadYet);
    s.link = LinkState::Connected { since: at(since) };
    s.airpods.as_mut().unwrap().ear_detection = ears;
    vec![s]
}

fn pods(first: Placement, second: Placement) -> Vec<DeviceSnapshot> {
    pods_on(0, live([first, second]))
}

fn pause() -> Vec<PauseAction> {
    vec![PauseAction::Pause { device: id() }]
}

fn music() -> Vec<PlayerId> {
    vec![PlayerId("music".to_owned())]
}

fn resume() -> Vec<PauseAction> {
    vec![PauseAction::Resume {
        device: id(),
        players: music(),
    }]
}

#[test]
fn one_out_pauses_and_two_in_the_ears_resume() {
    for out in [OutOfEar, InCase] {
        let mut ears = EarPause::default();
        assert_eq!(ears.check(&pods(InEar, InEar)), []);
        assert_eq!(ears.check(&pods(InEar, out)), pause(), "{out:?}");
        assert_eq!((ears.unnamed_out(id()), ears.is_out(id())), (1, true));
        assert_eq!(ears.came_out(id()), [], "nobody knows which one");
        ears.paused(id(), music());
        assert_eq!(ears.check(&pods(InEar, out)), []);
        assert_eq!(ears.check(&pods(InEar, InEar)), resume());
        assert_eq!((ears.unnamed_out(id()), ears.is_out(id())), (0, false));
    }
}

#[test]
fn the_second_one_joins_and_both_must_be_back() {
    let mut ears = EarPause::default();
    ears.check(&pods(InEar, InEar));
    assert_eq!(ears.check(&pods(InEar, OutOfEar)), pause());
    ears.paused(id(), music());
    assert_eq!(ears.check(&pods(OutOfEar, InCase)), []);
    assert_eq!(ears.unnamed_out(id()), 2);
    assert_eq!(ears.check(&pods(InEar, InCase)), []);
    assert_eq!(ears.unnamed_out(id()), 1);
    assert_eq!(ears.check(&pods(InEar, InEar)), resume());
}

#[test]
fn someone_who_wears_one_gets_the_music_back_with_one() {
    for other in [InCase, NotConnected] {
        let mut ears = EarPause::default();
        assert_eq!(ears.check(&pods(InEar, other)), []);
        assert_eq!(ears.check(&pods(OutOfEar, other)), pause(), "{other:?}");
        ears.paused(id(), music());
        assert_eq!(ears.unnamed_out(id()), 1);
        assert_eq!(ears.check(&pods(InEar, other)), resume(), "{other:?}");
    }
}

#[test]
fn an_earbud_that_is_not_connected_did_not_come_out() {
    let mut ears = EarPause::default();
    ears.check(&pods(InEar, InEar));
    assert_eq!(ears.check(&pods(InEar, NotConnected)), []);
    assert_eq!(ears.check(&pods(InEar, InCase)), []);
}

#[test]
fn an_earbud_put_in_pauses_nothing() {
    let mut ears = EarPause::default();
    ears.check(&pods(InCase, InCase));
    assert_eq!(ears.check(&pods(InEar, InCase)), []);
    assert_eq!(ears.check(&pods(InEar, InEar)), []);
}

#[test]
fn a_new_link_an_old_value_and_silence_pause_nothing() {
    let mut ears = EarPause::default();
    ears.check(&pods(InEar, InEar));
    let out = [InEar, OutOfEar];
    assert_eq!(ears.check(&pods_on(20, live(out))), [], "another link");

    let mut ears = EarPause::default();
    ears.check(&pods(InEar, InEar));
    let stale = Reading::Value {
        value: out,
        freshness: Freshness::Stale { since: at(9) },
    };
    assert_eq!(ears.check(&pods_on(0, stale)), []);
    assert_eq!(ears.check(&pods_on(0, live(out))), [], "nor what follows");

    let mut ears = EarPause::default();
    ears.check(&pods(InEar, InEar));
    let mut silent = pods_on(0, live(out));
    silent[0].silence = Silence::Silent { last_frame: at(9) };
    assert_eq!(ears.check(&silent), []);

    // The earbuds report only a change, so before the first one nothing is known.
    let mut ears = EarPause::default();
    ears.check(&pods_on(0, Reading::Error(ReadError::NotReadYet)));
    assert_eq!(ears.check(&pods_on(0, live(out))), []);
}

#[test]
fn a_link_lost_while_paused_resumes_nothing() {
    let mut ears = EarPause::default();
    ears.check(&pods(InEar, InEar));
    assert_eq!(ears.check(&pods(InEar, InCase)), pause());
    ears.paused(id(), music());
    let mut lost = pods(InEar, InCase);
    lost[0].link = LinkState::Reconnecting { lost_at: at(9) };
    assert_eq!(ears.check(&lost), []);
    assert!(!ears.is_out(id()));
    assert_eq!(ears.check(&pods_on(20, live([InEar, InEar]))), []);
}
