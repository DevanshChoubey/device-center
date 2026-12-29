//! Which rows each model has and on which page.

use dc_api::{DeviceSnapshot, GALAXY_CURVE_BANDS};
use dc_core::{DeviceClass, DeviceId, Freshness, LinkState, Timestamp};

use super::*;
use crate::view::kit::Row;

fn confirmed<T>(value: T) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Confirmed(value),
        freshness: Freshness::Snapshot {
            read_at: Timestamp::from_millis(1),
        },
    }
}

fn now() -> Now {
    Now {
        at: Timestamp::from_millis(2),
        tz: jiff::tz::TimeZone::UTC,
    }
}

/// A connected device of the model with these switches, all on.
fn buds(model: &'static str, switches: &[GalaxySwitch], eq: GalaxyEq) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([1; 16]),
        None,
        Some(model),
        Some(DeviceClass::Earbuds),
    );
    s.link = LinkState::Connected {
        since: Timestamp::from_millis(0),
    };
    let mut g = crate::view::galaxy::controls::unread();
    g.eq = confirmed(eq);
    g.more.switches = switches.iter().map(|s| (*s, confirmed(true))).collect();
    g.more.curve = Some(confirmed(GalaxyCurve([1; GALAXY_CURVE_BANDS])));
    s.galaxy = Some(Box::new(g));
    s
}

fn shown(s: &DeviceSnapshot, place: Place) -> Vec<(String, Vec<String>)> {
    let Some(Page::Groups { groups, footnote }) = page(s, place, &Writes::new(), &now()) else {
        return Vec::new();
    };
    assert_eq!(footnote, None);
    let title = |row: &Row| match row {
        Row::Switch(s) => s.title.clone(),
        Row::Slider(s) => s.title.clone(),
        Row::ModeStrip(_) | Row::Choice(_) | Row::Value(_) | Row::Reason(_) => {
            panic!("another row: {row:?}")
        }
    };
    groups
        .iter()
        .map(|g| (g.title.clone(), g.rows.iter().map(title).collect()))
        .collect()
}

#[test]
fn a_page_has_only_the_rows_of_the_model() {
    use GalaxySwitch as S;
    let fe = buds(
        "Galaxy Buds FE",
        &[S::CallsInEar, S::DoubleTap],
        GalaxyEq::Off,
    );
    assert_eq!(
        shown(&fe, Place::Ear),
        [(
            "On the earbuds".to_owned(),
            vec!["Calls in the earbuds when worn".to_owned()]
        )]
    );
    assert_eq!(
        shown(&fe, Place::Controls),
        [("Gestures".to_owned(), vec!["Double tap".to_owned()])]
    );
    for place in [Place::Sound, Place::Noise, Place::Ambient] {
        assert_eq!(shown(&fe, place), [], "{place:?}");
    }
    // the Buds3 Pro are pinched, not tapped
    let pro = buds("Galaxy Buds3 Pro", &[S::DoubleTap], GalaxyEq::Off);
    let rows = shown(&pro, Place::Controls);
    assert_eq!(rows[0].1, ["Double pinch"]);
}

#[test]
fn every_switch_has_one_page() {
    let places = [
        Place::Sound,
        Place::Noise,
        Place::Ambient,
        Place::Ear,
        Place::Controls,
    ];
    for switch in GalaxySwitch::ALL {
        let on = places
            .iter()
            .filter(|p| switches(**p).any(|s| s == switch))
            .count();
        assert_eq!(on, 1, "{switch:?}");
    }
}

// Rule A5: a slider writes the shown curve with its one change.
#[test]
fn the_sliders_of_the_own_curve_are_there_while_it_is_chosen() {
    let bass = buds("Galaxy Buds3 Pro", &[], GalaxyEq::BassBoost);
    assert_eq!(shown(&bass, Place::Sound), []);
    let own = buds("Galaxy Buds3 Pro", &[], GalaxyEq::Custom);
    let rows = shown(&own, Place::Sound);
    assert_eq!(rows[0].1.first().unwrap(), "63 Hz");
    assert_eq!(rows[0].1.len(), GALAXY_CURVE_BANDS);
    let Some(Page::Groups { groups, .. }) = page(&own, Place::Sound, &Writes::new(), &now()) else {
        panic!("groups")
    };
    let Row::Slider(second) = &groups[0].rows[1] else {
        panic!("a slider")
    };
    assert_eq!((second.range.min, second.range.max), (-10, 10));
    let want = GalaxyCurve([1, 10, 1, 1, 1, 1, 1, 1, 1]);
    assert_eq!(
        second.write(20),
        Some(Setting::Galaxy(GalaxySetting::Curve(want)))
    );
}
