//! OPPO-family devices through the app's pages.
//!
//! A Realme Buds Air 7: its page has its settings as the session read them (the rows drawn for the
//! Realme models at the owner's request on 2026-12-16, G105). Its session is
//! `fixtures/oppo_air7_init_derived.txt`, a copy of
//! `crates/dc-api/tests/fixtures/oppo_air7_init_derived.txt` (derived-upstream, opoBudsSocket.js,
//! c7d169b; levels 72, 65 and 40 and the settings are synthetic inputs named in its header: noise
//! cancelling high, EQ deep bass, game mode off and the other switches on).
//!
//! A `OnePlus` Nord Buds 4: the settings page of the approved mock (design/mock/index.html
//! `pageOppo`, approved by the owner on 2026-12-16 as drawn in a8fd67f; gap G105). Its sessions
//! are `fixtures/oppo_nord4_*_derived.txt`, laid out by hand from the Nord Buds 4 script of
//! `crates/dc-api/src/session/oppo/tests/nord.rs` (derived-private, PN-OPPO-27 and
//! PN-OPPO-28; the values are the mock's Trail Buds, synthetic). Every expected text is the mock's;
//! every other expectation is our rules A1, A5 and A10, not output of the app.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::{Route, SubPage};
use dc_app::view::labels::ModeStatus;
use dc_core::{Freshness, LinkState, Reading, WriteState};
use egui::accesskit::Role;
use rig::{Rig, Screen, ThemeMode};

/// What a CLI-only page says in place of the settings.
const NOTICE: &str = "Settings for this model aren't in the app yet; use the `dcx` CLI";
/// Why dual connection is read only while the capabilities are not read, on a `OnePlus` page.
const ONEPLUS_DUAL_LINE: &str = "The earbuds have not said yet how they switch it, so Device Center only shows it. You can change it in the OnePlus app.";
/// The same, on a Realme page.
const REALME_DUAL_LINE: &str = "The earbuds have not said yet how they switch it, so Device Center only shows it. You can change it in the Realme app.";

fn air7() -> Rig {
    let mut rig = Rig::new(
        "oppo_air7_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig
}

#[test]
fn buds_air_7_page_has_its_settings() {
    let mut rig = air7();
    rig.show(Screen::Home);
    assert!(rig.has("Studio Cans"), "the device is listed");
    rig.show(Screen::Device);
    assert!(rig.has("Studio Cans"));
    assert!(!rig.has(NOTICE), "the settings in place of the notice");
    assert_eq!(
        rig.drawn_mode_status(),
        line("Noise cancelling, high \u{b7} confirmed by the device")
    );
    assert_eq!(rig.selected("High"), Some(true));
    assert_eq!(rig.selected("Deep bass"), Some(true));
    assert_eq!(rig.selected("Clear bass"), Some(false));
    assert!(!rig.switch_on("Game mode"));
    for on in [
        "In-ear detection",
        "Spatial audio",
        "Wind noise reduction",
        "Auto answer",
    ] {
        assert!(rig.switch_on(on), "{on}");
    }
    assert_eq!(
        rig.sub_of("Dual connection").as_deref(),
        Some(REALME_DUAL_LINE)
    );
    assert!(rig.has("Realme Buds Air 7"), "the model, with its brand");
    // the battery the session read: the init levels 72, 65 and 40, then the fixture's push at
    // 900 ms (left 71); the app draws the number and the percent sign as two texts
    let shown: Vec<String> = rig.painted_texts().into_iter().map(|t| t.0).collect();
    for (value, part) in [("71", "Left"), ("65", "Right · charging"), ("40", "Case")] {
        let at = shown.iter().position(|t| t == value);
        assert!(at.is_some(), "{value} for {part}: {shown:?}");
        assert!(shown.iter().any(|t| t == part), "{part}: {shown:?}");
    }
    // no control of a Sony or Galaxy page is drawn for it
    for text in ["Listening mode", "Equalizer", "DSEE", "Speak-to-Chat"] {
        assert!(!rig.has(text), "{text} is on the page");
    }
    assert_eq!(rig.sliders().len(), 3, "low, middle and high tones");
}

// `oppo-t310`: the three bass levels at the end of the sound rows, on the Air 7 as well.
#[cfg(feature = "snapshots")]
#[test]
fn three_bass_levels_look_as_drawn() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (mode, theme) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        let mut rig = Rig::new("oppo_air7_init_derived.txt", ReplayOptions::default(), mode);
        rig.at("14:28:02");
        rig.show(Screen::Device);
        rig.scroll(640.0);
        assert!(rig.has("Middle tones"));
        rig.snapshot(&format!("oppo_air7_bass_{theme}"));
        results.extend(rig.take_snapshot_results());
    }
}

