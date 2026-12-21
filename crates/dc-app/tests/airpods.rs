//! An AirPods Pro 2 through the app's pages: its batteries and its settings page
//! (design/mock/brands/airpods.js, scenes `airpods`…; gap G135).
//! `fixtures/airpods_pro_2_init_derived.txt` is a copy of the dc-api fixture; its battery report
//! is that of a real AirPods Pro 2. The two write fixtures add one noise control change to it.
//! Every expected text is the mock's; the rest is our rules A1 and A5.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::view::labels::ModeStatus;
use rig::{Rig, Screen, ThemeMode};

const NOTICE: &str = "Settings for this model aren't in the app yet; use the `dcx` CLI";

fn pro_2(fixture: &str) -> Rig {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:28:02");
    rig.show(Screen::Device);
    rig
}

fn status(text: &str, failed: bool) -> ModeStatus {
    ModeStatus::Line {
        text: text.to_owned(),
        failed,
    }
}

#[test]
fn the_page_has_the_settings_in_place_of_the_cli_notice() {
    let rig = pro_2("airpods_pro_2_init_derived.txt");
    for text in [
        "AirPods Pro 2nd Gen",
        "99",
        "17",
        "Noise control",
        "Device Center shows Adaptive but cannot turn it on yet. Turn it on with an iPhone, iPad or Mac.",
        "Off works only while Off Listening Mode is on in the earbuds' settings, which Device Center cannot read. Turn noise control off on an iPhone, iPad or Mac.",
        "Every setting shows what the earbuds last confirmed.",
    ] {
        assert!(rig.has(text), "{text}");
    }
    assert!(!rig.has(NOTICE));
    assert_eq!(
        rig.drawn_mode_status(),
        Some(status(
            "Noise cancelling \u{b7} confirmed by the device",
            false
        ))
    );
    // By the whole label: the reasons name Adaptive and "Off Listening Mode".
    assert_eq!(
        (rig.count("Adaptive"), rig.count("Off")),
        (0, 0),
        "no such segment"
    );
    assert_eq!(
        rig.sub_of("Conversational awareness").as_deref(),
        Some("The earbuds report it only when they connect, not when it changes.")
    );
    assert!(!rig.has("Listening mode") && !rig.has("Equalizer"));
    assert!(rig.drawn_switches().is_empty() && rig.sliders().is_empty());
}

// Rule A5: the change shows as waiting until the earbuds report the mode.
#[test]
fn a_mode_is_on_once_the_earbuds_report_it() {
    let mut rig = pro_2("airpods_pro_2_write_derived.txt");
    rig.click("Transparency");
    rig.advance_ms(5);
    let waiting = rig.drawn_mode_status();
    assert!(
        matches!(&waiting, Some(ModeStatus::Line { text, failed: false })
            if text.starts_with("Waiting for ") && text.ends_with(" to confirm Transparency\u{2026}")),
        "{waiting:?}"
    );
    rig.advance_ms(1000);
    assert_eq!(
        rig.drawn_mode_status(),
        Some(status("Transparency \u{b7} confirmed by the device", false))
    );
}

#[test]
fn a_mode_never_reported_is_not_confirmed_and_can_be_tried_again() {
    let mut rig = pro_2("airpods_pro_2_write_never_derived.txt");
    rig.click("Transparency");
    rig.advance_ms(6000);
    let failed = rig.drawn_mode_status();
    assert!(
        matches!(&failed, Some(ModeStatus::Line { text, failed: true })
            if text.ends_with(" did not confirm Transparency. Still on Noise cancelling.")),
        "{failed:?}"
    );
    assert!(rig.has("Try again"));
}

// Rule A1: the session waits 8 s for silent earbuds (3 s for the handshake, 5 s for the reports),
// and until then "did not answer" is not true.
#[test]
fn did_not_answer_shows_only_once_the_session_stops_waiting() {
    let mut rig = Rig::new(
        "airpods_pro_2_silent_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:01");
    rig.show(Screen::Device);
    rig.advance_ms(5500);
    // painted: the line is a row's description, not a label
    let says_so = |rig: &Rig| {
        rig.painted_texts()
            .iter()
            .any(|(text, _, _)| text.contains("did not answer"))
    };
    assert!(!says_so(&rig));
    rig.advance_ms(3000);
    assert!(says_so(&rig));
}
