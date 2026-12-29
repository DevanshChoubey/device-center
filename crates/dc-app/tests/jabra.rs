//! Jabra earbuds through the app's pages (gap G146): their batteries and settings page.
//! `fixtures/elite_8_active_init_derived.txt` is a copy of the dc-api fixture; the `hear_through` and
//! `kept` ones add one noise mode change, made or not. The others are an Elite 7 Active and an
//! Elite Active 75t, which are not asked for events, an Evolve2 85, a headset, and an Elite 5 and an Elite 3, which
//! have Qualcomm's frames (`fixtures/gen_jabra_gaia.py`). Every expected text is the mock's
//! (design/mock/brands/jabra.js) or a value of the fixture; the rest is our rules A1, A2 and A5.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::view::labels::ModeStatus;
use dc_core::LinkState;
use rig::{Rig, Screen, ThemeMode};

const ELITE_8: &str = "elite_8_active_init_derived.txt";
const HEAR_THROUGH: &str = "elite_8_active_hear_through_derived.txt";
const KEPT: &str = "elite_8_active_kept_derived.txt";
const ELITE_7: &str = "elite_7_active_read_derived.txt";
const ELITE_75T: &str = "elite_active_75t_read_derived.txt";
const EVOLVE2_85: &str = "evolve2_85_derived.txt";
const ELITE_5: &str = "elite_5_derived.txt";
const ELITE_3: &str = "elite_3_derived.txt";

const NOTICE: &str = "Settings for this model aren't in the app yet; use the `dcx` CLI";
const MODES: [&str; 3] = ["Off", "HearThrough", "Noise Cancelling"];
/// The earbuds go away 6 s after their link opened, 1 s after `page_in`.
const GONE: ReplayOptions = ReplayOptions {
    busy: false,
    disconnect_at_ms: None,
    gone_at_ms: Some(6000),
};

fn page_in(fixture: &str, opts: ReplayOptions, theme: ThemeMode) -> Rig {
    let mut rig = Rig::new(fixture, opts, theme);
    rig.at("14:28:02");
    rig.advance_ms(3000);
    rig.show(Screen::Device);
    rig
}

fn page(fixture: &str) -> Rig {
    page_in(fixture, ReplayOptions::default(), ThemeMode::Dark)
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

/// The modes that are selected.
fn selected(rig: &Rig) -> Vec<&'static str> {
    let on = |m: &&str| rig.selected(m) == Some(true);
    MODES.into_iter().filter(on).collect()
}

/// Every text the last frame painted.
fn painted(rig: &Rig) -> Vec<String> {
    rig.painted_texts().into_iter().map(|t| t.0).collect()
}

/// The page shows each of these texts, in any order.
fn shows(rig: &Rig, texts: &[&str]) {
    let shown = painted(rig);
    for text in texts {
        assert!(shown.iter().any(|t| t == text), "{text}: {shown:?}");
    }
}

/// The `HearThrough` level, and the gains of "Bass boost": 270 and -118 sixtieths of a decibel in the two lowest bands.
const LEVEL_AND_BASS_BOOST: [&str; 6] = ["3 of 4", "+4.5 dB", "-2.0 dB", "0 dB", "0 dB", "0 dB"];

// `jabra`
#[test]
fn an_elite_8_active_has_its_batteries_and_every_setting() {
    let rig = page(ELITE_8);
    for text in [
        "Jabra Elite 8 Active",
        "Noise control",
        "HearThrough level",
        "Sound",
        "EQ preset",
        "The earbuds do not say whether their equalizer is on.",
        "Every setting shows what the earbuds last confirmed.",
        "About",
    ] {
        assert!(rig.has(text), "{text}");
    }
    assert!(rig.has("Reduce wind"));
    assert!(!rig.has(NOTICE));
    shows(&rig, &["Left", "80", "Right", "85", "Case", "90"]);
    assert_eq!(selected(&rig), ["Noise Cancelling"]);
    assert_eq!(
        rig.drawn_mode_status(),
        line("Noise Cancelling \u{b7} confirmed by the device")
    );
    assert_eq!(rig.slider_words(), LEVEL_AND_BASS_BOOST);
    assert_eq!(rig.selected("EQ preset: Bass boost"), Some(true));
    assert_eq!(rig.selected("EQ preset: Neutral"), Some(false));
}

