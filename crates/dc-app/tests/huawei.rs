//! Huawei and Honor earbuds through the app's pages (gap G144). The recordings are
//! `fixtures/huawei_freebuds_5_derived.txt`, a model with every setting of Huawei's,
//! `fixtures/honor_x5_pro_derived.txt`, where the noise control mode is all that can be changed, and
//! `fixtures/honor_earbuds_3_pro_derived.txt`, with AI awareness and gestures;
//! each says where its bytes come from. Every expected text is the mock's (design/mock/brands/huawei.js)
//! or the page kit's; the values are those in the recordings.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::view::device::NOT_IN_APP_YET;
use dc_app::view::labels::{EarlierWhy, ModeStatus};
use rig::{Rig, Screen, ThemeMode};

const FREEBUDS_5: &str = "huawei_freebuds_5_derived.txt";
const X5_PRO: &str = "honor_x5_pro_derived.txt";
const EARBUDS_3: &str = "honor_earbuds_3_pro_derived.txt";
const LEVEL: &str = "Noise cancelling level";
const LEVEL_OFF: &str = "Available while noise cancelling is on.";
const WEAR: &str = "Wearing detection";
const NOT_CONFIRMED: &str = "HUAWEI FreeBuds 5 did not confirm the change. Still on.";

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

/// The device page 5 s after the link opened.
fn page(fixture: &str, options: ReplayOptions, theme: ThemeMode) -> Rig {
    let mut rig = Rig::new(fixture, options, theme);
    rig.at("14:28:02");
    rig.advance_ms(3000);
    rig.show(Screen::Device);
    rig
}

fn live(fixture: &str) -> Rig {
    page(fixture, ReplayOptions::default(), ThemeMode::Dark)
}

/// The earbuds go away 4 s after the link opened.
fn gone() -> ReplayOptions {
    ReplayOptions {
        gone_at_ms: Some(4000),
        ..ReplayOptions::default()
    }
}

/// Turns noise control off, which the recording confirms.
fn turn_off(rig: &mut Rig) {
    rig.click("Off");
    rig.advance_ms(1100);
}

/// Turns wearing detection off. Its switch is below the fold, where a click does not reach it.
fn turn_wear_off(rig: &mut Rig) {
    rig.scroll(3_000.0);
    rig.click(WEAR);
}

/// Then turns wearing detection off, which nothing answers in the recording.
#[cfg(feature = "snapshots")]
fn wear_not_confirmed(rig: &mut Rig) {
    turn_off(rig);
    turn_wear_off(rig);
    rig.advance_ms(6000);
}

#[expect(
    clippy::unwrap_used,
    reason = "test support: a page without the switch must stop the test"
)]
fn wear(rig: &Rig) -> (bool, bool, bool) {
    rig.drawn_switches()
        .iter()
        .find(|s| s.title == WEAR)
        .map(|s| (s.on, s.pending, s.enabled))
        .unwrap()
}

#[test]
fn the_page_has_the_batteries_and_every_setting() {
    let rig = live(FREEBUDS_5);
    for text in [
        "HUAWEI FreeBuds 5",
        "100",
        "89",
        "Noise control",
        "Noise cancelling level",
        "Dynamic",
        "Cozy",
        "General",
        "Equalizer",
        "Default",
        "Bass",
        "Treble",
        "Voice",
        "Low latency",
        "Every setting shows what the earbuds last confirmed.",
        "About",
    ] {
        assert!(rig.has(text), "{text}");
    }
    // The model has no awareness mode and no ultra level, and has not said which earbud is worn.
    for text in ["Awareness", "Ultra", "earbud in your ear", NOT_IN_APP_YET] {
        assert!(!rig.has(text), "{text}");
    }
    assert_eq!(rig.selected("Noise Cancelling"), Some(true));
    assert_eq!(
        rig.drawn_mode_status(),
        line("Noise cancelling \u{b7} confirmed by the device")
    );
    assert_eq!(wear(&rig), (true, false, true));
    assert_eq!(
        rig.sub_of(WEAR).as_deref(),
        Some("The earbuds pause the music when you take one out")
    );
    assert!(!rig.switch_on("Low latency"));
}

#[test]
fn a_change_waits_until_the_earbuds_report_it() {
    let mut rig = live(FREEBUDS_5);
    rig.click("Off");
    rig.advance_ms(100);
    assert_eq!(
        rig.drawn_mode_status(),
        line("Waiting for HUAWEI FreeBuds 5 to confirm Off\u{2026}")
    );
    assert_eq!(rig.selected("Noise Cancelling"), Some(true));
    assert!(rig.has("Cozy"));
    rig.advance_ms(1000);
    assert_eq!(
        rig.drawn_mode_status(),
        line("Off \u{b7} confirmed by the device")
    );
    assert_eq!(rig.selected("Off"), Some(true));
    assert_eq!(rig.sub_of(LEVEL).as_deref(), Some(LEVEL_OFF));
    assert!(!rig.has("Cozy"));
}

