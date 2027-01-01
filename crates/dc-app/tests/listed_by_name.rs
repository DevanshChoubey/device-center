//! A paired device that is tried by its name, not connected at start: in the sidebar, on Home and
//! with a page of its own, claiming nothing from its name.
//!
//! Provenance: the words are the approved mock's (`design/mock/index.html`: "Not connected · not
//! read yet", and "Model not known yet" of a device the system has not described); the name is one
//! the tables try (`dc-protocol` `NAMED_ON_SERIAL_PORT`); the radio script is ours.

mod rig;

use dc_api::testing::{BtAddr, PairedDevice, RadioScript, SPP_UUID};
use dc_app::route::Route;
use rig::{Rig, ThemeMode};

const NAME: &str = "soundcore R50i VI";

fn away() -> Rig {
    let script = RadioScript {
        adapter: Vec::new(),
        scan: Vec::new(),
        pairs: Vec::new(),
        paired: vec![PairedDevice {
            addr: BtAddr([2, 0, 0, 0, 0, 9]),
            name: Some(NAME.to_owned()),
            modalias: None,
            uuids: vec![SPP_UUID],
            connected: false,
            identity_known: true,
        }],
    };
    let (mut rig, _) = Rig::with_radio_handle(script, ThemeMode::Dark);
    rig.open_add();
    rig.go(Route::Home);
    rig
}

#[test]
fn it_is_in_the_sidebar_and_on_home_as_not_connected() {
    let rig = away();
    assert!(rig.says_exactly(NAME));
    assert!(rig.says("Not connected \u{b7} not read yet"));
    assert!(!rig.says("No devices yet"));
    #[cfg(feature = "snapshots")]
    {
        let mut rig = rig;
        rig.snapshot("listed_by_name_home_dark");
    }
}

#[test]
fn its_page_says_the_model_is_not_known_and_shows_no_battery_or_setting() {
    let mut rig = away();
    let id = rig.core().devices()[0].id;
    rig.go(Route::Device(id));
    assert!(rig.says_exactly("Model not known yet"));
    assert!(!rig.says("%"), "no charge is claimed");
    assert!(!rig.says("Soundcore R50i VI ("), "no model from the name");
    #[cfg(feature = "snapshots")]
    rig.snapshot("listed_by_name_page_dark");
}

#[test]
fn the_batteries_page_lists_it_with_no_charge() {
    let mut rig = away();
    rig.go(Route::Batteries);
    assert!(rig.says(NAME));
    assert!(!rig.says("%"), "no charge is claimed");
}

// mock `pairedGroup`: a paired device that is in the sidebar has "Open".
#[test]
fn the_paired_group_opens_it() {
    let mut rig = away();
    rig.open_add();
    assert!(rig.says_exactly("Model not known yet. It is in the sidebar."));
    rig.add_click(&format!("Open {NAME}"));
    assert!(matches!(rig.core().route(), Route::Device(_)));
}
