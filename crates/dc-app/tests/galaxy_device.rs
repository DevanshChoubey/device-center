//! The Galaxy Buds Pro device page (Galaxy Task 4): the hero, the banner, "Earbuds", "Listening
//! mode", "More", Forget and the footnote.
//!
//! Provenance: every text is the approved mock's, `design/mock/index.html` at commit ad7aa27, at
//! the line each test names (`derived-doc`); the sessions are the generated fixtures
//! `fixtures/galaxy_mock_*_derived.txt` (`derived-upstream`, `gen_galaxy.py`). Nothing here is
//! output of the code under test. The Adaptive note is our own ruling (`docs/m2-mock-gaps.md`,
//! G55).

#![expect(
    clippy::expect_used,
    reason = "test code: a missing fixture or widget must stop the test"
)]

mod rig;

use dc_api::testing::ReplayOptions;
use dc_api::{DeviceSnapshot, NoiseControl, WearState};
use dc_app::route::{Route, SubPage};
use dc_app::view::device::display_name;
use dc_app::view::galaxy::page::{AmbView, AncView, GalaxyPage, page};
use dc_app::view::galaxy::{GalaxyStatus, WriteLine, about_firmware_sub};
use dc_app::view::headphones::BannerAction;
use dc_app::view::labels::ModeStatus;
use dc_app::view::time::Now;
use dc_app::writes::Writes;
use dc_core::{Battery, Freshness, LinkState, Percent, Reading, Timestamp, WriteState};
use rig::{Rig, Screen, ThemeMode};

const MODE_BUTTONS: [&str; 3] = ["Noise Cancelling", "Ambient Sound", "Off"];

fn state(variant: &str) -> Rig {
    let id = if variant.is_empty() {
        "galaxy-device.dark".to_owned()
    } else {
        format!("galaxy-device.dark.{variant}")
    };
    Rig::state(&id)
}

fn now_of(rig: &Rig) -> Now {
    Now {
        at: rig.now(),
        tz: jiff::tz::TimeZone::UTC,
    }
}

fn page_of(rig: &Rig, device: &DeviceSnapshot) -> GalaxyPage {
    page(device, &Writes::new(), &now_of(rig), None).expect("a Galaxy device has a page")
}

fn live() -> Freshness {
    Freshness::Live {
        received_at: Timestamp::from_millis(0),
    }
}

/// A rig on a write fixture that never confirms, on the device page at 14:28:01.
fn writing(fixture: &str) -> Rig {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:28:01");
    rig.show(Screen::Device);
    rig
}

/// Drags the ambient slider to 3 and lets go: the write the fixture never confirms.
fn drag_ambient(rig: &mut Rig) {
    let held = rig.drag_nth_slider_to_max(0);
    rig.release_at(held);
}

#[test]
fn wear_rows_use_mock_words() {
    // design/mock/index.html:942 (WEAR), :1047-1048 (the rows), :936 (UNREC wear.r 5).
    assert_eq!(state("").count("In ear"), 2);
    let one = state("one-case");
    assert_eq!(one.count("In ear"), 1);
    assert_eq!(one.count("In the case"), 1);
    assert_eq!(state("both-closed").count("In the closed case"), 2);
    let off = state("bud-off");
    assert_eq!(off.count("In ear"), 1);
    assert_eq!(off.count("Not connected"), 1);
    assert!(state("unrec").has("Unrecognised value (5)"));
}

#[test]
fn stale_wear_says_as_of() {
    // design/mock/index.html:1045: " · as of 14:29" for a lost link.
    let rig = state("stale");
    assert_eq!(rig.count("In ear \u{b7} as of 14:29"), 2);
}

#[test]
fn idle_wear_reads_out_of_the_case() {
    // design/mock/index.html:942. No fixture has an earbud out of the case and not worn, so the
    // snapshot is changed: the model, not a byte layout, is what is under test.
    let rig = state("");
    let mut device = rig.device().clone();
    let g = device.galaxy.as_mut().expect("galaxy readings");
    let right = g.wear.get_mut(1).expect("right earbud");
    right.reading = Reading::Value {
        value: WearState::Idle,
        freshness: live(),
    };
    let p = page_of(&rig, &device);
    assert_eq!(
        p.earbuds.get(1).map(|r| r.value.as_str()),
        Some("Out of the case, not worn")
    );
    assert_eq!(p.earbuds.first().map(|r| r.value.as_str()), Some("In ear"));
}

#[test]
fn first_read_draws_connecting() {
    // design/mock/index.html:982, :1000 (banner), and :1117-1123 at commit c447411 (the skeleton
    // page, approved 2026-12-01: the rows and groups are placeholders, not absent).
    let rig = state("first-read");
    assert!(rig.has("Connecting\u{2026}"));
    assert!(rig.has("Battery and settings appear when the earbuds answer."));
    assert_eq!(rig.count("Left earbud"), 1, "the title of a row being read");
    assert_eq!(rig.count("Right earbud"), 1);
    assert_eq!(
        rig.count("Not read yet"),
        8,
        "two earbuds, the strip, four More rows, the firmware"
    );
    // The firmware value is one of those blocks (the row keeps its title, no sub line).
    assert!(rig.has("Firmware"));
    assert_eq!(rig.description_of("Firmware"), None);
    assert!(rig.has("Changes are off until the earbuds answer."));
    for words in ["In ear", "Out of the case", "In the case"] {
        assert!(!rig.has(words), "no guessed wear state: {words}");
    }
}

