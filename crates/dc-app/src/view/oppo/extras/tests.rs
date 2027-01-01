//! Every expected text is the mock's (design/mock/index.html `oxCustom`, `oxHear`, `oxDevices`, scenes `oppo-extra…`,
//! approved 2026-12-21 by the coordinator, under the owner's delegation). The presets and devices
//! are synthetic. Which model has or changes what is dc-protocol's table and guard lists.

use dc_api::oppo::{CustomBand, OppoSetting};
use dc_api::{ApiError, Setting};
use dc_core::{Brand, LinkState, Timestamp, WriteState};

use super::super::tests::{live, not_confirmed, not_read, of, oppo, pending, readings, trail};
use super::*;
use crate::view::fixtures::{at, live_at, now};

fn preset(id: u8, name: &str, gains: &[(u16, i8)], selected: bool) -> CustomPreset {
    CustomPreset {
        id,
        name: name.to_owned(),
        selected,
        min: -6,
        max: 6,
        bands: gains
            .iter()
            .map(|(hz, gain)| CustomBand {
                hz: *hz,
                gain: *gain,
            })
            .collect(),
    }
}

fn host(name: &str, state: HostState, playing: bool, this_device: bool) -> Host {
    Host {
        name: name.to_owned(),
        state,
        this_device,
        main_audio: playing,
        playing,
    }
}

fn list_of<T>(value: Vec<T>) -> Reading<Vec<T>> {
    Reading::Value {
        value,
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

/// The mock's Trail Buds with what `oppo-extra` shows.
fn buds() -> DeviceSnapshot {
    let mut s = trail();
    let o = readings(&mut s);
    o.hearing_profile = live(false);
    o.custom_eq = list_of(vec![
        preset(10, "Custom1", &[(62, -2), (250, 0), (1000, 2)], false),
        preset(11, "Late night", &[(62, 4)], true),
    ]);
    o.hosts = list_of(vec![
        host("Desk Laptop", HostState::Connected, true, true),
        host("Pocket Phone", HostState::Connected, false, false),
        host("Old Tablet", HostState::NotConnected, false, false),
    ]);
    s
}

fn groups_of(s: &DeviceSnapshot) -> Vec<Extra> {
    groups(s, &Writes::new(), &now())
}

fn group<'a>(groups: &'a [Extra], title: &str) -> &'a Extra {
    groups
        .iter()
        .find(|g| g.title == title)
        .expect("the group is there")
}

fn item(row: &ExtraRow) -> (&str, Option<&str>, &str) {
    match row {
        ExtraRow::Item { name, line, value } => (name, line.as_deref(), value),
        ExtraRow::Reading(..)
        | ExtraRow::Control(_)
        | ExtraRow::Heading(..)
        | ExtraRow::Note(_) => panic!("an item expected, got {row:?}"),
    }
}

fn hearing_switch(groups: &[Extra]) -> &super::super::SwitchRow {
    match &group(groups, HEARING_ROW).rows[..] {
        [ExtraRow::Control(Control::Switch(s))] => s,
        rows => panic!("a switch expected, got {rows:?}"),
    }
}

#[test]
fn the_groups_show_what_the_earbuds_report() {
    let all = groups_of(&buds());
    let titles: Vec<&str> = all.iter().map(|g| g.title).collect();
    assert_eq!(
        titles,
        ["Custom presets", "Hearing profile", "Connected devices"]
    );
    let custom = group(&all, CUSTOM_ROW);
    assert_eq!(
        custom.rows.iter().map(item).collect::<Vec<_>>(),
        [
            (
                "Custom1",
                Some("62 Hz -2 \u{b7} 250 Hz 0 \u{b7} 1000 Hz +2"),
                "Not in use"
            ),
            ("Late night", Some("62 Hz +4"), "In use"),
        ]
    );
    assert_eq!(
        custom.note.as_deref(),
        Some(
            "Device Center only shows custom presets. The numbers are the earbuds' own steps, not decibels. Change them in the OnePlus app."
        )
    );
    let devices = group(&all, DEVICES_GROUP);
    assert_eq!(
        devices.rows.iter().map(item).collect::<Vec<_>>(),
        [
            ("Desk Laptop", Some("This computer"), "Playing"),
            ("Pocket Phone", None, "Connected"),
            ("Old Tablet", None, "Not connected"),
        ]
    );
    assert_eq!(
        devices.note.as_deref(),
        Some(
            "The list comes from the earbuds. Device Center only reads it. Change it in the OnePlus app."
        )
    );
}

// The Nord Buds 4 is on `guard::HEARING_WRITES`.
#[test]
fn the_hearing_profile_is_changed_and_never_shown_as_applied() {
    let mut s = buds();
    let all = groups_of(&s);
    let row = hearing_switch(&all);
    assert_eq!((row.title, row.sub), (HEARING_ROW, Some(HEARING_SUB)));
    assert!(!row.on && row.enabled);
    let on = OppoSetting::Switch(Feature::HearingProfile, true);
    assert_eq!(row.write(), oppo(on));

    readings(&mut s).hearing_profile = pending(true, false);
    let all = groups_of(&s);
    let row = hearing_switch(&all);
    assert!(!row.on && row.pending, "the confirmed value stays");
    assert_eq!(row.write(), None, "one change at a time");

    readings(&mut s).hearing_profile = not_confirmed(true, false);
    let all = groups_of(&s);
    let row = hearing_switch(&all);
    assert!(!row.on);
    assert_eq!(row.retry, oppo(on));
}

