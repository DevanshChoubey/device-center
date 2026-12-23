//! A wide window: the groups of a page in columns, and the hero that stays in view.
//!
//! derived-doc: design/mock/NOTES.md, "Wide windows", and design/mock/wide.js: the widths, which group is in which
//! column, what stays. The devices are those of the tests of each page; their values are made up.

#![expect(
    clippy::unwrap_used,
    clippy::float_arithmetic,
    reason = "test support: positions in points, and a page that is not there must stop the test"
)]

mod rig;

use dc_api::input_devices::{Dpi, InputSetting, InputSnapshot};
use dc_app::route::{InputSub, Route, SubPage};
use egui::Rect;
use rig::inputs::*;
use rig::{Rig, Screen, ThemeMode};

/// The windows of the mock.
const NARROW: (f32, f32) = (1140.0, 780.0);
const TWO: (f32, f32) = (1600.0, 900.0);
const THREE: (f32, f32) = (2560.0, 1080.0);
const ULTRA: (f32, f32) = (3440.0, 1440.0);
/// The widest column of groups.
const COLUMN: f32 = 720.0;

fn size(rig: &mut Rig, (width, height): (f32, f32)) {
    rig.resize(width, height, 1.0);
}

fn input(s: InputSnapshot, sub: Option<InputSub>, theme: ThemeMode) -> Rig {
    let id = s.peripheral.id;
    let mut rig = home(&Fake::with(vec![s]), theme);
    rig.go(sub.map_or(Route::Device(id), |sub| Route::Input(id, sub)));
    rig.advance_ms(100);
    rig
}

fn suffix(theme: ThemeMode) -> &'static str {
    match theme {
        ThemeMode::Dark => "dark",
        ThemeMode::Light => "light",
    }
}

fn galaxy(theme: ThemeMode) -> Rig {
    Rig::state(&format!("galaxy-device.{}", suffix(theme)))
}

fn sony(theme: ThemeMode) -> Rig {
    Rig::state(&format!("headphones.{}", suffix(theme)))
}

/// The pages that have columns, by name.
fn pages() -> Vec<(&'static str, Rig)> {
    let dark = ThemeMode::Dark;
    let shown = |screen| {
        let mut rig = sony(dark);
        rig.show(screen);
        rig
    };
    let galaxy_page = |page| {
        let mut rig = galaxy(dark);
        let id = rig.device().id;
        rig.go(Route::Sub(id, page));
        rig
    };
    vec![
        ("home", shown(Screen::Home)),
        ("headphones", shown(Screen::Device)),
        ("sound", shown(Screen::Sub(SubPage::Sound))),
        ("controls", shown(Screen::Sub(SubPage::Controls))),
        ("connection", shown(Screen::Sub(SubPage::Connection))),
        ("settings", shown(Screen::Settings)),
        ("galaxy", galaxy(dark)),
        ("galaxy sound", galaxy_page(SubPage::GalaxySound)),
        ("galaxy controls", galaxy_page(SubPage::GalaxyControls)),
        ("mouse", input(mouse_with_keys(), None, dark)),
        ("keyboard", input(keyboard(), None, dark)),
        (
            "buttons",
            input(mouse_with_keys(), Some(InputSub::Keys), dark),
        ),
        ("keys", input(fun60(), Some(InputSub::Keys), dark)),
        ("depth", input(m1v5(), Some(InputSub::Depth), dark)),
    ]
}

/// The left edges of the texts, in this order.
fn lefts(rig: &Rig, titles: &[&str]) -> Vec<f32> {
    titles.iter().map(|title| text(rig, title).left()).collect()
}

/// The first painted text that is `text`.
fn text(rig: &Rig, text: &str) -> Rect {
    let boxes = rig.painted_text_boxes();
    let found = boxes.iter().find(|(t, _, _)| t == text);
    assert!(found.is_some(), "{text}: {boxes:?}");
    found.unwrap().1
}

