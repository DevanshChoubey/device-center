//! The tray popover (design/mock/index.html `trayHtml`, `fTrayBtns`; New features approved by the
//! owner 2026-12-05). Built and tested, not shown in the app yet (coordinator ruling B,
//! 2026-12-05; gap G111): these tests draw it on a bare harness.

#![allow(
    clippy::unwrap_used,
    reason = "test support: a missing node must stop the test"
)]

mod rig;

use dc_api::DeviceSnapshot;
use dc_app::link_requests::LinkRequest;
use dc_app::screens::tray::{PopClick, popover};
use dc_app::theme::tokens::{Material, ThemeMode, palette};
use dc_app::view::time::Now;
use dc_core::{DeviceClass, DeviceId, LinkState};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rig::Rig;

/// Gym Buds, never connected on this run (the mock's off row, `trayHtml`).
fn gym_buds() -> DeviceSnapshot {
    let mut d = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([4; 16]),
        Some("Gym Buds".to_owned()),
        Some("Galaxy Buds FE"),
        Some(DeviceClass::Earbuds),
    );
    d.link = LinkState::NotConnected { last_seen: None };
    d
}

fn now_of(rig: &Rig) -> Now {
    let (at, tz) = rig.core().now();
    Now { at, tz }
}

/// Draws the popover of `devices` once per frame and keeps the last click.
fn harness(
    devices: Vec<DeviceSnapshot>,
    now: Now,
    request: Option<LinkRequest>,
) -> Harness<'static, Option<PopClick>> {
    let pal = palette(ThemeMode::Dark, Material::Solid);
    let mut svgs = dc_app::paint::svg::Svgs::default();
    let mut h = Harness::builder()
        .with_size(egui::vec2(360.0, 520.0))
        .build_ui_state(
            move |ui, click: &mut Option<PopClick>| {
                let pop = dc_app::view::tray::popover(&devices, &now, |_| request);
                if let Some(got) = popover(ui, &pop, true, &mut svgs, &pal) {
                    *click = Some(got);
                }
            },
            None,
        );
    dc_app::theme::fonts::install(&h.ctx);
    h.run();
    h
}

// derived-doc: design/mock/index.html `fTrayBtns` (the disconnect button's name and title) and
// `trayHtml` (the foot's three buttons, Quit named "Quit Device Center").
#[test]
fn the_buttons_report_what_they_ask_for() {
    let rig = Rig::state("home.dark");
    let id = rig.core().devices()[0].id;
    let mut devices = rig.core().devices().to_vec();
    devices.push(gym_buds());
    let mut h = harness(devices, now_of(&rig), None);
    assert!(h.query_by_label("Connected").is_some());
    h.get_by_label("Disconnect Studio Cans").click();
    h.run();
    assert_eq!(*h.state(), Some(PopClick::Disconnect(id)));
    h.get_by_label("Connect Gym Buds to this computer").click();
    h.run();
    assert_eq!(
        *h.state(),
        Some(PopClick::Card(
            gym_buds().id,
            dc_app::view::home::CardAction::Connect
        ))
    );
    for (label, want) in [
        ("Open Device Center", PopClick::Open),
        ("Settings\u{2026}", PopClick::Settings),
        ("Quit Device Center", PopClick::Quit),
    ] {
        h.get_by_label(label).click();
        h.run();
        assert_eq!(*h.state(), Some(want), "{label}");
    }
    assert!(h.query_by_label("Gym Buds \u{b7} not connected").is_some());
}

// Rule A5 (no silent retries): while a disconnect waits the button sends nothing again.
#[test]
fn a_waiting_disconnect_is_not_sent_twice() {
    let rig = Rig::state("home.dark");
    let mut h = harness(
        rig.core().devices().to_vec(),
        now_of(&rig),
        Some(LinkRequest::Disconnecting),
    );
    h.get_by_label("Disconnect Studio Cans").click();
    h.run();
    assert_eq!(*h.state(), None);
}

// derived-doc: design/mock/index.html `trayHtml`: with no devices, "No devices yet" and Add device.
#[test]
fn no_devices_offers_add_device() {
    let rig = Rig::state("home.dark");
    let mut h = harness(Vec::new(), now_of(&rig), None);
    assert!(h.query_by_label("No devices yet").is_some());
    h.get_by_label("Add device").click();
    h.run();
    assert_eq!(*h.state(), Some(PopClick::AddDevice));
}

/// The popover of the state `id` of the Batteries mock, with that state's own devices.
fn with_others(id: &str) -> dc_app::view::tray::Popover {
    let state = rig::batteries::state(id);
    dc_app::view::tray::popover(&state.own, &rig::batteries::now(), |_| None)
        .with_others(state.tray())
}

