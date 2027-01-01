//! The Galaxy Noise Control and Ambient Sound sub pages (Galaxy Task 6).
//!
//! Provenance: every text and layout rule is the approved mock's, `design/mock/index.html` at
//! commit ad7aa27, at the line each test names (`derived-doc`). The sessions are the generated
//! fixtures `fixtures/galaxy_mock_*_derived.txt` (`derived-upstream`: BudsLink
//! `galaxyBudsSocket.js`, commit c7d169b; `gen_galaxy.py`), whose base values are voice detection
//! off, wait 10 s, one earbud on, custom ambient sound off with left 2, right 2, tone 2, and
//! sidetone off. The byte layout of the custom ambient sound set (`setCustomizeAmbientSound`,
//! one message with the switch, both volumes and the tone) is the fixture header's. Nothing here
//! is output of the code under test.

#![expect(
    clippy::expect_used,
    reason = "test code: a missing page or slider must stop the test"
)]

mod rig;

use dc_api::testing::ReplayOptions;
use dc_api::{AmbientCustom, DeviceSnapshot, GalaxySetting};
use dc_app::route::SubPage;
use dc_app::view::galaxy::ambient::{self, AmbientPage, Knob, with_knob, with_switch};
use dc_app::view::galaxy::noise::{self, NoisePage};
use dc_app::writes::Writes;
use dc_core::{Reading, WriteState};
use rig::{Rig, Screen, ThemeMode};

const NAME: &str = "Galaxy Buds Pro";
const NO_ANSWER: &str = "The earbuds did not answer";
const NOT_REPORTED: &str = "Not reported by this firmware";

fn device(fixture: &str) -> DeviceSnapshot {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:32:00");
    rig.device().clone()
}

fn noise_of(fixture: &str) -> NoisePage {
    noise::page(&device(fixture), &Writes::new()).expect("a Galaxy device")
}

fn ambient_of(fixture: &str) -> AmbientPage {
    ambient::page(&device(fixture), &Writes::new()).expect("a Galaxy device")
}

/// How many times the last frame painted exactly this text (a row's line is painted, not a
/// widget of its own).
fn painted(rig: &Rig, text: &str) -> usize {
    rig.painted_texts()
        .iter()
        .filter(|(t, ..)| t == text)
        .count()
}

fn disabled_switches(rig: &Rig) -> Vec<String> {
    rig.drawn_switches()
        .into_iter()
        .filter(|s| !s.enabled)
        .map(|s| s.title)
        .collect()
}

#[test]
fn noise_groups_and_footnote() {
    // derived-doc: design/mock/index.html:1078-1081, commit ad7aa27: the groups "Voice detection"
    // and "Earbuds", their rows and the footnote under the second.
    let rig = Rig::state("galaxy-noise.dark");
    assert!(rig.has("Voice detection"), "the group title and the row");
    assert_eq!(rig.count("Earbuds"), 1, "the group title");
    for text in [
        "Detect conversations",
        "Wait before it ends",
        "Noise control with one earbud",
        "Each setting shows what the earbuds last confirmed. A change shows as pending until they confirm it.",
    ] {
        assert_eq!(painted(&rig, text), 1, "{text}");
    }
    // The interim notice is gone: the page draws the settings.
    assert!(!rig.has("aren't in the app yet"));
    // The base fixture: voice detection off, wait 10 s, one earbud on (fixture header).
    let switches = rig.drawn_switches();
    let on = |title: &str| {
        switches
            .iter()
            .find(|s| s.title == title)
            .map(|s| (s.on, s.enabled))
    };
    assert_eq!(on("Voice detection"), Some((false, true)));
    assert_eq!(on("Noise control with one earbud"), Some((true, true)));
    assert_eq!(rig.selected("10 s"), Some(true));
    assert_eq!(rig.selected("5 s"), Some(false));
    assert_eq!(rig.selected("15 s"), Some(false));
}

