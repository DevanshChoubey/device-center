//! The widget kit: the mock's building blocks drawn with egui (rows, switch, buttons, segmented
//! control, slider, banner, freshness).
//!
//! Each widget takes the [`Palette`](crate::theme::tokens::Palette) it draws with as its last
//! argument (before a content closure, for [`group::group`]) and returns an [`egui::Response`].
//! Sizes, colours and type come from [`crate::theme`], each with its mock line.
//!
//! The kit follows the mock's block flow: margins are explicit, so the `Ui` a screen draws into
//! has `item_spacing.y == 0`. A widget draws only what its arguments say; none keeps a value of
//! the device.

// Layout and colour maths in points and floats, as in the theme and paint kit (rule A8).
#![expect(
    clippy::arithmetic_side_effects,
    clippy::float_arithmetic,
    clippy::cast_possible_truncation,
    reason = "layout maths in points and float colour scaling; rule A8 allows it in dc-app"
)]

pub mod banner;
pub mod button;
pub mod fresh;
pub mod group;
pub mod row;
pub mod seg;
pub mod slider;
pub mod switch;

use std::sync::Arc;

use egui::epaint::{Galley, Shadow};
use egui::text::LayoutJob;
use egui::{Color32, Rect, Ui, vec2};

use crate::paint::shadow::css_shadow;
use crate::paint::svg::{Icon, Svgs};
use crate::theme::effect::BlackShadow;
use crate::theme::text::{self, TextSpec};

/// The text of one style, in `color`, laid out in at most `wrap_width` points.
pub(crate) fn galley(
    ui: &Ui,
    text: &str,
    spec: TextSpec,
    color: Color32,
    wrap_width: f32,
) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(text.to_owned(), text::format(spec, color));
    job.wrap.max_width = wrap_width.max(0.0);
    ui.ctx().fonts_mut(|f| f.layout_job(job))
}

/// `color` at `opacity` (CSS `opacity` on one shape).
pub(crate) fn faded(color: Color32, opacity: f32) -> Color32 {
    color.gamma_multiply(opacity)
}

/// A CSS black shadow as egui's, with `opacity` applied.
pub(crate) fn black_shadow(spec: BlackShadow, opacity: f32) -> Shadow {
    css_shadow(
        spec.x,
        spec.y,
        spec.blur,
        Color32::BLACK.gamma_multiply(spec.alpha * opacity),
    )
}

/// Paints `icon` in `color` filling `rect` (the icon's box).
pub(crate) fn paint_icon(ui: &Ui, svgs: &mut Svgs, icon: Icon, color: Color32, rect: Rect) {
    let tex = svgs.icon(ui.ctx(), icon, color, rect.width());
    ui.painter().image(
        tex.id(),
        rect,
        Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
}

/// A box of `side` points.
pub(crate) fn square(side: f32) -> egui::Vec2 {
    vec2(side, side)
}

/// Where a row tells the widgets drawn on its right side the row's title (their accessible name).
pub(crate) fn row_title_key() -> egui::Id {
    egui::Id::new("dc-row-title")
}

/// A uniform corner radius of `px` points (clamped to egui's `u8` range).
#[expect(clippy::cast_sign_loss, reason = "clamped to 0..=255 before the cast")]
pub(crate) fn radius(px: f32) -> egui::CornerRadius {
    egui::CornerRadius::same(px.round().clamp(0.0, 255.0) as u8)
}