fn nord(fixture: &str) -> Rig {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:28:01");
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

// `oppo`: the push at 900 ms put the earbuds on noise cancelling, auto.
#[test]
fn nord_buds_4_page_has_its_settings() {
    let rig = nord("oppo_nord4_init_derived.txt");
    assert!(rig.has("Trail Buds"));
    assert!(rig.has("OnePlus Nord Buds 4"));
    assert!(!rig.has(NOTICE), "the settings in place of the notice");
    for text in [
        "Noise control",
        "Noise cancelling level",
        "Sound",
        "EQ preset",
        "Spatial audio",
        "Dynamic bass",
        "Controls",
        "In-ear detection",
        "Dual connection",
        "Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried these changes on this model yet: the bass level and dynamic bass. They come from the maker's own list for this model. A change counts only when the earbuds confirm it.",
        "About",
    ] {
        assert!(rig.has(text), "{text}");
    }
    // Since 2026-12-26 a switch, by the maker's own list (`guard::official`).
    assert!(!rig.switch_on("Dynamic bass"));
    // a row's line is the description of its title
    for (title, sub) in [
        (
            "In-ear detection",
            "The earbuds pause music when one comes out",
        ),
        ("Dual connection", ONEPLUS_DUAL_LINE),
    ] {
        assert_eq!(rig.sub_of(title).as_deref(), Some(sub), "{title}");
    }
    assert_eq!(
        rig.drawn_mode_status(),
        line("Noise cancelling, auto \u{b7} confirmed by the device")
    );
    assert_eq!(rig.selected("Noise Cancelling"), Some(true));
    assert_eq!(rig.selected("Transparency"), Some(false));
    assert_eq!(rig.selected("Auto"), Some(true));
    assert_eq!(rig.selected("Balanced"), Some(true));
    assert_eq!(rig.selected("Vocal"), Some(false));
    assert!(!rig.switch_on("Spatial audio"));
    assert!(rig.switch_on("In-ear detection"));
    // no control of a Sony or Galaxy page is drawn for it
    for text in ["Listening mode", "Equalizer", "DSEE", "Speak-to-Chat"] {
        assert!(!rig.has(text), "{text} is on the page");
    }
}

// `oppo-nc-wait`, then the read-back confirms Transparency and the level row goes.
#[test]
fn nord_buds_4_transparency_waits_for_the_earbuds() {
    let mut rig = nord("oppo_nord4_transparency_derived.txt");
    let id = rig.device().id;
    rig.click("Transparency");
    rig.advance_ms(5);
    assert!(
        matches!(rig.device().link, LinkState::Connected { .. }),
        "the SET was not the one the fixture has"
    );
    assert!(rig.core().write_pending(id));
    assert_eq!(
        rig.drawn_mode_status(),
        line("Waiting for Trail Buds to confirm Transparency\u{2026}")
    );
    assert_eq!(
        rig.selected("Noise Cancelling"),
        Some(true),
        "not before it confirms"
    );
    assert!(rig.disabled("Vocal"), "one write at a time");
    rig.at("14:28:02");
    assert!(!rig.core().write_pending(id));
    assert_eq!(
        rig.drawn_mode_status(),
        line("Transparency \u{b7} confirmed by the device")
    );
    assert_eq!(rig.selected("Transparency"), Some(true));
    assert!(!rig.has("Noise cancelling level"));
    assert!(!rig.disabled("Vocal"));
}

// The settings are on the device page, so About must not send the user to `dcx`: it draws the model and the
// firmware (design/mock/index.html `pageOppo`, the About row, G105 and G125).
#[test]
fn about_shows_the_firmware_and_not_the_dcx_notice() {
    for (fixture, model) in [
        ("oppo_nord4_init_derived.txt", "OnePlus Nord Buds 4"),
        ("oppo_free4_unconfirmed_derived.txt", "OPPO Enco Free4"),
        (
            "oppo_free4_dynaudio_unconfirmed_derived.txt",
            "OPPO Enco Free4 Dynaudio",
        ),
    ] {
        let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
        rig.at("14:28:02");
        rig.show(Screen::Sub(SubPage::About));
        assert!(!rig.has(NOTICE), "{model}");
        for text in ["Page title: About", "Model", "Firmware"] {
            assert!(rig.has(text), "{model}: {text}");
        }
        assert!(painted(&rig).iter().any(|t| t == model), "{model}");
    }
}

// Issue 207's earbuds send their battery and never say which model they are. The page must not claim that
// the settings are missing from the app or are in `dcx`: they are here once the model is known (gap
// G155, copy approved 2026-12-22 by the coordinator, under the owner's delegation).
#[test]
fn earbuds_that_do_not_name_their_model_are_not_sent_to_dcx() {
    let mut rig = Rig::new(
        "oppo_nord4_no_product_id_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    for (at, line) in [
        (
            "14:28:03",
            "Device Center shows no controls until it knows the model.",
        ),
        (
            "14:28:20",
            "The earbuds did not say which model they are, so Device Center shows no controls",
        ),
    ] {
        rig.at(at);
        rig.show(Screen::Device);
        let texts = painted(&rig);
        assert!(!rig.has(NOTICE), "{at}");
        assert!(texts.iter().any(|t| t == line), "{at}: {texts:?}");
        assert_eq!(texts.iter().filter(|t| *t == "70").count(), 2, "{texts:?}");
    }
}

/// The line of earbuds recognised by their name (design/mock/index.html `BY_NAME`, scene
/// `oppo-byname`; approved 2026-12-24 by the coordinator, under the owner's delegation, G156).
const BY_NAME: &str =
    "These earbuds are recognised by their name. Only settings they have reported can be changed.";

// Issue 207's earbuds, whose name is the model's: its page under a banner, with controls for what they
// reported, until they name their model; then the usual page, in the same session.
#[test]
fn earbuds_recognised_by_their_name_have_the_models_page_before_they_name_it() {
    let mut rig = Rig::new(
        "oppo_nord4_by_name_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:10");
    rig.show(Screen::Device);
    let texts = painted(&rig);
    // once, in a banner above the settings
    let at = |text: &str| texts.iter().position(|t| t == text);
    assert_eq!(texts.iter().filter(|t| *t == BY_NAME).count(), 1);
    assert!(at(BY_NAME) < at("Noise control"), "{texts:?}");
    assert_eq!(texts.iter().filter(|t| *t == "70").count(), 2, "{texts:?}");
    for text in [
        "Transparency",
        "Noise cancelling level",
        "EQ preset",
        "Balanced",
        "In-ear detection",
        "Hearing profile",
        "Touch Controls",
        "OPPO, OnePlus, Realme or DIZO earbuds",
    ] {
        assert!(rig.has(text), "{text}: {texts:?}");
    }
    assert_eq!(
        rig.drawn_mode_status(),
        line("Noise cancelling, auto \u{b7} confirmed by the device")
    );
    assert!(!rig.disabled("Vocal") && !rig.disabled("Transparency"));
    assert!(!rig.has("Find My Buds\u{2026}"));
    assert!(!rig.has(NOTICE));
    rig.show(Screen::Sub(SubPage::OppoTouch));
    assert!(rig.has("Next track"));
    assert!(rig.has("Every setting shows what the earbuds last confirmed."));
    // The model came at 14:28:20.
    rig.at("14:28:22");
    rig.show(Screen::Device);
    assert!(!rig.has(BY_NAME));
    assert!(rig.has("OnePlus Nord Buds 4"));
    assert_eq!(
        rig.drawn_mode_status(),
        line("Noise cancelling, auto \u{b7} confirmed by the device")
    );
    assert_eq!(rig.selected("Balanced"), Some(true));
    assert!(!rig.disabled("Vocal"));
}

// `oppo-byname` (design/mock/index.html), in both themes.
#[cfg(feature = "snapshots")]
#[test]
fn the_page_by_name_looks_like_the_mock() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        let mut rig = Rig::new(
            "oppo_nord4_by_name_derived.txt",
            ReplayOptions::default(),
            mode,
        );
        rig.at("14:28:10");
        rig.show(Screen::Device);
        rig.snapshot(&format!("oppo_byname_{theme}"));
        to_the_end(&mut rig);
        rig.snapshot(&format!("oppo_byname_end_{theme}"));
        results.extend(rig.take_snapshot_results());
    }
}

