//! A Sony protocol v2 device's Touch Controls page and its More row (feature 7, gap G124), through
//! the app's pages.
//!
//! The sessions are `fixtures/sony_v2_*touch*_derived.txt` and `sony_v2_wf_limited_derived.txt`,
//! written by `fixtures/gen_sony_touch.py` from `crates/dc-api/tests/fixtures/wf_xm5_init_derived.txt`
//! (derived-upstream, sonySocketV2.js, c7d169b; the values are synthetic, not observed). Every
//! expected text is the approved mock's (design/mock/index.html `pageSonyTouch`, `stSub`,
//! `ST_FN`, `ST_CYCLE`, `ST_LINE`, `ST_LIMITED`, `pageWalk`; approved 2026-12-06 as drawn in
//! 4376cc1, `stouch-limited` by ruling the same day), never output of the app.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::{Route, SubPage};
use dc_core::{Freshness, LinkState, Reading};
use rig::{Rig, Screen, ThemeMode};

const BASE: &str = "sony_v2_walk_touch_derived.txt";
/// What a page says in place of settings the app does not draw.
const NOTICE: &str = "Settings for this model aren't in the app yet; use the `dcx` CLI";
const FUNCTIONS: [&str; 4] = ["Noise control", "Volume", "Playback", "Nothing"];
const CYCLES: [&str; 4] = [
    "Noise cancelling, Ambient sound, Off",
    "Noise cancelling, Ambient sound",
    "Noise cancelling, Off",
    "Ambient sound, Off",
];
const TOUCH_NOTE: &str = "What each earbud's taps and touch and hold do. Sony decides the gestures within each function.";
const CYCLE_NOTE: &str = "What a touch sensor set to Noise control steps through.";
const WAITING: &str = "Waiting for Walk Buds to confirm\u{2026}";

fn rig_at(fixture: &str, mode: ThemeMode, screen: Screen) -> Rig {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), mode);
    rig.at("14:28:01");
    rig.show(screen);
    rig
}

fn touch_page(fixture: &str) -> Rig {
    rig_at(fixture, ThemeMode::Dark, Screen::Sub(SubPage::SonyTouch))
}

fn connected(rig: &Rig) -> bool {
    matches!(rig.device().link, LinkState::Connected { .. })
}

// stouch-page (`pageWalk`): Touch Controls and About under More. Since G141 the device's other
// settings are above them (design/mock/brands/sonyv2.js), so `pageWalk`'s footnote about `dcx` is
// gone, and there is a Connection row.
#[test]
fn the_v2_device_page_has_touch_controls_and_about_under_more() {
    let mut rig = rig_at(BASE, ThemeMode::Dark, Screen::Device);
    // High enough that More is in view for the click below.
    rig.resize(1140.0, 2400.0, 1.0);
    assert!(connected(&rig));
    assert!(rig.has("More"));
    assert!(rig.has("Touch Controls"));
    assert_eq!(
        rig.description_of("Touch Controls").as_deref(),
        Some("Left noise control \u{b7} right playback")
    );
    assert!(rig.has("About"));
    assert_eq!(
        rig.description_of("About").as_deref(),
        Some("Firmware 2.0.1")
    );
    assert!(!rig.has(NOTICE));
    assert!(rig.has("Connection"));
    assert!(rig.has("Listening mode"));
    for text in ["Sound", "Controls & Gestures"] {
        assert_eq!(rig.count(text), 0, "{text}: a row of the WH-1000XM4's page");
    }
    rig.click("Touch Controls");
    let id = rig.device().id;
    assert_eq!(rig.route(), Route::Sub(id, SubPage::SonyTouch));
    assert!(rig.has("Page title: Touch Controls"));
}

