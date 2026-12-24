//! The window (P0-1) and keyboard focus (P0-4): the OS's own chrome, the rail below 900 pt, the
//! resize zones, the tab order, and the focus ring.
//!
//! Expected positions and behaviour come from the mock (`derived-doc: design/mock/index.html:<line>,
//! commit 6047e05`) and from `design/mock/NOTES.md`, "UX review P0", never from the app's own
//! output. The rig draws the macOS traffic lights unless a test asks for the right-hand chrome.

#![expect(
    clippy::panic,
    reason = "test code: a mock value that is not there must stop the test"
)]

mod rig;

use dc_app::route::{Route, SubPage};
use dc_app::window::Chrome;
use egui::{Key, Rect, ViewportCommand, pos2, vec2};
use rig::window::{ACCENT_DARK, ACCENT_LIGHT};
use rig::{Rig, Screen};

/// Where the ring is around a control: 2 pt outline, 2 pt offset, the stroke's centre line
/// 2 + 1 out (derived-doc: design/mock/index.html:92).
fn ring_around(rect: Rect) -> Rect {
    rect.expand(3.0)
}

fn right(id: &str) -> Rig {
    Rig::state(id).with_chrome(Chrome::Right)
}

// ---- The sizes are the mock's ----

const MOCK: &str = include_str!("../../../design/mock/index.html");

/// The pixel value of `prop` in the one-line rule that starts with `selector {` in the mock.
fn mock_px(selector: &str, prop: &str) -> f32 {
    let line = MOCK
        .lines()
        .find(|l| l.trim_start().starts_with(&format!("{selector} {{")))
        .unwrap_or_else(|| panic!("no one-line rule `{selector}` in the mock"));
    let body = line.split_once('{').map_or("", |(_, b)| b);
    let value = body
        .split(';')
        .find_map(|d| d.trim().strip_prefix(&format!("{prop}:")).map(str::trim))
        .unwrap_or_else(|| panic!("no `{prop}` in `{selector}`"));
    value
        .trim_end_matches("px")
        .trim_end_matches('}')
        .trim()
        .trim_end_matches("px")
        .parse()
        .unwrap_or_else(|_| panic!("`{prop}: {value}` is not a pixel value"))
}

#[test]
fn the_frame_sizes_are_the_mocks() {
    use dc_app::theme::frame::*;
    // derived-doc: design/mock/index.html:115-129 and :452-461, :92, commit 6047e05.
    assert_eq!(WINBTN_WIDTH, mock_px(".winctl.right button", "width"));
    assert_eq!(WINBTN_HEIGHT, mock_px(".winctl.right button", "height"));
    assert_eq!(WINBTN_GLYPH, mock_px(".winctl.right svg", "width"));
    assert_eq!(
        CONTENT_PAD_TOP_RIGHT_CHROME,
        mock_px("body[data-chrome=\"right\"] .content", "padding-top")
    );
    assert_eq!(
        MAIN_BAR_RIGHT_CHROME,
        mock_px("body[data-chrome=\"right\"] .main-bar", "right")
    );
    assert_eq!(RAIL_ADD_SIZE, mock_px("body[data-rail] .add-btn", "width"));
    assert_eq!(RAIL_ADD_SIZE, mock_px("body[data-rail] .add-btn", "height"));
    assert_eq!(
        RAIL_CONTENT_PAD_X,
        mock_px("body[data-rail] .content", "padding-left")
    );
    assert_eq!(RAIL_BADGE_TOP, mock_px("body[data-rail] .nav-badge", "top"));
    assert_eq!(
        RAIL_BADGE_RIGHT,
        mock_px("body[data-rail] .nav-badge", "right")
    );
}

// ---- The window buttons of the OS ----

#[test]
fn right_chrome_puts_minimize_maximize_and_close_at_the_top_right() {
    // derived-doc: design/mock/index.html:115, :123 (`.winctl.right`: right 14, top 10, gap 2,
    // padding 2, 1 px border; buttons 40 x 28), commit 6047e05. The pill is 3 x 40 + 2 x 2 + 2 x
    // (2 + 1) = 130 wide, so it starts at 1140 - 14 - 130 and its first button 3 further.
    let rig = right("home.dark");
    for (label, step) in [("Minimize", 0.0), ("Maximize", 42.0), ("Close", 84.0)] {
        let rect = rig.rect_of(label);
        assert_eq!(
            rect.min,
            pos2(1140.0 - 14.0 - 130.0 + 3.0 + step, 10.0 + 3.0),
            "{label}"
        );
        assert_eq!(rect.size(), vec2(40.0, 28.0), "{label}");
    }
}

