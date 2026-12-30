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
    assert!(!rig.has("Listening mode") && !rig.has("Equalizer"));
    // Only what the earbuds reported when the link opened has a row.
    let switches: Vec<_> = rig.drawn_switches().into_iter().map(|s| s.title).collect();
    assert_eq!(switches, ["Conversational awareness"]);
    assert!(!rig.has("Press speed") && rig.sliders().is_empty());
    for text in [
        "The earbuds can't confirm these",
        "Off: music won't pause when you take an earbud out.",
    ] {
        assert!(
            rig.painted_texts().iter().any(|(t, _, _)| t.contains(text)),
            "{text}"
        );
    }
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

// What the earbuds never say back: nothing is sent by choosing, and after Send it says so.
#[test]
fn a_setting_that_is_only_sent_says_when_and_that_nobody_knows_more() {
    let mut rig = pro_2("airpods_pro_2_send_derived.txt");
    // High enough for the rows under the page.
    rig.resize(1140.0, 1800.0, 1.0);
    rig.click("Automatic ear detection: Off");
    rig.click("Send Automatic ear detection");
    rig.advance_ms(1000);
    let sent = "Off. The earbuds can't confirm it.";
    assert!(
        rig.painted_texts()
            .iter()
            .any(|(t, _, _)| t.ends_with(sent)),
        "{:?}",
        rig.painted_texts()
    );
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

/// On a Mac (the fixture says so): nothing is opened, and no frame is sent, until it is chosen.
/// Scenes `airpods-mac-off` and `-mac-on`; the safeguard is the owner's (2026-12-30).
#[test]
fn a_mac_opens_nothing_until_the_link_is_chosen() {
    let mut rig = pro_2("airpods_pro_2_mac_derived.txt");
    assert!(rig.has("AirPods on a Mac: new, and not tried by us."));
    assert!(rig.count("Connect") == 1 && !rig.has("Turn off") && !rig.has("Noise control"));
    assert_eq!(rig.written_chunks(), Vec::<Vec<u8>>::new());

    rig.click("Connect");
    rig.advance_ms(2000);
    assert!(rig.has("Turn off") && rig.count("Connect") == 0);
    assert!(rig.has("Noise control") && rig.has("99"));
    assert_ne!(rig.written_chunks(), Vec::<Vec<u8>>::new());

    rig.click("Turn off");
    rig.advance_ms(500);
    assert!(rig.count("Connect") == 1 && !rig.has("Turn off") && !rig.has("Noise control"));
}

#[test]
fn another_system_has_no_banner() {
    let rig = pro_2("airpods_pro_2_init_derived.txt");
    assert!(!rig.has("AirPods on a Mac: new, and not tried by us."));
    assert!(!rig.has("Turn off"));
}
