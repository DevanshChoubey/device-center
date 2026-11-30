//! The Galaxy state ids of the rig. Task 16 owns this file and writes only it.

use super::Plan;

/// The plan of a Galaxy state id, or `None` when the id is not a Galaxy one. Task 3 knows no
/// Galaxy state ids yet.
pub fn plan_of(id: &str) -> Option<Plan> {
    let _ = id;
    None
}
