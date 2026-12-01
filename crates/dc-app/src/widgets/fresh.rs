//! The freshness line (mock `.fresh`, design/mock/index.html:199-204; the hero's glass capsule
//! `.hero .fresh`, :223-227).

use egui::epaint::CircleShape;
use egui::{Color32, Pos2, Response, Sense, Shape, Stroke, Ui, WidgetInfo, WidgetType, pos2, vec2};

use super::galley;
use crate::paint::glass::{GlassSpec, glass};
use crate::theme::color::{Mix, mix};
use crate::theme::size::{
    FRESH_CAPSULE_HEIGHT, FRESH_CAPSULE_PAD_X, FRESH_CAPSULE_WRAP_PAD_Y, FRESH_DOT,
    FRESH_DOT_OFF_BORDER, FRESH_DOT_RING, FRESH_GAP,
};
use crate::theme::text::FRESH;
use crate::theme::tokens::Palette;
use crate::view::device::{FreshKind, FreshLine};

/// Draws the freshness line: a dot and the text. `capsule` is the hero's glass pill (its text is
/// `--text`; drawn by `paint::glass`, which has no backdrop blur: gaps G15, G20 and G36).
pub fn fresh(ui: &mut Ui, line: &FreshLine, capsule: bool, pal: &Palette) -> Response {
    let ink = match (line.kind, capsule) {
        (FreshKind::Stale, _) => pal.orange_text,
        (FreshKind::Live | FreshKind::Plain | FreshKind::Off, true) => pal.text,
        (FreshKind::Live | FreshKind::Plain | FreshKind::Off, false) => pal.text_2a,
    };
    // `.fresh` is `inline-flex` (design/mock/index.html:198): the text wraps inside the width the
    // parent has, so a long line takes a second row and the time at its end stays in view. It
    // never asks the parent for more than it has.
    let pad = if capsule { FRESH_CAPSULE_PAD_X } else { 0.0 };
    let wrap = (ui.available_width() - 2.0 * pad - FRESH_DOT - FRESH_GAP).max(0.0);
    let text = galley(ui, &line.text, FRESH, ink, wrap);
    let content = vec2(
        FRESH_DOT + FRESH_GAP + text.size().x,
        text.size().y.max(FRESH_DOT),
    );
    let size = if capsule {
        vec2(
            content.x + 2.0 * FRESH_CAPSULE_PAD_X,
            // One line sits in the 28 px capsule; more rows grow it, 6 px above and below.
            FRESH_CAPSULE_HEIGHT.max(content.y + 2.0 * FRESH_CAPSULE_WRAP_PAD_Y),
        )
    } else {
        content
    };
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, line.text.clone()));
    if capsule {
        glass(ui, rect, &GlassSpec::hero(pal));
    }
    let left = rect.left() + if capsule { FRESH_CAPSULE_PAD_X } else { 0.0 };
    let middle = rect.center().y;
    dot(ui, line.kind, pos2(left + FRESH_DOT / 2.0, middle), pal);
    let origin = pos2(left + FRESH_DOT + FRESH_GAP, middle - text.size().y / 2.0);
    ui.painter().galley(origin, text, ink);
    response
}

/// The 7 px dot of `kind` centred at `center`.
fn dot(ui: &Ui, kind: FreshKind, center: Pos2, pal: &Palette) {
    let r = FRESH_DOT / 2.0;
    let painter = ui.painter();
    let circle = |radius, fill, stroke| {
        painter.add(Shape::Circle(CircleShape {
            center,
            radius,
            fill,
            stroke,
        }));
    };
    match kind {
        FreshKind::Live => {
            circle(
                r + FRESH_DOT_RING,
                mix(pal.green, 25, Mix::Transparent),
                Stroke::NONE,
            );
            circle(r, pal.green, Stroke::NONE);
        }
        FreshKind::Plain => circle(r, pal.text_3a, Stroke::NONE),
        FreshKind::Stale => circle(r, pal.orange, Stroke::NONE),
        // The border is inside the 7 px box: the stroke's centre line is half a border in.
        FreshKind::Off => circle(
            r - FRESH_DOT_OFF_BORDER / 2.0,
            Color32::TRANSPARENT,
            Stroke::new(FRESH_DOT_OFF_BORDER, pal.text_3a),
        ),
    }
}