#[test]
fn adaptive_on_a_pro_is_the_unknown_mode_note() {
    // Our own copy (G55): the Pro has no Adaptive mode, so it is a mode the app does not know.
    let rig = state("");
    let mut device = rig.device().clone();
    let g = device.galaxy.as_mut().expect("galaxy readings");
    g.noise_control = Reading::Value {
        value: WriteState::Confirmed(NoiseControl::Adaptive),
        freshness: live(),
    };
    let mode = page_of(&rig, &device).mode.expect("the mode group");
    assert_eq!(
        mode.block.status,
        ModeStatus::Note(
            "Noise control: Adaptive, which this model does not offer. Device Center does not know this mode."
                .to_owned()
        )
    );
    assert!(mode.block.buttons.iter().all(|b| !b.on));
    assert!(mode.anc.is_none() && mode.amb.is_none());
}

#[test]
fn sony_sub_page_on_a_galaxy_device_redirects() {
    for page in [SubPage::Sound, SubPage::Controls, SubPage::Battery] {
        let mut rig = state("");
        let id = rig.device().id;
        rig.go(Route::Sub(id, page));
        assert_eq!(rig.route(), Route::Device(id), "{page:?}");
        assert!(rig.has("Earbuds"), "{page:?}: the Galaxy device page");
        assert!(rig.has("Listening mode"), "{page:?}");
    }
}

#[test]
fn no_charging_bolt_for_the_pro() {
    // The design spec section 4.1: the Buds Pro does not report charging.
    let rig = state("");
    let mut device = rig.device().clone();
    for part in &mut device.battery {
        if let Reading::Value { value, .. } = &mut part.reading {
            *value = Battery {
                percent: Percent::new(64).expect("a percentage"),
                charging: Some(true),
            };
        }
    }
    let p = page_of(&rig, &device);
    assert_ne!(p.hero.batteries.len(), 0);
    for b in &p.hero.batteries {
        assert!(!b.charging, "{b:?}");
        assert!(b.note.as_deref() != Some("charging"), "{b:?}");
    }
    assert!(!rig.has("charging"));
}

#[test]
fn anc_segment_only_with_noise_cancelling() {
    // design/mock/index.html:1049-1050 and :1051.
    let rig = state("");
    assert!(rig.has("Level 0"));
    assert_eq!(rig.selected("Level 1"), Some(true));
    assert_eq!(rig.selected("Level 0"), Some(false));
    assert!(!rig.has("Ambient level"));
    let ambient = state("ambient");
    assert!(ambient.has("Ambient level"));
    assert!(ambient.has("2 of 3"));
    assert!(!ambient.has("Level 0") && !ambient.has("Level 1"));
}

#[test]
fn invalid_anc_is_out_of_range_and_no_option_on() {
    // design/mock/index.html:1049 (ancNote) and :936: a row with the reason, no segments.
    let rig = state("invalid");
    assert!(!rig.has("Level 0") && !rig.has("Level 1"));
    assert_eq!(
        rig.description_of("Noise cancelling level").as_deref(),
        Some("Out of range (4)")
    );
}

#[test]
fn unknown_mode_note() {
    // design/mock/index.html:974 and :685.
    let rig = state("unrec");
    assert_eq!(
        rig.drawn_mode_status(),
        Some(ModeStatus::Note(
            "Noise control: unrecognised value (7). Device Center does not know this mode."
                .to_owned()
        ))
    );
    for b in MODE_BUTTONS {
        assert_eq!(rig.selected(b), Some(false), "{b}");
    }
    assert!(!rig.has("Level 0") && !rig.has("Ambient level"));
}

#[test]
fn more_rows_sub_lines() {
    // design/mock/index.html:1059-1065. The Ambient Sound row is named "Ambient Sound settings"
    // because the mode button on the same page is "Ambient Sound".
    let rig = state("");
    for (title, sub) in [
        (
            "Noise Control",
            "Voice detection: off \u{b7} One earbud: on",
        ),
        ("Sound", "Equalizer: Dynamic \u{b7} Balance 16 of 32"),
        ("Ambient Sound settings", "Custom: off \u{b7} Sidetone: off"),
        (
            "Controls & Gestures",
            "Touch and hold: noise control \u{b7} Touch lock: off",
        ),
        ("About", "Firmware R190XXU0AWA1"),
    ] {
        assert_eq!(rig.description_of(title).as_deref(), Some(sub), "{title}");
    }
}

#[test]
fn firmware_variant_more_rows_say_not_reported() {
    // design/mock/index.html:1007, :1060-1064 (gOnOff).
    let rig = state("firmware");
    let noise = rig.description_of("Noise Control").expect("a sub line");
    assert!(noise.contains("One earbud: not reported"), "{noise}");
    let ambient = rig
        .description_of("Ambient Sound settings")
        .expect("a sub line");
    assert!(ambient.contains("Custom: not reported"), "{ambient}");
    assert!(ambient.contains("Sidetone: not reported"), "{ambient}");
}

#[test]
fn gs_states_show_banner_about_forget_only() {
    // design/mock/index.html:998-1001 (banners), :1042 (About), G6 and ruling 13 (no buttons).
    // `unread` is built by the interface request that is pending.
    for (variant, bold, rest, sub) in [(
        "busy",
        "Another app is using the control channel.",
        "The earbuds are connected for audio, but Device Center cannot read or change them. Device Center keeps trying and reads them as soon as the other app lets go.",
        "Another app has the control channel",
    )] {
        let rig = state(variant);
        assert!(rig.has(&format!("{bold} {rest}")), "{variant}");
        assert!(
            rig.has("About") && rig.has("Forget This Device\u{2026}"),
            "{variant}"
        );
        assert!(
            !rig.has("Listening mode") && !rig.has("Earbuds"),
            "{variant}"
        );
        assert!(!rig.has("More"), "{variant}");
        assert_eq!(
            rig.description_of("Firmware").as_deref(),
            Some(sub),
            "{variant}"
        );
        for button in ["Connect", "Reconnect", "Stop"] {
            assert_eq!(rig.count(button), 0, "{variant}: {button}");
        }
    }
}

