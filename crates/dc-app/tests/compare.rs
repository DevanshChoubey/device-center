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

/// The screens whose pages are Task 18's (Sound, Controls, Battery, About). Their pairs are
/// added with that task.
const TASK_18_SCREENS: [&str; 4] = ["sound", "controls", "battery", "about"];

fn is_task_18(id: &str) -> bool {
    id.split('.')
        .next()
        .is_some_and(|screen| TASK_18_SCREENS.contains(&screen))
}

#[test]
fn the_app_side_of_every_pair_is_current() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../design/compare");
    let mut results = egui_kittest::SnapshotResults::new();
    let mut built = 0;
    for id in all_state_ids().iter().filter(|id| !is_task_18(id)) {
        let mut rig = Rig::state(id);
        rig.snapshot_in(&dir, &format!("{id}.app"));
        results.extend(rig.take_snapshot_results());
        built += 1;
    }
    // 52 states, less the 12 of Task 18 (sound, controls, battery, about x 2 themes, the two
    // `sound.*.stale` and the two `about.*.earlier`).
    assert_eq!(built, 40);
}
