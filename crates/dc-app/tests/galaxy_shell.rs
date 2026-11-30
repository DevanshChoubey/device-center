//! The shell's Galaxy scaffolding (Galaxy Task 3): routes, the sub-page stubs, the Add device
//! button and the redirect of a mismatched route. No screen logic is tested here; Tasks 4, 12 and
//! 16 own the pages.
//!
//! The session is `fixtures/galaxy_buds_pro_init_derived.txt`, a copy of
//! `crates/dc-api/tests/fixtures/buds_pro_init_derived.txt` (derived-upstream, galaxyBudsSocket.js,
//! c7d169b). Expected texts are the owner's interim notice (task brief, 2026-11-30) and the
//! approved mock at commit ad7aa27 (design/mock/index.html), never what a run printed.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::{Route, SubPage};
use dc_app::view::device::display_name;
use rig::{Rig, Screen, ThemeMode};

const NOTICE: &str = "Settings for this model aren't in the app yet; use the `dcx` CLI";

/// The Galaxy rig, as `tests/galaxy.rs:34` builds it.
fn galaxy() -> Rig {
    let mut rig = Rig::new(
        "galaxy_buds_pro_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig
}

#[test]
fn shell_routes_galaxy_pages() {
    let mut rig = galaxy();
    assert_eq!(rig.route(), Route::Home);
    // The sidebar row's label starts with the name and goes on with the charge and mode.
    rig.click_containing(&format!("{}, ", display_name(rig.device())));
    assert_eq!(rig.route(), Route::Device(rig.device().id));
    // `is_galaxy` is true since Task 4: the device page draws, not the interim notice.
    assert!(rig.has("Listening mode"), "the Galaxy device page");
    assert_eq!(rig.count(NOTICE), 0, "no interim notice");
    rig.show(Screen::Sub(SubPage::GalaxySound));
    assert_eq!(
        rig.route(),
        Route::Sub(rig.device().id, SubPage::GalaxySound)
    );
    // derived-doc: design/mock/index.html:1061, commit ad7aa27 (the Sound row's title).
    assert!(rig.has("Page title: Sound"), "the title capsule");
    // Superseded by Galaxy Task 7: the Sound page draws its settings (mock :1082), not the
    // interim notice.
    assert_eq!(rig.count(NOTICE), 0, "the Sound page has no notice");
    assert!(rig.has("Treble boost"), "the preset row of mock :1082");
}

#[test]
fn every_galaxy_sub_page_has_its_title_capsule_and_the_notice() {
    // derived-doc: design/mock/index.html:1060-1063, commit ad7aa27 (the More rows' titles).
    // The Noise Control, Ambient Sound and Controls & Gestures pages draw their settings (the
    // last bool), so they have no notice: design/mock/index.html:1078-1090, commit ad7aa27,
    // replaces it.
    for (page, title, interim) in [
        (SubPage::GalaxyNoise, "Noise Control", false),
        (SubPage::GalaxySound, "Sound", false),
        (SubPage::GalaxyAmbient, "Ambient Sound", false),
        (SubPage::GalaxyControls, "Controls & Gestures", false),
    ] {
        let mut rig = galaxy();
        rig.show(Screen::Sub(page));
        assert!(rig.has(&format!("Page title: {title}")), "{page:?}");
        assert_eq!(rig.has(NOTICE), interim, "{page:?}");
        if page == SubPage::GalaxySound {
            // Superseded by Galaxy Task 7: mock :1082 draws the presets, not the notice.
            assert!(rig.has("Treble boost"), "{page:?}");
        }
    }
}

#[test]
fn add_device_button_opens_add_page() {
    // derived-doc: design/mock/index.html:138, :438, commit ad7aa27 (`.add-btn.active`, the
    // button goes to the add view), :1154 (the head).
    let mut rig = galaxy();
    let button = egui::accesskit::Role::Button;
    assert_eq!(rig.selected_with_role(button, "Add device"), Some(false));
    rig.add_click("Add device");
    assert_eq!(rig.route(), Route::AddDevice);
    assert_eq!(rig.selected_with_role(button, "Add device"), Some(true));
    assert!(rig.has("Add a device"));
    assert!(rig.has("Put the device in pairing mode. Only devices you choose are paired."));
}

#[test]
fn galaxy_sub_page_on_a_sony_device_redirects() {
    // The other direction (a Sony page on a Galaxy device) is in `galaxy_device.rs`.
    let mut rig = Rig::new(
        "xm4_mock_base_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    let id = rig.device().id;
    rig.go(Route::Sub(id, SubPage::GalaxySound));
    assert_eq!(rig.route(), Route::Device(id));
    assert!(rig.has("Listening mode"), "the XM4 device page");
}

#[test]
fn debug_of_a_typed_code_is_redacted() {
    // Our rule D7 and the Galaxy global constraint: `Debug` never prints a passkey or code, and
    // `Intent` derives `Debug` around `AddIntent`.
    let typed = dc_app::add::AddIntent::Code("482915".to_owned());
    assert!(!format!("{typed:?}").contains("482915"), "{typed:?}");
    let intent = dc_app::screens::Intent::Add(typed);
    assert!(!format!("{intent:?}").contains("482915"), "{intent:?}");
}
