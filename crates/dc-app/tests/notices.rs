//! The bell button and its popover, in the whole window.
//!
//! derived-doc: design/mock/NOTES.md, "Notifications button", and design/mock/index.html `bellHtml`,
//! `noticesHtml`, `placeNotices`. The rules of clearing have their own tests in the view layer; here they
//! are checked from the button to the page.

#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "a test: positions in points, and a lock of its own fake"
)]

mod rig;

use dc_api::input_devices::{InputSetting, InputState};
use dc_app::route::Route;
use dc_app::window::Chrome;
use egui::{Rect, pos2, vec2};
use rig::inputs::{Fake, MOUSE, away, charged, failed, home, mouse};
use rig::{Rig, ThemeMode};

const NONE: &str = "Notifications";
const ONE: &str = "Notifications: 1 needs attention";
const TWO: &str = "Notifications: 2 need attention";
const EMPTY: &str = "Nothing needs attention";
const TITLE: &str = "Needs attention";
const LOW_CANS: &str = "Studio Cans battery is low (12%)";

fn low() -> String {
    format!("{MOUSE} battery is low (9%)")
}

fn unconfirmed() -> String {
    format!("{MOUSE} did not confirm a change")
}

fn clear(title: &str) -> String {
    format!("Clear: {title}")
}

/// A mouse with a low battery and a change it did not confirm: two notices.
fn two() -> (Rig, Fake) {
    let fake = Fake::with(vec![failed(
        charged(mouse(), 9),
        InputSetting::PollingRate(500),
    )]);
    (home(&fake, ThemeMode::Dark), fake)
}

/// The next look of the app at the mouse, which now is `s`.
fn becomes(rig: &mut Rig, fake: &Fake, s: dc_api::input_devices::InputSnapshot) {
    fake.0.lock().unwrap().list = vec![s];
    rig.advance_ms(2_000);
}

fn is_open(rig: &Rig) -> bool {
    rig.count(TITLE) + rig.count(EMPTY) == 1
}

#[test]
fn the_bell_opens_the_rows_and_home_has_none_of_them() {
    let (mut rig, _) = two();
    assert_eq!(rig.bell_name(), TWO);
    for title in [TITLE, &low(), &unconfirmed()] {
        assert_eq!(rig.count(title), 0, "{title} is not on Home");
    }
    rig.open_notices();
    for title in [TITLE, &low(), &unconfirmed()] {
        assert_eq!(rig.count(title), 1, "{title} is in the popover");
        assert!(title == TITLE || rig.count(&clear(title)) == 1);
    }
    assert_eq!(rig.description_of(&low()).as_deref(), Some("Read at 14:32"));
    rig.click(&unconfirmed());
    assert_eq!(rig.route(), Route::Device(mouse().peripheral.id));
    assert!(!is_open(&rig), "going there closes it");
    assert_eq!(rig.bell_name(), TWO, "going there clears nothing");
}

#[test]
fn the_bell_is_on_every_page_in_every_window() {
    for chrome in [Chrome::Mac, Chrome::Right] {
        for (width, height) in [(1140.0, 780.0), (760.0, 640.0), (720.0, 560.0)] {
            let mut rig = Rig::state("home.dark.batt-low").with_chrome(chrome);
            rig.resize(width, height, 1.0);
            let id = rig.device().id;
            for route in [
                Route::Home,
                Route::Batteries,
                Route::Settings,
                Route::Device(id),
            ] {
                let at = format!("{chrome:?} {width} {route:?}");
                rig.go(route);
                let bell = rig.rect_of(ONE);
                assert_eq!(bell.size(), vec2(32.0, 32.0), "{at}");
                // `.titlebar height: 46px` holds the traffic lights; `.search-row margin-top: 2px`.
                assert_eq!(bell.top(), 11.0 + 46.0 + 2.0, "{at}");
                rig.open_notices();
                let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(width, height));
                let row = rig.rect_of(LOW_CANS);
                assert!(window.shrink(12.0).contains_rect(row), "{at}: {row:?}");
                assert_eq!(rig.route(), route, "{at}: the page stays");
                rig.press_escape();
                assert!(!is_open(&rig), "{at}");
            }
        }
    }
}