#[test]
fn right_chrome_has_no_traffic_lights_and_mac_chrome_has_no_pill() {
    // derived-doc: design/mock/index.html:113-115 (one variant shown per `data-chrome`).
    let rig = right("home.dark");
    assert!(rig.rect_of("Close").min.x > 900.0, "close is at the right");
    let rig = Rig::state("home.dark").with_chrome(Chrome::Mac);
    assert!(
        rig.rect_of("Close").max.x < 100.0,
        "close is a dot at the left"
    );
}

#[test]
fn right_chrome_buttons_do_what_their_names_say() {
    // derived-doc: design/mock/index.html:559-562 (buttons "Minimize", "Maximize", "Close").
    let mut rig = right("home.dark");
    let sent = rig.click_and_collect("Close");
    assert!(sent.iter().any(|c| matches!(c, ViewportCommand::Close)));
    let sent = rig.click_and_collect("Minimize");
    assert!(
        sent.iter()
            .any(|c| matches!(c, ViewportCommand::Minimized(true)))
    );
    let sent = rig.click_and_collect("Maximize");
    assert!(
        sent.iter()
            .any(|c| matches!(c, ViewportCommand::Maximized(true)))
    );
}

#[test]
fn right_chrome_moves_the_page_below_the_buttons_and_the_bar_clear_of_them() {
    // derived-doc: design/mock/index.html:127-129 (`body[data-chrome="right"] .content
    // { padding-top: 54px }`, `.main-bar:not(:empty) + .content` 64, `.main-bar { right: 170px }`).
    let mut rig = right("home.dark");
    let (start, _) = rig.screen_probe().expect("the screen was drawn");
    assert_eq!(start.top(), 54.0);
    rig.show(Screen::Sub(SubPage::Sound));
    let (start, _) = rig.screen_probe().expect("the screen was drawn");
    assert_eq!(start.top(), 64.0);
    let title = rig.rect_containing("Page title");
    assert!(title.right() <= 1140.0 - 170.0, "{title:?}");
}

#[test]
fn mac_chrome_keeps_the_page_where_it_was() {
    // derived-doc: design/mock/index.html:127 (only the right-hand chrome moves the page).
    let rig = Rig::state("home.dark");
    let (start, _) = rig.screen_probe().expect("the screen was drawn");
    assert_eq!(start.top(), 22.0);
}

// ---- Tab order ----

#[test]
fn the_first_tab_stops_are_the_bell_and_home_and_nothing_is_focused_before_them() {
    // derived-doc: design/mock/NOTES.md "P0-4 Keyboard focus" ("the title bar is not focusable;
    // focus starts on the first sidebar item (Home); the window buttons are ... last"), with the
    // bell above Home first ("Notifications button").
    for chrome in [Chrome::Right, Chrome::Mac] {
        let mut rig = Rig::state("home.dark").with_chrome(chrome);
        assert_eq!(rig.focused_label(), None, "{chrome:?}");
        rig.press_tab();
        assert_eq!(
            rig.focused_label().as_deref(),
            Some("Notifications"),
            "{chrome:?}"
        );
        rig.press_tab();
        assert_eq!(rig.focused_label().as_deref(), Some("Home"), "{chrome:?}");
    }
}

#[test]
fn the_window_buttons_are_the_last_stops_and_the_drag_region_is_none() {
    // derived-doc: design/mock/index.html:111-112, :559 (`.winctl` last in the DOM, "so the
    // window buttons come last in the tab order"; "the title bar itself is not focusable").
    let mut rig = right("home.dark");
    let stops = rig.tab_stops(60);
    assert!(stops.len() > 6, "{stops:?}");
    assert!(
        stops.iter().all(|s| !s.is_empty()),
        "a nameless stop (the drag region or a resize zone): {stops:?}"
    );
    let tail: Vec<&str> = stops
        .iter()
        .rev()
        .take(3)
        .rev()
        .map(String::as_str)
        .collect();
    assert_eq!(tail, ["Minimize", "Maximize", "Close"], "{stops:?}");
    let before: Vec<&String> = stops.iter().rev().skip(3).collect();
    assert!(
        before
            .iter()
            .all(|s| !["Minimize", "Maximize", "Close"].contains(&s.as_str())),
        "{stops:?}"
    );
    let mut mac = Rig::state("home.dark").with_chrome(Chrome::Mac);
    let stops = mac.tab_stops(60);
    let tail: Vec<&str> = stops
        .iter()
        .rev()
        .take(3)
        .rev()
        .map(String::as_str)
        .collect();
    assert_eq!(tail, ["Close", "Minimize", "Maximize"], "{stops:?}");
}