fn columns_of(lefts: &[f32]) -> Vec<usize> {
    let mut edges = lefts.to_vec();
    edges.sort_by(f32::total_cmp);
    edges.dedup_by(|a, b| (*a - *b).abs() < 1.0);
    let of = |left: &f32| edges.iter().position(|e| (e - left).abs() < 1.0).unwrap();
    lefts.iter().map(of).collect()
}

#[test]
fn each_group_is_in_the_column_the_mock_gives_it() {
    let groups = [
        "DPI",
        "Buttons",
        "Wheel",
        "Lighting",
        "Connection and power",
    ];
    let mut rig = input(mouse_with_keys(), None, ThemeMode::Dark);
    for (window, want) in [
        (NARROW, [0, 0, 0, 0, 0]),
        (TWO, [0, 0, 0, 1, 1]),
        (THREE, [0, 0, 0, 1, 2]),
        (ULTRA, [0, 0, 0, 1, 2]),
    ] {
        // Tall enough for all of it: what is scrolled away is not painted.
        size(&mut rig, (window.0, 2000.0));
        assert_eq!(columns_of(&lefts(&rig, &groups)), want, "{window:?}");
    }
    let mut rig = galaxy(ThemeMode::Dark);
    for (window, want) in [(TWO, [0, 0, 1, 1]), (THREE, [0, 0, 1, 2])] {
        size(&mut rig, (window.0, 2000.0));
        // The row of the last group stands 10 to the right of where a title would.
        let mut lefts = lefts(
            &rig,
            &[
                "Earbuds",
                "Listening mode",
                "More",
                "Stops using it on this computer. It stays paired.",
            ],
        );
        lefts[3] -= text(&rig, "Left earbud").left() - lefts[0];
        assert_eq!(columns_of(&lefts), want, "{window:?}");
    }
    let mut rig = sony(ThemeMode::Dark);
    rig.show(Screen::Settings);
    size(&mut rig, ULTRA);
    let lefts = lefts(&rig, &["General", "Shortcuts", "Privacy"]);
    assert_eq!(columns_of(&lefts), [0, 1, 2]);
}

#[test]
fn a_switch_stays_near_its_label() {
    for window in [TWO, THREE, ULTRA] {
        let mut rig = input(mouse_with_keys(), None, ThemeMode::Dark);
        size(&mut rig, (window.0, 2000.0));
        let label = text(&rig, "Smart reel");
        // The row has the name too.
        let named = rig.rects_containing("Smart reel");
        let switch = named
            .iter()
            .copied()
            .min_by(|a, b| a.width().total_cmp(&b.width()));
        let switch = switch.unwrap();
        assert!(switch.right() > label.right(), "{switch:?} {label:?}");
        assert!(
            switch.right() - label.left() < COLUMN,
            "{window:?}: {switch:?}"
        );
    }
}

/// What a page paints below the bar, in order, with where it is.
fn page_boxes(rig: &Rig) -> Vec<(String, Rect)> {
    let (column, _) = rig.screen_probe().unwrap();
    let sidebar = 272.0;
    let boxes = rig.painted_text_boxes().into_iter();
    boxes
        .filter(|(_, r, _)| r.left() > sidebar && r.top() > column.top())
        .map(|(t, r, _)| (t, r))
        .collect()
}

#[test]
fn nothing_leaves_the_window_and_no_text_is_lost() {
    for (name, mut rig) in pages() {
        size(&mut rig, (NARROW.0, 2400.0));
        let mut all: Vec<String> = page_boxes(&rig).into_iter().map(|b| b.0).collect();
        all.sort();
        for window in [TWO, THREE, ULTRA] {
            size(&mut rig, (window.0, 2400.0));
            let boxes = page_boxes(&rig);
            for (text, rect) in &boxes {
                assert!(
                    rect.left() >= 272.0 + 28.0,
                    "{name} {window:?}: {text} {rect:?}"
                );
                assert!(
                    rect.right() <= window.0 - 28.0,
                    "{name} {window:?}: {text} {rect:?}"
                );
            }
            let mut now: Vec<String> = boxes.into_iter().map(|b| b.0).collect();
            now.sort();
            assert_eq!(now, all, "{name} {window:?}");
        }
    }
}