// stouch: both groups, the model's functions in its order, what the earbuds confirmed, and the
// footnotes.
#[test]
fn the_page_shows_what_the_earbuds_confirmed() {
    let rig = touch_page(BASE);
    assert!(rig.has("Touch sensor"));
    assert!(rig.has("Noise control cycle"));
    assert!(rig.has("Modes in the cycle"));
    for f in FUNCTIONS {
        assert_eq!(
            rig.selected(&format!("Left earbud: {f}")),
            Some(f == "Noise control"),
            "left {f}"
        );
        assert_eq!(
            rig.selected(&format!("Right earbud: {f}")),
            Some(f == "Playback"),
            "right {f}"
        );
    }
    for c in CYCLES {
        assert_eq!(
            rig.selected(&format!("Modes in the cycle: {c}")),
            Some(c == "Noise cancelling, Ambient sound"),
            "{c}"
        );
    }
    assert!(rig.has(TOUCH_NOTE));
    assert!(rig.has(CYCLE_NOTE));
    assert!(!rig.has(NOTICE));
}

// stouch-wait, then the read-back confirms (rule A5): the chip moves only when the earbuds say so.
#[test]
fn a_function_change_waits_for_the_earbuds_and_then_shows_it() {
    let mut rig = touch_page("sony_v2_walk_touch_write_derived.txt");
    let id = rig.device().id;
    rig.click("Left earbud: Volume");
    rig.advance_ms(5);
    assert!(connected(&rig), "the SET was not the one the fixture has");
    assert!(rig.core().write_pending(id));
    assert!(rig.has(WAITING));
    assert_eq!(rig.selected("Left earbud: Noise control"), Some(true));
    assert_eq!(rig.selected("Left earbud: Volume"), Some(false));
    assert!(
        rig.disabled("Right earbud: Nothing"),
        "the other chips are off"
    );
    assert!(rig.disabled("Modes in the cycle: Ambient sound, Off"));
    rig.at("14:28:02");
    assert!(connected(&rig));
    assert!(!rig.has(WAITING));
    assert_eq!(rig.selected("Left earbud: Volume"), Some(true));
    assert_eq!(rig.selected("Right earbud: Playback"), Some(true));
    assert!(!rig.disabled("Right earbud: Nothing"));
}

// stouch-failed.
#[test]
fn a_change_the_earbuds_never_confirm_says_what_is_still_on() {
    let mut rig = touch_page("sony_v2_walk_touch_never_derived.txt");
    rig.click("Left earbud: Volume");
    rig.advance_ms(5);
    assert!(connected(&rig), "the SET was not the one the fixture has");
    rig.at("14:28:07");
    assert!(
        rig.has("Walk Buds did not confirm the change. The left earbud is still on Noise control.")
    );
    assert!(rig.has("Try again"));
    assert_eq!(rig.selected("Left earbud: Noise control"), Some(true));
    // "Try again" sends the value asked for again; this time the earbuds confirm it (at 14:28:40,
    // as in headphones.rs's retry: the unanswered read-back is no longer owed).
    rig.at("14:28:40");
    rig.click("Try again");
    rig.advance_ms(5);
    assert!(connected(&rig), "the retry was not the SET the fixture has");
    assert!(rig.has(WAITING));
    rig.at("14:28:41");
    assert_eq!(rig.selected("Left earbud: Volume"), Some(true));
    assert!(!rig.has("Try again"));
}

// stouch-cycle-wait, then confirmed.
#[test]
fn a_cycle_change_waits_and_is_confirmed() {
    let mut rig = touch_page("sony_v2_walk_cycle_write_derived.txt");
    rig.click("Modes in the cycle: Noise cancelling, Off");
    rig.advance_ms(5);
    assert!(connected(&rig), "the SET was not the one the fixture has");
    assert!(rig.has(WAITING));
    assert!(
        rig.disabled("Left earbud: Volume"),
        "the other chips are off"
    );
    rig.at("14:28:02");
    assert!(!rig.has(WAITING));
    assert_eq!(
        rig.selected("Modes in the cycle: Noise cancelling, Off"),
        Some(true)
    );
}

