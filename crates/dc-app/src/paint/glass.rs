//! Glass panels: the fill and border of the mock's `backdrop-filter` surfaces (the main-bar
//! capsules, design/mock/index.html:146-149, and the hero freshness capsule, /:223-225).
//!
//! # No backdrop blur (spike, gap G36)
//!
//! The brief asked for a real blur of what lies under the panel, through an egui-wgpu paint
//! callback. egui-wgpu 0.36.2 cannot give a callback those pixels:
//!
//! - `CallbackTrait::prepare` runs before egui's single render pass, on the frame's encoder, and
//!   the pass is what draws the page into the surface texture. This frame's backdrop does not
//!   exist yet at `prepare`; the surface texture is also not readable (no `COPY_SRC`).
//! - `paint` runs inside that pass and may only draw into it; a pass cannot sample its own target.
//! - The shapes under `rect` are not reachable either: a callback gets no `Context`, and the
//!   glyph and image textures they use live in egui's own renderer, so re-drawing them into a
//!   second target would need a second renderer with every texture uploaded again.
//!
//! So [`glass`] draws the tint and the border only, with no wgpu callback. This works the same on
//! every renderer (the kittest renderer and lavapipe included) and costs two shapes. The blur and
//! saturate values stay in [`GlassSpec`] as the mock's values, so a real backdrop path can use
//! them if egui gains one; they are not applied today. What differs from the mock: the two
//! main-bar capsules keep the shell's opaque window-colour base under the tint, so the page
//! scrolling under them is hidden, not blurred; the hero capsule sits on the hero card's
//! gradients, which show through it unblurred.

use egui::epaint::RectShape;
use egui::{Color32, Rect, Shape, Stroke, StrokeKind, Ui};

use crate::theme::size::{
    BACK_HEIGHT, FRESH_CAPSULE_HEIGHT, GLASS_BLUR_HERO, GLASS_BLUR_MAIN_BAR, GLASS_BORDER_WIDTH,
    GLASS_SATURATE_MAIN_BAR,
};
use crate::theme::tokens::Palette;
use crate::widgets::radius;

/// How a glass panel looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassSpec {
    /// Corner radius in points; a pill uses half its height.
    pub radius: f32,
    /// CSS `blur(r)` is a standard deviation, so this is `r`. Not applied today (see the module
    /// documentation).
    pub blur_sigma: f32,
    /// CSS `saturate(s)`; 1.0 is none. Not applied today.
    pub saturate: f32,
    /// The fill (`--glass`).
    pub tint: Color32,
    /// The 1 px border (`--line`).
    pub border: Color32,
}

impl GlassSpec {
    /// `.back, .main-title` (mock :146-149): blur 24, saturate 1.8.
    pub fn main_bar(pal: &Palette) -> Self {
        Self {
            radius: BACK_HEIGHT / 2.0,
            blur_sigma: GLASS_BLUR_MAIN_BAR,
            saturate: GLASS_SATURATE_MAIN_BAR,
            tint: pal.glass,
            border: pal.line,
        }
    }

    /// `.hero .fresh` (mock /:223-225): blur 20, no saturate.
    pub fn hero(pal: &Palette) -> Self {
        Self {
            radius: FRESH_CAPSULE_HEIGHT / 2.0,
            blur_sigma: GLASS_BLUR_HERO,
            saturate: 1.0,
            tint: pal.glass,
            border: pal.line,
        }
    }

    /// A glass fill with no backdrop filter, `radius` points round (the sidebar, whose blur is
    /// not part of this task).
    pub fn flat(radius: f32, pal: &Palette) -> Self {
        Self {
            radius,
            blur_sigma: 0.0,
            saturate: 1.0,
            tint: pal.glass,
            border: pal.line,
        }
    }
}

/// The two shapes [`glass`] paints: the tint over the whole rect (CSS `background` runs under the
/// border, `background-clip: border-box`), then the border inside the rect.
pub fn glass_shapes(rect: Rect, spec: &GlassSpec) -> [Shape; 2] {
    let corner = radius(spec.radius);
    [
        Shape::Rect(RectShape::filled(rect, corner, spec.tint)),
        Shape::Rect(RectShape::stroke(
            rect,
            corner,
            Stroke::new(GLASS_BORDER_WIDTH, spec.border),
            StrokeKind::Inside,
        )),
    ]
}

/// Paints a glass panel over `rect`: the tint and the border. See the module documentation for
/// why there is no blur.
pub fn glass(ui: &Ui, rect: Rect, spec: &GlassSpec) {
    for shape in glass_shapes(rect, spec) {
        ui.painter().add(shape);
    }
}