// design/mock/index.html:1117-1123 at commit c447411 (approved 2026-12-01): the Connecting page
// keeps the banner, About and Forget, and draws the other groups as placeholders. It replaces the
// `connecting` entry the test above had while the mock showed the banner, About and Forget alone.
#[test]
fn the_connecting_page_keeps_banner_about_forget_and_skeletons_the_rest() {
    let rig = state("connecting");
    assert!(rig.has("Connecting\u{2026} Battery and settings appear when the earbuds answer."));
    assert!(rig.has("About") && rig.has("Forget This Device\u{2026}"));
    for group in ["Earbuds", "Listening mode", "More"] {
        assert!(rig.has(group), "{group}");
    }
    assert_eq!(
        rig.count("Not read yet"),
        8,
        "two earbuds, the strip, four More rows, the firmware"
    );
    // The firmware value is one of those blocks (the row keeps its title, no sub line).
    assert!(rig.has("Firmware"));
    assert_eq!(rig.description_of("Firmware"), None);
    for button in ["Connect", "Reconnect", "Stop"] {
        assert_eq!(rig.count(button), 0, "{button}");
    }
}

#[test]
fn amb_pending_slider_disabled_and_line() {
    // design/mock/index.html:1024, :1035 (disabled while a write waits), :1236.
    let mut rig = writing("galaxy_mock_write_amb_never_derived.txt");
    drag_ambient(&mut rig);
    rig.at("14:28:02");
    let sliders = rig.sliders();
    assert_eq!(sliders.len(), 1);
    assert!(
        sliders.first().is_some_and(|s| s.1),
        "the slider is disabled"
    );
    assert_eq!(
        sliders.first().map(|s| s.2),
        Some(2.0),
        "the slider still reads the confirmed level, not the one asked for"
    );
    assert!(rig.has("Waiting for Galaxy Buds Pro to confirm ambient level\u{2026}"));
    for b in MODE_BUTTONS {
        assert!(rig.disabled(b), "{b}");
    }
}

#[test]
fn anc_failed_still_current() {
    // design/mock/index.html:1024 (gMsg), :951 (gval anc): "Still level 1."
    let mut rig = state("anc-failed");
    assert!(rig.has("Galaxy Buds Pro did not confirm noise cancelling level. Still level 1."));
    assert_eq!(rig.selected("Level 1"), Some(true));
    let id = rig.device().id;
    assert!(!rig.core().write_pending(id));
    rig.click("Try again");
    assert!(rig.core().write_pending(id), "one write was sent");
    assert_eq!(
        rig.selected("Level 1"),
        Some(true),
        "still the confirmed level"
    );
}

#[test]
fn noreply2_mode_note_and_rows() {
    // design/mock/index.html:975, :681, :1038, :1053.
    let rig = state("noreply2");
    assert_eq!(
        rig.drawn_mode_status(),
        Some(ModeStatus::Note(
            "Noise control: the earbuds did not answer".to_owned()
        ))
    );
    for b in MODE_BUTTONS {
        assert!(rig.disabled(b), "{b}");
        assert_eq!(rig.selected(b), Some(false), "{b}");
    }
    assert_eq!(
        rig.description_of("Controls & Gestures").as_deref(),
        Some("Touch and hold: \u{2014} \u{b7} Touch lock: no answer")
    );
    let noise = rig.description_of("Noise Control").expect("a sub line");
    assert!(noise.contains("Voice detection: no answer"), "{noise}");
    assert!(noise.contains("One earbud: no answer"), "{noise}");
}

#[test]
fn every_control_disabled_while_a_write_waits() {
    // design/mock/index.html:1012, :1032, :1236, :373.
    let rig = state("mode-pending");
    for label in [
        "Noise Cancelling",
        "Ambient Sound",
        "Off",
        "Level 0",
        "Level 1",
    ] {
        assert!(rig.disabled(label), "{label}");
    }
}

#[test]
fn controls_disabled_while_not_live() {
    // design/mock/index.html:1066 and :1012.
    let rig = state("stale");
    for label in [
        "Noise Cancelling",
        "Ambient Sound",
        "Off",
        "Level 0",
        "Level 1",
    ] {
        assert!(rig.disabled(label), "{label}");
    }
    assert!(rig.has(
        "Every setting shows what the earbuds last confirmed. Changes are off while not connected."
    ));
    assert!(!state("").has("Changes are off"));
}

/// The device as the manager's shutdown leaves it: the link not connected with a last-seen time,
/// every reading made stale at that time (`AppCore::refresh`, `DeviceSnapshot::make_stale`).
fn after_shutdown(rig: &Rig) -> DeviceSnapshot {
    let since = Timestamp::from_millis(rig.now().as_millis().saturating_sub(60_000));
    let mut device = rig.device().clone();
    device.link = LinkState::NotConnected {
        last_seen: Some(since),
    };
    device.make_stale(since);
    device
}