/// The footnote of a model no owner has confirmed (design/mock/index.html `pageOppoMore`,
/// readOnly "unconfirmed", scene `oppo-unconf`; approved by the owner on 2026-12-17, G125).
fn unconfirmed_note(model: &str, brand: &str) -> String {
    format!(
        "These settings are not confirmed on the {model} yet, so Device Center only shows them. Change them in the {brand} app."
    )
}

/// The footnote of the Buds Wireless 3, which an unconfirmed model never shows.
const W3_WORDS: &str = "Device Center only shows the settings of this model.";

/// Every text the last frame painted.
fn painted(rig: &Rig) -> Vec<String> {
    rig.painted_texts().into_iter().map(|t| t.0).collect()
}

fn unconfirmed(fixture: &str) -> Rig {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:28:02");
    rig.show(Screen::Device);
    rig
}

// An OPPO Enco X3s (derived-private: PN-OPPO-210; the session's values are the fixture's synthetic inputs:
// Adaptive, preset 1, game mode on, the other switches off). Only the maker's own list opens its noise control,
// equalizer and some switches (docs/oppo-id-audit.md, "Opened by the maker's own list"): they have their controls, every other
// value is a row with no control, and the footnote says that nobody is known to have tried them.
#[test]
fn a_model_opened_by_the_makers_list_says_that_nobody_tried_it() {
    let mut rig = unconfirmed("oppo_x3s_unconfirmed_derived.txt");
    assert!(rig.has("Studio Cans"));
    assert!(rig.has("OPPO Enco X3s"), "the model, with its brand");
    assert!(!rig.has(NOTICE), "the values in place of the notice");
    assert!(!rig.has(&unconfirmed_note("Enco X3s", "OPPO")));
    assert!(!rig.has(W3_WORDS));
    assert_eq!(
        rig.drawn_mode_status(),
        line("Adaptive \u{b7} confirmed by the device")
    );
    let mut shown = painted(&rig);
    // Controls is under the first window height
    to_the_end(&mut rig);
    shown.extend(painted(&rig));
    for text in [
        "Noise control",
        "Ultimate sound",
        "Thundering bass",
        "Dynaudio featured",
        "Game mode",
        "On",
        "Off",
    ] {
        assert!(shown.iter().any(|t| t == text), "{text}: {shown:?}");
    }
    assert!(rig.has("As far as we know, nobody has tried these changes on this model yet: noise control, the EQ preset, in-ear detection, game mode, dual connection and the hearing profile. They come from the maker's own list for this model. A change counts only when the earbuds confirm it. When dual connection is changed, the earbuds may disconnect for a moment. Device Center shows the other settings and does not change them. Change them in the OPPO app."));
    // Game mode waits for what the earbuds list on the link, and 3D audio stays a value: no slider or switch.
    assert_eq!(rig.sliders().len(), 0);
    for (title, switches) in [
        ("Game mode", 0),
        ("In-ear detection", 1),
        ("Spatial audio", 0),
    ] {
        let drawn = rig.count_with_role(Role::CheckBox, title);
        assert_eq!(drawn, switches, "{title}");
    }
    assert!(rig.has("About"));
}

