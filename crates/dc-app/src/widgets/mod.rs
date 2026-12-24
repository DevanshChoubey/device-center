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

pub mod badge;
pub mod banner;
pub mod battery;
pub mod button;
pub mod charge;
pub mod chips;
pub mod dialog;
pub mod empty_state;
pub mod entry;
pub mod focus;
pub mod fresh;
pub mod group;
pub mod kbd;
pub mod modes;
pub mod nav_item;
pub mod passkey;
pub mod ring;
pub mod row;
pub mod seg;
pub mod slider;
pub mod status_line;
pub mod step_row;
pub mod switch;
pub mod tag;

use std::sync::Arc;

use egui::epaint::{Galley, Shadow};
use egui::text::LayoutJob;
use egui::{Color32, Rect, Ui, vec2};

use crate::paint::shadow::css_shadow;
use crate::paint::svg::{Art, ArtStyle, Icon, Svgs, shadow_margin};
use crate::theme::effect::BlackShadow;
use crate::theme::text::{self, TextSpec};

/// Where the shell tells the widgets that the page is drawn for the first time since a page
/// change.
const PAGE_ENTERED: &str = "dc-page-entered";

/// Tells the widgets whether this frame is the first of a page after a page change (the shell
/// calls it every frame). Widgets that animate between two values (the switch) then draw the
/// value they are given at once: egui keeps each id's animation state while its page is not
/// drawn, so a value that changed meanwhile would otherwise be seen sliding from the old one.
pub fn set_page_entered(ctx: &egui::Context, entered: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(PAGE_ENTERED), entered));
}

/// Whether this frame is the first of a page after a page change; see [`set_page_entered`].
pub fn page_entered(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(egui::Id::new(PAGE_ENTERED)))
        .unwrap_or(false)
}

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

/// One line of `text` in `spec` and `color`, cut with an ellipsis at `wrap_width`
/// (`white-space: nowrap; overflow: hidden; text-overflow: ellipsis`). Its `elided` is true
/// when something was cut.
pub(crate) fn galley_ellipsized(
    ui: &Ui,
    text: &str,
    spec: TextSpec,
    color: Color32,
    wrap_width: f32,
) -> Arc<Galley> {
    // Text that fits is laid out as it always was.
    let whole = galley(ui, text, spec, color, f32::INFINITY);
    if whole.size().x <= wrap_width {
        return whole;
    }
    let mut job = LayoutJob::single_section(text.to_owned(), text::format(spec, color));
    job.wrap.max_width = wrap_width.max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('\u{2026}');
    ui.ctx().fonts_mut(|f| f.layout_job(job))
}

/// How far to draw `laid` (`text` in `spec`) above its line box's top to put the glyphs where
/// CSS does: a line box shorter than the font's own `normal` one has negative half-leading, which
/// puts the glyphs higher in it, and egui keeps them at the top. Zero for a style with no
/// `line-height` or a taller one.
pub(crate) fn half_leading_lift(ui: &Ui, text: &str, spec: TextSpec, laid: &Galley) -> f32 {
    if spec.line_height.is_none() {
        return 0.0;
    }
    let natural = galley(
        ui,
        text,
        TextSpec {
            line_height: None,
            ..spec
        },
        Color32::WHITE,
        f32::INFINITY,
    );
    ((natural.size().y - laid.size().y) / 2.0).max(0.0)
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
    paint_icon_in(ui, ui.painter(), svgs, icon, color, rect);
}

/// As [`paint_icon`] with a given painter, for an icon that is clipped (a segment's cell).
pub(crate) fn paint_icon_in(
    ui: &Ui,
    painter: &egui::Painter,
    svgs: &mut Svgs,
    icon: Icon,
    color: Color32,
    rect: Rect,
) {
    let tex = svgs.icon(ui.ctx(), icon, color, rect.width());
    painter.image(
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

/// A count as a float for layout (`n` columns share a width).
#[expect(clippy::cast_precision_loss, reason = "a handful of columns")]
pub(crate) fn count(n: usize) -> f32 {
    n as f32
}

/// The y of the first line's baseline, from the galley's top.
pub(crate) fn baseline(galley: &Galley) -> f32 {
    galley
        .rows
        .first()
        .and_then(|row| row.glyphs.first().map(|glyph| row.pos.y + glyph.pos.y))
        .unwrap_or_else(|| galley.size().y)
}

/// Paints `art` in `style` filling `rect` (the drawing's box). The texture is the box plus
/// [`shadow_margin`] on every side, so it is drawn into `rect` grown by that margin
/// (the contract of [`Svgs::art`]).
pub(crate) fn paint_art(
    ui: &Ui,
    svgs: &mut Svgs,
    art: Art,
    style: ArtStyle,
    colors: (Color32, Color32),
    rect: Rect,
) {
    let (stroke, card) = colors;
    let tex = svgs.art(ui.ctx(), art, style, stroke, card, rect.width());
    ui.painter().image(
        tex.id(),
        rect.expand(shadow_margin(style)),
        Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
}

/// `v` rounded to a byte, clamped to 0..=255 (an alpha, a spread).
#[expect(clippy::cast_sign_loss, reason = "clamped to 0..=255 before the cast")]
pub(crate) fn to_u8(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

/// `v` rounded up to a whole number of steps, clamped to 0..=65535.
#[expect(
    clippy::cast_sign_loss,
    reason = "clamped to the u16 range before the cast"
)]
pub(crate) fn steps(v: f32) -> u16 {
    v.ceil().clamp(0.0, 65535.0) as u16
}
