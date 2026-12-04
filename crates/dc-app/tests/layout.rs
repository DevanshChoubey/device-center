//! Layout: nothing a screen draws leaves the box it belongs to, at the window sizes the app is
//! really used at (the owner's 1090 x 560 among them) and at 125% and 150% scale.
//!
//! The fixtures are `synthetic` (see their headers): they exist to put 100% in every battery and a
//! very long name on a device, which the mock's data never does. Expected geometry is the mock's
//! box model (`derived-doc: design/mock/index.html:<line>, commit 2428585`), never the app's own
//! output.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::{Route, SubPage};
use egui::Rect;
use rig::{Rig, ThemeMode};

/// A Galaxy Buds Pro with 100% in the left bud, the right bud and the case.
const FULL: &str = "layout_galaxy_buds_pro_full_synthetic.txt";
/// The same, with a 66 character name.
const LONG_NAME: &str = "layout_galaxy_buds_pro_long_name_synthetic.txt";

/// A card's padding and border: `.card { padding: 18px; border: 1px }` (derived-doc:
/// design/mock/index.html:283-289, commit 2428585). The card's content lies inside them.
const CARD_INSET: f32 = 18.0 + 1.0;

/// The window sizes of the owner's reports and of the mock, in pixels: (width, height, scale).
const WINDOWS: [(f32, f32, f32); 5] = [
    (1090.0, 560.0, 1.0),
    (900.0, 600.0, 1.0),
    (1140.0, 780.0, 1.0),
    (1400.0, 900.0, 1.0),
    (1140.0, 780.0, 1.5),
];

fn full_home(theme: ThemeMode) -> Rig {
    let mut rig = Rig::new(FULL, ReplayOptions::default(), theme);
    rig.at("14:32:00");
    rig.go(Route::Home);
    rig
}

#[test]
fn every_battery_of_a_home_card_is_inside_the_cards_content() {
    // derived-doc: design/mock/index.html:283-289, :294, :298, commit 2428585: the card's text
    // column is `flex: 1; min-width: 0` inside 18 px of padding and a 1 px border, so what the
    // column holds ends at the card's inner edge. Three 100% batteries do not fit one row of the
    // 222 pt column at 700 pt; the app wraps them rather than draw them past the border.
    for theme in [ThemeMode::Dark, ThemeMode::Light] {
        for (w, h, scale) in WINDOWS {
            let mut rig = full_home(theme);
            rig.resize(w, h, scale);
            let card = rig.rect_containing(" card");
            let content = card.shrink(CARD_INSET);
            let pills = ["Left 100%", "Right 100%", "Case 100%"].map(|p| rig.rect_of(p));
            for pill in pills {
                assert!(
                    content.contains_rect(pill),
                    "a battery {pill:?} leaves the card's content {content:?} at {w}x{h} @{scale}"
                );
            }
        }
    }
}

/// The page column the shell gave the screen.
#[expect(
    clippy::expect_used,
    reason = "a test: a page the shell did not record has nothing to measure"
)]
fn column(rig: &Rig) -> Rect {
    rig.screen_probe().expect("the shell recorded the screen").0
}

#[test]
fn the_hero_of_a_device_with_old_values_stays_in_the_page_column_at_150_percent() {
    // derived-doc: design/mock/index.html:156, :223-227, :228-240, commit 2428585 (the page is
    // at most 700 wide; the freshness capsule is `inline-flex` and the batteries `flex: 1`, so
    // neither is wider than the hero's text column). 1140 px at 150% is a 760 pt window.
    for id in [
        "galaxy-device.dark.stale",
        "galaxy-device.dark.reconnecting",
    ] {
        let mut rig = Rig::state(id);
        rig.resize(1140.0, 780.0, 1.5);
        let column = column(&rig);
        let capsules = rig.rects_containing("values from");
        assert!(!capsules.is_empty(), "{id} draws a freshness line");
        for capsule in capsules {
            assert!(
                column.contains_rect(capsule),
                "{id}: the capsule {capsule:?} leaves the page column {column:?}"
            );
        }
        for part in ["Left", "Right", "Case"] {
            for rect in rig.rects_containing(part) {
                assert!(
                    rect.right() <= column.right() + 0.5,
                    "{id}: {part} {rect:?} leaves the page column {column:?}"
                );
            }
        }
    }
}

#[test]
fn the_back_and_title_capsules_stay_in_the_bar_with_a_long_name() {
    // derived-doc: design/mock/index.html:152-154, commit 2428585 (`.back` and `.main-title` are
    // pills in the 20 px inset of the bar); a name wider than the bar is cut with an ellipsis, as
    // the sidebar's rows cut it (`text-overflow: ellipsis`), and the time/words that say what
    // the page is stay (the title is the page's, not the device's).
    let mut rig = Rig::new(LONG_NAME, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:32:00");
    let id = rig.core().devices()[0].id;
    for page in [SubPage::GalaxyNoise, SubPage::GalaxyAmbient, SubPage::About] {
        rig.go(Route::Sub(id, page));
        for (w, h, scale) in [
            (900.0, 600.0, 1.0),
            (640.0, 600.0, 1.0),
            (1140.0, 780.0, 1.5),
        ] {
            rig.resize(w, h, scale);
            let window = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w / scale, h / scale));
            let back = rig.rect_containing("Back to ");
            let title = rig.rect_containing("Page title: ");
            assert!(
                window.contains_rect(back) && window.contains_rect(title),
                "{page:?} at {w}x{h} @{scale}: back {back:?}, title {title:?} leave the window {window:?}"
            );
            assert!(
                back.right() <= title.left(),
                "{page:?} at {w}x{h} @{scale}: back {back:?} overlaps the title {title:?}"
            );
        }
    }
}