#[test]
fn tmo_unrecognised_line() {
    // derived-doc: design/mock/index.html:1080, :938, :943-945, commit ad7aa27: a wait the
    // earbuds report outside the table (20) is "Unrecognised value (20)", no segment is on, and
    // the segments stay usable so a pick sets it.
    let page = noise_of("galaxy_mock_unrec_derived.txt");
    assert_eq!(page.timeout.on, None);
    assert!(page.timeout.enabled);
    assert_eq!(page.timeout.reason, None);
    let rig = Rig::state("galaxy-noise.dark.unrec");
    assert_eq!(
        rig.count("Wait: Unrecognised value (20). Pick a value to set it."),
        1
    );
    for segment in ["5 s", "10 s", "15 s"] {
        assert_eq!(rig.selected(segment), Some(false), "{segment}");
        assert!(!rig.disabled(segment), "{segment}");
    }
}

#[test]
fn noreply_rows_dash_with_reason() {
    // derived-doc: design/mock/index.html:1005-1009 (`gnote`), :1033-1036, :1080, commit ad7aa27:
    // a reading with no value says why and draws "—" in place of its control (rule A1).
    let page = noise_of("galaxy_mock_noreply_derived.txt");
    assert_eq!(page.detect.state, None);
    assert_eq!(page.detect.sub.as_deref(), Some(NO_ANSWER));
    assert_eq!(page.timeout.reason.as_deref(), Some(NO_ANSWER));
    assert_eq!(page.one_earbud.state, None);
    assert_eq!(page.one_earbud.sub.as_deref(), Some(NO_ANSWER));
    let rig = Rig::state("galaxy-noise.dark.noreply");
    assert_eq!(painted(&rig, NO_ANSWER), 3);
    assert_eq!(painted(&rig, "\u{2014}"), 3);
    assert!(rig.drawn_switches().is_empty(), "no switch is drawn");
    assert!(!rig.has("5 s"), "no segment is drawn");
}

#[test]
fn firmware_one_earbud_not_reported() {
    // derived-doc: design/mock/index.html:1005-1007, commit ad7aa27: a firmware that does not
    // report one earbud says so; voice detection and the wait are still drawn.
    let page = noise_of("galaxy_mock_firmware_derived.txt");
    assert_eq!(page.one_earbud.state, None);
    assert_eq!(page.one_earbud.sub.as_deref(), Some(NOT_REPORTED));
    assert!(page.detect.state.is_some());
    let rig = Rig::state("galaxy-noise.dark.firmware");
    assert_eq!(painted(&rig, NOT_REPORTED), 1);
    assert_eq!(painted(&rig, "\u{2014}"), 1);
    assert_eq!(rig.selected("10 s"), Some(true));
}

#[test]
fn detect_pending_line() {
    // derived-doc: design/mock/index.html:1021-1023, :1012, commit ad7aa27: "Waiting for <name>
    // to confirm voice detection…" with a spinner; the switch still shows what the earbuds
    // confirmed (off), is drawn pending, and every other control is off while a write waits.
    let rig = Rig::state("galaxy-noise.dark.detect-pending");
    assert_eq!(
        rig.count(&format!(
            "Waiting for {NAME} to confirm voice detection\u{2026}"
        )),
        1
    );
    let switches = rig.drawn_switches();
    let detect = switches
        .iter()
        .find(|s| s.title == "Voice detection")
        .expect("the switch");
    assert!(!detect.on, "the confirmed value, not the one asked for");
    assert!(detect.pending);
    assert!(
        switches
            .iter()
            .filter(|s| s.title != "Voice detection")
            .all(|s| !s.enabled)
    );
    assert!(rig.disabled("5 s") && rig.disabled("10 s") && rig.disabled("15 s"));
}