#[test]
fn the_popover_opens_over_the_search_for_a_new_device() {
    // Its circles turn without an end, so the frames are counted here and not run until they rest.
    let mut rig = Rig::state("home.dark.batt-low");
    rig.go_one_frame(Route::AddDevice);
    rig.click_and_step(ONE);
    rig.step();
    assert_eq!(rig.count(LOW_CANS), 1);
    assert_eq!(rig.route(), Route::AddDevice);
}

#[test]
fn the_bell_is_beside_search_and_alone_in_the_rail() {
    let mut rig = Rig::state("home.dark");
    let (search, bell) = (rig.rect_of("Search"), rig.rect_of(NONE));
    // `.search-row gap: 8px`, in the place that the search field had alone.
    assert_eq!(bell.left(), search.right() + 8.0);
    assert_eq!(bell.center().y, search.center().y);
    rig.resize(760.0, 640.0, 1.0);
    assert_eq!(rig.count("Search"), 0);
    assert_eq!(rig.rect_of(NONE).center().x, 46.0, "the middle of the rail");
}

#[test]
fn clearing_hides_the_notice_and_nothing_else() {
    let (mut rig, _) = two();
    rig.go(Route::Batteries);
    let page = |rig: &Rig| {
        let texts = rig.painted_texts().into_iter();
        // The bell's own badge is the only text that may differ.
        texts
            .filter(|(t, _, at)| !(at.y < 90.0 && t.len() == 1))
            .collect::<Vec<_>>()
    };
    let before = page(&rig);
    rig.open_notices();
    let x = rig.rect_of(&clear(&low()));
    rig.click_at(x.center());
    assert_eq!(rig.count(&low()), 0);
    assert_eq!(rig.count(&unconfirmed()), 1);
    assert!(is_open(&rig), "it stays open");
    assert_eq!(rig.bell_name(), ONE);
    rig.click("Clear all");
    assert_eq!(rig.count(EMPTY), 1);
    assert_eq!(rig.count("Clear all"), 0);
    assert_eq!(rig.bell_name(), NONE);
    rig.press_escape();
    assert_eq!(
        page(&rig),
        before,
        "the page, its colours and the Batteries badge"
    );
    // The change that was not confirmed is still told of on the page of the device.
    rig.go(Route::Device(mouse().peripheral.id));
    assert!(
        rig.painted_texts().iter().any(
            |(t, ..)| t == &format!("{MOUSE} did not confirm the change. Still 1000 a second.")
        ),
        "{:?}",
        rig.painted_texts()
    );
}

#[test]
fn a_cleared_notice_comes_back_when_it_begins_again() {
    let fake = Fake::with(vec![charged(mouse(), 9)]);
    let mut rig = home(&fake, ThemeMode::Dark);
    rig.open_notices();
    rig.click(&clear(&low()));
    rig.press_escape();
    becomes(&mut rig, &fake, charged(mouse(), 8));
    assert_eq!(rig.bell_name(), NONE, "the same condition goes on");
    becomes(&mut rig, &fake, away(charged(mouse(), 8), InputState::Off));
    becomes(&mut rig, &fake, charged(mouse(), 8));
    assert_eq!(rig.bell_name(), NONE, "being away is not recovering");
    becomes(&mut rig, &fake, charged(mouse(), 80));
    assert_eq!(rig.bell_name(), NONE);
    becomes(&mut rig, &fake, charged(mouse(), 9));
    assert_eq!(rig.bell_name(), ONE, "low again");
}