/// The page of the `variant` after a shutdown, checked for what is old on it; the level rows.
fn shutdown_page(variant: &str) -> (Option<AncView>, Option<AmbView>) {
    let rig = state(variant);
    let device = after_shutdown(&rig);
    let p = page_of(&rig, &device);
    assert_eq!(p.status, GalaxyStatus::Ready);
    assert_eq!(p.earbuds.len(), 2);
    for row in &p.earbuds {
        assert!(
            row.value.ends_with(" \u{b7} last known"),
            "{}: {}",
            row.title,
            row.value
        );
        assert_ne!(row.value, "In ear", "no wear row is bare");
    }
    let footnote = p.footnote.expect("the footnote");
    assert!(
        footnote.ends_with("Changes are off while not connected."),
        "{footnote}"
    );
    let mode = p.mode.expect("the mode group");
    assert_eq!(mode.block.status, ModeStatus::LastKnown);
    assert!(mode.block.buttons.iter().all(|b| !b.enabled));
    (mode.anc, mode.amb)
}

#[test]
fn galaxy_values_after_shutdown_are_old() {
    // design/mock/index.html:1045 (" · last known" for a device that is off), :1066 (the
    // footnote), :1012 (controls off). The model-level state of a shut-down manager, in the
    // noise cancelling mode (the level segments) and the ambient mode (the slider).
    let (anc, amb) = shutdown_page("");
    assert!(
        matches!(anc, Some(AncView::Segments { enabled: false, .. })),
        "the level segments are drawn and off: {anc:?}"
    );
    assert_eq!(amb, None, "no slider in the noise cancelling mode");
    let (anc, amb) = shutdown_page("ambient");
    assert!(
        matches!(amb, Some(AmbView::Slider { enabled: false, .. })),
        "the slider is drawn and off: {amb:?}"
    );
    assert_eq!(anc, None, "no level segments in the ambient mode");
}

#[test]
fn touch_that_is_out_of_range_says_so() {
    // design/mock/index.html:1052 for the per-side case; a whole reading the device sent out of
    // range has no side to name, so the sub line says it (our ruling, G55).
    let rig = state("");
    let mut device = rig.device().clone();
    let g = device.galaxy.as_mut().expect("galaxy readings");
    g.touch_and_hold = Reading::Error(dc_core::ReadError::InvalidValue {
        what: "touch and hold",
        raw: 9,
    });
    let p = page_of(&rig, &device);
    let row = p
        .more
        .iter()
        .find(|r| r.title == "Controls & Gestures")
        .expect("the Controls row");
    assert!(
        row.sub.starts_with("Touch and hold: out of range (9)"),
        "{}",
        row.sub
    );
}

#[test]
fn anc_level_of_two_or_more_is_a_missing_row() {
    // design/mock/index.html:1049: a level the Pro does not have gets the reason, no segments.
    let rig = state("");
    let mut device = rig.device().clone();
    let g = device.galaxy.as_mut().expect("galaxy readings");
    g.anc_level = Reading::Value {
        value: WriteState::Confirmed(2),
        freshness: live(),
    };
    let mode = page_of(&rig, &device).mode.expect("the mode group");
    assert_eq!(
        mode.anc,
        Some(AncView::Missing("Out of range (2)".to_owned()))
    );
}

#[test]
fn galaxy_unread_banner_and_about() {
    // derived-doc: design/mock/index.html:1571 `fBanner` (the banner with its Connect button,
    // New features, approved 2026-12-05) and :1042 (the About sub line). The replay cannot build `unread` (interface request pending), so the
    // never-read snapshot is a first-read one with the link off and no last-seen time.
    let rig = state("first-read");
    let mut device = rig.device().clone();
    device.link = LinkState::NotConnected { last_seen: None };
    let p = page_of(&rig, &device);
    assert_eq!(p.status, GalaxyStatus::Unread);
    let banner = p.banner.expect("the unread banner");
    assert_eq!(banner.bold, "Not connected.");
    assert_eq!(
        banner.rest,
        "Nothing has been read from the earbuds since Device Center started, so no battery or settings are shown."
    );
    assert_eq!(banner.actions, [BannerAction::Connect]);
    assert_eq!(
        about_firmware_sub(GalaxyStatus::Unread).as_deref(),
        Some("Not read yet")
    );
    assert!(p.mode.is_none() && p.more.is_empty() && p.footnote.is_none());
}

#[test]
fn amb_failed_still_current() {
    // design/mock/index.html:1024, :952 (gval amb).
    let mut rig = writing("galaxy_mock_write_amb_never_derived.txt");
    drag_ambient(&mut rig);
    rig.at("14:28:07");
    assert!(rig.has("Galaxy Buds Pro did not confirm ambient level. Still 2."));
    assert!(rig.has("Try again"));
}

#[test]
fn nofw_about_dash() {
    // design/mock/index.html:1064: the device page's About row.
    let rig = state("nofw");
    assert_eq!(
        rig.description_of("About").as_deref(),
        Some("Firmware: not reported yet")
    );
}

#[test]
fn forget_opens_the_confirm_dialog() {
    // design/mock/index.html:891-894.
    let mut rig = Rig::state_probed("galaxy-device.dark");
    rig.open_forget();
    assert!(rig.has("Forget Galaxy Buds Pro?"), "the dialog's title");
    assert!(rig.has("Whole device"), "the part the dialog names");
    assert!(rig.has("Unpaired from this computer only"), "the effect");
    assert_eq!(
        rig.forget_calls(),
        0,
        "nothing is sent until it is confirmed"
    );
}