#[test]
fn noise_stale_says_as_of_and_disabled() {
    // derived-doc: docs/superpowers/specs/2026-11-30-galaxy-gui-and-pairing-design.md:65 (stale
    // values are marked "as of 14:29") and design/mock/index.html:1032 (`isLiveish`: a link that
    // is not live disables every control), commit ad7aa27. The fixture's link drops at 14:29.
    let rig = Rig::state("galaxy-noise.dark.stale");
    assert_eq!(painted(&rig, "Detect conversations \u{b7} as of 14:29"), 1);
    assert_eq!(
        painted(&rig, "as of 14:29"),
        2,
        "the wait row and one earbud"
    );
    assert!(rig.drawn_switches().iter().all(|s| !s.enabled));
    assert_eq!(rig.drawn_switches().len(), 2);
    for segment in ["5 s", "10 s", "15 s"] {
        assert!(rig.disabled(segment), "{segment}");
    }
    // The old values stay drawn, never as current.
    assert_eq!(rig.selected("10 s"), Some(true));
}

#[test]
fn tmo_failed_still_10_seconds() {
    // derived-doc: design/mock/index.html:1024, :948-961, commit ad7aa27: "<name> did not confirm
    // voice detection wait. Still 10 seconds." with Try again; the confirmed value stays on the
    // control. "Still" is read from the snapshot, not captured when the write began.
    let mut rig = Rig::state("galaxy-noise.dark.tmo-failed");
    assert_eq!(
        rig.count(&format!(
            "{NAME} did not confirm voice detection wait. Still 10 seconds."
        )),
        1
    );
    assert_eq!(rig.selected("10 s"), Some(true));
    assert_eq!(rig.selected("15 s"), Some(false));
    assert!(rig.has("Try again"));
    // Try again is the user's own click: one request, nothing before it.
    let id = rig.device().id;
    assert!(!rig.core().write_pending(id));
    rig.click("Try again");
    assert!(rig.core().write_pending(id));
}

#[test]
fn custom_written_as_one_set() {
    // derived-doc: design/mock/index.html:1086, :1295-1298, commit ad7aa27: the custom ambient
    // sound is one set, written whole with the one change; the footnote says so.
    // derived-upstream: fixtures/gen_galaxy.py header (setCustomizeAmbientSound, one message
    // with the switch, both volumes and the tone), BudsLink c7d169b.
    let shown = AmbientCustom {
        enabled: false,
        left: 2,
        right: 2,
        tone: 2,
    };
    assert_eq!(
        with_knob(shown, Knob::Right, 3),
        AmbientCustom {
            enabled: false,
            left: 2,
            right: 3,
            tone: 2
        }
    );
    assert!(with_switch(shown).enabled);
    assert_eq!(
        Rig::state("galaxy-ambient.dark").count(
            "Custom ambient sound is written as one set: the switch, both volumes and the tone."
        ),
        1
    );
}

#[test]
fn a_moved_custom_slider_asks_for_the_whole_set() {
    // derived-doc and derived-upstream: as `custom_written_as_one_set`.
    // The page: move the Right volume slider to 3 (a click a quarter of the track from its end).
    let mut rig = Rig::new(
        "galaxy_mock_write_custom_never_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:01");
    rig.show(Screen::Sub(SubPage::GalaxyAmbient));
    let sliders = rig.sliders();
    assert_eq!(sliders.len(), 3);
    let (track, _, value) = sliders[1];
    assert_eq!(value, 2.0);
    let before = rig.written_chunks().len();
    rig.click_at(egui::pos2(
        track.left() + track.width() * 0.75,
        track.center().y,
    ));
    // The page asks for the write as the slider is let go.
    let id = rig.device().id;
    assert!(
        rig.core().write_pending(id),
        "the click reached no slider: {sliders:?}, now {:?}",
        rig.sliders()
    );
    rig.at("14:28:02");
    let custom_of = |rig: &Rig| {
        let galaxy = rig.device().galaxy.as_ref().expect("galaxy");
        galaxy.ambient_custom.clone()
    };
    // The session runs on threads of its own: a busy computer may not have taken the click in yet.
    let mut custom = custom_of(&rig);
    for _ in 0..200 {
        if !matches!(
            &custom,
            Reading::Value {
                value: WriteState::Confirmed(_),
                ..
            }
        ) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        rig.advance_ms(100);
        custom = custom_of(&rig);
    }
    // The fixture expects another set, so the session may already have given the write up;
    // either way the request carried the whole set.
    let Reading::Value {
        value: WriteState::Pending { requested, .. } | WriteState::NotConfirmed { requested, .. },
        ..
    } = custom
    else {
        panic!(
            "a write was made: {custom:?}; sent since the click: {:02x?}; still waiting: {}",
            &rig.written_chunks()[before..],
            rig.core().write_pending(id)
        );
    };
    assert_eq!(
        requested,
        AmbientCustom {
            enabled: false,
            left: 2,
            right: 3,
            tone: 2
        }
    );
}