// `jabra-wait`, then the mode read back confirms it
#[test]
fn a_change_moves_the_strip_only_when_the_mode_is_read_back() {
    let mut rig = page(HEAR_THROUGH);
    rig.click("HearThrough");
    rig.advance_ms(100);
    assert_eq!(
        rig.drawn_mode_status(),
        line("Waiting for Jabra Elite 8 Active to confirm HearThrough\u{2026}")
    );
    assert_eq!(selected(&rig), ["Noise Cancelling"]);
    assert!(rig.disabled("EQ preset: Neutral"), "one change at a time");
    rig.advance_ms(1000);
    assert_eq!(
        rig.drawn_mode_status(),
        line("HearThrough \u{b7} confirmed by the device")
    );
    assert_eq!(selected(&rig), ["HearThrough"]);
    assert!(!rig.disabled("EQ preset: Neutral"));
}

// `jabra-failed`: earbuds that take the change and keep the old mode did not make it.
#[test]
fn a_mode_the_earbuds_kept_is_not_confirmed_and_the_old_one_stays() {
    let mut rig = page(KEPT);
    rig.click("HearThrough");
    // The old mode was read back twice by now, and the change still has time.
    rig.advance_ms(1500);
    assert_eq!(
        rig.drawn_mode_status(),
        line("Waiting for Jabra Elite 8 Active to confirm HearThrough\u{2026}")
    );
    rig.advance_ms(5000);
    assert_eq!(
        rig.drawn_mode_status(),
        Some(ModeStatus::Line {
            text: "Jabra Elite 8 Active did not confirm HearThrough. Still on Noise Cancelling."
                .to_owned(),
            failed: true,
        })
    );
    assert_eq!(selected(&rig), ["Noise Cancelling"]);
    assert!(!rig.disabled("Try again"));
    assert!(
        matches!(rig.device().link, LinkState::Connected { .. }),
        "something else than the fixture's requests was sent"
    );
}

// `jabra-lost`
#[test]
fn a_lost_link_dates_the_values_and_turns_the_controls_off() {
    let mut rig = page_in(ELITE_8, GONE, ThemeMode::Dark);
    assert_eq!(rig.slider_words(), LEVEL_AND_BASS_BOOST);
    assert!(!rig.disabled("EQ preset: Neutral"));
    rig.advance_ms(2000);
    shows(
        &rig,
        &[
            "Mode from 14:28 \u{b7} controls are off while disconnected",
            "Values from 14:28. Changes are off while not connected.",
        ],
    );
    assert!(!rig.has("Every setting shows what the earbuds last confirmed."));
    for control in MODES
        .into_iter()
        .chain(["EQ preset: Neutral", "EQ preset: Bass boost"])
    {
        assert!(rig.disabled(control), "{control}");
    }
}

// `jabra-7`: what the maker's own list has for this model (docs/jabra-id-audit.md).
#[test]
fn an_elite_7_active_has_the_settings_of_its_form() {
    let rig = page(ELITE_7);
    shows(&rig, &["Jabra Elite 7 Active", "Case", "100"]);
    assert!(!rig.has(NOTICE) && !rig.has("HearThrough level"));
    assert_eq!(selected(&rig), ["Noise Cancelling"]);
    for control in MODES {
        assert!(!rig.disabled(control), "{control}");
    }
    assert_eq!(rig.selected("EQ preset: Neutral"), Some(true));
    assert_eq!(rig.sliders().len(), 5, "the bands");
}

