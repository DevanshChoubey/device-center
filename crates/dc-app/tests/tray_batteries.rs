//! The batteries popover of the tray (design/mock/tray-batteries.js, approved 2026-12-24 by the
//! coordinator, under the owner's delegation), drawn on a bare harness: on Windows and macOS it has a
//! window of its own beside the tray icon (`dc_app::tray_window`).

#![allow(
    clippy::unwrap_used,
    reason = "test support: a missing node must stop the test"
)]
#![allow(clippy::float_arithmetic, reason = "points of a drawing")]

mod rig;

use dc_api::DeviceSnapshot;
use dc_api::peripherals::{Charge, Kind, Level, Peripheral};
use dc_app::screens::tray_batteries::{Pick, popover, size};
use dc_app::theme::tokens::{Material, ThemeMode, palette};
use dc_app::view::tray_batteries::TrayList;
use dc_core::{Battery, Freshness, Part, PartReading, Percent, Reading};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rig::batteries::{at, buds, cans, charging, keys, mouse, now, other, pct};

fn list(own: &[DeviceSnapshot], others: &[Peripheral]) -> TrayList {
    TrayList::new(own, others, &now())
}

/// The mock's buds with the case it draws, 88%.
fn buds_with_case() -> DeviceSnapshot {
    let mut buds = buds();
    set(&mut buds, Part::Case, 88);
    buds
}

fn set(device: &mut DeviceSnapshot, part: Part, percent: u8) {
    let value = Battery {
        percent: Percent::new(percent).unwrap(),
        charging: Some(false),
    };
    let freshness = Freshness::Live {
        received_at: at("14:32"),
    };
    device.battery.retain(|r| r.part != part);
    device.battery.push(PartReading {
        part,
        reading: Reading::Value { value, freshness },
    });
}

/// `LISTS.eight` of the mock.
fn eight() -> TrayList {
    let word = Some(Charge::Level(Level::Normal));
    let others = [
        mouse(pct(62)),
        keys(word),
        other(20, "Den Keyboard", Kind::Keyboard, pct(84)),
        other(21, "Drawing Pen", Kind::Stylus, None),
        charging(other(22, "Sofa Controller", Kind::GameController, pct(35))),
        other(23, "Travel Mouse", Kind::Mouse, pct(12)),
    ];
    list(&[cans(), buds_with_case()], &others)
}

/// `low`, `charging`, `old` and `unknown` of the mock, a row or two of each, with the long names.
fn states() -> TrayList {
    let mut low = buds_with_case();
    set(&mut low, Part::Right, 9);
    let mut charge = buds_with_case();
    charge.id = dc_core::DeviceId::from_bytes([40; 16]);
    charge.name = Some("Priya's Commute Buds for the Early Train".to_owned());
    for reading in &mut charge.battery {
        if let Reading::Value { value, .. } = &mut reading.reading {
            value.charging = Some(reading.part != Part::Case);
        }
    }
    let mut old = buds_with_case();
    old.id = dc_core::DeviceId::from_bytes([41; 16]);
    old.name = Some("Old Buds".to_owned());
    old.make_stale(at("14:05"));
    let mut gone = mouse(pct(9)).out_of_reach(at("14:05"));
    gone.name = Some("Studio Mouse of the Editing Room, Second Floor".to_owned());
    let own = vec![low, charge, old];
    list(
        &own,
        &[
            gone,
            keys(Some(Charge::Level(Level::Low))),
            other(21, "Drawing Pen", Kind::Stylus, None),
        ],
    )
}

fn harness(list: TrayList) -> Harness<'static, Option<Pick>> {
    let pal = palette(ThemeMode::Dark, Material::Solid);
    let mut svgs = dc_app::paint::svg::Svgs::default();
    let mut h = Harness::builder()
        .with_size(egui::vec2(360.0, 620.0))
        .build_ui_state(
            move |ui, pick: &mut Option<Pick>| {
                // Its window has the size it says it has: nothing is cut and nothing is left over.
                let top = ui.cursor().top();
                *pick = popover(ui, &list, &mut svgs, &pal).or(*pick);
                assert_eq!(ui.min_rect().bottom() - top, size(&list).y);
            },
            None,
        );
    dc_app::theme::fonts::install(&h.ctx);
    h.run();
    h
}

// "A click on a device opens its page": every row can be clicked, and says its whole line to
// assistive tools.
#[test]
fn every_row_and_the_foot_say_what_they_ask_for() {
    let mut h = harness(eight());
    let mut asks = |label: &str| {
        *h.state_mut() = None;
        h.get_by_label(label).click();
        h.run();
        *h.state()
    };
    let buds = "Commute Buds: L 64% \u{b7} R 61% \u{b7} Case 88%";
    assert_eq!(asks(buds), Some(Pick::Device(self::buds().id)));
    let mouse_row = asks("Desk Mouse: 62%");
    assert_eq!(mouse_row, Some(Pick::Device(mouse(None).id)));
    assert_eq!(asks("Open Device Center"), Some(Pick::Open));
    assert_eq!(asks("Settings\u{2026}"), Some(Pick::Settings));
    assert_eq!(asks("Quit Device Center"), Some(Pick::Quit));
    assert!(h.query_by_label("8 connected \u{b7} 1 low").is_some());
}

#[test]
fn the_ninth_leads_to_the_batteries_page_and_none_says_so() {
    let more: Vec<Peripheral> = (30..39)
        .map(|n| other(n, &format!("Mouse {n}"), Kind::Mouse, pct(50)))
        .collect();
    let mut h = harness(list(&[], &more));
    h.get_by_label("1 more").click();
    h.run();
    assert_eq!(*h.state(), Some(Pick::Batteries));
    let h = harness(TrayList::default());
    assert!(h.query_by_label("No batteries to show").is_some());
}

// An unknown level is a dash with its reason, an old one says from when it is, and a charging one is
// not low (rules A1, A2).
#[test]
fn each_state_says_itself() {
    let states = states();
    let subs: Vec<&str> = states.shown().iter().map(|r| r.sub.as_str()).collect();
    assert_eq!(
        subs,
        [
            "Low",
            "From 14:05",
            "Charging",
            "Keyboard \u{b7} low",
            "Stylus \u{b7} not reported",
            "Mouse \u{b7} from 14:05"
        ]
    );
    let pen = &states.shown()[4];
    assert_eq!(pen.charges[0].text, "\u{2014}");
    assert!(pen.ring.dashed && pen.ring.percent.is_none());
    // The mouse nobody can read now is not counted as connected.
    assert_eq!(states.head(), "5 connected \u{b7} 2 low");
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    fn shot(name: &str, list: &TrayList) {
        rig::snapshot_screen(name, size(list).y + 32.0, |ui, svgs, pal| {
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                popover(ui, list, svgs, pal);
            });
        });
    }

    #[test]
    fn tray_batteries() {
        shot("tray_batteries", &eight());
    }

    #[test]
    fn tray_batteries_states() {
        shot("tray_batteries_states", &states());
    }

    #[test]
    fn tray_batteries_none() {
        shot("tray_batteries_none", &TrayList::default());
    }
}
