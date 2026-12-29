use dc_core::Percent;
use dc_core::peripheral::{Charge, Level};
use dc_transport::pads::NoList;

use super::*;
use crate::peripherals::system::tests::after;
use crate::peripherals::{Presence, Source, SystemStatus, SystemView};
use dc_core::LinkState;

/// Gives one answer for each look.
struct Script(Vec<Result<Vec<Pad>, NoList>>);

impl Pads for Script {
    fn read(&mut self) -> Result<Vec<Pad>, NoList> {
        self.0.remove(0)
    }
}

fn at(ms: i64) -> Timestamp {
    Timestamp::from_millis(ms)
}

fn pad(told: Told) -> Pad {
    Pad {
        identity: "MADE-UP".to_owned(),
        address: None,
        name: Some("Sony DualSense".to_owned()),
        told,
        may_be_off: false,
    }
}

fn level(charge: Charge) -> Told {
    Told::Level {
        charge,
        charging: Some(false),
    }
}

fn half() -> Told {
    level(Charge::Percent(Percent::new(55).unwrap()))
}

/// What is shown after each look, one second apart.
fn looks(script: Vec<Result<Vec<Pad>, NoList>>) -> Vec<SystemView> {
    let count = i64::try_from(script.len()).unwrap();
    let mut controllers = Controllers(Box::new(Script(script)));
    let mut views = Vec::new();
    for n in 1..=count {
        let now = at(n.saturating_mul(1000));
        let read = controllers.read(now);
        let next = after(views.last(), read, now);
        views.push(next);
    }
    views
}

#[test]
fn a_controller_is_listed_with_its_level_and_who_read_it() {
    let views = looks(vec![Ok(vec![pad(half())])]);
    assert_eq!(views[0].status(), SystemStatus::NotOnThisSystem);
    let (_, others) = views[0].beside(&[]);
    assert_eq!(others.len(), 1);
    assert_eq!(others[0].source, Source::GameController);
    assert_eq!(others[0].kind, Kind::GameController);
    assert_eq!(others[0].presence, Presence::Told);
    assert_eq!(
        others[0].batteries[0].reading,
        Reading::Value {
            value: PeripheralBattery {
                charge: Charge::Percent(Percent::new(55).unwrap()),
                charging: Some(false),
            },
            freshness: Freshness::Snapshot { read_at: at(1000) },
        }
    );
}

#[test]
fn a_word_stays_a_word() {
    let views = looks(vec![Ok(vec![pad(level(Charge::Level(Level::Normal)))])]);
    let (_, others) = views[0].beside(&[]);
    let value = others[0].batteries[0].reading.value().unwrap();
    assert_eq!(value.charge, Charge::Level(Level::Normal));
}

// Rule A2: a controller that is asleep, switched off or whose link was lost keeps no level as current.
#[test]
fn a_controller_that_went_away_is_not_connected_and_its_level_old() {
    let views = looks(vec![Ok(vec![pad(half())]), Ok(Vec::new())]);
    let (_, others) = views[1].beside(&[]);
    assert_eq!(
        others[0].link,
        LinkState::NotConnected {
            last_seen: Some(at(2000))
        }
    );
    assert!(!others[0].has_current_value());
}

#[test]
fn a_list_that_fails_says_nothing_of_the_controllers() {
    let views = looks(vec![Ok(vec![pad(half())]), Err(NoList)]);
    let (_, others) = views[1].beside(&[]);
    assert_eq!(others[0].link, LinkState::Lost { at: at(2000) });
    assert!(!others[0].has_current_value());
}

#[test]
fn a_controller_that_does_not_tell_says_why_and_has_no_level() {
    for why in [
        Why::ShortReports,
        Why::Fault,
        Why::NoLevel,
        Why::NotTrusted,
        Why::SharedId,
    ] {
        let views = looks(vec![Ok(vec![pad(Told::NotKnown(why))])]);
        let (_, others) = views[0].beside(&[]);
        let Reading::Unsupported { reason } = &others[0].batteries[0].reading else {
            panic!("{why:?}");
        };
        assert!(reason.len() > 20, "{why:?}");
        assert!(matches!(others[0].link, LinkState::Connected { .. }));
    }
}

#[test]
fn a_controller_that_may_be_off_says_so() {
    let mut one = pad(half());
    one.may_be_off = true;
    let views = looks(vec![Ok(vec![one])]);
    assert!(views[0].beside(&[]).1[0].may_be_off());
}
