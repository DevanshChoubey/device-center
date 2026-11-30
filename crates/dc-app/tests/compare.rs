//! The app side of the mock comparison pairs (`design/compare/<state-id>.app.png`, Task 22).
//!
//! Each pair is judged point to point in `docs/m2-mock-checklist.md`. The mock side
//! (`<state-id>.mock.png`) is captured from `design/mock/index.html` in a browser; this test keeps
//! the app side from drifting once the owner has read the pair. Regenerate with
//! `UPDATE_SNAPSHOTS=1 cargo nextest run -p dc-app --features snapshots --test compare`.

#![cfg(feature = "snapshots")]

mod rig;

use rig::{Rig, all_state_ids};
use std::path::Path;

#[test]
fn the_app_side_of_every_pair_is_current() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../design/compare");
    let mut results = egui_kittest::SnapshotResults::new();
    let mut built = 0;
    for id in &all_state_ids() {
        let mut rig = Rig::state(id);
        rig.snapshot_in(&dir, &format!("{id}.app"));
        results.extend(rig.take_snapshot_results());
        built += 1;
    }
    // Every state id has an app side. `about.*.earlier` has no mock side (G40(h)).
    assert_eq!(built, 52);
}