// `oppo-unconf-noise`: an OPPO Enco Free4 Dynaudio, whose noise control an owner set and read back (docs/oppo-id-audit.md, "Noise control
// of three unconfirmed models"). The strip has the modes that were, and the other settings stay values.
#[test]
fn a_model_whose_noise_control_was_read_back_has_the_strip() {
    #[cfg(feature = "snapshots")]
    let mut results = egui_kittest::SnapshotResults::new();
    for (mode, theme) in [(ThemeMode::Dark, "dark"), (ThemeMode::Light, "light")] {
        let mut rig = Rig::new(
            "oppo_free4_dynaudio_unconfirmed_derived.txt",
            ReplayOptions::default(),
            mode,
        );
        rig.at("14:28:02");
        rig.show(Screen::Device);
        assert_eq!(
            rig.drawn_mode_status(),
            line("Adaptive \u{b7} confirmed by the device")
        );
        for segment in ["Transparency", "Noise Cancelling"] {
            assert_eq!(rig.selected(segment), Some(false), "{segment}");
            assert!(!rig.disabled(segment), "{segment}");
        }
        #[cfg(feature = "snapshots")]
        rig.snapshot(&format!("oppo_unconf_noise_{theme}"));
        #[cfg(not(feature = "snapshots"))]
        let _ = theme;
        to_the_end(&mut rig);
        // In-ear detection, game mode, dual connection and the hearing profile: section "Opened with two public sources". Two
        // of them wait for what the earbuds list on the link, and this link lists nothing. The equalizer: "Opened by
        // the maker's own list".
        assert!(rig.has("Only noise control, in-ear detection, game mode, dual connection and the hearing profile are confirmed on the Enco Free4 Dynaudio. As far as we know, nobody has tried these changes on this model yet: the EQ preset. They come from the maker's own list for this model. A change counts only when the earbuds confirm it. Device Center shows the other settings and does not change them. Change them in the OPPO app."));
        assert!(!rig.has(&unconfirmed_note("Enco Free4 Dynaudio", "OPPO")));
        for (title, switches) in [
            ("Game mode", 0),
            ("In-ear detection", 1),
            ("Spatial audio", 0),
        ] {
            let drawn = rig.count_with_role(Role::CheckBox, title);
            assert_eq!(drawn, switches, "{title}");
        }
        #[cfg(feature = "snapshots")]
        results.extend(rig.take_snapshot_results());
    }
}

