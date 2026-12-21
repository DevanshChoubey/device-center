//! A Melomania A100 through the app's pages: its batteries, noise control and mono (gap G139).
//! `fixtures/cambridge_a100_init_derived.txt` is a copy of the dc-api fixture; the battery message
//! in it is a real one (98, 100 and 78). `fixtures/cambridge_a100_noise_derived.txt` adds two noise
//! control changes, the first answered. Every expected text is the mock's
//! (design/mock/brands/cambridge.js); the rest is our rules A1 and A5.

mod rig;

use dc_api::testing::ReplayOptions;
use rig::{Rig, Screen, ThemeMode};

/// The strip's line while nothing was changed on this link.
const NOT_SAID: &str =
    "Noise control: the earbuds do not say which mode is on. No option is selected.";
const MODES: [&str; 3] = ["Off", "Transparency", "Noise Cancelling"];

fn page(fixture: &str, opts: ReplayOptions) -> Rig {
    let mut rig = Rig::new(fixture, opts, ThemeMode::Dark);
    rig.at("14:28:02");
    rig.show(Screen::Device);
    rig
}

/// The strip's line, and whether it is an error.
#[expect(
    clippy::panic,
    reason = "test support: a strip without a line must stop the test"
)]
fn status(rig: &Rig) -> (String, bool) {
    use dc_app::view::labels::ModeStatus;
    match rig.drawn_mode_status() {
        Some(ModeStatus::Note(text)) => (text, false),
        Some(ModeStatus::Line { text, failed }) => (text, failed),
        other => panic!("not a line of the kit: {other:?}"),
    }
}

fn none_selected(rig: &Rig) -> bool {
    MODES.iter().all(|m| rig.selected(m) == Some(false))
}

#[test]
fn the_page_has_batteries_noise_control_and_mono() {
    let rig = page("cambridge_a100_init_derived.txt", ReplayOptions::default());
    for text in [
        "Cambridge Audio Melomania A100",
        "Noise control",
        "Sound",
        "Mono",
        "Mono shows what the earbuds last confirmed.",
        "About",
        "98",
        "100",
        "78",
    ] {
        assert!(rig.has(text), "{text}");
    }
    assert!(!rig.has("Settings for this model aren't in the app yet; use the `dcx` CLI"));
    assert!(!rig.has("Listening mode") && !rig.has("Equalizer"));
    assert_eq!(status(&rig), (NOT_SAID.to_owned(), false));
    assert!(none_selected(&rig));
    assert!(!rig.switch_on("Mono"));
    assert_eq!(
        rig.sub_of("Mono").as_deref(),
        Some("Plays both channels in both earbuds")
    );
}

#[test]
fn a_noise_control_change_waits_then_says_how_it_ended_and_selects_nothing() {
    let mut rig = page("cambridge_a100_noise_derived.txt", ReplayOptions::default());
    rig.click("Transparency");
    let name = "Melomania A100";
    assert_eq!(
        status(&rig),
        (
            format!("Waiting for {name} to confirm Transparency\u{2026}"),
            false
        )
    );
    assert!(none_selected(&rig), "a click selects nothing");
    assert!(rig.disabled("Off") && rig.disabled("Noise Cancelling"));
    rig.advance_ms(1000);
    assert_eq!(
        status(&rig),
        (
            "Noise control: the earbuds confirmed Transparency, and a touch on an earbud can change it. No option is selected."
                .to_owned(),
            false
        )
    );
    assert!(none_selected(&rig), "nor does the confirmation");
    // The second change has no answer within the 5 s the session waits.
    rig.click("Noise Cancelling");
    rig.advance_ms(6000);
    assert_eq!(
        status(&rig),
        (
            format!("{name} did not confirm Noise cancelling. No option is selected."),
            true
        )
    );
    assert!(none_selected(&rig));
    assert!(!rig.disabled("Try again"));
}

#[test]
fn a_lost_link_forgets_how_a_change_ended_and_turns_the_strip_off() {
    let mut rig = page(
        "cambridge_a100_noise_derived.txt",
        ReplayOptions {
            gone_at_ms: Some(3500),
            ..ReplayOptions::default()
        },
    );
    rig.click("Transparency");
    rig.advance_ms(1000);
    assert!(status(&rig).0.contains("confirmed Transparency"));
    rig.advance_ms(2000);
    assert_eq!(status(&rig), (NOT_SAID.to_owned(), false));
    assert!(MODES.iter().all(|m| rig.disabled(m)));
}

#[test]
fn a_busy_channel_has_no_control() {
    let rig = page(
        "cambridge_a100_init_derived.txt",
        ReplayOptions {
            busy: true,
            ..ReplayOptions::default()
        },
    );
    assert!(rig.has("Noise control") && rig.has("Mono"));
    assert!(MODES.iter().all(|m| !rig.has(m)));
    assert_eq!(
        rig.count_with_role(egui::accesskit::Role::CheckBox, "Mono"),
        0
    );
}