#[test]
fn a_click_beside_the_popover_only_closes_it() {
    let (mut rig, _) = two();
    let batteries = rig.rect_of("Settings").center();
    rig.open_notices();
    rig.click_at(batteries);
    assert!(!is_open(&rig));
    assert_eq!(rig.route(), Route::Home, "the click went no further");
    rig.click_at(batteries);
    assert_eq!(rig.route(), Route::Settings);
    // The bell itself closes it too.
    let bell = rig.rect_of(TWO).center();
    rig.click_at(bell);
    assert!(is_open(&rig));
    rig.click_at(bell);
    assert!(!is_open(&rig));
}

#[test]
fn the_keyboard_opens_clears_and_closes() {
    let (mut rig, _) = two();
    rig.press_tab();
    assert_eq!(rig.focused_label().as_deref(), Some(TWO));
    rig.press_and_collect(egui::Key::Enter);
    assert!(is_open(&rig));
    assert_eq!(rig.focused_label().as_deref(), Some("Clear all"));
    // Tab goes over what is in the popover and over nothing behind it.
    let mut stops = rig.tab_stops(20);
    stops.sort();
    let mut inside = vec![
        "Clear all".to_owned(),
        low(),
        clear(&low()),
        unconfirmed(),
        clear(&unconfirmed()),
    ];
    inside.sort();
    assert_eq!(stops, inside);
    while rig.focused_label() != Some(clear(&low())) {
        rig.press_tab();
    }
    rig.press_and_collect(egui::Key::Enter);
    assert_eq!(rig.count(&low()), 0);
    assert_eq!(
        rig.focused_label(),
        Some(clear(&unconfirmed())),
        "the x of the next row"
    );
    rig.press_escape();
    assert!(!is_open(&rig));
    assert_eq!(
        rig.focused_label().as_deref(),
        Some(ONE),
        "back on the bell"
    );
}

#[test]
fn escape_closes_the_popover_and_not_the_page() {
    let mut rig = Rig::state("home.dark.batt-low");
    let route = Route::Device(rig.device().id);
    rig.go(route);
    rig.open_notices();
    rig.press_escape();
    assert!(!is_open(&rig));
    assert_eq!(rig.route(), route);
}

#[test]
fn many_notices_scroll_in_a_short_window() {
    let list = (1..=12).map(|id| {
        let mut s = charged(mouse(), 9);
        s.peripheral.id = dc_core::DeviceId::from_bytes([id; 16]);
        s
    });
    let fake = Fake::with(list.collect());
    let mut rig = home(&fake, ThemeMode::Dark);
    rig.resize(720.0, 560.0, 1.0);
    assert_eq!(rig.bell_name(), "Notifications: 12 need attention");
    rig.open_notices();
    let rows = |rig: &Rig| rig.rects_containing(&clear(&low()));
    let bottom = |rig: &Rig| rows(rig).iter().map(Rect::bottom).fold(0.0, f32::max);
    assert!(bottom(&rig) > 560.0, "more than fits");
    let at = rig.rect_of("Clear all").center() + vec2(0.0, 80.0);
    rig.scroll_at(at, 2000.0);
    assert!(bottom(&rig) <= 560.0 - 12.0, "{}", bottom(&rig));
}

#[cfg(feature = "snapshots")]
#[test]
fn the_popover_matches_its_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    let mut keep = |rig: &mut Rig, name: &str| {
        rig.snapshot(name);
        results.extend(rig.take_snapshot_results());
    };
    for (theme, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        let s = failed(charged(mouse(), 9), InputSetting::PollingRate(500));
        let mut rig = home(&Fake::with(vec![s]), mode);
        rig.open_notices();
        keep(&mut rig, &format!("notices_open_{theme}"));
        rig.click("Clear all");
        keep(&mut rig, &format!("notices_empty_{theme}"));
        let mut rig = Rig::state(&format!("home.{theme}.batt-low"));
        rig.resize(760.0, 640.0, 1.0);
        rig.open_notices();
        keep(&mut rig, &format!("notices_rail_{theme}"));
    }
}