// `oppo-unconf-eq`: an OPPO Enco X3, whose presets were read back too. Their names are the maker's (docs/oppo-id-audit.md, "Equalizer of
// two unconfirmed models").
#[test]
fn a_model_whose_presets_were_read_back_has_their_chips() {
    #[cfg(feature = "snapshots")]
    let mut results = egui_kittest::SnapshotResults::new();
    for (mode, theme) in [(ThemeMode::Dark, "dark"), (ThemeMode::Light, "light")] {
        let mut rig = Rig::new(
            "oppo_x3_unconfirmed_derived.txt",
            ReplayOptions::default(),
            mode,
        );
        rig.at("14:28:02");
        rig.show(Screen::Device);
        for preset in [
            "Ultimate sound",
            "HD clarity",
            "Vocal",
            "Thundering bass",
            "Dynaudio featured",
        ] {
            assert!(rig.has(preset), "{preset}");
        }
        #[cfg(feature = "snapshots")]
        rig.snapshot(&format!("oppo_unconf_eq_{theme}"));
        #[cfg(not(feature = "snapshots"))]
        let _ = theme;
        to_the_end(&mut rig);
        assert!(rig.has("Only noise control, the EQ preset and dual connection are confirmed on the Enco X3. As far as we know, nobody has tried these changes on this model yet: in-ear detection and the hearing profile. They come from the maker's own list for this model. A change counts only when the earbuds confirm it. Device Center shows the other settings and does not change them. Change them in the OPPO app."));
        #[cfg(feature = "snapshots")]
        results.extend(rig.take_snapshot_results());
    }
}

// A DIZO GoPods (derived-private: PN-OPPO-240): no setting data, so the page has its battery and
// the footnote, and no setting row.
#[test]
fn an_unconfirmed_model_with_no_data_shows_its_battery_and_the_footnote() {
    let rig = unconfirmed("oppo_gopods_unconfirmed_derived.txt");
    assert!(rig.has("DIZO GoPods"));
    assert!(!rig.has(NOTICE));
    assert!(rig.has(&unconfirmed_note("GoPods", "DIZO")));
    // the levels the fixture replays (synthetic: 80, 75, 60)
    let shown = painted(&rig);
    for (value, part) in [("80", "Left"), ("75", "Right"), ("60", "Case")] {
        assert!(shown.iter().any(|t| t == value), "{value}: {shown:?}");
        assert!(shown.iter().any(|t| t == part), "{part}: {shown:?}");
    }
    for text in [
        "Noise control",
        "EQ preset",
        "Sound",
        "Controls",
        "Settings",
    ] {
        assert!(!shown.iter().any(|t| t == text), "{text} is on the page");
    }
    assert!(rig.has("About"));
}