// stouch-own: each side has the chips that the device listed for it.
#[test]
fn each_earbud_has_the_functions_the_device_lists_for_it() {
    let rig = touch_page("sony_v2_walk_touch_own_derived.txt");
    assert_eq!(
        rig.selected("Left earbud: Next and previous track"),
        Some(false)
    );
    assert_eq!(rig.selected("Right earbud: Playback"), Some(true));
    assert_eq!(rig.selected("Right earbud: Nothing"), Some(false));
    assert!(!rig.has("Right earbud: Volume"));
    assert!(!rig.has("Right earbud: Next and previous track"));
}

// stouch-unrec.
#[test]
fn an_unrecognised_function_locks_the_other_earbud() {
    let rig = touch_page("sony_v2_walk_touch_unrec_derived.txt");
    assert!(rig.has("Right earbud: unrecognised value (0x45). No option is selected."));
    assert!(rig.has("Device Center sets both earbuds in one change, so the left earbud cannot change until the right earbud has a function Device Center knows."));
    for f in FUNCTIONS {
        assert_eq!(rig.selected(&format!("Right earbud: {f}")), Some(false));
        assert!(rig.disabled(&format!("Left earbud: {f}")), "left {f}");
    }
    assert!(
        !rig.disabled("Right earbud: Volume"),
        "picking one still works"
    );
}

// The ruling of 2026-12-06 (stouch-limited): a WF-1000XM5 whose function list names only 0xFE
// shows the model wording on both rows and on the More row, with no value and no chips. (The
// mock draws the scene on its LinkBuds S, which also has the cycle group; the WF-1000XM5 has
// none, so the page here is the Touch sensor group alone.)
#[test]
fn a_device_that_lists_only_the_limited_setting_gets_the_model_wording() {
    const LIMITED: &str = "Device Center does not read touch controls on this model.";
    let mut rig = touch_page("sony_v2_wf_limited_derived.txt");
    assert!(rig.has("Touch sensor"));
    assert_eq!(rig.subs_of("Left earbud"), [LIMITED]);
    assert_eq!(rig.subs_of("Right earbud"), [LIMITED]);
    assert!(!rig.has("Left earbud: Noise control and Quick Access"));
    assert!(!rig.has(TOUCH_NOTE));
    assert!(
        !rig.has("Noise control cycle"),
        "the WF-1000XM5 has no cycle"
    );
    assert!(!rig.has("did not report this setting"));
    rig.show(Screen::Device);
    assert_eq!(
        rig.description_of("Touch Controls").as_deref(),
        Some(LIMITED)
    );
}

