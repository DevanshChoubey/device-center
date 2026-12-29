//! The order is the mock's (design/mock/index.html `opSections`; approved 2026-12-24 by the
//! coordinator, under the owner's delegation). The presets and devices are synthetic; which model has
//! which row is dc-protocol's table.

use dc_api::DeviceSnapshot;
use dc_api::oppo::{CustomPreset, OppoReadings, model_by_product_id};
use dc_core::{Brand, Freshness, LinkState, ReadError, Reading, Timestamp, WriteState};

use super::super::extras::{DEVICES_GROUP, groups};
use super::super::tests::{live, not_read, of, readings, trail};
use super::super::{CONFIRMED_NOTE, EARLIER_NOTE, page};
use super::*;
use crate::view::fixtures::{live_at, now};
use crate::writes::Writes;

const CUSTOM_NOTE: &str = "Device Center only shows custom presets. The numbers are the earbuds' own steps, not decibels. Change them in the OnePlus app.";
const DEVICES: (&str, &[&str]) = (DEVICES_GROUP, &["Connected devices"]);

fn sections_of(s: &DeviceSnapshot) -> Vec<Section> {
    let writes = Writes::new();
    let page = page(s, &writes, &now()).expect("the device has the page");
    sections(&page, groups(s, &writes, &now()))
}

/// The heading and the row titles of each group.
fn drawn(all: &[Section]) -> Vec<(&'static str, Vec<String>)> {
    let name = |r: &ExtraRow| match r {
        ExtraRow::Item { name, .. } => name.clone(),
        ExtraRow::Note(line) => format!("note: {line}"),
        ExtraRow::Reading(..) | ExtraRow::Control(_) | ExtraRow::Heading(..) => {
            r.title().unwrap_or_default().to_owned()
        }
    };
    all.iter()
        .map(|s| (s.title, s.rows.iter().map(name).collect()))
        .collect()
}