// Its mode was recorded, its other settings are in the maker's list (docs/jabra-id-audit.md), and nobody was seen trying one.
#[test]
fn an_elite_active_75t_says_that_nobody_tried() {
    let rig = page(ELITE_75T);
    assert!(rig.has(
        "Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried a change on this model yet. A change counts \
         only when the earbuds confirm it."
    ));
    assert!(!rig.has(NOTICE));
    assert_eq!(selected(&rig), ["Noise Cancelling"]);
    for mode in MODES {
        assert!(!rig.disabled(mode), "{mode}");
    }
    shows(&rig, &["Case", "100"]);
    assert_eq!(rig.selected("EQ preset: Neutral"), Some(true));
}

// `jabra-headset`
#[test]
fn an_evolve2_85_has_one_battery_and_the_older_noise_control() {
    let rig = page(EVOLVE2_85);
    shows(&rig, &["Jabra Evolve2 85", "75"]);
    assert_eq!(
        rig.selected("Noise control: Noise cancelling"),
        Some(true),
        "{:?}",
        painted(&rig)
    );
    assert!(!rig.has(NOTICE));
}

// `jabra-gaia`: what the earbuds list, in the rows of the other models.
#[test]
fn an_elite_5_has_what_it_lists() {
    let rig = page(ELITE_5);
    shows(
        &rig,
        &["Jabra Elite 5", "Left", "80", "Right", "85", "Case", "90"],
    );
    assert_eq!(rig.selected("Noise control: Noise cancelling"), Some(true));
    assert_eq!(
        rig.slider_words(),
        ["3 of 4", "0 dB", "0 dB", "0 dB", "0 dB", "0 dB"]
    );
    assert_eq!(rig.selected("EQ preset: Neutral"), Some(true));
    shows(
        &rig,
        &[
            "100 Hz",
            "400 Hz",
            "1.5 kHz",
            "4 kHz",
            "9 kHz",
            "Device Center cannot tell whether the equalizer of the earbuds is on.",
        ],
    );
    assert_eq!(rig.selected("Noise control button: All three"), Some(true));
    assert_eq!(
        rig.selected("Music during HearThrough: Plays on"),
        Some(true)
    );
    let titles: Vec<String> = rig.drawn_switches().into_iter().map(|s| s.title).collect();
    assert_eq!(
        titles,
        [
            "In-ear detection",
            "Pause when taken out",
            "Hear your own voice in calls",
            "Answer by putting an earbud in",
            "Mute by taking an earbud out"
        ]
    );
    assert!(rig.has("Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried a change on this model yet. A change counts \
         only when the earbuds confirm it."));
    assert!(!rig.has(NOTICE));
}

// `jabra-gaia-few`
#[test]
fn an_elite_3_has_hear_through_and_no_noise_cancelling() {
    let rig = page(ELITE_3);
    assert!(rig.switch_on("HearThrough"));
    assert_eq!(
        rig.slider_words(),
        ["4 of 4", "+3.6 dB", "-2.0 dB", "0 dB", "0 dB", "0 dB"]
    );
    assert_eq!(rig.selected("EQ preset: Bass boost"), Some(true));
    assert!(!rig.has("In-ear detection") && !rig.has("Noise control button"));
    assert!(!rig.switch_on("Hear your own voice in calls"));
}

/// The device pages against `tests/snapshots/jabra_<name>_<theme>.png`.
#[cfg(feature = "snapshots")]
#[test]
fn device_pages_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    let live = ReplayOptions::default();
    for (name, fixture, opts, change, wait_ms) in [
        ("elite_8_active", ELITE_8, live, false, 0),
        ("elite_8_active_waiting", HEAR_THROUGH, live, true, 100),
        ("elite_8_active_not_confirmed", KEPT, live, true, 6500),
        ("elite_8_active_lost", ELITE_8, GONE, false, 2000),
        ("elite_active_75t", ELITE_75T, live, false, 0),
        ("elite_7_active", ELITE_7, live, false, 0),
        ("evolve2_85", EVOLVE2_85, live, false, 0),
        ("elite_5", ELITE_5, live, false, 0),
        ("elite_3", ELITE_3, live, false, 0),
    ] {
        for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
            let mut rig = page_in(fixture, opts, mode);
            if change {
                rig.click("HearThrough");
            }
            rig.advance_ms(wait_ms);
            rig.snapshot(&format!("jabra_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}
