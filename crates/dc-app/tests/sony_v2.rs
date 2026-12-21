//! A Sony protocol v2 device (a WH-1000XM5) through the app's pages: its settings on the device
//! page (G141, `view::brands::sonyv2`; design/mock/brands/sonyv2.js), with Touch Controls (G124),
//! Connection and About under More. Touch Controls itself is `tests/sony_touch.rs`.
//!
//! The session is `fixtures/sony_v2_xm5_init_derived.txt`, a copy of
//! `crates/dc-api/tests/fixtures/xm5_init_derived.txt` (derived-upstream, sonySocketV2.js,
//! c7d169b; its values are synthetic, not observed). Every expected value is that fixture's (its
//! header names them), every text the mock's; none is output of the app.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::{Route, SubPage};
use dc_core::Reading;
use rig::{Rig, Screen, ThemeMode};

/// What a page says in place of settings the app does not draw.
const NOTICE: &str = "Settings for this model aren't in the app yet; use the `dcx` CLI";

fn xm5() -> Rig {
    let mut rig = Rig::new(
        "sony_v2_xm5_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig
}

// Scene `sonyv2`: every setting shows what the headphones confirmed (rule A5), in place of the
// notice (G141, which closes G66).
#[test]
fn a_v2_device_page_shows_its_settings() {
    let mut rig = xm5();
    rig.show(Screen::Device);
    assert!(rig.has("Studio Cans"), "the device is listed");
    assert!(!rig.has(NOTICE), "no notice beside the settings");
    // derived-upstream: the fixture's 67 17 (Ambient, voice on, level 12), as
    // dc-api tests/v2.rs `assert_xm5_rest`.
    assert!(rig.has("Listening mode"));
    assert!(rig.has("Ambient level"));
    assert!(rig.switch_on("Focus on voice"));
    // derived-upstream: 57 00 10 06 (Bright, Clear Bass 0, bands 2 3 0 -1 1).
    assert_eq!(rig.selected("Preset: Bright"), Some(true));
    assert_eq!(rig.selected("Preset: Off"), Some(false));
    let sliders: Vec<f64> = rig
        .sliders()
        .into_iter()
        .map(|(_, _, value)| value)
        .collect();
    assert_eq!(sliders, [12.0, 2.0, 3.0, 0.0, -1.0, 1.0, 0.0]);
    // derived-upstream: e7 01 01, f7 01 00, 27 05 10, f7 0c 01, fb 0c 01 02.
    assert!(rig.switch_on("DSEE"));
    assert!(rig.switch_on("Pause when you take them off"));
    assert!(rig.switch_on("Auto power off"));
    assert!(!rig.switch_on("Speak-to-Chat"));
    assert_eq!(rig.selected("Sensitivity: High"), Some(true));
    assert_eq!(rig.selected("Duration: Long"), Some(true));
    // A setting the wire guard turns off keeps its row, with dc-api's reason and no value.
    let Reading::Unsupported { reason } = &rig.device().voice_notifications else {
        panic!("voice notifications have a value");
    };
    assert_eq!(
        rig.subs_of("Voice notifications"),
        [dc_app::view::kit::sentence(reason)]
    );
}

// More: Touch Controls (the WH-1000XM5 has the noise control cycle, G124), Connection and About.
#[test]
fn a_v2_device_page_has_touch_controls_connection_and_about_by_model() {
    let mut rig = xm5();
    rig.show(Screen::Device);
    assert_eq!(rig.count("More"), 1, "one More group");
    for row in ["Touch Controls", "Connection", "About"] {
        assert_eq!(rig.count(row), 1, "{row}");
    }
    // A v2 model with neither touch setting has no Touch Controls row (the Sony ULT;
    // derived-upstream: deviceConfigs/Sony-ULT.js, c7d169b, has neither flag).
    let mut ult = rig.device().clone();
    ult.model = Some("Sony ULT");
    let painted = rig::painted_screen(ThemeMode::Dark, |ui, svgs, pal| {
        dc_app::screens::headphones::show(ui, rig.core(), &ult, svgs, pal);
    });
    assert!(!painted.has(NOTICE));
    assert!(painted.has("Listening mode"));
    assert!(painted.has("More"));
    assert!(painted.has("Connection"));
    assert!(painted.has("About"));
    assert!(!painted.has("Touch Controls"));
    assert!(!painted.has("Equalizer"), "the model has none");
}

// our rule A1: what the session read is shown: the battery the init exchange delivered.
#[test]
fn a_v2_device_page_still_shows_what_the_session_read() {
    let mut rig = xm5();
    rig.show(Screen::Device);
    assert!(rig.has("80%"), "the battery the session read");
}

// The WH-1000XM4's sub pages are not this device's: its settings are on its page.
#[test]
fn a_v1_settings_page_of_a_v2_device_goes_to_the_device_page() {
    for page in [SubPage::Sound, SubPage::Controls, SubPage::Battery] {
        let mut rig = xm5();
        rig.show(Screen::Sub(page));
        assert_eq!(rig.route(), Route::Device(rig.device().id), "{page:?}");
    }
}

// Scenes `codec` and `devices`: the Connection page draws its groups on a v2 device too.
#[test]
fn a_v2_connection_page_draws_its_groups() {
    let mut rig = xm5();
    rig.show(Screen::Sub(SubPage::Connection));
    assert!(!rig.has(NOTICE));
    assert!(rig.has(dc_app::view::connection::devices::GROUP));
    assert!(rig.has(dc_app::view::connection::devices::ADDRESS));
}

// The About row opens the About page, which draws the model and the firmware
// the session read, and no control.
#[test]
fn a_v2_about_page_with_touch_controls_shows_what_was_read() {
    let mut rig = xm5();
    rig.show(Screen::Sub(SubPage::About));
    assert!(!rig.has(NOTICE));
    assert!(rig.has("Firmware"));
    assert!(rig.has("1.2.3"), "the firmware the init exchange delivered");
    assert!(rig.drawn_switches().is_empty(), "no switch");
    assert_eq!(rig.sliders().len(), 0);
}
