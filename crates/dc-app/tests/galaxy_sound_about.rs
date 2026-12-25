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

/// The line under the presets while equalizer changes are turned off (galaxy-rf-hotfix: the id
/// BudsLink uses for them, 0x56, is Samsung's RF test command).
const EQ_OFF: &str =
    "Equalizer changes are turned off in this version while a safety fix is checked.";

/// Whether the last frame painted a text containing `text` (a row's title, line and value are
/// painted, not labelled widgets).
fn shows(rig: &Rig, text: &str) -> bool {
    rig.painted_texts().iter().any(|(t, ..)| t.contains(text))
}

fn sound(variant: &str) -> Rig {
    Rig::state(&format!("galaxy-sound.dark{variant}"))
}

/// The Sound page of a model that has no scene of its own, live.
fn sound_of(fixture: &str) -> Rig {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:28:01");
    rig.show(Screen::Sub(SubPage::GalaxySound));
    rig
}

/// The Sound page of the Buds3 FE, whose equalizer changes stay turned off (`send_gate.rs`: one
/// source for that model).
fn sound_with_presets_off() -> Rig {
    sound_of("galaxy_mock_buds3fe_derived.txt")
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
        // send_gate.rs: two sources agree on the Buds Pro's equalizer, so it can be changed.
        assert!(!rig.disabled(p), "{p}");
    }
    assert!(!shows(&rig, EQ_OFF), "{:?}", rig.painted_texts());
    // Nobody is known to have tried the presets on this model, and the group itself says so.
    assert!(rig.has(
        "Galaxy Buds Pro has presets only. There are no band sliders. As far as we know, nobody has tried the equalizer on \
         this model yet. A change counts only when the earbuds confirm it."
    ));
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
    // the sidebar and the notes may name Device Center
    for (text, _, _) in rig.painted_texts() {
        let text = text.replace("Device Center", "");
        assert!(
            !text.contains("Centre") && !text.contains("Center"),
            "{text}"
        );
    }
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

// engineering rule A5: Try again is the user's own click and sends one request. (Converted from
// the equalizer version: the Sound page's only writable control is now the balance slider.)
#[test]
fn bal_try_again_sends_one_request() {
    let mut rig = balance_written("14:28:07");
    let id = rig.device().id;
    assert!(!rig.core().write_pending(id));
    let sets = |rig: &Rig| {
        rig.written_chunks()
            .iter()
            .filter(|c| c.get(3) == Some(&0x8F))
            .count()
    };
    let before = sets(&rig);
    assert_eq!(before, 1, "the first write");
    rig.click("Try again");
    assert!(rig.core().write_pending(id));
    rig.advance_ms(500);
    assert_eq!(sets(&rig), before + 1, "exactly one more request");
}

/// A rig on the balance fixture whose write at 14:28:01 is given up at 14:28:07 (the session's
/// 5 s wait), checked to offer "Try again" while connected; then the link drops at 14:28:20 and
/// the device stays away (rig at 14:28:30).
fn balance_failed_then_dropped() -> Rig {
    let opts = ReplayOptions {
        disconnect_at_ms: Some(20_000),
        gone_at_ms: Some(20_000),
        ..ReplayOptions::default()
    };
    let mut rig = Rig::new(
        "galaxy_mock_write_bal_never_derived.txt",
        opts,
        ThemeMode::Dark,
    );
    rig.at("14:28:01");
    rig.show(Screen::Sub(SubPage::GalaxySound));
    let held = rig.drag_nth_slider_to_max(0);
    rig.release_at(held);
    rig.at("14:28:07");
    assert!(!rig.disabled("Try again"), "offered while connected");
    rig.at("14:28:30");
    rig
}

// Plan :727, mock :1012, :1024. Review wb-app I3 (a): the balance write was not confirmed, then
// the link dropped; the line stays, its "Try again" is off and a click on it sends nothing.
#[test]
fn bal_try_again_is_off_after_the_link_drops() {
    let mut rig = balance_failed_then_dropped();
    assert!(shows(&rig, "did not confirm stereo balance"));
    assert!(rig.all_disabled("Try again"));
    rig.advance_ms(1_000);
    let before = rig.written_chunks().len();
    assert!(rig.click_each("Try again") > 0);
    rig.advance_ms(1_000);
    assert_eq!(rig.written_chunks().len(), before, "nothing was sent");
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
    // The balance's line and the low latency row (G128) each carry it; the presets, which can be
    // changed on this model, say it in their own line.
    let n = rig
        .painted_texts()
        .iter()
        .filter(|(t, ..)| t.contains("as of 14:29"))
        .count();
    assert_eq!(n, 2, "{:?}", rig.painted_texts());
    assert!(shows(&rig, "Preset from 14:29"));
    let live = sound("");
    assert!(!shows(&live, "as of"), "{:?}", live.painted_texts());
}