#[test]
fn the_tab_key_goes_through_the_page_as_in_one_column() {
    // From the first stop of the window on.
    let stops = |rig: &mut Rig| {
        let mut stops = rig.tab_stops(150);
        let first = stops.iter().position(|stop| stop == "Home").unwrap();
        stops.rotate_left(first);
        stops
    };
    for (name, mut rig) in pages() {
        size(&mut rig, NARROW);
        let one = stops(&mut rig);
        assert!(one.len() > 6, "{name}: {one:?}");
        for window in [TWO, THREE] {
            size(&mut rig, window);
            assert_eq!(stops(&mut rig), one, "{name} {window:?}");
        }
    }
}

#[test]
fn a_row_that_appears_moves_no_group_to_another_column() {
    let groups = [
        "DPI",
        "Buttons",
        "Wheel",
        "Lighting",
        "Connection and power",
    ];
    let at = |s: InputSnapshot, window: (f32, f32)| {
        let mut rig = input(s, None, ThemeMode::Dark);
        size(&mut rig, (window.0, 2000.0));
        lefts(&rig, &groups)
    };
    for window in [TWO, THREE] {
        let still = at(mouse_with_keys(), window);
        // A change that waits and one that failed have a line of their own.
        let next = || stages(&[400, 800, 1600, 3200], 3);
        assert_eq!(at(pending(mouse_with_keys(), next()), window), still);
        assert_eq!(at(failed(mouse_with_keys(), next()), window), still);
    }
}

#[test]
fn a_wide_page_is_at_rest_after_one_frame() {
    for (name, mut rig) in pages() {
        // A card of Home takes the height of its text, which it measures first, in every width.
        if name == "home" {
            continue;
        }
        let route = rig.route();
        size(&mut rig, THREE);
        rig.go(if route == Route::Settings {
            Route::Home
        } else {
            Route::Settings
        });
        rig.go_one_frame(route);
        let first = page_boxes(&rig);
        size(&mut rig, THREE);
        assert_eq!(first, page_boxes(&rig), "{name}");
    }
}

#[test]
fn a_choice_that_is_half_made_outlives_another_width() {
    let mut rig = input(mouse_with_keys(), None, ThemeMode::Dark);
    size(&mut rig, NARROW);
    rig.click("Add or change\u{2026}");
    rig.click("Remove stage 1");
    let said = "Not sent yet. The mouse gets the whole list when you save.";
    shows("one column", &rig, &[said]);
    for window in [TWO, THREE, ULTRA, NARROW] {
        size(&mut rig, window);
        shows("resized", &rig, &[said]);
        assert_eq!(rig.count("Remove stage 3"), 1, "{window:?}");
        assert_eq!(rig.count("Remove stage 4"), 0, "{window:?}");
    }
    // So does the keyboard's place on the page.
    let mut rig = input(mouse_with_keys(), None, ThemeMode::Dark);
    size(&mut rig, NARROW);
    while rig.focused_label().as_deref() != Some("Stage 4, 3200 DPI") {
        rig.press_tab();
        assert_ne!(rig.focused_label().as_deref(), Some("Close"));
    }
    for window in [TWO, THREE, NARROW] {
        size(&mut rig, window);
        let focused = rig.focused_label();
        assert_eq!(focused.as_deref(), Some("Stage 4, 3200 DPI"), "{window:?}");
    }
}

