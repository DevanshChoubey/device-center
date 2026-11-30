//! The Galaxy Sound and About sub pages (Galaxy Task 7).
//!
//! Provenance: every text is the approved mock's, `design/mock/index.html` at commit ad7aa27, at
//! the line each test names (`derived-doc`); the sessions are the generated fixtures
//! `fixtures/galaxy_mock_*_derived.txt` (`derived-upstream`, BudsLink `galaxyBudsSocket.js` at
//! c7d169b, via `gen_galaxy.py`). Nothing here is output of the code under test.

#![expect(
    clippy::float_cmp,
    clippy::wildcard_enum_match_arm,
    reason = "test code: a missing widget must stop the test; slider values are exact small \
              integers; the shape walk keeps only the dashes"
)]

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::SubPage;
use dc_app::screens::galaxy_sub::sound::{DrawnPreset, drawn_presets};
use dc_app::theme::tokens::{GALAXY_TONE, Material, palette};
use rig::{Rig, Screen, ThemeMode};

/// The mock's six presets, left to right (mock :932 `EQL`, :1082).
const PRESETS: [&str; 6] = [
    "Off (flat)",
    "Bass boost",
    "Soft",
    "Dynamic",
    "Clear",
    "Treble boost",
];

/// Whether the last frame painted a text containing `text` (a row's title, line and value are
/// painted, not labelled widgets).
fn shows(rig: &Rig, text: &str) -> bool {
    rig.painted_texts().iter().any(|(t, ..)| t.contains(text))
}

fn sound(variant: &str) -> Rig {
    Rig::state(&format!("galaxy-sound.dark{variant}"))
}

/// A rig on the balance fixture that never confirms, at the Sound page, 14:28:01 (the write is at
/// t = 1000 ms), with the slider dragged to its end and let go, then at `at`.
fn balance_written(at: &str) -> Rig {
    let mut rig = Rig::new(
        "galaxy_mock_write_bal_never_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:01");
    rig.show(Screen::Sub(SubPage::GalaxySound));
    let held = rig.drag_nth_slider_to_max(0);
    rig.release_at(held);
    rig.at(at);
    rig
}

// mock :1082: six presets in the order of EQL (mock :932), Dynamic on (mock :515-522 values), and
// the footnote under the group.
#[test]
fn six_presets_in_mock_order() {
    let rig = sound("");
    let lefts: Vec<f32> = PRESETS.iter().map(|p| rig.rect_of(p).left()).collect();
    assert!(lefts.windows(2).all(|w| w[0] < w[1]), "{lefts:?}");
    for p in PRESETS {
        assert_eq!(rig.selected(p), Some(p == "Dynamic"), "{p}");
        // mock :382 `.modes.six .mode { height: 38px }`
        assert_eq!(rig.rect_of(p).height(), 38.0, "{p}");
        assert!(!rig.disabled(p), "{p}");
    }
    assert!(rig.has("Galaxy Buds Pro has presets only. There are no band sliders."));
    assert!(shows(&rig, "Equalizer"), "the group title");
}

// mock :1082 `gunrec("eq")` with UNREC eq 9 (mock :936).
#[test]
fn eq_unrecognised_no_preset_on() {
    let rig = sound(".unrec");
    for p in PRESETS {
        assert_eq!(rig.selected(p), Some(false), "{p}");
    }
    assert!(rig.has("Equalizer: unrecognised value (9). No preset is selected."));
}

// mock :1082 `gnote("eq")`, :1009 (no answer to the extended status).
#[test]
fn eq_noreply_disables_presets() {
    let rig = sound(".noreply");
    assert!(rig.has("The earbuds did not answer. Equalizer: \u{2014}"));
    for p in PRESETS {
        assert!(rig.disabled(p), "{p}");
        assert_eq!(rig.selected(p), Some(false), "{p}");
    }
}

// spec §4.1 at ad7aa27; mock :1083 `gunrec("bal")` with `invalid` bal 40 (mock :936).
#[test]
fn balance_out_of_range_is_a_dash_and_no_slider() {
    let rig = sound(".invalid");
    assert!(shows(&rig, "Left to right"));
    assert!(shows(&rig, "Out of range (40)"));
    assert!(shows(&rig, "\u{2014}"));
    assert!(rig.sliders().is_empty(), "no slider is drawn");
}