// stouch-notlisted: the WH-1000XM5 lists no 0x69.
#[test]
fn a_cycle_the_device_does_not_list_says_so() {
    let mut rig = Rig::new(
        "sony_v2_xm5_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig.show(Screen::Sub(SubPage::SonyTouch));
    assert!(
        !rig.has("Touch sensor"),
        "the WH-1000XM5 has no touch sensor"
    );
    assert_eq!(
        rig.subs_of("Modes in the cycle"),
        ["Studio Cans did not report this setting."]
    );
    assert!(!rig.has("What the noise control button steps through."));
}

// stouch-nc: not connected, every row says so, the footnote, and no old value.
#[test]
fn not_connected_shows_no_value() {
    let rig = touch_page(BASE);
    let mut device = rig.device().clone();
    let at = rig.core().now().0;
    device.link = LinkState::Lost { at };
    if let Reading::Value { freshness, .. } = &mut device.touch_functions {
        *freshness = Freshness::Stale { since: at };
    }
    if let Reading::Value { freshness, .. } = &mut device.nc_cycle {
        *freshness = Freshness::Stale { since: at };
    }
    let page = rig.painted_page(&device, SubPage::SonyTouch);
    assert!(page.has("Not connected"));
    assert!(page.has("Changes are off while not connected."));
    assert!(!page.has("Volume"));
    assert!(!page.has("Noise cancelling, Off"));
}

// stouch-earlier (G40 (h)): on a connected link, readings still from an earlier one are dated
// with the sub page's banner, from the readings this page draws (`drawn_freshness`), and shown.
// The whole-device "Connected · values from …" form needs every reading of the device old; it is
// the shared sub page code's (tests/sub.rs).
#[test]
fn values_from_an_earlier_link_are_dated() {
    let rig = touch_page(BASE);
    let mut device = rig.device().clone();
    // The link came up now; the values are from one that dropped a minute before.
    let now = rig.core().now().0;
    device.link = LinkState::Connected { since: now };
    let at = dc_core::Timestamp::from_millis(now.as_millis() - 60_000);
    for freshness in [
        match &mut device.touch_functions {
            Reading::Value { freshness, .. } => Some(freshness),
            Reading::Unsupported { .. } | Reading::Error(_) => None,
        },
        match &mut device.nc_cycle {
            Reading::Value { freshness, .. } => Some(freshness),
            Reading::Unsupported { .. } | Reading::Error(_) => None,
        },
    ]
    .into_iter()
    .flatten()
    {
        *freshness = Freshness::Stale { since: at };
    }
    let page = rig.painted_page(&device, SubPage::SonyTouch);
    assert!(
        page.labels.iter().any(|t| t == "Values from 14:27"),
        "{:?}",
        page.labels
    );
    assert!(page.has("Volume"), "the values are shown");
}

// stouch-reading: a first read in flight: each row's value is a skeleton.
#[test]
fn a_read_in_flight_draws_skeletons() {
    let rig = touch_page(BASE);
    let mut device = rig.device().clone();
    device.link = LinkState::Connected {
        since: rig.core().now().0,
    };
    device.touch_functions = Reading::Error(dc_core::ReadError::NotReadYet);
    device.nc_cycle = Reading::Error(dc_core::ReadError::NotReadYet);
    let page = rig.painted_page(&device, SubPage::SonyTouch);
    assert_eq!(page.skeletons, 3, "left, right and the cycle");
    assert!(!page.has(TOUCH_NOTE));
}

// Only a device whose page lists it opens it: any other goes back to its device page.
#[test]
fn the_page_on_a_device_without_it_redirects() {
    let mut rig = Rig::new(
        "xm4_mock_base_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    let id = rig.device().id;
    rig.go(Route::Sub(id, SubPage::SonyTouch));
    assert_eq!(rig.route(), Route::Device(id));
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    fn pair(name: &str, fixture: &str, screen: Screen, steps: impl Fn(&mut Rig)) {
        let mut results = egui_kittest::SnapshotResults::new();
        for (mode, theme) in [(ThemeMode::Dark, "dark"), (ThemeMode::Light, "light")] {
            let mut rig = rig_at(fixture, mode, screen);
            steps(&mut rig);
            rig.snapshot(&format!("{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }

    #[test]
    fn stouch_page() {
        pair("stouch_page", BASE, Screen::Device, |_| {});
    }

    #[test]
    fn stouch() {
        pair("stouch", BASE, Screen::Sub(SubPage::SonyTouch), |_| {});
    }

    #[test]
    fn stouch_wait() {
        pair(
            "stouch_wait",
            "sony_v2_walk_touch_write_derived.txt",
            Screen::Sub(SubPage::SonyTouch),
            |rig| {
                rig.click("Left earbud: Volume");
                rig.advance_ms(5);
            },
        );
    }

    #[test]
    fn stouch_own() {
        pair(
            "stouch_own",
            "sony_v2_walk_touch_own_derived.txt",
            Screen::Sub(SubPage::SonyTouch),
            |_| {},
        );
    }

    #[test]
    fn stouch_unrec() {
        pair(
            "stouch_unrec",
            "sony_v2_walk_touch_unrec_derived.txt",
            Screen::Sub(SubPage::SonyTouch),
            |_| {},
        );
    }

    #[test]
    fn stouch_limited() {
        pair(
            "stouch_limited",
            "sony_v2_wf_limited_derived.txt",
            Screen::Sub(SubPage::SonyTouch),
            |_| {},
        );
    }
}