#[test]
fn write_line_none_without_a_write() {
    let rig = state("");
    let mode = page_of(&rig, rig.device()).mode.expect("the mode group");
    assert_eq!(mode.line, WriteLine::None);
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    /// Every `galaxy-device.*` id of the checklist except the ones the interface request
    /// blocks (`device.unread`); `amb-*` need a drag, which a step cannot make.
    const VARIANTS: [&str; 34] = [
        "",
        "snapshot",
        "stale",
        "reconnecting",
        "connecting",
        "busy",
        "one-case",
        "both-closed",
        "bud-off",
        "case-nr",
        "low-bud",
        "firmware",
        "noreply",
        "noreply2",
        "unrec",
        "invalid",
        "ambient",
        "off",
        "mode-pending",
        "mode-failed",
        "anc-pending",
        "anc-failed",
        "nofw",
        "forget",
        "idle",
        "first-read",
        "adaptive",
        "adaptive-on",
        "adaptive-pending",
        "adaptive-failed",
        "adaptive-stale",
        "adaptive-model",
        "adaptive-unconf",
        "adaptive-unconf-on",
    ];

    #[test]
    fn galaxy_device_states() {
        let mut results = egui_kittest::SnapshotResults::new();
        for theme in ["dark", "light"] {
            for variant in VARIANTS {
                let name = if variant.is_empty() {
                    "default"
                } else {
                    variant
                };
                let name = format!("galaxy_device_{}_{theme}", name.replace('-', "_"));
                let mut rig = if variant.is_empty() {
                    Rig::state(&format!("galaxy-device.{theme}"))
                } else {
                    Rig::state(&format!("galaxy-device.{theme}.{variant}"))
                };
                rig.snapshot(&name);
                results.extend(rig.take_snapshot_results());
            }
            // More, Forget and the footnote are below the fold: the states that change the More
            // rows are drawn scrolled to the end (design/mock/index.html:1059-1066).
            for variant in ["", "firmware", "nofw", "noreply2"] {
                let mut rig = Rig::state(&if variant.is_empty() {
                    format!("galaxy-device.{theme}")
                } else {
                    format!("galaxy-device.{theme}.{variant}")
                });
                rig.scroll(2000.0);
                let name = if variant.is_empty() {
                    "default"
                } else {
                    variant
                };
                rig.snapshot(&format!("galaxy_device_{name}_scrolled_{theme}"));
                results.extend(rig.take_snapshot_results());
            }
            for (name, wait) in [("amb_pending", "14:28:02"), ("amb_failed", "14:28:07")] {
                let mut rig = Rig::new(
                    "galaxy_mock_write_amb_never_derived.txt",
                    ReplayOptions::default(),
                    if theme == "dark" {
                        ThemeMode::Dark
                    } else {
                        ThemeMode::Light
                    },
                );
                rig.at("14:28:01");
                rig.show(Screen::Device);
                drag_ambient(&mut rig);
                rig.at(wait);
                rig.snapshot(&format!("galaxy_device_{name}_{theme}"));
                results.extend(rig.take_snapshot_results());
            }
        }
    }
}

/// The five Galaxy sub pages.
const SUB_PAGES: [SubPage; 5] = [
    SubPage::GalaxyNoise,
    SubPage::GalaxySound,
    SubPage::GalaxyAmbient,
    SubPage::GalaxyControls,
    SubPage::About,
];

#[test]
fn gs_banner_opens_every_galaxy_sub_page() {
    // design/mock/index.html:913 (`gBanner(d) + pageGSub(d)` on every Galaxy sub page),
    // :998-1001 (the banners). Review wb-app I1.
    for (variant, bold, rest) in [
        (
            "busy",
            "Another app is using the control channel.",
            "The earbuds are connected for audio, but Device Center cannot read or change them. Device Center keeps trying and reads them as soon as the other app lets go.",
        ),
        (
            "connecting",
            "Connecting\u{2026}",
            "Battery and settings appear when the earbuds answer.",
        ),
    ] {
        let mut rig = state(variant);
        for sub in SUB_PAGES {
            rig.show(Screen::Sub(sub));
            assert_eq!(
                rig.count(&format!("{bold} {rest}")),
                1,
                "{variant} on {sub:?}"
            );
            assert!(rig.has("Firmware"), "{variant} on {sub:?}: the About group");
        }
    }
}

#[test]
fn gs_banner_of_a_device_never_read() {
    // derived-doc: design/mock/index.html:1571 `fBanner` (the unread banner with its Connect
    // button, New features, approved 2026-12-05; it replaced :999's Bluetooth settings hand-off).
    // The replay cannot build `unread` (interface request pending), so the never-read snapshot is
    // a first-read one with the link off; the sub pages draw this same `gs_banner`.
    let rig = state("first-read");
    let mut device = rig.device().clone();
    device.link = LinkState::NotConnected { last_seen: None };
    let banner =
        dc_app::view::galaxy::page::gs_banner(&device, GalaxyStatus::Unread, &now_of(&rig), None)
            .expect("the unread banner");
    assert_eq!(banner.bold, "Not connected.");
    assert_eq!(
        banner.rest,
        "Nothing has been read from the earbuds since Device Center started, so no battery or settings are shown."
    );
    assert_eq!(banner.actions, [BannerAction::Connect]);
    // derived-doc: the same `fBanner`: a connect that failed speaks first, with "Try again" and
    // the Bluetooth settings.
    let failed = dc_app::view::galaxy::page::gs_banner(
        &device,
        GalaxyStatus::Unread,
        &now_of(&rig),
        Some(dc_app::link_requests::LinkRequest::ConnectFailed),
    )
    .expect("the failed banner");
    assert_eq!(
        failed.bold,
        format!("Could not connect to {}.", display_name(&device))
    );
    assert_eq!(
        failed.actions,
        [
            BannerAction::TryConnect,
            BannerAction::OpenBluetoothSettings
        ]
    );
}