// galaxy-rf-hotfix: every preset is drawn off, none is waiting for the device (no dashes), and
// the confirmed one is on.
#[test]
fn presets_are_drawn_off_and_none_is_pending() {
    let rig = sound_with_presets_off();
    assert!(shows(&rig, EQ_OFF), "{:?}", rig.painted_texts());
    let (presets, dashes) = drawn(&rig);
    assert_eq!(presets.len(), 6);
    for p in &presets {
        assert!(!p.enabled, "{} is off", p.label);
        assert!(!p.pending, "{}", p.label);
        assert_eq!(p.on, p.label == "Dynamic", "{}", p.label);
    }
    assert!(dashes.is_empty(), "no dashed outline: nothing is waiting");
}

// galaxy-rf-hotfix, rule A5: equalizer changes are turned off, so a click on a preset is not an
// `Intent::Write`: nothing reaches the wire (BudsLink's equalizer id, 0x56, is Samsung's RF test
// command), the preset is not on, and the confirmed one stays on.
#[test]
fn a_preset_click_sends_nothing() {
    let mut rig = sound_with_presets_off();
    let before = rig.written_chunks().len();
    let id = rig.device().id;
    rig.click("Bass boost");
    rig.advance_ms(10);
    assert_eq!(rig.written_chunks().len(), before, "nothing was written");
    assert!(!rig.core().write_pending(id));
    assert_eq!(rig.selected("Bass boost"), Some(false));
    assert_eq!(rig.selected("Dynamic"), Some(true));
}

// ---- the presets and low latency where dc-api takes them (G130, G128) ----
//
// provenance: derived-doc: design/mock/index.html `gxEq` and `gxLatency` (scenes `galaxy-eq*` and
// `galaxy-latency*`) and design/mock/NOTES.md "Galaxy settings not in the app yet", approved
// 2026-12-21. The models are the fixtures' (gen_galaxy.py `RECORDED`).

const GAMES_NOTE: &str = "Samsung makes this for its own phones and tablets. On this computer the delay may stay the same.";

/// The writes of message `id` the app sent (a standard frame's id is its fourth byte).
fn sent(rig: &Rig, id: u8) -> usize {
    rig.written_chunks()
        .iter()
        .filter(|c| c.get(3) == Some(&id))
        .count()
}

#[test]
fn presets_that_can_be_set_are_enabled_and_say_what_is_confirmed() {
    let rig = sound(".eq");
    for p in PRESETS {
        assert!(!rig.disabled(p), "{p}");
        assert_eq!(rig.selected(p), Some(p == "Dynamic"), "{p}");
    }
    assert!(shows(&rig, "Dynamic \u{b7} confirmed by the device"));
    assert!(!shows(&rig, EQ_OFF));
    assert!(!shows(&rig, "dcx"), "the interim line is gone");
    assert!(shows(
        &rig,
        "Galaxy Buds2 Pro has presets only. There are no band sliders."
    ));
}

#[test]
fn a_preset_waits_and_the_confirmed_one_stays_on() {
    let rig = sound(".eq-pending");
    assert!(shows(
        &rig,
        "Waiting for Galaxy Buds2 Pro to confirm Bass boost\u{2026}"
    ));
    let (presets, dashes) = drawn(&rig);
    for p in &presets {
        assert_eq!(p.on, p.label == "Dynamic", "{}", p.label);
        assert_eq!(p.pending, p.label == "Bass boost", "{}", p.label);
        assert!(!p.enabled, "{}", p.label);
    }
    assert!(
        !dashes.is_empty(),
        "the waiting preset has the dashed outline"
    );
    assert_eq!(sent(&rig, 0x86), 1);
}

#[test]
fn a_preset_not_confirmed_offers_try_again_which_sends_one_request() {
    let mut rig = sound(".eq-failed");
    assert!(shows(
        &rig,
        "Galaxy Buds2 Pro did not confirm Bass boost. Still on Dynamic."
    ));
    assert_eq!(rig.selected("Dynamic"), Some(true));
    assert_eq!(rig.count("Try again"), 1);
    assert_eq!(sent(&rig, 0x86), 1, "no silent retry");
    rig.click("Try again");
    rig.advance_ms(500);
    assert_eq!(sent(&rig, 0x86), 2, "exactly one more request");
}

#[test]
fn a_preset_from_before_the_link_dropped_is_dated_and_off() {
    let rig = sound(".eq-stale");
    assert!(shows(
        &rig,
        "Preset from 14:29 \u{b7} controls are off while disconnected"
    ));
    assert!(!shows(&rig, "confirmed by the device"));
    for p in PRESETS {
        assert!(rig.disabled(p), "{p}");
    }
}

// The approved unrecognised line (mock :1082); a preset can still be picked over it.
#[test]
fn an_unrecognised_preset_selects_none_and_can_be_replaced() {
    let rig = sound(".eq-unrec");
    assert!(shows(
        &rig,
        "Equalizer: unrecognised value (9). No preset is selected."
    ));
    for p in PRESETS {
        assert_eq!(rig.selected(p), Some(false), "{p}");
        assert!(!rig.disabled(p), "{p}");
    }
}

/// The low latency switch the page drew, as (on, pending, enabled).
fn latency_switch(rig: &Rig) -> Option<(bool, bool, bool)> {
    rig.drawn_switches()
        .into_iter()
        .rfind(|s| s.title == "Low latency")
        .map(|s| (s.on, s.pending, s.enabled))
}

