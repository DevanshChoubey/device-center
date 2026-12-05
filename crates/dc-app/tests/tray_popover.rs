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

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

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