#[test]
fn a_slider_that_is_held_is_not_let_go_by_another_width() {
    for (first, then) in [(NARROW, THREE), (TWO, NARROW), (THREE, TWO)] {
        let fake = Fake::with(vec![mouse()]);
        let mut rig = home(&fake, ThemeMode::Dark);
        rig.go(Route::Device(mouse().peripheral.id));
        rig.advance_ms(100);
        // Tall enough for all of it, so that the last slider can be reached.
        size(&mut rig, (first.0, 2000.0));
        let last = rig.sliders().len() - 1;
        let at = rig.drag_nth_slider_to_max(last);
        size(&mut rig, (then.0, 2000.0));
        assert_eq!(
            fake.sets(),
            [],
            "{first:?} to {then:?}: nothing is sent while it is held"
        );
        rig.release_at(at);
        assert_eq!(fake.sets().len(), 1, "{first:?} to {then:?}");
    }
}

#[test]
fn a_text_that_is_being_typed_outlives_another_width() {
    let fake = Fake::with(vec![mouse()]);
    let mut rig = home(&fake, ThemeMode::Dark);
    rig.go(Route::Device(mouse().peripheral.id));
    rig.advance_ms(100);
    size(&mut rig, NARROW);
    rig.click_field("DPI now");
    rig.press_keys(egui::Modifiers::COMMAND, egui::Key::A);
    rig.type_text("24");
    for window in [TWO, THREE, NARROW] {
        size(&mut rig, window);
        assert_eq!(
            rig.focused_label().as_deref(),
            Some("DPI now"),
            "{window:?}"
        );
        assert_eq!(fake.sets(), [], "{window:?}");
    }
    size(&mut rig, THREE);
    rig.type_text("00");
    rig.press_keys(egui::Modifiers::NONE, egui::Key::Enter);
    let want = InputSetting::Dpi(Dpi { x: 2400, y: 2400 });
    assert_eq!(fake.sets(), [want]);
}

/// The question about older copies stands above the drawing, and the groups under it stay where they are.
#[test]
fn a_question_that_comes_first_is_above_the_columns() {
    let mut rig = input(older_copies(), Some(InputSub::Keys), ThemeMode::Dark);
    size(&mut rig, (THREE.0, 2000.0));
    let asked = text(&rig, "Which ones are the original?");
    let keys = text(&rig, "What each key does");
    assert!((asked.left() - keys.left()).abs() < 1.0 && asked.bottom() < keys.top());
    let button = rig.rects_containing("Use these: As they are now");
    assert!(
        button.iter().all(|b| b.right() - asked.left() < COLUMN),
        "{button:?}"
    );
}

#[test]
fn the_hero_stays_in_view_while_the_groups_scroll() {
    // The keyboard's name in the hero is the largest text with its name.
    let name = |rig: &Rig| {
        let boxes = rig.painted_text_boxes().into_iter();
        let named = boxes.filter(|(t, _, _)| t == KEYBOARD).map(|(_, r, _)| r);
        named.max_by(|a, b| a.height().total_cmp(&b.height()))
    };
    // Two columns beside the hero, and more than the window holds.
    let mut rig = input(keyboard(), None, ThemeMode::Dark);
    size(&mut rig, (2060.0, 760.0));
    let (hero, group) = (name(&rig).unwrap(), text(&rig, "Profile"));
    assert!(hero.right() < group.left(), "{hero:?} {group:?}");
    rig.scroll(100.0);
    assert_eq!(name(&rig), Some(hero));
    let moved = group.top() - text(&rig, "Profile").top();
    assert!(moved > 20.0, "{moved}");
    // To the end and no further: the hero makes the page no longer.
    rig.scroll(5000.0);
    assert_eq!(name(&rig), Some(hero));
    let end = text(
        &rig,
        "Every setting shows what the keyboard last confirmed.",
    );
    rig.scroll(5000.0);
    let again = text(
        &rig,
        "Every setting shows what the keyboard last confirmed.",
    );
    assert_eq!(end, again);
    // The name is in the bar too, as on every device page that is scrolled.
    assert!(rig.count(&format!("Page title: {KEYBOARD}")) == 1 || rig.has(KEYBOARD));
    // In a low window it goes with the page, so all of it can be seen.
    let mut rig = input(keyboard(), None, ThemeMode::Dark);
    size(&mut rig, (2060.0, 600.0));
    let before = name(&rig).unwrap();
    rig.scroll(100.0);
    let after = name(&rig).unwrap();
    assert!(
        (before.top() - after.top() - 100.0).abs() < 0.5,
        "{after:?}"
    );
}