#[test]
fn a_stray_tab_and_enter_or_space_never_closes_the_window() {
    // derived-doc: the task's rule (P0-4): Enter or Space on a window button must not follow
    // from a stray Tab from the start; the review observed Tab, Tab, Enter quitting the app
    // (docs/reviews/2026-12-01-ux-review.md, P0-4).
    for key in [Key::Enter, Key::Space] {
        let mut rig = right("home.dark");
        rig.press_tab();
        rig.press_tab();
        let sent = rig.press_and_collect(key);
        assert!(
            !sent.iter().any(|c| matches!(
                c,
                ViewportCommand::Close
                    | ViewportCommand::Minimized(_)
                    | ViewportCommand::Maximized(_)
            )),
            "{key:?}: {sent:?}"
        );
    }
}

#[test]
fn enter_on_a_focused_close_button_closes() {
    // derived-doc: design/mock/index.html:559 (a `<button>`: Enter and Space activate it).
    let mut rig = right("home.dark");
    for _ in 0..60 {
        rig.press_tab();
        if rig.focused_label().as_deref() == Some("Close") {
            break;
        }
    }
    assert_eq!(rig.focused_label().as_deref(), Some("Close"));
    let sent = rig.press_and_collect(Key::Enter);
    assert!(
        sent.iter().any(|c| matches!(c, ViewportCommand::Close)),
        "{sent:?}"
    );
}

// ---- The focus ring ----

#[test]
fn a_focused_control_draws_one_ring_two_points_wide_and_two_out() {
    // derived-doc: design/mock/index.html:92 (`:focus-visible { outline: 2px solid var(--focus);
    // outline-offset: 2px }`), :48 (`--focus: var(--accent)`).
    let mut rig = Rig::state("home.dark");
    assert_eq!(rig.focus_rings(ACCENT_DARK), Vec::<Rect>::new());
    rig.press_tab();
    let rings = rig.focus_rings(ACCENT_DARK);
    assert_eq!(rings, [ring_around(rig.rect_of("Notifications"))]);
    rig.press_tab();
    let rings = rig.focus_rings(ACCENT_DARK);
    assert_eq!(rings, [ring_around(rig.rect_of("Home"))]);
}

#[test]
fn the_ring_is_the_light_accent_in_the_light_theme() {
    // derived-doc: design/mock/index.html:13 (`--accent: #4F5DFF`) and :48.
    let mut rig = Rig::state("home.light");
    rig.press_tab();
    assert_eq!(rig.focus_rings(ACCENT_LIGHT).len(), 1);
    assert_eq!(rig.focus_rings(ACCENT_DARK), Vec::<Rect>::new());
}

#[test]
fn a_pointer_press_hides_the_ring_and_tab_brings_it_back() {
    // derived-doc: design/mock/NOTES.md "P0-4": "keyboard focus only (`:focus-visible`; a mouse
    // click draws none)".
    let mut rig = Rig::state("home.dark");
    rig.press_tab();
    assert_eq!(rig.focus_rings(ACCENT_DARK).len(), 1);
    rig.click("Settings");
    assert_eq!(
        rig.focus_rings(ACCENT_DARK),
        Vec::<Rect>::new(),
        "a mouse click leaves no ring"
    );
    rig.press_tab();
    assert_eq!(rig.focus_rings(ACCENT_DARK).len(), 1);
}