#[test]
fn a_confirmation_in_a_short_window_keeps_its_buttons_on_screen() {
    // derived-doc: design/mock/index.html:1203-1215, commit 2428585 (the dialog is centred in the
    // window with a 380 px card). A window shorter than the card scrolls the body; the buttons
    // are always reachable (rule A4: a confirmation can always be answered).
    let (mut rig, _radio) = Rig::add_state("add-confirm-galaxy.dark").expect("a known state");
    for height in [400.0_f32, 320.0, 560.0] {
        rig.resize(1090.0, height, 1.0);
        let window = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1090.0, height));
        for button in ["Cancel", "Pair"] {
            let rect = rig.rect_of(button);
            assert!(
                window.contains_rect(rect),
                "{button} {rect:?} is outside the {height} pt window"
            );
        }
    }
}

#[test]
fn three_full_batteries_of_a_home_card_share_one_row_where_home_is_wide() {
    // derived-doc: design/mock/index.html:156 and the `.home` modifier added beside it (Home's
    // column is wider than 700 so three batteries fit the card's text column at the mock's 12 px
    // gap; decided by the controller on the owner's delegation, 2026-12-01, design/mock/NOTES.md).
    // The window sizes are those where the column can be its full width.
    for theme in [ThemeMode::Dark, ThemeMode::Light] {
        for (w, h) in [(1090.0, 560.0), (1140.0, 780.0), (1400.0, 900.0)] {
            let mut rig = full_home(theme);
            rig.resize(w, h, 1.0);
            let content = rig.rect_containing(" card").shrink(CARD_INSET);
            let pills = ["Left 100%", "Right 100%", "Case 100%"].map(|p| rig.rect_of(p));
            for pill in pills {
                assert!(
                    content.contains_rect(pill),
                    "a battery {pill:?} leaves the card's content {content:?} at {w}x{h}"
                );
                assert!(
                    (pill.top() - pills[0].top()).abs() < 0.5,
                    "the batteries are not on one row at {w}x{h}: {pills:?}"
                );
            }
        }
    }
}

/// The XM4 listening control with four modes, on its device page, at `width` x 780.
fn xm4_modes(width: f32) -> Rig {
    let mut rig = Rig::new(
        "xm4_mock_base_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:01");
    rig.show(rig::Screen::Device);
    rig.resize(width, 780.0, 1.0);
    rig
}

#[test]
fn the_xm4_wind_segment_fits_its_own_cell_and_never_reaches_the_selected_pill() {
    // derived-doc: design/mock/index.html:296-307 and NOTES.md "P0-7", commit 49b3c2b (the
    // approved mock, PR #121): `.modes` is a grid of equal `minmax(0, 1fr)` cells with a 4 pt gap
    // and 5 pt padding; `.mode` centres its own content and clips at its cell (`overflow:
    // hidden`), the label is one line with an ellipsis, the icon stays 20 pt, and under 640 pt of
    // group content the icons are dropped. The strip reads Noise Cancelling, Wind, Ambient, Off;
    // the accessible name stays the full one. 720 is the minimum window width, 1140 the default.
    for width in [720.0, 760.0, 900.0, 1140.0, 1400.0] {
        let rig = xm4_modes(width);
        let cells = [
            "Noise Cancelling",
            "Wind Noise Reduction",
            "Ambient Sound",
            "Off",
        ]
        .map(|name| rig.rect_of(name));
        let shown = ["Noise Cancelling", "Wind", "Ambient", "Off"];
        // Equal cells, in order, not overlapping: no segment reaches the selected pill.
        let (first, last) = (cells[0], cells[3]);
        for pair in cells.windows(2) {
            assert!(
                pair[0].right() <= pair[1].left(),
                "{width}: segments {:?} and {:?} overlap",
                pair[0],
                pair[1]
            );
            assert!(
                (pair[0].width() - pair[1].width()).abs() < 0.5,
                "{width}: unequal cells {:?} and {:?}",
                pair[0],
                pair[1]
            );
        }
        let selected = cells[0];
        let texts = rig.painted_text_boxes();
        let icons = rig.painted_icon_boxes();
        for (index, (cell, label)) in cells.iter().zip(shown).enumerate() {
            let boxes: Vec<_> = texts.iter().filter(|(t, ..)| t == label).collect();
            let (_, rect, rows) = boxes
                .iter()
                .find(|(_, r, _)| cell.contains_rect(*r))
                .unwrap_or_else(|| panic!("{width}: {label} is not inside its cell {cell:?}"));
            assert_eq!(*rows, 1, "{width}: {label} is on one line");
            assert!(
                cell.contains_rect(*rect),
                "{width}: {label} {rect:?} vs {cell:?}"
            );
            if index > 0 {
                assert!(
                    !selected.intersects(*rect),
                    "{width}: {label} {rect:?} reaches the selected pill {selected:?}"
                );
            }
            // Every icon that is not inside a cell would sit under a neighbour.
            for icon in &icons {
                if cell.intersects(*icon) {
                    assert!(
                        cell.contains_rect(*icon),
                        "{width}: an icon straddles {cell:?}"
                    );
                }
            }
        }
        assert!(first.right() <= last.left(), "{width}: strip order");
        // Icons: shown with more than 640 pt of group content, dropped at 640 or less. The
        // group's content is the strip plus its 14 pt margins, 5 pt padding and 1 pt borders.
        let in_cells = icons
            .iter()
            .filter(|i| cells.iter().any(|c| c.contains_rect(**i)))
            .count();
        let content = last.right() - first.left() + 2.0 * (5.0 + 1.0 + 14.0);
        assert_eq!(
            in_cells,
            if content > 640.0 { 4 } else { 0 },
            "{width}: icons for {content} pt of group content"
        );
    }
}