// derived-doc: design/mock/batteries.js `tray`, state by state (approved 2026-12-22): connected
// devices only, the low ones first, five at most, and a line when the list is not all there.
#[test]
fn the_other_devices_are_listed_low_ones_first() {
    let lines = |id: &str| {
        with_others(id).others.map(|o| {
            let names: Vec<String> = o.rows.iter().map(|r| r.name.clone()).collect();
            (names.join(", "), o.more, o.note.map_or("", |(n, _)| n))
        })
    };
    let some = |names: &str, more, note| Some((names.to_owned(), more, note));
    let four = "Desk Mouse, Desk Keyboard, Sofa Controller, Game Headset";
    assert_eq!(lines("bat"), some(four, 0, ""));
    assert_eq!(lines("bat-low"), some(four, 0, ""));
    assert_eq!(
        lines("bat-many"),
        some(
            "Travel Mouse, Desk Mouse, Desk Keyboard, Sofa Controller, Game Headset",
            2,
            ""
        )
    );
    assert_eq!(lines("bat-stale"), some("Desk Mouse", 0, ""));
    assert_eq!(
        lines("bat-reading"),
        some("", 0, "Looking for other devices\u{2026}")
    );
    assert_eq!(
        lines("bat-missing"),
        some("", 0, "Other batteries cannot be read")
    );
    assert_eq!(
        lines("bat-silent"),
        some("", 0, "Other batteries are not current")
    );
    assert_eq!(
        lines("bat-partly"),
        some("Desk Mouse, Desk Keyboard", 0, "")
    );
    assert_eq!(lines("bat-none"), None);
    assert_eq!(lines("bat-os"), None);
}

#[test]
fn the_other_devices_lead_to_the_batteries_page() {
    let pal = palette(ThemeMode::Dark, Material::Solid);
    let mut svgs = dc_app::paint::svg::Svgs::default();
    let pop = with_others("bat-many");
    let mut h = Harness::builder()
        .with_size(egui::vec2(360.0, 620.0))
        .build_ui_state(
            move |ui, click: &mut Option<PopClick>| {
                *click = popover(ui, &pop, true, &mut svgs, &pal).or(*click);
            },
            None,
        );
    dc_app::theme::fonts::install(&h.ctx);
    h.run();
    for label in ["All batteries", "2 more"] {
        *h.state_mut() = None;
        h.get_by_label(label).click();
        h.run();
        assert_eq!(*h.state(), Some(PopClick::Batteries), "{label}");
    }
    // The headset on a dongle has a page of its own; a mouse has none, so a click on it does nothing.
    let id = rig::batteries::state("bat-many").others;
    let id = id
        .iter()
        .find(|p| p.name.as_deref() == Some("Game Headset"));
    for (label, asks) in [
        ("Game Headset", id.map(|p| PopClick::Page(p.id))),
        ("Desk Mouse", None),
    ] {
        *h.state_mut() = None;
        h.get_by_label(label).click();
        h.run();
        assert_eq!(*h.state(), asks, "{label}");
    }
    assert!(h.query_by_label("Battery 12%").is_some());
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    /// A state of the Batteries mock that changes the popover.
    fn others(id: &str) {
        let pop = with_others(id);
        let name = id.replace("bat", "tray_popover_others").replace('-', "_");
        rig::snapshot_screen(&name, 520.0, |ui, svgs, pal| {
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                popover(ui, &pop, true, svgs, pal);
            });
        });
    }

    #[test]
    fn tray_popover_others() {
        others("bat");
    }

    #[test]
    fn tray_popover_others_low() {
        others("bat-low");
    }

    #[test]
    fn tray_popover_others_many() {
        others("bat-many");
    }

    #[test]
    fn tray_popover_others_reading() {
        others("bat-reading");
    }

    #[test]
    fn tray_popover_others_missing() {
        others("bat-missing");
    }

    #[test]
    fn tray_popover_others_silent() {
        others("bat-silent");
    }

    fn shot(name: &str, devices: Vec<DeviceSnapshot>, now: Now) {
        rig::snapshot_screen(name, 420.0, move |ui, svgs, pal| {
            let pop = dc_app::view::tray::popover(&devices, &now, |_| None);
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                popover(ui, &pop, true, svgs, pal);
            });
        });
    }

    // The mock's tray scene: a live device with its modes, and one not connected.
    #[test]
    fn tray_popover() {
        let rig = Rig::state("home.dark");
        let mut devices = rig.core().devices().to_vec();
        devices.push(gym_buds());
        shot("tray_popover", devices, now_of(&rig));
    }

    // A lost link: the values kept with their time, no modes, and Connect.
    #[test]
    fn tray_popover_stale() {
        let rig = Rig::state("home.dark.stale");
        shot(
            "tray_popover_stale",
            rig.core().devices().to_vec(),
            now_of(&rig),
        );
    }

    #[test]
    fn tray_popover_empty() {
        let rig = Rig::state("home.dark");
        shot("tray_popover_empty", Vec::new(), now_of(&rig));
    }
}