#[test]
fn every_tab_stop_of_every_page_has_exactly_one_ring_around_it() {
    // derived-doc: design/mock/NOTES.md "P0-4": "Every focusable control draws one ring".
    for (name, screen) in [
        ("home", Screen::Home),
        ("device", Screen::Device),
        ("sound", Screen::Sub(SubPage::Sound)),
        ("settings", Screen::Settings),
    ] {
        let mut rig = Rig::state("home.dark").with_chrome(Chrome::Right);
        rig.show(screen);
        let mut stops = 0;
        for _ in 0..80 {
            rig.press_tab();
            let label = rig.focused_label().unwrap_or_default();
            let rect = rig.focused_rect().expect("a stop has a rectangle");
            let rings = rig.focus_rings(ACCENT_DARK);
            assert_eq!(rings, [ring_around(rect)], "{name}: stop {stops} `{label}`");
            stops += 1;
            if label == "Close" {
                break;
            }
        }
        assert!(stops > 4, "{name}: only {stops} stops");
    }
}

#[test]
fn a_dialog_button_gets_the_ring_too() {
    // derived-doc: design/mock/NOTES.md "P0-4": dialogs' buttons are controls like the rest.
    let mut rig = Rig::state("forget.dark");
    for _ in 0..80 {
        rig.press_tab();
        if rig.focused_label().as_deref() == Some("Cancel") {
            break;
        }
    }
    assert_eq!(rig.focused_label().as_deref(), Some("Cancel"));
    let rect = rig.focused_rect().expect("rect");
    assert_eq!(rig.focus_rings(ACCENT_DARK), [ring_around(rect)]);
}

// ---- Resize ----

#[test]
fn a_press_on_an_edge_starts_a_resize_the_way_of_that_edge() {
    // derived-doc: docs/reviews/2026-12-01-ux-review.md P0-1 ("6 px hit zones on all edges and
    // 12 px corners. Send `ViewportCommand::BeginResize(dir)`").
    use egui::viewport::ResizeDirection as D;
    for (at, want) in [
        (pos2(1137.0, 400.0), D::East),
        (pos2(2.0, 400.0), D::West),
        (pos2(600.0, 777.0), D::South),
        (pos2(1135.0, 775.0), D::SouthEast),
        (pos2(5.0, 5.0), D::NorthWest),
    ] {
        let mut rig = Rig::state("home.dark");
        let sent = rig.press_pointer_and_collect(at);
        assert!(
            sent.iter()
                .any(|c| matches!(c, ViewportCommand::BeginResize(d) if *d == want)),
            "{at:?}: {sent:?}"
        );
    }
}

#[test]
fn a_press_inside_the_zones_starts_no_resize_and_a_maximised_window_has_none() {
    let mut rig = Rig::state("home.dark");
    let sent = rig.press_pointer_and_collect(pos2(1100.0, 400.0));
    assert!(
        !sent
            .iter()
            .any(|c| matches!(c, ViewportCommand::BeginResize(_))),
        "{sent:?}"
    );
    // Where the window system reports the state (everywhere but macOS) its word is the truth.
    let mut rig = right("home.dark");
    rig.set_maximized(true);
    let sent = rig.press_pointer_and_collect(pos2(1137.0, 400.0));
    assert!(
        !sent
            .iter()
            .any(|c| matches!(c, ViewportCommand::BeginResize(_))),
        "{sent:?}"
    );
}

#[test]
fn the_titlebar_drags_the_window_and_the_zones_are_no_tab_stops() {
    // derived-doc: design/mock/index.html:87 (`.titlebar`), NOTES.md: "the title bar is not
    // focusable".
    let mut rig = Rig::state("home.dark");
    let sent = rig.press_pointer_and_collect(pos2(600.0, 20.0));
    assert!(
        sent.iter().any(|c| matches!(c, ViewportCommand::StartDrag)),
        "{sent:?}"
    );
}

// ---- The rail ----

fn rail(id: &str, width: f32, height: f32) -> Rig {
    let mut rig = Rig::state(id);
    rig.resize(width, height, 1.0);
    rig
}

#[test]
fn the_sidebar_is_the_rail_below_900_and_the_sidebar_from_900() {
    // derived-doc: design/mock/index.html:1107 (`+S.mock.win < 900` sets `data-rail`), :453
    // (the rail hides the search field and the group titles).
    let wide = rail("home.dark", 900.0, 700.0);
    assert!(wide.has("Connected 1"), "900 pt keeps the sidebar");
    assert!(wide.has("Search"));
    let narrow = rail("home.dark", 899.0, 700.0);
    assert!(!narrow.has("Search"));
    assert!(
        !narrow.has("Connected 1"),
        "the first group's title is hidden"
    );
    assert!(
        narrow.has("Not connected 0"),
        "the second is the rule, named for assistive tools"
    );
}

