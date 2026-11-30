//! `Rig::snapshot` must give the same picture of a pending state whatever number of frames ran
//! before it. `egui_kittest` turns the frame clock 0.25 s a frame, the pending spinner turns by
//! that clock (0.8 s a turn), and a loaded machine runs a variable number of extra frames while a
//! state is built (the frame clock at the end of the build was seen at 5.77, 6.02 and 6.27 s in
//! one batch of runs). Before PR #21 froze the phase, that moved the ring and failed
//! `headphones_pending_*` by 16 or 17 pixels on CI (PRs #23 and #24), then passed on rerun.
//!
//! This test adds the extra frames itself, so it does not wait for a loaded machine. It checks the
//! committed `headphones_pending_*` pictures, at the pixel threshold of every other snapshot.

#![cfg(feature = "snapshots")]

mod rig;

use rig::Rig;

/// Extra frames before the snapshot. One frame turns the ring 112.5 degrees, so the angles of
/// 0 to 3 extra frames all differ.
const EXTRA_FRAMES: [usize; 4] = [0, 1, 2, 3];

#[test]
fn the_pending_snapshot_does_not_depend_on_the_frame_count() {
    let mut results = egui_kittest::SnapshotResults::new();
    for theme in ["dark", "light"] {
        for extra in EXTRA_FRAMES {
            let mut rig = Rig::state(&format!("headphones.{theme}.pending"));
            for _ in 0..extra {
                rig.step();
            }
            rig.snapshot(&format!("headphones_pending_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}
