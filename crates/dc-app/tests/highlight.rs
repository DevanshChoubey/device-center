//! The highlight of the selected row in the sidebar and the rail: its 1 px ring is whole, the top
//! edge included.
//!
//! derived-doc: design/mock/index.html, `.nav-item.active` (`box-shadow: inset 0 0 0 1px <tone
//! 38%>`, the lit edge a line below it) and NOTES.md "The ring of the selected row": the ring is the same on
//! all four sides.

#![cfg(feature = "snapshots")]
#![expect(
    clippy::expect_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::float_arithmetic,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "a test: it measures the pixels of a frame it drew"
)]

mod rig;

use dc_app::route::Route;
use egui::Rect;
use rig::{Rig, ThemeMode};

/// Scales in pixels per point: whole, and the fractional ones of common desktops.
const SCALES: [f32; 5] = [1.0, 1.25, 1.5, 1.75, 2.0];
/// The least the bottom edge must differ from the fill beside it, summed over the three channels,
/// so that a ring that is not drawn at all does not pass as even.
const VISIBLE: i32 = 60;
/// The top edge is at least this share of the bottom one, in percent. The gradient under the ring is
/// not the same at both, so they are not equal to the last step.
const EVEN: i32 = 80;

/// How far the pixels around `edge` (a height in points) go from the row's own fill towards the
/// ring's colour, at most: darker in the light theme, lighter in the dark one.
fn ring_at(rig: &mut Rig, theme: ThemeMode, row: Rect, x: f32, edge: f32, scale: f32) -> i32 {
    let px = |points: f32| (points * scale).round() as u32;
    let (column, middle) = (px(x), px(edge));
    let inside = if edge < row.center().y { 4.0 } else { -4.0 };
    let mut at = vec![(column, px(edge + inside))];
    at.extend((middle.saturating_sub(2)..=middle + 2).map(|y| (column, y)));
    let light: Vec<i32> = rig
        .pixels(&at)
        .iter()
        .map(|p| p.iter().map(|&c| i32::from(c)).sum())
        .collect();
    let towards = |v: &i32| match theme {
        ThemeMode::Light => light[0] - v,
        ThemeMode::Dark => v - light[0],
    };
    light[1..].iter().map(towards).max().unwrap_or(0)
}

/// The top and bottom edge of the row named `label` are drawn at three places between its corners.
fn assert_whole(rig: &mut Rig, theme: ThemeMode, label: &str, scale: f32) {
    // A page can have the same words as its row: the row is the one in the sidebar.
    let row = rig
        .rects_containing(label)
        .into_iter()
        .find(|r| r.right() < 272.0 && r.height() >= 40.0)
        .expect("the row is in the sidebar");
    for share in [0.3, 0.5, 0.7] {
        let x = row.left() + row.width() * share;
        let top = ring_at(rig, theme, row, x, row.top(), scale);
        let bottom = ring_at(rig, theme, row, x, row.bottom(), scale);
        assert!(
            bottom >= VISIBLE && top * 100 >= bottom * EVEN,
            "{label}: at {share} of the width the top edge is {top} from the fill and the bottom \
             edge {bottom}, {theme:?}, scale {scale}"
        );
    }
}

/// The selected rows in a window of `width` x `height` points, at every scale.
fn check(width: f32, height: f32) {
    for (id, theme) in [
        ("home.light", ThemeMode::Light),
        ("home.dark", ThemeMode::Dark),
    ] {
        let mut rig = Rig::state(id);
        let device = rig.device().id;
        let device_row = "Studio Cans, 72% · Noise Cancelling";
        for scale in SCALES {
            rig.resize(width * scale, height * scale, scale);
            // 10 of margin, 1 of border and 10 of padding under the gear: the window has its size.
            let foot = rig.rect_of("Settings").bottom();
            assert!((foot - (height - 21.0)).abs() < 1.0, "{foot} at {scale}");
            for (route, label) in [
                (Route::Home, "Home"),
                (Route::Batteries, "Batteries"),
                (Route::Device(device), device_row),
            ] {
                rig.go(route);
                assert_whole(&mut rig, theme, label, scale);
            }
        }
    }
}

#[test]
fn the_selected_row_of_the_sidebar_has_its_whole_ring() {
    check(1140.0, 780.0);
}

#[test]
fn the_selected_row_of_the_rail_has_its_whole_ring() {
    check(760.0, 640.0);
}