#[test]
fn the_rail_is_82_wide_and_its_buttons_sit_where_the_mock_puts_them() {
    // derived-doc: design/mock/index.html:452 (columns 82px), :83 (sidebar margin 10, border 1),
    // :87 (titlebar 46), :454 (`.nav` padding 8), :125 (Home 40 high), :460 (Add 44 x 44), :136
    // (gear 38), :459 (the foot a column, centred), `.sidebar-foot` padding 10 and gap 8.
    let rig = rail("home.dark", 760.0, 640.0);
    // The bell is between them: 2 + 32 + 8 (`.search-row margin`, `.bell-btn height`).
    let bell = rig.rect_of("Notifications");
    assert_eq!(bell, Rect::from_min_max(pos2(30.0, 59.0), pos2(62.0, 91.0)));
    let home = rig.rect_of("Home");
    assert_eq!(
        home,
        Rect::from_min_max(pos2(19.0, 99.0), pos2(73.0, 139.0))
    );
    let add = rig.rect_of("Add device");
    assert_eq!(add.size(), vec2(44.0, 44.0));
    assert_eq!(add.center().x, 46.0);
    let gear = rig.rect_of("Settings");
    assert_eq!(gear.size(), vec2(38.0, 38.0));
    assert_eq!(gear.center().x, 46.0);
    // 640 - 10 (margin) - 1 (border) = 629 is the foot's bottom; 10 pad under the gear.
    assert_eq!(gear.bottom(), 629.0 - 10.0);
    assert_eq!(add.bottom() + 8.0, gear.top());
}

#[test]
fn a_device_in_the_rail_is_one_52_high_button_with_the_wide_rows_name() {
    // derived-doc: design/mock/index.html:455 (`.nav-item` in the rail: centred, padding 6px 0;
    // the avatar is 40 and the row's minimum is 52), :1054 (the label is the row's).
    let rig = rail("home.dark", 760.0, 640.0);
    let row = rig.rect_containing("Studio Cans, ");
    assert_eq!(row.size(), vec2(54.0, 52.0));
    assert_eq!(row.center().x, 46.0);
}

#[test]
fn the_rail_opens_a_device_and_keeps_the_page_in_the_space_that_is_left() {
    // derived-doc: design/mock/index.html:461 (`body[data-rail] .content` padding 20 at the
    // sides) with the 82 wide first column (:452).
    let mut rig = rail("home.dark", 760.0, 640.0);
    let (start, _) = rig.screen_probe().expect("drawn");
    assert_eq!(start.left(), 82.0 + 20.0);
    assert_eq!(start.width(), 760.0 - 82.0 - 40.0);
    rig.click_containing("Studio Cans, ");
    assert_eq!(rig.route(), Route::Device(rig.device().id));
    assert_eq!(rig.selected("Home"), Some(false));
}