// G142 (design/mock/index.html `oppo-extra`, `oppo-touch`): the Nord Buds 4's hearing profile is
// off in the fixture, and its capability list was not read, so its two lists say they were not
// reported. The gestures are the fixture's table reply (`8108`), the same on both earbuds: single
// play or pause, double next, triple previous, hold noise control.
#[test]
fn nord_buds_4_has_the_hearing_profile_and_its_touch_page() {
    let mut rig = nord("oppo_nord4_init_derived.txt");
    for title in ["Hearing profile", "Custom presets", "Connected devices"] {
        assert!(rig.has(title), "{title}");
    }
    // they are rows of Sound (design/mock/index.html `opSections`)
    for heading in ["Hearing", "Custom EQ"] {
        assert!(!painted(&rig).iter().any(|t| t == heading), "{heading}");
    }
    assert!(!rig.switch_on("Hearing profile"));
    let shown = painted(&rig);
    assert!(
        shown.iter().any(|t| t == "Custom presets"),
        "a list that was not read: {shown:?}"
    );
    to_the_end(&mut rig);
    rig.click("Touch Controls");
    let id = rig.device().id;
    assert_eq!(rig.route(), Route::Sub(id, SubPage::OppoTouch));
    assert!(!rig.has(NOTICE), "the page in place of the notice");
    for side in ["Left earbud", "Right earbud"] {
        for (gesture, action) in [
            ("single tap", "Play or pause"),
            ("double tap", "Next track"),
            ("triple tap", "Previous track"),
            ("touch and hold", "Noise control"),
        ] {
            let chip = format!("{side}, {gesture}: {action}");
            assert_eq!(rig.selected(&chip), Some(true), "{chip}");
        }
    }
    let before = rig.written_chunks().len();
    rig.click("Left earbud, double tap: Next track");
    assert_eq!(rig.written_chunks().len(), before, "it is on already");
}

// design/mock/index.html `oxChange`: a saved curve has its sliders under the page. "Flat" only
// moves them; nothing is sent until "Save".
#[test]
fn a_saved_curve_is_drawn_and_a_draft_sends_nothing() {
    let mut rig = nord("oppo_nord4_curve_derived.txt");
    assert!(rig.has("Change \u{201c}Gym\u{201d}"));
    assert!(rig.has("Save this curve"));
    assert!(!rig.has("Put back"), "nothing was changed yet");
    rig.scroll(1_800.0);
    let before = rig.written_chunks().len();
    rig.click("Flat");
    assert!(rig.has("Not saved yet. The earbuds still have their own curve."));
    assert_eq!(rig.written_chunks().len(), before, "only the sliders moved");
}

#[cfg(feature = "snapshots")]
#[test]
fn a_saved_curve_looks_as_drawn() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (mode, theme) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        let mut rig = Rig::new(
            "oppo_nord4_curve_derived.txt",
            ReplayOptions::default(),
            mode,
        );
        rig.at("14:28:02");
        rig.show(Screen::Device);
        rig.scroll(1_150.0);
        rig.snapshot(&format!("oppo_curve_{theme}"));
        rig.scroll(650.0);
        rig.snapshot(&format!("oppo_curve_end_{theme}"));
        results.extend(rig.take_snapshot_results());
    }
}

/// Scrolls to the end of the page: More and the rows under it are below the window's first 780
/// points, where a click does not reach them.
fn to_the_end(rig: &mut Rig) {
    rig.scroll(3_000.0);
}

/// Scrolls the Nord Buds 3 Pro's page to "Controls", which is under all of "Sound".
const TO_CONTROLS: f32 = 560.0;

const FIND: &str = "Find My Buds\u{2026}";
const FIND_TITLE: &str = "Play a sound on Trail Buds?";

// Rule A4: the row sends nothing, and neither does Cancel or Escape.
#[test]
fn find_my_buds_asks_first() {
    let mut rig = nord("oppo_nord4_init_derived.txt");
    let before = rig.written_chunks().len();
    to_the_end(&mut rig);
    for how in ["button", "escape"] {
        rig.click(FIND);
        assert!(rig.has(FIND_TITLE), "{how}: the dialog opened");
        for fact in [
            "Device Trail Buds",
            "Model OnePlus Nord Buds 4",
            "Plays on Left and right bud",
        ] {
            assert!(rig.has(fact), "{how}: {fact}");
        }
        assert!(rig.has(&format!("Effect {}", dc_api::FIND_EFFECT)), "{how}");
        if how == "button" {
            rig.click("Cancel");
        } else {
            rig.press_escape();
        }
        assert!(!rig.has(FIND_TITLE), "{how}: the dialog closed");
    }
    rig.advance_ms(5_000);
    assert_eq!(rig.written_chunks().len(), before, "nothing was sent");
    assert_eq!(rig.core().find_ring(rig.device().id), None);
}

