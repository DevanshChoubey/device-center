//! A Sony protocol v2 device (a WH-1000XM5) through the app's pages. dc-api reads, writes and
//! confirms a v2 device's settings and the `dcx` CLI shows the confirmation, but the approved mock
//! has no v2 screens or listening-mode list, so the app draws what the session read and no
//! control (mock first, screen later). The one exception is Touch Controls (G124, a deliberate
//! partial override of G66): a v2 model with touch controls has that row and About under More,
//! and its page says the other settings are in the `dcx` CLI (`pageWalk`); every other v2 page
//! says to use the `dcx` CLI. Touch Controls itself is `tests/sony_touch.rs`.
//!
//! The session is `fixtures/sony_v2_xm5_init_derived.txt`, a copy of
//! `crates/dc-api/tests/fixtures/xm5_init_derived.txt` (derived-upstream, sonySocketV2.js,
//! c7d169b; its values are synthetic, not observed). The notice is the Galaxy Buds Pro's sentence;
//! every other expectation is those rules, not output of the app.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::SubPage;
use rig::{Rig, Screen, ThemeMode};

/// What a v2 page says in place of the settings.
const NOTICE: &str = "Settings for this model aren't in the app yet; use the `dcx` CLI";
/// The footnote of a v2 device page with Touch Controls (design/mock/index.html `pageWalk`).
const PAGE_NOTE: &str =
    "The other settings of this model have no screen yet. They are in the dcx command.";

/// Every control and group a Sony v1 device page draws.
const SETTINGS_UI: [&str; 9] = [
    "Listening mode",
    "Noise Cancelling",
    "Ambient Sound",
    "Focus on voice",
    "Controls & Gestures",
    "Equalizer",
    "DSEE",
    "Speak-to-Chat",
    "More",
];

fn xm5() -> Rig {
    let mut rig = Rig::new(
        "sony_v2_xm5_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig
}

// our rule A1 and the mock-first rule: the mock has no v2 settings screens but Touch Controls
// (G124), so no other control is drawn: the WH-1000XM5 has a noise control cycle, so its page has
// More with Touch Controls and About, and the footnote says where the other settings are (the
// CLI confirms v2 writes, rule A5).
#[test]
fn a_v2_device_page_shows_touch_controls_or_the_notice_by_model() {
    let mut rig = xm5();
    rig.show(Screen::Device);
    assert!(rig.has("Studio Cans"), "the device is listed");
    assert_eq!(rig.count(PAGE_NOTE), 1, "the footnote, once");
    assert!(!rig.has(NOTICE), "no notice beside the More rows");
    assert_eq!(rig.count("More"), 1, "one More group (G124)");
    assert_eq!(rig.count("Touch Controls"), 1);
    assert_eq!(rig.count("About"), 1);
    for text in SETTINGS_UI.iter().filter(|t| **t != "More") {
        assert!(!rig.has(text), "{text} is on the page");
    }
    assert!(rig.drawn_switches().is_empty(), "no switch");
    assert_eq!(rig.sliders().len(), 0, "no slider");
    // A v2 model with neither touch setting keeps the notice and no More group (the Sony ULT;
    // derived-upstream: deviceConfigs/Sony-ULT.js, c7d169b, has neither flag).
    let mut ult = rig.device().clone();
    ult.model = Some("Sony ULT");
    let painted = rig::painted_screen(ThemeMode::Dark, |ui, svgs, pal| {
        dc_app::screens::headphones::show(ui, rig.core(), &ult, svgs, pal);
    });
    assert!(painted.has(NOTICE), "the notice");
    assert!(!painted.has("More"));
    assert!(!painted.has("Touch Controls"));
    assert!(!painted.has(PAGE_NOTE));
}

// our rule A1: what the session read is shown: the battery the init exchange delivered.
#[test]
fn a_v2_device_page_still_shows_what_the_session_read() {
    let mut rig = xm5();
    rig.show(Screen::Device);
    assert!(rig.has("80%"), "the battery the session read");
}

#[test]
fn a_v2_sub_page_shows_the_notice_and_no_controls() {
    for page in [SubPage::Sound, SubPage::Controls, SubPage::Battery] {
        let mut rig = xm5();
        rig.show(Screen::Sub(page));
        assert!(rig.has(NOTICE), "{page:?}");
        assert!(rig.drawn_switches().is_empty(), "{page:?}");
        assert_eq!(rig.sliders().len(), 0, "{page:?}");
        assert!(!rig.has("Equalizer"), "{page:?}");
    }
}

// G124 (`pageWalk`): the About row opens the About page, which draws the model and the firmware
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
