//! Pixel Buds through the app's pages. The device page has the settings (gap G134, mock:
//! design/mock/brands/pixel.js, approved 2026-12-21 by the coordinator, under the owner's
//! delegation); until then it said to use the `dcx` CLI.
//!
//! The session is `fixtures/pixel_buds_init_derived.txt`, a copy of
//! `crates/dc-api/tests/fixtures/pixel_buds_init_derived.txt` (derived-upstream,
//! googleBudsSocket.js and googleBudsProtocol.js, c7d169b; its values are synthetic, not observed,
//! and named in its header). Every expected text is the mock's; every other expectation is our
//! rules A1, A2, A5 and A10, not output of the app.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::{Route, SubPage};
use dc_app::view::labels::ModeStatus;
use rig::{Rig, Screen, ThemeMode};

/// What a CLI-only page says in place of the settings.
const NOTICE: &str = "Settings for this model aren't in the app yet; use the `dcx` CLI";

fn pixel() -> Rig {
    let mut rig = Rig::new(
        "pixel_buds_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig
}

// our rule A1: a card shows what the session read. The fixture's last runtime push (at 1100 ms,
// googleBudsSocket.js:_processPacket runtime info, c7d169b) reports left 71% and right 65% and no
// case, so the case is "not reported", not 0% and not the 40% of the earlier push (rule A2); the
// attention list says so, and nothing is a Sony reason written for another place.
#[test]
fn a_pixel_card_shows_battery_and_link() {
    let mut rig = pixel();
    rig.show(Screen::Home);
    assert!(rig.has("Pocket Buds"), "the device is listed");
    assert!(rig.has("Connected"), "the link");
    for text in ["71%", "65%"] {
        assert!(rig.has(text), "{text}");
    }
    assert!(!rig.has("40%"), "a part no longer reported is not shown");
    assert!(!rig.has("not available on"), "no Sony reason on the card");
    rig.open_notices();
    assert!(rig.has("Pocket Buds case: battery not reported"));
}

// The fixture's header: Volume EQ on, bands +5 +3 0 0 0 (Bass boost, googleBudsConfig.js:62-71),
// last saved -1 0 +4 +2 0 (Vocal boost), press-and-hold modes without Adaptive, and a push to
// transparency at 1000 ms.
#[test]
fn a_pixel_device_page_has_its_settings() {
    let mut rig = pixel();
    rig.show(Screen::Device);
    assert!(rig.has("Pocket Buds"));
    assert!(rig.has("Google Pixel Buds"));
    assert!(!rig.has(NOTICE), "the settings in place of the notice");
    assert_eq!(
        rig.drawn_mode_status(),
        Some(ModeStatus::Line {
            text: "Transparency \u{b7} confirmed by the device".to_owned(),
            failed: false,
        })
    );
    assert_eq!(rig.count("Adaptive"), 0, "these buds have not shown it");
    assert!(rig.has(
        "These buds have not shown Adaptive, neither as their mode nor in their press-and-hold modes."
    ));
    assert!(rig.switch_on("Volume EQ"));
    assert_eq!(rig.selected("EQ preset: Bass boost"), Some(true));
    assert_eq!(rig.selected("EQ preset: Clarity"), Some(false));
    for text in ["Low bass", "Bass", "Mid", "Treble", "Upper treble"] {
        assert!(rig.has(text), "{text}");
    }
    assert_eq!(rig.sliders().len(), 5, "one per band");
    // Coordinator's ruling 2026-12-21 (design/mock/NOTES.md): a screen reader gets the words the
    // row shows, not the number of the step.
    assert_eq!(
        rig.slider_words(),
        ["+5 dB", "+3 dB", "0 dB", "0 dB", "0 dB"],
        "the bands of Bass boost"
    );
    assert!(rig.has("Last saved equalizer"));
    // the fixture has no modalias, so the model is not known: the rest is not read, and said once
    assert_eq!(
        rig.count("Not read: this app could not tell which Pixel Buds model this is, and models differ here."),
        1
    );
    assert_eq!(rig.count("Multipoint"), 0);
    assert!(rig.has("About"));
    // no control of a Sony page is drawn for it
    for text in [
        "Listening mode",
        "DSEE",
        "Speak-to-Chat",
        "Controls & Gestures",
    ] {
        assert!(!rig.has(text), "{text} is on the page");
    }
}

// The settings are all on the device page, so a page of the first mock's Sony settings leads back
// to it; About is the one page under "More".
#[test]
fn a_pixel_sub_page_leads_to_the_device_page() {
    for page in [SubPage::Sound, SubPage::Controls, SubPage::Battery] {
        let mut rig = pixel();
        let id = rig.device().id;
        rig.show(Screen::Sub(page));
        assert_eq!(rig.route(), Route::Device(id), "{page:?}");
    }
    let mut rig = pixel();
    rig.show(Screen::Sub(SubPage::About));
    assert!(!rig.has(NOTICE));
    assert_eq!(rig.drawn_switches(), []);
    assert_eq!(rig.sliders().len(), 0);
    assert!(!rig.has("Equalizer"));
}
