//! The Galaxy Buds Pro on Home. Moved unchanged from `tests/galaxy.rs` by Galaxy Task 3 so the
//! device pages (Task 4) and Home (Task 5) have a test file each.
//!
//! The session is `fixtures/galaxy_buds_pro_init_derived.txt`, a copy of
//! `crates/dc-api/tests/fixtures/buds_pro_init_derived.txt` (derived-upstream, galaxyBudsSocket.js,
//! c7d169b). Every expectation is our rules A1 and A10, not output of the app.

mod rig;

use dc_api::testing::ReplayOptions;
use rig::{Rig, Screen, ThemeMode};

fn galaxy() -> Rig {
    let mut rig = Rig::new(
        "galaxy_buds_pro_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig
}

// our rule A10 and A1: the model's table decides which controls exist, and a reason written for
// another place is not shown as a fact about the device.
#[test]
fn home_lists_the_device_and_says_nothing_of_a_mode() {
    let mut rig = galaxy();
    rig.show(Screen::Home);
    assert!(rig.has("Pocket Buds"), "the device is listed");
    assert!(!rig.has("not available on"), "no Sony reason on the card");
    assert!(!rig.has("Noise Cancelling"));
    assert!(!rig.has("Ambient Sound"));
}
