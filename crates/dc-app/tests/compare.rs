//! The app side of the mock comparison pairs (`design/compare/<state-id>.app.png`, Task 22).
//!
//! Each pair is judged point to point in `docs/m2-mock-checklist.md`. The mock side
//! (`<state-id>.mock.png`) is captured from `design/mock/index.html` in a browser; this test keeps
//! the app side from drifting once the owner has read the pair. Regenerate with
//! `UPDATE_SNAPSHOTS=1 cargo nextest run -p dc-app --features snapshots --test compare`.

#![cfg(feature = "snapshots")]

mod rig;

use rig::{Rig, ThemeMode, all_state_ids};
use std::path::Path;

#[test]
fn the_app_side_of_every_pair_is_current() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../design/compare");
    let mut results = egui_kittest::SnapshotResults::new();
    let mut built = 0;
    for id in &all_state_ids() {
        let mut rig = Rig::state(id);
        // Settings draws the tray, login and alerts rows as a Linux desktop with all three
        // reports them (the mock's default `fGeneral`), not the rows of a system with none.
        if id.starts_with("settings") {
            drop(rig.mock_desktop());
        }
        rig.snapshot_in(&dir, &format!("{id}.app"));
        results.extend(rig.take_snapshot_results());
        built += 1;
    }
    // Every state id has an app side. `about.*.earlier` has no mock side (G40(h)).
    assert_eq!(built, 52);
}

// UX review P0-3, P0-6 (design/mock/index.html:826 `btBtn`, :884, :887; `.first-run` :469-476):
// the new UI of PR #124, drawn with a Bluetooth settings panel so the button is on the page.
// The mock side of each pair is captured from the mock in a browser.
#[test]
fn the_bluetooth_and_first_run_states_are_current() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../design/compare");
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        // First run: no device listed, so Home says how to start (P0-6).
        let mut rig = Rig::with_radio(rig::add::empty_script(), mode);
        rig.snapshot_in(&dir, &format!("home.{theme}.first-run.app"));
        results.extend(rig.take_snapshot_results());
        // A link lost: the card on Home and the banner on the page offer Connect (`cBtn`).
        let mut rig = Rig::state(&format!("home.{theme}.stale"));
        rig.with_panel("gnome-control-center");
        rig.snapshot_in(&dir, &format!("home.{theme}.stale.bt.app"));
        results.extend(rig.take_snapshot_results());
        let mut rig = Rig::state(&format!("headphones.{theme}.stale"));
        rig.with_panel("gnome-control-center");
        rig.snapshot_in(&dir, &format!("headphones.{theme}.stale.bt.app"));
        results.extend(rig.take_snapshot_results());
        // The panel did not open: an error banner says so and what to do instead. Connect
        // replaced the hand-off on a lost link; a connect that failed offers it again (`fBanner`,
        // New features, approved 2026-12-05).
        let mut rig = Rig::state_probed(&format!("headphones.{theme}.stale"));
        rig.with_panel("dc-no-such-panel");
        rig.answer_links(dc_api::testing::LinkAnswer::Fail);
        rig.click("Connect");
        rig.advance_ms(500);
        rig.click("Open Bluetooth settings");
        rig.wait_until_shown("Bluetooth settings did not open");
        rig.snapshot_in(&dir, &format!("headphones.{theme}.stale.bt-error.app"));
        results.extend(rig.take_snapshot_results());
    }
}