// The fixture's earbuds never reported their capabilities, so dc-api refuses the start before any
// byte (`guard::FIND_CAPS_NOT_READ`), and the row says that nothing was played.
#[test]
fn a_start_the_session_refuses_says_nothing_was_played() {
    let mut rig = nord("oppo_nord4_init_derived.txt");
    let before = rig.written_chunks().len();
    to_the_end(&mut rig);
    rig.click(FIND);
    rig.click("Play Sound");
    rig.advance_ms(1_000);
    let id = rig.device().id;
    assert_eq!(rig.core().find_ring(id), None);
    assert!(rig.core().find_refusal(id).is_some());
    let shown = painted(&rig);
    assert!(
        shown.iter().any(|t| t.starts_with("No sound was played: ")),
        "{shown:?}"
    );
    assert_eq!(rig.written_chunks().len(), before, "nothing was sent");
}

const STOP: &str = "Stop the sound on Trail Buds";
// provenance: derived-private, PN-OPPO-420 (`0400 01` starts, `0400 00` stops), numbered after the
// init of the fixture.
const START_FRAME: [u8; 10] = [0xaa, 0x08, 0, 0, 0x00, 0x04, 0x0c, 0x01, 0, 0x01];
const STOP_FRAME: [u8; 10] = [0xaa, 0x08, 0, 0, 0x00, 0x04, 0x0d, 0x01, 0, 0x00];

fn sent(rig: &Rig, frame: [u8; 10]) -> usize {
    let written = rig.written_chunks();
    written.iter().filter(|c| c.as_slice() == frame).count()
}

/// The Nord Buds 4 after a start it accepted.
fn ringing() -> Rig {
    let mut rig = nord("oppo_nord4_find_derived.txt");
    to_the_end(&mut rig);
    rig.click(FIND);
    rig.click("Play Sound");
    rig.at("14:28:02");
    assert_eq!(sent(&rig, START_FRAME), 1);
    rig
}

// The coordinator's rulings of 2026-12-21: a Stop button's name says the device, on the banner as on
// the row, and an acknowledged stop ends the sound.
#[test]
fn a_ringing_device_has_a_stop_that_names_it() {
    let mut rig = ringing();
    assert!(rig.has("The earbuds should be ringing."));
    assert_eq!(rig.count(STOP), 2, "on the banner and on the row");
    assert_eq!(rig.count("Stop"), 0, "its name says what it stops");
    // the banner is at the top, the row at the end
    rig.scroll(-3_000.0);
    rig.click_first(STOP);
    rig.advance_ms(1_000);
    assert_eq!(sent(&rig, STOP_FRAME), 1);
    assert_eq!(rig.core().find_ring(rig.device().id), None);
    assert!(!rig.has("The earbuds should be ringing."));
}

// The OS takes the link from under the session, so the stop goes first.
#[test]
fn disconnect_stops_the_sound_first() {
    let mut rig = ringing();
    rig.click("Disconnect Trail Buds from this computer");
    rig.advance_ms(3_000);
    assert_eq!(sent(&rig, STOP_FRAME), 1);
    assert!(!matches!(rig.device().link, LinkState::Connected { .. }));
    assert_eq!(rig.core().find_ring(rig.device().id), None);
}

// The Enco Free4 is not one an owner line names: its page has no way to ring it.
#[test]
fn an_unconfirmed_model_has_no_find_row() {
    let rig = unconfirmed("oppo_free4_unconfirmed_derived.txt");
    assert!(!rig.has(FIND));
}