#[test]
fn the_rail_is_still_a_row_per_device_at_the_minimum_size() {
    // derived-doc: docs/reviews/2026-12-01-ux-review.md P0-1 and NOTES.md: minimum 720 x 560,
    // and the rail holds to it.
    let rig = rail("home.dark", 720.0, 560.0);
    assert_eq!(rig.rect_of("Home").width(), 54.0);
    assert!(rig.rect_of("Settings").bottom() <= 560.0);
    assert!(rig.rect_of("Add device").top() > rig.rect_containing("Studio Cans, ").bottom());
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    fn each_theme(name: &str, prepare: impl Fn(&mut Rig, &str)) {
        let mut results = egui_kittest::SnapshotResults::new();
        for theme in ["dark", "light"] {
            let mut rig = Rig::state(&format!("home.{theme}"));
            prepare(&mut rig, theme);
            rig.snapshot(&format!("window_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }

    #[test]
    fn rail_home_760() {
        each_theme("rail_home_760", |rig, _| rig.resize(760.0, 640.0, 1.0));
    }

    #[test]
    fn rail_device_860() {
        each_theme("rail_device_860", |rig, _| {
            rig.resize(860.0, 700.0, 1.0);
            rig.show(Screen::Device);
        });
    }

    #[test]
    fn right_chrome_home() {
        each_theme("right_chrome_home", |rig, _| {
            rig.harness_set_chrome(Chrome::Right);
        });
    }

    #[test]
    fn right_chrome_device_rail_720() {
        each_theme("right_chrome_device_rail_720", |rig, _| {
            rig.harness_set_chrome(Chrome::Right);
            rig.resize(720.0, 560.0, 1.0);
            rig.show(Screen::Device);
        });
    }

    #[test]
    fn focus_ring_nav_item() {
        each_theme("focus_nav_item", |rig, _| {
            // The bell, Home, and the row the picture is of.
            rig.press_tab();
            rig.press_tab();
            rig.press_tab();
        });
    }

    #[test]
    fn focus_ring_window_button() {
        each_theme("focus_window_button", |rig, _| {
            rig.harness_set_chrome(Chrome::Right);
            for _ in 0..60 {
                rig.press_tab();
                if rig.focused_label().as_deref() == Some("Close") {
                    break;
                }
            }
        });
    }

    #[test]
    fn focus_ring_grouped_row() {
        each_theme("focus_row", |rig, _| {
            rig.show(Screen::Device);
            for _ in 0..80 {
                rig.press_tab();
                if rig.focused_label().as_deref() == Some("Sound") {
                    break;
                }
            }
            assert_eq!(rig.focused_label().as_deref(), Some("Sound"));
        });
    }

    #[test]
    fn focus_ring_dialog_button() {
        let mut results = egui_kittest::SnapshotResults::new();
        for theme in ["dark", "light"] {
            let mut rig = Rig::state(&format!("forget.{theme}"));
            for _ in 0..80 {
                rig.press_tab();
                if rig.focused_label().as_deref() == Some("Cancel") {
                    break;
                }
            }
            rig.snapshot(&format!("window_focus_dialog_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}

// ---- Maximise where the window system does not say (macOS) ----

#[test]
fn mac_maximize_toggles_though_the_window_system_never_reports_it() {
    // review Important 1: egui-winit sets `viewport().maximized` once, at start, on macOS; here it
    // stays `Some(false)` through both clicks, as it does there.
    let mut rig = Rig::state("home.dark");
    rig.set_maximized(false);
    let maximized = |sent: &[ViewportCommand]| {
        sent.iter().find_map(|c| {
            if let ViewportCommand::Maximized(on) = c {
                Some(*on)
            } else {
                None
            }
        })
    };
    let first = rig.click_and_collect("Maximize");
    assert_eq!(maximized(&first), Some(true), "{first:?}");
    let second = rig.click_and_collect("Maximize");
    assert_eq!(maximized(&second), Some(false), "{second:?}");
    let third = rig.click_and_collect("Maximize");
    assert_eq!(maximized(&third), Some(true), "{third:?}");
}

#[test]
fn mac_has_no_resize_zones_after_it_maximised_the_window() {
    let mut rig = Rig::state("home.dark");
    rig.set_maximized(false);
    let _ = rig.click_and_collect("Maximize");
    // Now zoomed by us: no resize zones, though the window system still says `Some(false)`.
    let sent = rig.press_pointer_and_collect(pos2(1137.0, 400.0));
    assert!(
        !sent
            .iter()
            .any(|c| matches!(c, ViewportCommand::BeginResize(_))),
        "{sent:?}"
    );
}

#[test]
fn the_window_is_not_shrunk_to_the_monitor_while_it_is_maximised() {
    // review Minor 1: the monitor size can arrive late; a maximised window is left alone.
    let mut rig = Rig::state("home.dark");
    rig.set_maximized(true);
    let sent = rig.report_monitor_before_fit(vec2(1000.0, 700.0));
    assert!(
        !sent
            .iter()
            .any(|c| matches!(c, ViewportCommand::InnerSize(_))),
        "{sent:?}"
    );
    // The same window, not maximised, is shrunk (the check is the maximise state, not the rig).
    let mut rig = Rig::state("home.dark");
    rig.set_maximized(false);
    let sent = rig.report_monitor_before_fit(vec2(1000.0, 700.0));
    assert!(
        sent.iter()
            .any(|c| matches!(c, ViewportCommand::InnerSize(_))),
        "{sent:?}"
    );
}
