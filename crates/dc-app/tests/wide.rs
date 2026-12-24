//! A wide window: the page stays one column, and the column grows.
//!
//! derived-doc: design/mock/NOTES.md, "Wide windows", and design/mock/wide.js: the widths. The owner, 2026-12-24:
//! "I just wanted the middle screen to be wider not to put it side by side". The devices are those of the tests of
//! each page; their values are made up.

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
/// The page's column in each of them (the sidebar and the paddings take 328): 80% of the room, 700 to 1800.
const WIDTHS: [((f32, f32), f32); 4] = [
    (NARROW, 700.0),
    (TWO, 1017.6),
    (THREE, 1785.6),
    (ULTRA, 1800.0),
];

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

/// The pages that grow, by name.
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

#[test]
fn the_page_is_one_column_that_grows_with_the_window() {
    let below = |rig: &Rig, titles: &[&str], what: &str| {
        let lefts = lefts(rig, titles);
        assert!(
            lefts.iter().all(|left| (left - lefts[0]).abs() < 1.0),
            "{what}: {lefts:?}"
        );
        let tops: Vec<f32> = titles.iter().map(|title| text(rig, title).top()).collect();
        assert!(tops.is_sorted(), "{what}: {tops:?}");
    };
    let mouse = [
        "DPI",
        "Buttons",
        "Wheel",
        "Lighting",
        "Connection and power",
    ];
    for (window, _) in WIDTHS {
        // Tall enough for all of it: what is scrolled away is not painted.
        let tall = (window.0, 2600.0);
        let mut rig = input(mouse_with_keys(), None, ThemeMode::Dark);
        size(&mut rig, tall);
        below(&rig, &mouse, "mouse");
        let mut rig = galaxy(ThemeMode::Dark);
        size(&mut rig, tall);
        below(&rig, &["Earbuds", "Listening mode", "More"], "galaxy");
        let mut rig = sony(ThemeMode::Dark);
        rig.show(Screen::Settings);
        size(&mut rig, tall);
        below(&rig, &["General", "Shortcuts", "Privacy"], "settings");
    }
}

#[test]
fn every_page_has_the_width_of_the_mock_and_stands_in_the_middle() {
    for (name, mut rig) in pages() {
        if name == "home" {
            continue;
        }
        for (window, width) in WIDTHS {
            size(&mut rig, window);
            let (column, drawn) = rig.screen_probe().unwrap();
            assert!(
                (column.width() - width).abs() < 0.6,
                "{name} {window:?}: {column:?}"
            );
            assert!(drawn.width() <= width + 0.6, "{name} {window:?}: {drawn:?}");
            let middle = f32::midpoint(272.0, window.0);
            assert!(
                (column.center().x - middle).abs() < 1.0,
                "{name} {window:?}: {column:?}"
            );
        }
    }
}

/// In a wide window the batteries of a device stand beside its name, in the same card.
#[test]
fn the_batteries_stand_at_the_right_of_a_wide_hero() {
    let mut rig = galaxy(ThemeMode::Dark);
    let model = "Samsung Galaxy Buds Pro";
    for window in [NARROW, TWO] {
        size(&mut rig, window);
        assert!(text(&rig, "Left").top() > text(&rig, model).bottom());
    }
    for window in [THREE, ULTRA] {
        size(&mut rig, window);
        let (label, name) = (text(&rig, "Left"), text(&rig, model));
        assert!(
            label.left() > name.right(),
            "{window:?}: {label:?} {name:?}"
        );
        assert!(text(&rig, "Earbuds").top() > label.bottom(), "{window:?}");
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
        // The track is where it is now, and the held handle follows the pointer to its end.
        let track = rig.sliders()[last].0;
        rig.move_held_to(egui::pos2(track.right() + 40.0, track.center().y));
        assert_eq!(fake.sets(), [], "{first:?} to {then:?}: still held");
        rig.release_at(egui::pos2(track.right() + 40.0, track.center().y));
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

/// The drawing of a keyboard grows to a size at which its keys are large, and no further.
#[test]
fn the_drawing_of_a_keyboard_stays_in_the_middle_of_its_group() {
    let mut rig = input(fun60(), Some(InputSub::Keys), ThemeMode::Dark);
    let keys = |rig: &Rig| {
        let of = |t: &str| text(rig, t);
        (of("Esc"), of("Backspace"))
    };
    size(&mut rig, NARROW);
    let (first, last) = keys(&rig);
    let narrow = last.right() - first.left();
    size(&mut rig, ULTRA);
    let (first, last) = keys(&rig);
    let wide = last.right() - first.left();
    assert!(wide > narrow * 1.4 && wide < 1180.0, "{narrow} {wide}");
    let (column, _) = rig.screen_probe().unwrap();
    assert!(first.left() > column.left() + 200.0, "{first:?} {column:?}");
    assert!(last.right() < column.right() - 200.0, "{last:?} {column:?}");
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
    for page in [Route::Check(Some(id)), Route::Check(None)] {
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