// mock :1083: `${g.bal} of 32`, no centre mark; bal 16 in the base fixture (mock :515-522).
#[test]
fn balance_shows_n_of_32_no_centre() {
    let rig = sound("");
    assert!(rig.has("16 of 32"));
    assert!(!rig.has("Centre") && !rig.has("Center"));
    let sliders = rig.sliders();
    assert_eq!(sliders.len(), 1);
    assert_eq!(sliders[0].2, 16.0);
    assert!(!sliders[0].1, "enabled");
}

/// One frame of the Sound page on a bare context, with its drawn presets and the dashes it
/// painted (a stroke 2 wide in the Galaxy tone).
fn drawn(rig: &Rig) -> (Vec<DrawnPreset>, Vec<egui::Rect>) {
    fn walk(shape: &egui::Shape, out: &mut Vec<egui::Rect>) {
        match shape {
            egui::Shape::Vec(inner) => inner.iter().for_each(|s| walk(s, out)),
            egui::Shape::LineSegment { points, stroke }
                if stroke.width == 2.0 && stroke.color == GALAXY_TONE =>
            {
                out.push(egui::Rect::from_two_pos(points[0], points[1]));
            }
            egui::Shape::Path(p)
                if p.stroke.width == 2.0
                    && p.stroke.color == egui::epaint::ColorMode::Solid(GALAXY_TONE) =>
            {
                out.push(egui::Rect::from_points(&p.points));
            }
            _ => {}
        }
    }
    let ctx = egui::Context::default();
    dc_app::theme::fonts::install(&ctx);
    let pal = palette(ThemeMode::Dark, Material::Solid);
    let mut svgs = dc_app::paint::svg::Svgs::default();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(700.0, 1200.0),
        )),
        ..egui::RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        dc_app::screens::galaxy_sub::sound::show(ui, rig.core(), rig.device(), &mut svgs, &pal);
    });
    output.textures_delta.clear();
    let mut dashes = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut dashes);
    }
    (drawn_presets(&ctx), dashes)
}

// mock :267 `.mode.pending { outline: 2px dashed var(--tone) }`, :373 (a pending preset keeps
// full opacity), :1082 `gTarget("eq", k)`: the asked-for preset is dashed, the confirmed one
// stays on.
#[test]
fn eq_pending_dashed_outline() {
    let rig = sound(".eq-pending");
    let (presets, dashes) = drawn(&rig);
    assert_eq!(presets.len(), 6);
    for p in &presets {
        assert_eq!(p.pending, p.label == "Bass boost", "{}", p.label);
        assert_eq!(p.on, p.label == "Dynamic", "{}", p.label);
        assert!(
            !p.enabled || p.label == "never",
            "{} is off while a write waits",
            p.label
        );
        let has_dash = dashes.iter().any(|d| p.rect.contains_rect(*d));
        assert_eq!(has_dash, p.pending, "dashes in {}", p.label);
    }
    assert!(rig.has("Waiting for Galaxy Buds Pro to confirm equalizer\u{2026}"));
}

// mock :1023 (gMsg), :1018 GN: after the wait the page says so and the confirmed value stays.
#[test]
fn eq_failed_still_dynamic() {
    let rig = sound(".eq-failed");
    assert!(rig.has("Galaxy Buds Pro did not confirm equalizer. Still Dynamic."));
    assert!(rig.has("Try again"));
    assert_eq!(rig.selected("Dynamic"), Some(true));
    assert_eq!(rig.selected("Bass boost"), Some(false));
}

// engineering rule A5: Try again is the user's own click and sends one request.
#[test]
fn eq_try_again_sends_one_request() {
    let mut rig = sound(".eq-failed");
    let id = rig.device().id;
    assert!(!rig.core().write_pending(id));
    rig.click("Try again");
    assert!(rig.core().write_pending(id));
}

