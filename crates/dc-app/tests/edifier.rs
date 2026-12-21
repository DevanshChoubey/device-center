//! Edifier earbuds through the app's pages: their batteries and noise control (gap G138).
//! `fixtures/edifier_x5_pro_observed.txt` is a copy of the dc-api fixture, an X5 Pro's frames
//! (BudsLink pull request 76, 2026-08-17): noise cancelling at connect, then the change to off.
//! Every expected text is the mock's (design/mock/brands/edifier.js).

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::view::labels::ModeStatus;
use rig::{Rig, Screen, ThemeMode};

fn page(opts: ReplayOptions) -> Rig {
    let mut rig = Rig::new("edifier_x5_pro_observed.txt", opts, ThemeMode::Dark);
    rig.at("14:28:02");
    rig.show(Screen::Device);
    rig
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "compared with `drawn_mode_status`, which is an `Option`"
)]
fn line(text: &str) -> Option<ModeStatus> {
    Some(ModeStatus::Line {
        text: text.to_owned(),
        failed: false,
    })
}

#[test]
fn the_page_has_batteries_and_noise_control() {
    let rig = page(ReplayOptions::default());
    for text in [
        "Edifier headphones or earbuds",
        "Noise control",
        "Device Center does not know which Edifier model this is.",
        "Every setting shows what the earbuds last confirmed.",
        "About",
        "100",
    ] {
        assert!(rig.has(text), "{text}");
    }
    assert!(!rig.has("Settings for this model aren't in the app yet; use the `dcx` CLI"));
    assert!(!rig.has("Listening mode") && !rig.has("Equalizer"));
    assert!(rig.drawn_switches().is_empty() && rig.sliders().is_empty());
    assert_eq!(
        rig.drawn_mode_status(),
        line("Noise cancelling \u{b7} confirmed by the device")
    );
    assert_eq!(rig.selected("Noise Cancelling"), Some(true));
    assert_eq!(rig.selected("Ambient"), Some(false));
    assert_eq!(rig.selected("Off"), Some(false));
}

#[test]
fn a_change_moves_the_strip_only_when_the_earbuds_report_it() {
    let mut rig = page(ReplayOptions::default());
    // The recording's change to Off: sent at 7464 ms, answered at 7532 and 7559 ms.
    rig.advance_ms(5464);
    rig.click("Off");
    rig.advance_ms(5);
    assert_eq!(
        rig.drawn_mode_status(),
        line("Waiting for EDIFIER X5 Pro to confirm Off\u{2026}")
    );
    assert_eq!(rig.selected("Noise Cancelling"), Some(true));
    rig.advance_ms(1000);
    assert_eq!(
        rig.drawn_mode_status(),
        line("Off \u{b7} confirmed by the device")
    );
    assert_eq!(rig.selected("Off"), Some(true));
}

#[test]
fn a_busy_channel_has_no_control() {
    let rig = page(ReplayOptions {
        busy: true,
        ..ReplayOptions::default()
    });
    assert!(rig.has("Noise control"));
    assert!(!rig.has("Noise Cancelling") && !rig.has("Ambient"));
}