/// `device` with every Galaxy reading that has a value made stale at `since`, the link and the
/// batteries untouched: what dc-api keeps after a drop until the 0x61 answer comes.
fn galaxy_stale(device: &mut DeviceSnapshot, since: Timestamp) {
    fn old<T>(r: &mut Reading<T>, since: Timestamp) {
        if let Reading::Value { freshness, .. } = r {
            *freshness = Freshness::Stale { since };
        }
    }
    let g = device.galaxy.as_mut().expect("galaxy readings");
    for p in &mut g.wear {
        old(&mut p.reading, since);
    }
    old(&mut g.detect_conversations, since);
    old(&mut g.one_earbud, since);
    old(&mut g.eq, since);
    old(&mut g.stereo_balance, since);
    old(&mut g.ambient_custom, since);
    old(&mut g.low_latency, since);
    old(&mut g.sidetone, since);
    old(&mut g.touch_and_hold, since);
    old(&mut g.touch_lock, since);
    old(&mut device.firmware, since);
}

#[test]
fn stale_galaxy_values_are_marked_on_a_live_link() {
    // Rule A2 and design/mock/index.html:1045 (" · as of 14:29"). Review wb-app I2: the link is
    // up and the battery was read again, but the wear and the More values are from before the
    // drop at 14:29, so each says so.
    let rig = state("");
    let mut device = rig.device().clone();
    assert!(matches!(device.link, LinkState::Connected { .. }));
    // The state stands at 14:32:00 (`NOW` in tests/rig/galaxy.rs); a minute before is 14:31 on
    // the 24-hour clock of mock :542.
    let since = Timestamp::from_millis(rig.now().as_millis() - 60_000);
    galaxy_stale(&mut device, since);
    let p = page_of(&rig, &device);
    let suffix = " \u{b7} as of 14:31";
    for row in &p.earbuds {
        assert_eq!(row.value, format!("In ear{suffix}"), "{}", row.title);
    }
    // Every row whose line is a reading. Ear Detection's line (feature 3, `fRows`) is not a
    // reading, so it is never marked; Microphone's (feature 4, `fRows`) and Connection's
    // (feature 5, `fRows`) are the sound system's, which the screen fills in, as is Sound
    // correction's (`fRows`, approved 2026-12-22).
    for row in &p.more {
        if row.page == dc_app::route::SubPage::GalaxyEar {
            assert_eq!(row.sub, "Pause when an earbud comes out");
            continue;
        }
        if row.page == dc_app::route::SubPage::Microphone
            || row.page == dc_app::route::SubPage::SoundCorrection
            || row.page == dc_app::route::SubPage::Connection
        {
            assert_eq!(row.sub, "");
            continue;
        }
        assert!(row.sub.ends_with(suffix), "{}: {}", row.title, row.sub);
    }
    assert_eq!(
        p.more.len(),
        9,
        "the five rows of reading values, Ear Detection, Connection, Sound correction and \
         Microphone"
    );
    // A current value is not marked.
    let fresh = page_of(&rig, rig.device());
    assert!(fresh.earbuds.iter().all(|r| r.value == "In ear"));
    assert!(fresh.more.iter().all(|r| !r.sub.contains("as of")));
}

#[test]
fn each_galaxy_mark_follows_its_own_reading() {
    // Rule A2; review wb-app I2 (on a link that is up, the mark comes from each reading, not from
    // the link) and design/mock/index.html:1045 (" · as of HH:MM"). The link is connected, and
    // only the left earbud's wear and the equalizer are from before a drop at 14:31: the right
    // earbud's wear and the other rows are not marked.
    let rig = state("");
    let mut device = rig.device().clone();
    assert!(matches!(device.link, LinkState::Connected { .. }));
    let since = Timestamp::from_millis(rig.now().as_millis() - 60_000);
    let g = device.galaxy.as_mut().expect("galaxy readings");
    if let Reading::Value { freshness, .. } = &mut g.wear[0].reading {
        *freshness = Freshness::Stale { since };
    }
    if let Reading::Value { freshness, .. } = &mut g.eq {
        *freshness = Freshness::Stale { since };
    }
    let p = page_of(&rig, &device);
    let as_of = " \u{b7} as of 14:31";
    assert_eq!(p.earbuds[0].value, format!("In ear{as_of}"));
    assert_eq!(
        p.earbuds[1].value, "In ear",
        "a current wear reading is not marked"
    );
    for row in &p.more {
        let marked = row.sub.ends_with(as_of);
        assert_eq!(marked, row.title == "Sound", "{}: {}", row.title, row.sub);
    }
}

#[test]
fn wear_from_before_a_reconnect_is_marked_while_other_values_are_live() {
    // Rule A2; review of #60 on wb-app I2 and design/mock/index.html:1045 (" · as of 14:29").
    // After a reconnect the noise control is already read again (live), so the page counts as
    // current (view/device.rs counts Galaxy readings), but the batteries and the wear are still
    // from before the drop: each wear row says so.
    let rig = state("");
    let mut device = rig.device().clone();
    assert!(matches!(device.link, LinkState::Connected { .. }));
    let since = Timestamp::from_millis(rig.now().as_millis() - 60_000);
    for p in &mut device.battery {
        if let Reading::Value { freshness, .. } = &mut p.reading {
            *freshness = Freshness::Stale { since };
        }
    }
    let g = device.galaxy.as_mut().expect("galaxy readings");
    for p in &mut g.wear {
        if let Reading::Value { freshness, .. } = &mut p.reading {
            *freshness = Freshness::Stale { since };
        }
    }
    assert!(
        matches!(
            g.noise_control,
            Reading::Value {
                freshness: Freshness::Live { .. },
                ..
            }
        ),
        "the noise control is live"
    );
    let p = page_of(&rig, &device);
    for row in &p.earbuds {
        assert_eq!(row.value, "In ear \u{b7} as of 14:31", "{}", row.title);
    }
}