#[test]
fn firmware_hides_custom_sliders() {
    // derived-doc: design/mock/index.html:1005-1007, :1085-1086, commit ad7aa27: a firmware that
    // does not report custom ambient sound gets only the switch row, with the reason.
    let page = ambient_of("galaxy_mock_firmware_derived.txt");
    assert_eq!(page.custom.switch.state, None);
    assert_eq!(page.custom.switch.sub.as_deref(), Some(NOT_REPORTED));
    assert_eq!(page.custom.sliders.len(), 0);
    let rig = Rig::state("galaxy-ambient.dark.firmware");
    assert_eq!(painted(&rig, NOT_REPORTED), 2, "custom and sidetone");
    assert_eq!(rig.sliders().len(), 0);
    for label in ["Left volume", "Right volume", "Tone"] {
        assert!(!rig.has(label), "{label}");
    }
    assert_eq!(rig.drawn_switches().len(), 0);
}

#[test]
fn sidetone_failed_line() {
    // derived-doc: design/mock/index.html:1024, :1087, commit ad7aa27: the On calls group's line.
    let rig = Rig::state("galaxy-ambient.dark.sidetone-failed");
    assert_eq!(
        rig.count(&format!("{NAME} did not confirm sidetone. Still off.")),
        1
    );
    assert!(rig.has("Try again"));
    assert_eq!(painted(&rig, "Hear yourself on calls"), 1);
}

#[test]
fn custom_failed_still_the_set() {
    // derived-doc: design/mock/index.html:1024, :958, commit ad7aa27: the line names the whole
    // set the earbuds last confirmed, and the sliders show that set, not the one asked for.
    let rig = Rig::state("galaxy-ambient.dark.custom-failed");
    assert_eq!(
        rig.count(&format!(
            "{NAME} did not confirm custom ambient sound. Still off, left 2, right 2, tone 2."
        )),
        1
    );
    assert!(rig.has("Try again"));
    let values: Vec<f64> = rig.sliders().iter().map(|s| s.2).collect();
    assert_eq!(values, [2.0, 2.0, 2.0]);
    assert_eq!(rig.count("2 of 4"), 3);
    assert!(rig.sliders().iter().all(|s| !s.1));
    let switches = rig.drawn_switches();
    let custom = switches
        .iter()
        .find(|s| s.title == "Custom ambient sound")
        .expect("the switch");
    assert!(!custom.on && !custom.pending);
}

#[test]
fn ambient_pending_keeps_the_confirmed_set() {
    // derived-doc: design/mock/index.html:1012, :1021-1023, commit ad7aa27: while the custom set
    // waits, the line says so, the switch is pending and the sliders are off.
    let rig = Rig::state("galaxy-ambient.dark.custom-pending");
    assert_eq!(
        rig.count(&format!(
            "Waiting for {NAME} to confirm custom ambient sound\u{2026}"
        )),
        1
    );
    let switches = rig.drawn_switches();
    let custom = switches
        .iter()
        .find(|s| s.title == "Custom ambient sound")
        .expect("the switch");
    assert!(custom.pending && !custom.on);
    // Left volume, right volume and tone (mock :1086): an empty list would pass `all`.
    assert_eq!(rig.sliders().len(), 3, "the three sliders are drawn");
    assert!(rig.sliders().iter().all(|s| s.1), "the sliders are off");
    assert!(disabled_switches(&rig).contains(&"Sidetone".to_owned()));
}