fn expect(groups: &[(&'static str, &[&str])]) -> Vec<(&'static str, Vec<String>)> {
    groups
        .iter()
        .map(|(title, rows)| (*title, rows.iter().map(|r| (*r).to_owned()).collect()))
        .collect()
}

fn list_of<T>(value: Vec<T>) -> Reading<Vec<T>> {
    Reading::Value {
        value,
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

fn preset(name: &str) -> CustomPreset {
    CustomPreset {
        id: 10,
        name: name.to_owned(),
        selected: false,
        min: -6,
        max: 6,
        bands: Vec::new(),
    }
}

/// `oppo-extra-empty`: the owner's Nord Buds 4.
fn empty_lists(mut s: DeviceSnapshot) -> DeviceSnapshot {
    let o = readings(&mut s);
    o.hearing_profile = live(false);
    o.custom_eq = list_of(Vec::new());
    o.hosts = list_of(Vec::new());
    s
}

const NORD_SOUND: &[&str] = &[
    "EQ preset",
    "Custom presets",
    "Bass level",
    "Spatial audio",
    "Dynamic bass",
    "Hearing profile",
];

#[test]
fn sound_holds_the_custom_presets_and_the_hearing_profile() {
    let all = sections_of(&empty_lists(trail()));
    assert_eq!(
        drawn(&all),
        expect(&[
            ("Sound", NORD_SOUND),
            ("Controls", &["In-ear detection", "Dual connection"]),
            DEVICES,
        ])
    );
    let notes: Vec<_> = all.iter().map(|s| s.note.as_deref()).collect();
    // The Nord Buds 4's dynamic bass: the maker's own list, tried by nobody we know of.
    let new = "As far as we know, nobody has tried these changes on this model yet: the bass level and dynamic bass. They come from the maker's own list for this model. A change counts only when the earbuds confirm it.";
    let note = format!("{CONFIRMED_NOTE} {new}");
    assert_eq!(notes, [None, Some(note.as_str()), None]);
}

#[test]
fn the_buds_4_have_every_sound_row_in_order() {
    let all = sections_of(&empty_lists(of(Brand::OnePlus, "Buds 4")));
    let sound = [
        "EQ preset",
        "Custom presets",
        "Bass level",
        "Spatial audio",
        "Dynamic bass",
        "High-res audio",
        "Hearing profile",
    ];
    assert_eq!(drawn(&all)[0], expect(&[("Sound", &sound)])[0]);
}

// `oppo-extra`: the presets stand under a row that names them, with why they are only shown.
#[test]
fn custom_presets_stand_under_their_name_and_reason() {
    let mut s = empty_lists(trail());
    readings(&mut s).custom_eq = list_of(vec![preset("Custom1"), preset("Late night")]);
    let all = sections_of(&s);
    let sound = [
        "EQ preset",
        "Custom presets",
        "Custom1",
        "Late night",
        "Bass level",
        "Spatial audio",
        "Dynamic bass",
        "Hearing profile",
    ];
    assert_eq!(drawn(&all)[0], expect(&[("Sound", &sound)])[0]);
    assert_eq!(
        all[0].rows[1],
        ExtraRow::Heading(CUSTOM_ROW, Some(CUSTOM_NOTE.to_owned()))
    );
}

// `oppo-extra-reading`, `oppo-reading`: what is late has its skeleton in its own place.
#[test]
fn a_read_in_flight_keeps_the_order() {
    let mut s = trail();
    s.link = LinkState::Connected { since: now().at };
    let all = sections_of(&s);
    assert_eq!(drawn(&all)[0], expect(&[("Sound", NORD_SOUND)])[0]);
    assert!(matches!(all[0].rows[1], ExtraRow::Reading(CUSTOM_ROW, _)));
    readings(&mut s).eq_preset = not_read();
    let all = sections_of(&s);
    assert_eq!(drawn(&all)[0], expect(&[("Sound", NORD_SOUND)])[0]);
    assert!(
        all[0]
            .rows
            .iter()
            .all(|r| matches!(r, ExtraRow::Reading(..)))
    );
    assert_eq!(all[1].note.as_deref(), Some(READING_NOTE));
}

// `oppo-byname-none`: one "Settings" group, with no heading for what is left over.
#[test]
fn a_page_without_values_has_all_its_rows_in_settings() {
    let mut s = trail();
    let o: &mut OppoReadings = readings(&mut s);
    o.noise_control = Reading::Error(ReadError::NoReply);
    o.eq_preset = Reading::Error(ReadError::NoReply);
    o.in_ear_detection = Reading::Error(ReadError::NoReply);
    o.dual_connection = Reading::Error(ReadError::NoReply);
    o.spatial_audio = Reading::Error(ReadError::NoReply);
    o.dynamic_bass = Reading::Error(ReadError::NoReply);
    o.bass_level = Reading::Error(ReadError::NoReply);
    let rows = [
        "Noise control",
        "EQ preset",
        "Custom presets",
        "Bass level",
        "Spatial audio",
        "In-ear detection",
        "Dual connection",
        "Dynamic bass",
        "Hearing profile",
    ];
    assert_eq!(
        drawn(&sections_of(&s)),
        expect(&[("Settings", &rows), DEVICES])
    );
}

// `oppo-t01`, `oppo-w3`: game mode alone joins Sound; `oppo-t110`: with no Sound it stays.
#[test]
fn game_mode_alone_has_no_heading_beside_sound() {
    let one = |id: u32| {
        let model = model_by_product_id(id).expect("in the table");
        let mut s = trail();
        s.brand = Some(model.brand);
        s.model = Some(model.name);
        let o = readings(&mut s);
        o.product_id = Some(id);
        o.game_mode = live(false);
        drawn(&sections_of(&s))
    };
    let t01 = table_id("Buds T01");
    let t110 = table_id("Buds T110");
    assert_eq!(one(t01), expect(&[("Sound", &["EQ preset", "Game mode"])]));
    assert_eq!(one(t110), expect(&[("Controls", &["Game mode"])]));
}

fn table_id(name: &str) -> u32 {
    let model = dc_api::oppo::model_by_label(Brand::Realme, name).expect("in the table");
    model.product_id
}

// The hearing profile alone is from an earlier link: said at its row, once.
#[test]
fn an_old_hearing_profile_says_so_at_its_row() {
    let old = Reading::Value {
        value: WriteState::Confirmed(true),
        freshness: Freshness::Stale {
            since: Timestamp::from_millis(0),
        },
    };
    let mut s = empty_lists(trail());
    readings(&mut s).hearing_profile = old.clone();
    let last = |s: &DeviceSnapshot| sections_of(s)[0].rows.last().cloned();
    assert_eq!(last(&s), Some(ExtraRow::Note(EARLIER_NOTE.to_owned())));
    readings(&mut s).in_ear_detection = old;
    let all = sections_of(&s);
    assert_eq!(all[1].note.as_deref(), Some(EARLIER_NOTE));
    assert_eq!(
        all[0].rows.last().and_then(ExtraRow::title),
        Some(HEARING_ROW)
    );
}