// A model whose hearing profile only the maker's own list opens (`guard::official`): the OnePlus Buds Pro 2. It has
// the switch of the others.
#[test]
fn a_model_of_the_makers_list_has_the_hearing_profile_switch() {
    let mut s = of(Brand::OnePlus, "Buds Pro 2");
    readings(&mut s).hearing_profile = live(true);
    let all = groups_of(&s);
    let row = hearing_switch(&all);
    assert!(row.on && row.enabled);
    let off = OppoSetting::Switch(Feature::HearingProfile, false);
    assert_eq!(row.write(), oppo(off));
}

#[test]
fn an_empty_list_says_so() {
    let mut s = buds();
    let o = readings(&mut s);
    o.custom_eq = list_of(Vec::new());
    o.hosts = list_of(Vec::new());
    let all = groups_of(&s);
    // Where a curve could be changed, the line says where one is made.
    let none = "The earbuds keep none. Save one in the OnePlus app first.";
    assert!(none.starts_with(NO_CUSTOM));
    for (title, row, line) in [
        (CUSTOM_ROW, CUSTOM_ROW, none),
        (DEVICES_GROUP, DEVICES_GROUP, NO_DEVICES),
    ] {
        let g = group(&all, title);
        assert_eq!(item(&g.rows[0]), (row, Some(line), NONE), "{title}");
        assert_eq!((g.rows.len(), &g.note), (1, &None), "{title}");
    }
}

#[test]
fn a_list_not_read_is_a_skeleton_then_a_reason() {
    let mut s = buds();
    let o = readings(&mut s);
    o.custom_eq = not_read();
    s.link = LinkState::Connected { since: now().at };
    let all = groups_of(&s);
    assert!(matches!(
        group(&all, CUSTOM_ROW).rows[..],
        [ExtraRow::Reading(CUSTOM_ROW, _)]
    ));
    s.link = LinkState::Connected {
        since: at("2026-11-25T14:00:00Z"),
    };
    let all = groups_of(&s);
    assert!(matches!(
        &group(&all, CUSTOM_ROW).rows[..],
        [ExtraRow::Control(Control::Dash {
            title: CUSTOM_ROW,
            ..
        })]
    ));
}

#[test]
fn nothing_is_drawn_while_not_connected_or_for_what_the_model_lacks() {
    let mut s = buds();
    s.link = LinkState::NotConnected { last_seen: None };
    assert_eq!(groups_of(&s), []);
    for (brand, label) in [
        (Brand::Realme, "Buds Wireless 3"),
        (Brand::OnePlus, "Buds 4"),
    ] {
        let s = of(brand, label);
        let (model, _) = drawn_model(&s).unwrap();
        let titles: Vec<&str> = groups_of(&s).iter().map(|g| g.title).collect();
        for (title, has) in [
            (HEARING_ROW, model.has(Feature::HearingProfile)),
            (CUSTOM_ROW, model.has_custom_eq()),
            (DEVICES_GROUP, model.has(Feature::DualConnection)),
        ] {
            assert_eq!(titles.contains(&title), has, "{label}: {title}");
        }
    }
}

// Rules D5 and D7: the names are the device's text and personal.
#[test]
fn names_are_printable_and_not_in_debug() {
    let row = host_row(&host("Desk\u{1b}[2J", HostState::Unknown(7), false, false));
    assert_eq!(
        item(&row),
        ("Desk\u{fffd}[2J", None, "Unrecognised state (0x07)")
    );
    assert!(!format!("{row:?}").contains("Desk"));
    let unnamed = preset_row(&preset(12, " ", &[], false));
    assert_eq!(item(&unnamed), ("Preset 12", None, "Not in use"));
}

#[test]
fn a_refused_change_is_said_at_the_switch() {
    let s = buds();
    let mut writes = Writes::new();
    let on = Setting::Oppo(OppoSetting::Switch(Feature::HearingProfile, true));
    writes.refuse(s.id, on, ApiError::NotConnected);
    let all = groups(&s, &writes, &now());
    assert_eq!(
        hearing_switch(&all).line,
        crate::view::galaxy::WriteLine::Refused(
            "The device is not connected; connect it and try again.".to_owned()
        )
    );
}

#[test]
fn values_of_an_earlier_link_are_dated_and_locked() {
    let mut s = buds();
    readings(&mut s).hearing_profile = Reading::Value {
        value: WriteState::Confirmed(true),
        freshness: dc_core::Freshness::Stale {
            since: Timestamp::from_millis(0),
        },
    };
    let all = groups_of(&s);
    assert!(!hearing_switch(&all).enabled);
    assert_eq!(group(&all, HEARING_ROW).note.as_deref(), Some(EARLIER_NOTE));
}