#[test]
fn polled_settings_are_not_drawn_live() {
    // design/mock/index.html:607 ("Connected · last read …", grey dot) for the snapshot state:
    // the settings answer our 0x61 once and are never pushed, so a battery push does not make
    // the page live (rule A2). Task 14 mismatch 1. The replay reads them at 14:28:00.1 and the
    // rig stands at 14:30:01, so the capsule says "2 min ago" as the mock does (:972).
    let rig = state("snapshot");
    let p = page_of(&rig, rig.device());
    assert_eq!(p.hero.fresh.kind, dc_app::view::device::FreshKind::Plain);
    assert_eq!(p.hero.fresh.text, "Connected \u{b7} last read 2 min ago");
    assert!(!rig.has("live, updated"));
    // A page whose values are all pushed stays live (mock :606).
    let base = state("");
    let live = page_of(&base, base.device());
    assert_eq!(live.hero.fresh.kind, dc_app::view::device::FreshKind::Live);
}

#[test]
fn level_try_again_is_off_while_not_live() {
    // Plan :727 ("While any write waits, every control on every Galaxy page is disabled"),
    // mock :1012. Review wb-app I3 (a): the level write was not confirmed, then the link dropped.
    let rig = state("anc-failed");
    let mut device = rig.device().clone();
    let at = Timestamp::from_millis(rig.now().as_millis());
    device.link = LinkState::Lost { at };
    device.make_stale(at);
    let mode = page_of(&rig, &device).mode.expect("the mode group");
    assert!(matches!(mode.line, WriteLine::NotConfirmed { .. }));
    assert!(!mode.line_enabled);
    assert_eq!(mode.line_retry, None, "nothing to send");
    // While connected it is offered.
    let mode = page_of(&rig, rig.device()).mode.expect("the mode group");
    assert!(mode.line_enabled && mode.line_retry.is_some());
}

#[test]
fn try_again_is_off_while_another_write_waits() {
    // Plan :727, mock :1012, :1236. Review wb-app I3 (b): a not-confirmed level and a mode write
    // that waits. The "Try again" is drawn disabled and a click sends nothing.
    let mut rig = state("anc-failed");
    assert!(!rig.disabled("Try again"));
    rig.click("Off");
    let id = rig.device().id;
    assert!(rig.core().write_pending(id), "the mode write waits");
    assert!(rig.disabled("Try again"));
    let before = rig.written_chunks().len();
    rig.click("Try again");
    assert_eq!(rig.written_chunks().len(), before, "nothing was sent");
}

#[test]
fn mode_try_again_sends_nothing_while_another_write_waits() {
    // Plan :727. Review wb-app I3: the mode was not confirmed and another write waits, so its
    // "Try again" has nothing to send.
    let rig = state("mode-failed");
    let mut device = rig.device().clone();
    let g = device.galaxy.as_mut().expect("galaxy readings");
    assert!(matches!(
        g.noise_control.value(),
        Some(WriteState::NotConfirmed { .. })
    ));
    let mode = page_of(&rig, &device).mode.expect("the mode group");
    assert!(mode.mode_retry.is_some(), "offered while nothing waits");
    let g = device.galaxy.as_mut().expect("galaxy readings");
    if let Reading::Value { value, .. } = &mut g.eq {
        let shown = *value.shown();
        *value = WriteState::Pending {
            requested: shown,
            last_confirmed: shown,
            since: Timestamp::from_millis(0),
        };
    }
    let mode = page_of(&rig, &device).mode.expect("the mode group");
    assert_eq!(mode.mode_retry, None);
}

#[test]
fn mode_try_again_is_drawn_disabled_while_another_write_waits() {
    // Review wf4 N1. The page model says the mode block's "Try again" cannot be used while
    // another write waits, and while nothing waits it can.
    let rig = state("mode-failed");
    let mut device = rig.device().clone();
    let mode = page_of(&rig, &device).mode.expect("the mode group");
    assert!(mode.block.retry_enabled, "offered while nothing waits");
    let g = device.galaxy.as_mut().expect("galaxy readings");
    if let Reading::Value { value, .. } = &mut g.eq {
        let shown = *value.shown();
        *value = WriteState::Pending {
            requested: shown,
            last_confirmed: shown,
            since: Timestamp::from_millis(0),
        };
    }
    let mode = page_of(&rig, &device).mode.expect("the mode group");
    assert!(matches!(mode.block.status, ModeStatus::Failed { .. }));
    assert!(!mode.block.retry_enabled, "gated while another write waits");
}

#[test]
fn mode_line_over_stale_values_on_a_connected_link_does_not_say_connect() {
    // Review wf4 N2, gap G84. The link is connected (the capsule says so) and the noise control
    // is still the value from before: the line must not tell the user to connect.
    let rig = state("mode-failed");
    let mut device = rig.device().clone();
    let g = device.galaxy.as_mut().expect("galaxy readings");
    if let Reading::Value { freshness, .. } = &mut g.noise_control {
        *freshness = Freshness::Stale {
            since: Timestamp::from_millis(0),
        };
    }
    let mode = page_of(&rig, &device).mode.expect("the mode group");
    let text = mode.block.status_text("Buds Pro");
    assert!(!text.contains("Connect the device"), "{text}");
    assert!(text.starts_with("Last known mode."), "{text}");
    assert!(mode.block.buttons.iter().all(|b| !b.enabled));
}

// ---- Adaptive (G127) ----
//
// provenance: derived-doc: design/mock/index.html `gxView`, `gxModeNote` and `modesBlock` (scenes
// `galaxy-adaptive*`) and design/mock/NOTES.md "Galaxy settings not in the app yet", approved
// 2026-12-21. Which model gets which is dc-api's answer.