#[test]
fn a_change_nothing_answers_is_not_confirmed_and_can_be_tried_again() {
    let mut rig = live(FREEBUDS_5);
    turn_off(&mut rig);
    turn_wear_off(&mut rig);
    rig.advance_ms(2000);
    assert!(wear(&rig).1);
    assert!(!rig.has(NOT_CONFIRMED));
    rig.advance_ms(4000);
    assert_eq!(wear(&rig), (true, false, true));
    assert!(rig.has(NOT_CONFIRMED));
    assert!(!rig.disabled("Try again"));
}

#[test]
fn a_lost_link_keeps_the_values_with_their_time_and_takes_no_change() {
    let rig = page(FREEBUDS_5, gone(), ThemeMode::Dark);
    assert_eq!(
        rig.drawn_mode_status(),
        Some(ModeStatus::Earlier {
            from: "14:28".to_owned(),
            why: EarlierWhy::Disconnected
        })
    );
    assert!(rig.has("Values from 14:28. Changes are off while not connected."));
    for control in [
        "Noise Cancelling",
        "Off",
        "Noise cancelling level: Cozy",
        "Equalizer: Bass",
    ] {
        assert!(rig.disabled(control), "{control}");
    }
    assert!(rig.drawn_switches().iter().all(|s| !s.enabled));
}

#[test]
fn honor_earbuds_change_the_mode_and_only_show_wearing_detection() {
    let mut rig = live(X5_PRO);
    for text in ["HONOR CHOICE Earbuds X5 Pro", "92", "95", "49"] {
        assert!(rig.has(text), "{text}");
    }
    for text in [LEVEL, "Equalizer", "Low latency"] {
        assert!(!rig.has(text), "{text}");
    }
    assert_eq!(rig.drawn_switches(), []);
    assert_eq!(
        rig.sub_of(WEAR).as_deref(),
        Some("The earbuds answer this change and do not make it.")
    );
    assert_eq!(rig.selected("Awareness"), Some(true));
    turn_off(&mut rig);
    assert_eq!(rig.selected("Off"), Some(true));
    assert_eq!(
        rig.drawn_mode_status(),
        line("Off \u{b7} confirmed by the device")
    );
}

#[test]
fn the_earbuds_3_pro_have_their_own_words_and_gestures() {
    let mut rig = live(EARBUDS_3);
    for text in [
        "75",
        "77",
        "66",
        "Intelligent",
        "Moderate",
        "AI awareness",
        "Goes back after",
        "Gestures",
        "Double tap, left",
        "Press and hold",
        "Noise modes to step through",
        "Noise cancelling, awareness and off",
        "Left earbud in your ear",
        "Every setting shows what the earbuds last confirmed.",
    ] {
        assert!(rig.has(text), "{text}");
    }
    for text in ["Dynamic", "General", "Equalizer", "Low latency"] {
        assert!(!rig.has(text), "{text}");
    }
    assert!(rig.switch_on("AI awareness"));
    rig.scroll(300.0);
    rig.click("AI awareness");
    rig.advance_ms(1000);
    assert!(!rig.switch_on("AI awareness"));
    assert_eq!(
        rig.sub_of("Goes back after").as_deref(),
        Some("Available while AI awareness is on.")
    );
}

/// A picture's name, recording, options, and what is done on the page first.
#[cfg(feature = "snapshots")]
type State = (&'static str, &'static str, ReplayOptions, fn(&mut Rig));