#[test]
fn low_latency_is_a_switch_where_it_can_be_set() {
    for (variant, on) in [(".latency", false), (".latency-on", true)] {
        let rig = sound(variant);
        assert_eq!(latency_switch(&rig), Some((on, false, true)), "{variant}");
        for text in ["Games", "Less audio delay, for games", GAMES_NOTE] {
            assert!(shows(&rig, text), "{variant}: {text}");
        }
    }
}

#[test]
fn low_latency_waits_then_offers_try_again_which_sends_one_request() {
    let rig = sound(".latency-pending");
    assert_eq!(
        latency_switch(&rig),
        Some((false, true, false)),
        "still the confirmed value"
    );
    assert!(shows(
        &rig,
        "Waiting for Galaxy Buds2 Pro to confirm low latency\u{2026}"
    ));
    let mut rig = sound(".latency-failed");
    assert_eq!(latency_switch(&rig), Some((false, false, true)));
    assert!(shows(
        &rig,
        "Galaxy Buds2 Pro did not confirm low latency. Still off."
    ));
    assert_eq!(sent(&rig, 0x85), 1, "no silent retry");
    rig.click("Try again");
    rig.advance_ms(500);
    assert_eq!(sent(&rig, 0x85), 2, "exactly one more request");
}

#[test]
fn stale_low_latency_is_off_limits_and_dated() {
    let rig = sound(".latency-stale");
    assert_eq!(latency_switch(&rig), Some((true, false, false)));
    assert!(shows(
        &rig,
        "Less audio delay, for games \u{b7} as of 14:29"
    ));
}

#[test]
fn low_latency_that_was_not_answered_is_a_dash_and_no_switch() {
    let rig = sound(".latency-noanswer");
    assert_eq!(latency_switch(&rig), None);
    assert!(shows(&rig, "Low latency"));
    assert!(shows(&rig, "The earbuds did not answer"));
}

// The Buds Pro takes both changes (dc-protocol send_gate.rs: two separate sources for each): one
// click sends one request, and the confirmed preset stays on until the earbuds answer.
#[test]
fn the_buds_pro_takes_a_preset_and_low_latency() {
    let mut rig = sound("");
    assert_eq!(latency_switch(&rig), Some((false, false, true)));
    rig.click("Bass boost");
    rig.advance_ms(10);
    assert_eq!(sent(&rig, 0x86), 1);
    assert_eq!(rig.selected("Dynamic"), Some(true));
    let mut rig = sound("");
    rig.click("Low latency");
    rig.advance_ms(10);
    assert_eq!(sent(&rig, 0x85), 1);
}

// Read-only on the Buds4 Pro (dc-protocol send_gate.rs: one source): the value, dc-api's own
// reason (`GalaxyRefusal::NotSupportedYet`) and no switch.
#[test]
fn low_latency_of_the_buds4_pro_is_a_value_with_its_reason() {
    let rig = sound_of("galaxy_mock_buds4pro_derived.txt");
    assert_eq!(latency_switch(&rig), None);
    assert!(shows(&rig, "Low latency"));
    assert!(shows(
        &rig,
        "Device Center cannot change this setting on Galaxy Buds4 Pro yet."
    ));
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
        for v in ["", "noreply", "unrec", "invalid", "stale"] {
            pair(&mut results, "sound", v);
        }
        for v in [
            "eq",
            "eq-pending",
            "eq-failed",
            "eq-stale",
            "eq-unrec",
            "latency",
            "latency-on",
            "latency-pending",
            "latency-failed",
            "latency-stale",
            "latency-noanswer",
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

// derived-doc: design/mock/index.html:306 and :425-426, commit 49b3c2b (P0-7): `.mode span` is
// `white-space: nowrap` with an ellipsis, `.modes.six .mode` is 38 high with `padding: 0 2px` and
// 12.5 px labels, and a `.mode` clips at its own cell. At the 720 pt minimum window the six preset
// labels stay on one line, inside their own cell, and the cells do not overlap.
#[test]
fn the_six_presets_keep_one_line_labels_inside_their_cells_at_720() {
    let mut rig = sound("");
    for width in [720.0, 900.0, 1140.0] {
        rig.resize(width, 780.0, 1.0);
        let cells: Vec<egui::Rect> = PRESETS.iter().map(|p| rig.rect_of(p)).collect();
        for pair in cells.windows(2) {
            assert!(pair[0].right() <= pair[1].left(), "{width}: {pair:?}");
        }
        let texts = rig.painted_text_boxes();
        for (label, cell) in PRESETS.iter().zip(&cells) {
            let (_, rect, rows) = texts
                .iter()
                .find(|(t, r, _)| t == label && cell.intersects(*r))
                .unwrap_or_else(|| panic!("{width}: {label} is not drawn in its cell {cell:?}"));
            assert_eq!(*rows, 1, "{width}: {label} wraps");
            assert!(
                cell.contains_rect(*rect),
                "{width}: {label} {rect:?} leaves {cell:?}"
            );
        }
    }
}