const ADAPTIVE_NOTE: &str = "Device Center cannot set Adaptive on the Galaxy Buds3 FE yet, because it has not been checked on this model. Use the Galaxy Wearable app.";

/// Whether the last frame painted a text containing `text`.
fn paints(rig: &Rig, text: &str) -> bool {
    rig.painted_texts().iter().any(|(t, ..)| t.contains(text))
}

/// The mode writes (0x78) the app sent.
fn mode_writes(rig: &Rig) -> usize {
    rig.written_chunks()
        .iter()
        .filter(|c| c.get(3) == Some(&0x78))
        .count()
}

/// The Listening mode buttons, as (label, on, pending, enabled), and the line under them.
fn strip(rig: &Rig) -> (Vec<(&'static str, bool, bool, bool)>, String) {
    let block = page_of(rig, rig.device())
        .mode
        .expect("the mode group")
        .block;
    let line = block.status_text(&display_name(rig.device()));
    let buttons = block
        .buttons
        .iter()
        .map(|b| (b.label, b.on, b.pending, b.enabled))
        .collect();
    (buttons, line)
}

#[test]
fn adaptive_is_the_second_segment_where_the_model_takes_it() {
    let rig = state("adaptive");
    let (buttons, line) = strip(&rig);
    assert_eq!(
        buttons,
        [
            ("Noise Cancelling", true, false, true),
            ("Adaptive", false, false, true),
            ("Ambient Sound", false, false, true),
            ("Off", false, false, true),
        ]
    );
    assert_eq!(line, "Noise Cancelling \u{b7} confirmed by the device");
    assert!(!paints(&rig, "cannot set Adaptive"));
    // The level row of the approved strip (mock :1050), with the levels a real Buds4 Pro takes: 0 to
    // 4 (dc-protocol galaxy/captures/buds4_pro_anc_level.txt). The recorded status is on level 4.
    assert!(paints(&rig, "Noise cancelling level"));
    for (level, on) in [(0, false), (1, false), (2, false), (3, false), (4, true)] {
        let name = format!("Level {level}");
        assert_eq!(rig.selected(&name), Some(on), "{name}");
        assert!(!rig.disabled(&name), "{name}");
    }
    // NOTES.md, 1: no level row where the levels are disputed or the model has none.
    for variant in ["adaptive-model", "adaptive-unconf"] {
        assert!(
            !paints(&state(variant), "Noise cancelling level"),
            "{variant}"
        );
    }

    let (buttons, line) = strip(&state("adaptive-on"));
    let on: Vec<_> = buttons.iter().filter(|b| b.1).map(|b| b.0).collect();
    assert_eq!(on, ["Adaptive"]);
    assert_eq!(line, "Adaptive \u{b7} confirmed by the device");
}

#[test]
fn adaptive_waits_with_the_confirmed_mode_still_on() {
    let rig = state("adaptive-pending");
    let (buttons, line) = strip(&rig);
    assert_eq!(
        buttons,
        [
            ("Noise Cancelling", true, false, false),
            ("Adaptive", false, true, false),
            ("Ambient Sound", false, false, false),
            ("Off", false, false, false),
        ]
    );
    assert_eq!(
        line,
        "Waiting for Galaxy Buds4 Pro to confirm Adaptive\u{2026}"
    );
    assert_eq!(mode_writes(&rig), 1);
}

#[test]
fn adaptive_not_confirmed_offers_try_again_which_sends_one_request() {
    let mut rig = state("adaptive-failed");
    let (buttons, line) = strip(&rig);
    assert!(buttons.iter().all(|b| b.1 == (b.0 == "Noise Cancelling")));
    assert_eq!(
        line,
        "Galaxy Buds4 Pro did not confirm Adaptive. Still on Noise Cancelling."
    );
    assert_eq!(mode_writes(&rig), 1, "no silent retry");
    rig.click("Try again");
    rig.advance_ms(500);
    assert_eq!(mode_writes(&rig), 2, "exactly one more request");
}

#[test]
fn adaptive_from_before_the_link_dropped_is_dated_and_off() {
    let (buttons, line) = strip(&state("adaptive-stale"));
    assert!(buttons.iter().all(|b| !b.3));
    assert_eq!(
        line,
        "Mode from 14:29 \u{b7} controls are off while disconnected"
    );
}

#[test]
fn a_model_without_adaptive_has_no_segment_and_no_line() {
    for variant in ["adaptive-model", ""] {
        let rig = state(variant);
        let labels: Vec<_> = strip(&rig).0.iter().map(|b| b.0).collect();
        assert_eq!(labels, MODE_BUTTONS, "{variant}");
        assert!(!paints(&rig, "Adaptive"), "{variant}");
    }
}

#[test]
fn a_model_whose_adaptive_is_not_checked_says_so_and_still_names_the_mode() {
    let rig = state("adaptive-unconf");
    let labels: Vec<_> = strip(&rig).0.iter().map(|b| b.0).collect();
    assert_eq!(labels, MODE_BUTTONS);
    assert!(paints(&rig, ADAPTIVE_NOTE), "{:?}", rig.painted_texts());

    // Set to Adaptive in another app: told by name, no segment on, the same line.
    let rig = state("adaptive-unconf-on");
    let (buttons, line) = strip(&rig);
    assert!(buttons.iter().all(|b| !b.1 && b.3), "{buttons:?}");
    assert_eq!(line, "Adaptive \u{b7} confirmed by the device");
    assert!(paints(&rig, ADAPTIVE_NOTE));
}