// mock :1023, GN :944: the slider is off while the write waits.
#[test]
fn bal_pending_slider_disabled() {
    let rig = balance_written("14:28:02");
    assert!(rig.has("Waiting for Galaxy Buds Pro to confirm stereo balance\u{2026}"));
    let sliders = rig.sliders();
    assert_eq!(sliders.len(), 1);
    assert!(sliders[0].1, "disabled");
    assert_eq!(sliders[0].2, 16.0, "the confirmed value, not the asked one");
    for p in PRESETS {
        assert!(
            rig.disabled(p),
            "{p}: every control is off while a write waits"
        );
    }
}

// mock :1024: after the wait, "Still 16 of 32" (the value read at render time) and Try again.
#[test]
fn bal_failed_still() {
    let rig = balance_written("14:28:07");
    assert!(rig.has("Galaxy Buds Pro did not confirm stereo balance. Still 16 of 32."));
    assert!(rig.has("Try again"));
    assert_eq!(rig.sliders()[0].2, 16.0);
}

// mock :1082-1083 with the link dropped: every control is off, nothing reads as live.
#[test]
fn sound_stale_presets_disabled() {
    let rig = sound(".stale");
    for p in PRESETS {
        assert!(rig.disabled(p), "{p}");
    }
    let sliders = rig.sliders();
    assert_eq!(sliders.len(), 1);
    assert!(sliders[0].1, "the slider is disabled");
}

// derived-doc: design/mock/index.html:1032 (`isLiveish`) and :1045 (" · as of 14:29" for a lost
// link), the same marking as the Noise and Controls pages (`galaxy_controls.rs`): a value from
// before the link dropped says when it was last read, and a live page says nothing of the kind.
#[test]
fn sound_stale_values_say_as_of() {
    let rig = sound(".stale");
    assert!(shows(&rig, "as of 14:29"), "{:?}", rig.painted_texts());
    // The equalizer's line and the balance's line each carry it.
    let n = rig
        .painted_texts()
        .iter()
        .filter(|(t, ..)| t.contains("as of 14:29"))
        .count();
    assert_eq!(n, 2, "{:?}", rig.painted_texts());
    let live = sound("");
    assert!(!shows(&live, "as of"), "{:?}", live.painted_texts());
}

// derived-upstream: fixtures/galaxy_mock_write_eq_never_derived.txt line `1000 out fd 04 00 56 01
// 38 b4 dd` (BudsLink galaxyBudsSocket.js at c7d169b; `gen_galaxy.py` `eq` write of "Bass boost"):
// a click on a preset is an `Intent::Write` that reaches the wire as that frame, and the preset
// is not on until the device says so (rule A5).
#[test]
fn a_preset_click_writes_that_preset_and_is_not_on_until_confirmed() {
    let mut rig = Rig::new(
        "galaxy_mock_write_eq_never_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:01");
    rig.show(Screen::Sub(SubPage::GalaxySound));
    let before = rig.written_chunks().len();
    rig.click("Bass boost");
    rig.advance_ms(10);
    let sent = rig.written_chunks();
    assert!(
        sent[before..].contains(&vec![0xfd, 0x04, 0x00, 0x56, 0x01, 0x38, 0xb4, 0xdd]),
        "{:02x?}",
        &sent[before..]
    );
    assert_eq!(rig.selected("Bass boost"), Some(false), "no optimistic UI");
    assert_eq!(rig.selected("Dynamic"), Some(true));
}

/// The texts the Galaxy About page paints for the rig's device. The page is drawn through
/// `galaxy_sub::show` itself: the shell sends About to it only once `galaxy::owns` is true (the
/// device page task), so a rig state would still show the Sony page.
fn about_texts(rig: &Rig) -> Vec<String> {
    rig::painted_screen(ThemeMode::Dark, |ui, svgs, pal| {
        dc_app::screens::galaxy_sub::show(ui, rig.core(), rig.device(), SubPage::About, svgs, pal);
    })
    .texts
}

fn about(fixture: &str) -> Vec<String> {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:28:02");
    about_texts(&rig)
}