// `oppo-nord3pro-preset` and `oppo-nord3pro-level` (design/mock/index.html): preset 4 by its number,
// and noise cancelling whose level the earbuds did not say.
#[test]
fn nord_buds_3_pro_has_its_page() {
    #[cfg(feature = "snapshots")]
    let mut results = egui_kittest::SnapshotResults::new();
    for (mode, theme) in [(ThemeMode::Dark, "dark"), (ThemeMode::Light, "light")] {
        let mut rig = Rig::new(
            "oppo_nord3pro_init_derived.txt",
            ReplayOptions::default(),
            mode,
        );
        rig.at("14:28:01");
        rig.show(Screen::Device);
        assert!(rig.has("OnePlus Nord Buds 3 Pro"));
        assert!(!rig.has(NOTICE), "the settings in place of the notice");
        assert_eq!(
            rig.drawn_mode_status(),
            line("Noise cancelling \u{b7} confirmed by the device")
        );
        assert_eq!(
            rig.sub_of("Noise cancelling level").as_deref(),
            Some("The earbuds have not said which level is on, so none is marked.")
        );
        for level in ["Auto", "Low", "Mid", "High"] {
            assert_eq!(rig.selected(level), Some(false), "{level}");
        }
        assert_eq!(rig.selected("Preset 4"), Some(true));
        assert_eq!(rig.selected("Balanced"), Some(false));
        assert_eq!(
            rig.sub_of("Dual connection").as_deref(),
            Some(ONEPLUS_DUAL_LINE)
        );
        #[cfg(feature = "snapshots")]
        rig.snapshot(&format!("oppo_nord3pro_{theme}"));
        to_the_end(&mut rig);
        #[cfg(feature = "snapshots")]
        rig.snapshot(&format!("oppo_nord3pro_end_{theme}"));
        assert!(rig.has(FIND), "{theme}: an owner line names it");
        #[cfg(feature = "snapshots")]
        results.extend(rig.take_snapshot_results());
    }
}

// `oppo-nord3pro-link`: the capabilities read on the link list switch changes, so game mode is a switch;
// it changes only when the earbuds report the new value.
#[test]
fn game_mode_is_changed_where_the_link_lists_it() {
    let mut rig = Rig::new(
        "oppo_nord3pro_link_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:01");
    rig.show(Screen::Device);
    // Controls is under the first window height and above the end
    rig.scroll(TO_CONTROLS);
    let before = rig.written_chunks().len();
    assert!(!rig.switch_on("Game mode"));
    #[cfg(feature = "snapshots")]
    rig.snapshot("oppo_nord3pro_link_dark");
    rig.click("Game mode");
    rig.advance_ms(5);
    assert!(rig.has("Waiting for Trail Buds to confirm\u{2026}"));
    assert!(!rig.switch_on("Game mode"), "not before it is confirmed");
    rig.advance_ms(3_000);
    // derived-private: PN-OPPO-18: SET `0403`, switch `06` on.
    let sent = rig.written_chunks()[before..].concat();
    assert!(
        sent.windows(4).any(|w| w == [0x02, 0x00, 0x06, 0x01]),
        "{sent:02x?}"
    );
    assert!(rig.switch_on("Game mode"));
}

// Turning dual connection off can end this computer's own link. The earbuds acknowledge the change and
// drop the link before their switches are read: it is neither confirmed nor shown as the old value.
#[test]
fn dual_connection_that_ends_the_link_is_not_shown_as_done() {
    let mut rig = Rig::new(
        "oppo_nord3pro_dual_derived.txt",
        ReplayOptions {
            gone_at_ms: Some(1_015),
            ..ReplayOptions::default()
        },
        ThemeMode::Dark,
    );
    rig.at("14:28:01");
    rig.show(Screen::Device);
    rig.scroll(TO_CONTROLS);
    let id = rig.device().id;
    assert!(rig.switch_on("Dual connection"));
    assert_eq!(
        rig.sub_of("Dual connection").as_deref(),
        Some("Turning it off disconnects the other device.")
    );
    let before = rig.written_chunks().len();
    rig.click("Dual connection");
    rig.advance_ms(5);
    assert!(rig.core().write_pending(id));
    assert!(rig.has("Waiting for Trail Buds to confirm\u{2026}"));
    assert!(
        rig.switch_on("Dual connection"),
        "not before it is confirmed"
    );
    rig.advance_ms(3_000);
    // derived-private: PN-OPPO-9; realme-buds-control protocol.py L45, L80: SET `0403`, switch `11` off,
    // once.
    let sent = rig.written_chunks()[before..].concat();
    let sets = sent.windows(4).filter(|w| *w == [0x02, 0x00, 0x11, 0x00]);
    assert_eq!(sets.count(), 1, "{sent:02x?}");
    assert!(!matches!(rig.device().link, LinkState::Connected { .. }));
    assert!(!rig.core().write_pending(id));
    assert!(matches!(
        rig.device().oppo.as_ref().map(|o| &o.dual_connection),
        Some(Reading::Value {
            value: WriteState::NotConfirmed {
                requested: false,
                last_confirmed: true,
            },
            freshness: Freshness::Stale { .. },
        })
    ));
    assert_eq!(
        rig.sub_of("Dual connection").as_deref(),
        Some("Not connected")
    );
}