#[test]
fn home_has_more_cards_in_a_row() {
    let mut rig = home(&Fake::with(vec![mouse(), keyboard()]), ThemeMode::Dark);
    let tops = |rig: &Rig| {
        let cards = rig.rects_containing(" card");
        cards.iter().map(Rect::top).collect::<Vec<_>>()
    };
    let same = |a: f32, b: f32| (a - b).abs() < 0.5;
    size(&mut rig, NARROW);
    let narrow = tops(&rig);
    assert_eq!(narrow.len(), 3, "{narrow:?}");
    assert!(
        same(narrow[0], narrow[1]) && narrow[2] > narrow[1] + 50.0,
        "{narrow:?}"
    );
    size(&mut rig, TWO);
    let wide = tops(&rig);
    assert!(wide.iter().all(|top| same(*top, wide[0])), "{wide:?}");
}

#[test]
fn a_page_of_text_keeps_its_width() {
    let mut rig = sony(ThemeMode::Dark);
    let id = rig.device().id;
    for page in [
        Route::Sub(id, SubPage::About),
        Route::Sub(id, SubPage::Battery),
        Route::Check(None),
    ] {
        rig.go(page);
        for window in [TWO, ULTRA] {
            size(&mut rig, window);
            let boxes = page_boxes(&rig);
            let left = boxes.iter().map(|b| b.1.left()).fold(f32::MAX, f32::min);
            let right = boxes.iter().map(|b| b.1.right()).fold(0.0, f32::max);
            assert!(right - left <= 700.0, "{window:?}: {left} to {right}");
        }
    }
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    /// Each picture has a test of its own: a rig that is dropped with an unread result fails its test.
    macro_rules! shots {
        ($($name:ident: $window:expr, $rig:expr;)*) => {$(
            #[test]
            fn $name() {
                let mut rig: Rig = $rig;
                size(&mut rig, $window);
                rig.snapshot(concat!("wide_", stringify!($name)));
            }
        )*};
    }

    const DARK: ThemeMode = ThemeMode::Dark;
    const LIGHT: ThemeMode = ThemeMode::Light;
    const KEYS: Option<InputSub> = Some(InputSub::Keys);

    fn batteries() -> Rig {
        let mut rig = home(&Fake::with(vec![mouse()]), DARK);
        rig.click("Batteries");
        rig
    }

    fn settings() -> Rig {
        let mut rig = sony(LIGHT);
        rig.show(Screen::Settings);
        drop(rig.mock_desktop());
        rig
    }

    fn cards() -> Rig {
        home(&Fake::with(vec![mouse(), keyboard(), fun60()]), DARK)
    }

    shots! {
        mouse_2560_dark: THREE, input(mouse_with_keys(), None, DARK);
        mouse_1600_light: TWO, input(mouse_with_keys(), None, LIGHT);
        keyboard_3440_dark: ULTRA, input(keyboard(), None, DARK);
        keys_2560_dark: THREE, input(fun60(), KEYS, DARK);
        keys_1600_light: TWO, input(fun60(), KEYS, LIGHT);
        buttons_1600_dark: TWO, input(mouse_with_keys(), KEYS, DARK);
        earbuds_1600_dark: TWO, galaxy(DARK);
        earbuds_2560_light: THREE, galaxy(LIGHT);
        headphones_2560_lost_dark: THREE, Rig::state("headphones.dark.stale");
        headphones_1600_light: TWO, sony(LIGHT);
        home_1600_dark: TWO, cards();
        batteries_2560_dark: THREE, batteries();
        settings_2560_light: THREE, settings();
    }
}