// mock :1091: firmware not pushed yet.
#[test]
fn about_firmware_not_reported_yet() {
    let texts = about("galaxy_mock_nofw_derived.txt");
    let drawn = |t: &str| texts.iter().any(|x| x == t);
    assert!(drawn("Firmware"));
    assert!(drawn("\u{2014}"));
    assert!(drawn(
        "Not reported yet. The earbuds send it a moment after connecting."
    ));
    assert!(drawn(
        "Firmware updates are done in the maker's app for now."
    ));
}

// mock :1091, :1041: Model and Firmware and the footnote.
#[test]
fn about_has_model_firmware_and_footnote() {
    let texts = about("galaxy_mock_base_derived.txt");
    let drawn = |t: &str| texts.iter().any(|x| x == t);
    assert!(drawn("About") && drawn("Model") && drawn("Firmware"));
    assert!(drawn("Samsung Galaxy Buds Pro"));
    assert!(!texts.iter().any(|t| t.contains("Not reported yet")));
    assert!(drawn(
        "Firmware updates are done in the maker's app for now."
    ));
}

// mock :1076: a state that replaces the settings shows the device page's About group only.
#[test]
fn about_in_gs_state_is_device_about() {
    let texts = about("galaxy_mock_busy_derived.txt");
    let drawn = |t: &str| texts.iter().any(|x| x == t);
    assert!(drawn("About") && drawn("Model") && drawn("Firmware"));
    assert!(drawn("Another app has the control channel"));
    assert!(drawn("Samsung Galaxy Buds Pro"));
    assert!(!drawn(
        "Firmware updates are done in the maker's app for now."
    ));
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

// Plan :727 ("While any write waits, every control on every Galaxy page is disabled"), mock
// :1012, :1024. Review wb-app I3 (a): the equalizer write was not confirmed, then the link
// dropped; the line stays, its "Try again" is off.
#[test]
fn eq_try_again_is_off_after_the_link_drops() {
    let mut rig = failed_then_dropped(
        "galaxy_mock_write_eq_never_derived.txt",
        SubPage::GalaxySound,
        "Bass boost",
    );
    assert!(shows(&rig, "did not confirm equalizer"));
    try_again_is_off(&mut rig);
}

// Plan :727, mock :1236. Review wb-app I3 (b): the equalizer was not confirmed and a balance
// write waits.
#[test]
fn eq_try_again_is_off_while_another_write_waits() {
    let mut rig = sound(".eq-failed");
    assert!(!rig.disabled("Try again"));
    let held = rig.drag_nth_slider_to_max(0);
    rig.release_at(held);
    let id = rig.device().id;
    assert!(rig.core().write_pending(id), "the balance write waits");
    assert!(rig.all_disabled("Try again"));
    // The equalizer's SET frame (id 0x56, derived-upstream: the eq-never fixture's out frame).
    let eq_sets = |rig: &Rig| {
        rig.written_chunks()
            .iter()
            .filter(|c| c.get(3) == Some(&0x56))
            .count()
    };
    let before = eq_sets(&rig);
    // Clicked while the balance write still waits: time does not move between the two.
    assert!(rig.click_each("Try again") > 0);
    assert!(
        rig.core().write_pending(id),
        "the balance write still waits"
    );
    rig.advance_ms(1_000);
    assert_eq!(eq_sets(&rig), before, "no equalizer request was sent");
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    fn pair(results: &mut egui_kittest::SnapshotResults, page: &str, variant: &str) {
        for theme in ["dark", "light"] {
            let id = if variant.is_empty() {
                format!("galaxy-{page}.{theme}")
            } else {
                format!("galaxy-{page}.{theme}.{variant}")
            };
            let mut rig = Rig::state(&id);
            let name = if variant.is_empty() { "live" } else { variant };
            rig.snapshot(&format!("galaxy_{page}_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }

    #[test]
    fn sound_states() {
        let mut results = egui_kittest::SnapshotResults::new();
        for v in [
            "",
            "noreply",
            "unrec",
            "invalid",
            "stale",
            "eq-pending",
            "eq-failed",
        ] {
            pair(&mut results, "sound", v);
        }
    }

    #[test]
    fn about_states() {
        let mut results = egui_kittest::SnapshotResults::new();
        for v in ["", "nofw", "busy"] {
            pair(&mut results, "about", v);
        }
    }
}