#[test]
fn setting_of_a_shown_set_is_the_set() {
    // The write a switch click makes is the set with the switch turned over.
    let page = ambient_of("galaxy_mock_base_derived.txt");
    let shown = page.custom.shown.expect("the set");
    assert_eq!(
        GalaxySetting::AmbientCustom(with_switch(shown)),
        GalaxySetting::AmbientCustom(AmbientCustom {
            enabled: true,
            left: 2,
            right: 2,
            tone: 2
        })
    );
}

#[cfg(feature = "snapshots")]
#[test]
fn galaxy_noise_ambient_states() {
    // Every state id of the checklist's noise and ambient rows, in both themes
    // (docs/galaxy-mock-checklist.md :95-118), against tests/snapshots/galaxy_<page>_<variant>_<theme>.png.
    let mut results = egui_kittest::SnapshotResults::new();
    for id in Rig::all_galaxy_state_ids() {
        let mut parts = id.split('.');
        let (Some(page), Some(theme)) = (parts.next(), parts.next()) else {
            continue;
        };
        if page != "galaxy-noise" && page != "galaxy-ambient" {
            continue;
        }
        let variant = parts.next().unwrap_or("default");
        let mut rig = Rig::state(&id);
        rig.snapshot(&format!("{}_{variant}_{theme}", page.replace('-', "_")));
        results.extend(rig.take_snapshot_results());
    }
}

/// A rig on the write `fixture`, whose `click` on `page` at 14:28:01 is given up at 14:28:07
/// (the session's 5 s wait), checked to offer "Try again" while connected; then the link drops
/// at 14:28:20 and the device stays away (rig at 14:28:30).
fn failed_then_dropped(fixture: &str, page: dc_app::route::SubPage, click: &str) -> Rig {
    let opts = ReplayOptions {
        disconnect_at_ms: Some(20_000),
        gone_at_ms: Some(20_000),
        ..ReplayOptions::default()
    };
    let mut rig = Rig::new(fixture, opts, ThemeMode::Dark);
    rig.at("14:28:01");
    rig.show(Screen::Sub(page));
    rig.click(click);
    rig.at("14:28:07");
    assert!(!rig.disabled("Try again"), "offered while connected");
    rig.at("14:28:30");
    rig
}

/// "Try again" is drawn disabled and a click on it sends nothing.
fn try_again_is_off(rig: &mut Rig) {
    // Every line's "Try again" is off, not only the first one's.
    assert!(rig.all_disabled("Try again"));
    // What an earlier write still sends is sent first.
    rig.advance_ms(1_000);
    let before = rig.written_chunks().len();
    assert!(rig.click_each("Try again") > 0);
    rig.advance_ms(1_000);
    assert_eq!(rig.written_chunks().len(), before, "nothing was sent");
}

// Plan :727, mock :1012, :1024. Review wb-app I3: on Noise and Ambient a "Try again" whose click
// was already dropped while the link is down is now also drawn disabled.
#[test]
fn noise_and_ambient_try_again_are_off_after_the_link_drops() {
    for (fixture, page, click) in [
        (
            "galaxy_mock_write_detect_never_derived.txt",
            SubPage::GalaxyNoise,
            "Voice detection",
        ),
        (
            "galaxy_mock_write_sidetone_never_derived.txt",
            SubPage::GalaxyAmbient,
            "Sidetone",
        ),
    ] {
        let mut rig = failed_then_dropped(fixture, page, click);
        try_again_is_off(&mut rig);
    }
}