/// The device page against `tests/snapshots/huawei_<state>_<theme>.png`.
#[cfg(feature = "snapshots")]
#[test]
fn device_pages_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    let states: [State; 8] = [
        ("live", FREEBUDS_5, ReplayOptions::default(), |_| {}),
        ("off", FREEBUDS_5, ReplayOptions::default(), turn_off),
        ("wait", FREEBUDS_5, ReplayOptions::default(), |rig| {
            rig.click("Off");
            rig.advance_ms(100);
        }),
        (
            "failed",
            FREEBUDS_5,
            ReplayOptions::default(),
            wear_not_confirmed,
        ),
        ("stale", FREEBUDS_5, gone(), |_| {}),
        ("honor", X5_PRO, ReplayOptions::default(), |_| {}),
        ("honor_3", EARBUDS_3, ReplayOptions::default(), |_| {}),
        (
            "honor_3_gestures",
            EARBUDS_3,
            ReplayOptions::default(),
            |rig| rig.scroll(500.0),
        ),
    ];
    for (state, fixture, options, act) in states {
        for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
            let mut rig = page(fixture, options, mode);
            act(&mut rig);
            rig.snapshot(&format!("huawei_{state}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}

const SIX: &str = "huawei_freebuds_6i_gestures_derived.txt";
const PRO_5: &str = "huawei_freebuds_pro_5_gestures_derived.txt";
const SEVEN: &str = "huawei_freebuds_7_gestures_derived.txt";
const LOCKED: &str =
    "The earbuds use a value Device Center could not set again, so it does not replace it.";

fn painted(rig: &Rig, text: &str) -> bool {
    rig.painted_texts().iter().any(|(t, ..)| t == text)
}

// provenance: the fixture's recorded answers, and the words of design/mock/brands/huawei.js "huawei-gestures"
#[test]
fn a_freebuds_6i_has_its_gestures_and_changes_one_earbud() {
    let mut rig = live(SIX);
    for chip in [
        "Double tap, left: Play or pause",
        "Double tap, right: Next track",
        "Triple tap, left: Previous track",
        "Triple tap, right: Next track",
        "Press and hold, left: Noise control",
        "Press and hold, right: Noise control",
        "Noise modes to step through, left: Noise cancelling, awareness and off",
        "Swipe: Volume",
    ] {
        assert_eq!(rig.selected(chip), Some(true), "{chip}");
    }
    // The change is asked for, sent for the right earbud alone and read back.
    rig.scroll(TO_HOLD);
    rig.click("Press and hold, right: Voice assistant");
    rig.advance_ms(1000);
    let right = "Press and hold, right: Voice assistant";
    let left = "Press and hold, left: Noise control";
    assert_eq!(
        (rig.selected(right), rig.selected(left)),
        (Some(true), Some(true))
    );
    assert!(painted(
        &rig,
        "Available while press and hold is set to noise control."
    ));
    // provenance: the change of the left one in OpenFreebuds d362277 test_buds_se4.py L161, with the tag of the right one
    let sent = rig.written_chunks();
    let changes = sent.iter().filter(|c| c.get(4..6) == Some(&[0x2B, 0x16]));
    assert_eq!(
        changes.map(|c| c[6..9].to_vec()).collect::<Vec<_>>(),
        [[2, 1, 0]]
    );
    // Nothing answers the swipe: it is not done.
    rig.scroll(400.0);
    rig.advance_ms(2000);
    rig.click("Swipe: Nothing");
    rig.advance_ms(9000);
    assert_eq!(rig.selected("Swipe: Volume"), Some(true));
    assert!(rig.has("HUAWEI FreeBuds 6i did not confirm the change. Still Volume."));
}

#[test]
fn pinches_are_switches_and_a_value_of_huaweis_app_is_not_replaced() {
    let mut rig = live(PRO_5);
    assert_eq!(rig.selected("Double tap: Play or pause"), Some(true));
    assert_eq!(
        rig.selected("Press and hold, right: Noise control"),
        Some(false)
    );
    rig.scroll(TO_PINCH);
    assert!(painted(&rig, LOCKED));
    assert!(rig.switch_on("Pinch once") && rig.switch_on("Pinch twice"));
    assert!(!rig.switch_on("Pinch three times"));
    assert_eq!(
        rig.selected("Pinch and hold, left: Noise control"),
        Some(true)
    );
    assert_eq!(
        rig.selected("Pinch and hold, right: Voice assistant"),
        Some(true)
    );
}

#[test]
fn two_values_for_one_setting_are_shown_and_a_silent_pinch_has_no_switch() {
    let mut rig = live(SEVEN);
    rig.advance_ms(6000);
    let both = "Left: Play or pause. Right: Nothing";
    assert!(rig.has(both), "both values are said");
    for chip in ["Double tap: Play or pause", "Double tap: Nothing"] {
        assert_eq!(rig.selected(chip), Some(false), "{chip}");
    }
    rig.scroll(TO_PINCH);
    assert!(rig.has("Pinch once"));
    assert!(
        rig.drawn_switches()
            .iter()
            .all(|s| !s.title.starts_with("Pinch"))
    );
}

/// From the top of the page to the press and hold of the 6i, and to the pinches.
const TO_HOLD: f32 = 1_000.0;
const TO_PINCH: f32 = 1_350.0;

#[cfg(feature = "snapshots")]
#[test]
fn the_gestures_look_as_drawn() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, name) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        for (fixture, model, at) in [
            (SIX, "6i_taps", 560.0),
            (SIX, "6i_hold", TO_HOLD),
            (PRO_5, "pro_5_pinch", TO_PINCH),
            (SEVEN, "7_no_answer", TO_PINCH),
        ] {
            let mut rig = page(fixture, ReplayOptions::default(), theme);
            rig.advance_ms(1500);
            rig.scroll(at);
            rig.snapshot(&format!("huawei_{model}_{name}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}
