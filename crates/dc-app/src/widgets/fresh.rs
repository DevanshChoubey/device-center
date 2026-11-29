//! The freshness line (mock `.fresh`, design/mock/index.html:199-204; the hero's glass capsule
//! `.hero .fresh`, :223-227).

use egui::epaint::{CircleShape, RectShape};
use egui::{
    Color32, Pos2, Response, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo, WidgetType, pos2,
    vec2,
};

use super::{galley, radius};
use crate::theme::color::{Mix, mix};
use crate::theme::size::{
    FRESH_CAPSULE_HEIGHT, FRESH_CAPSULE_PAD_X, FRESH_DOT, FRESH_DOT_OFF_BORDER, FRESH_DOT_RING,
    FRESH_GAP, GROUP_BORDER_WIDTH,
};
use crate::theme::text::FRESH;
use crate::theme::tokens::Palette;
use crate::view::device::{FreshKind, FreshLine};

/// Draws the freshness line: a dot and the text. `capsule` is the hero's glass pill (its text is
/// `--text`; the glass's backdrop blur, kept by G15, is not drawn: egui has no backdrop blur).
pub fn fresh(ui: &mut Ui, line: &FreshLine, capsule: bool, pal: &Palette) -> Response {
    let ink = match (line.kind, capsule) {
        (FreshKind::Stale, _) => pal.orange,
        (FreshKind::Live | FreshKind::Plain | FreshKind::Off, true) => pal.text,
        (FreshKind::Live | FreshKind::Plain | FreshKind::Off, false) => pal.text_2,
    };
    let text = galley(ui, &line.text, FRESH, ink, f32::INFINITY);
    let content = vec2(
        FRESH_DOT + FRESH_GAP + text.size().x,
        text.size().y.max(FRESH_DOT),
    );
    let size = if capsule {
        vec2(content.x + 2.0 * FRESH_CAPSULE_PAD_X, FRESH_CAPSULE_HEIGHT)
    } else {
        content
    };
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, line.text.clone()));
    if capsule {
        ui.painter().add(Shape::Rect(RectShape::new(
            rect,
            radius(FRESH_CAPSULE_HEIGHT / 2.0),
            pal.glass,
            Stroke::new(GROUP_BORDER_WIDTH, pal.line),
            StrokeKind::Inside,
        )));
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
        FreshKind::Plain => circle(r, pal.text_3, Stroke::NONE),
        FreshKind::Stale => circle(r, pal.orange, Stroke::NONE),
        // The border is inside the 7 px box: the stroke's centre line is half a border in.
        FreshKind::Off => circle(
            r - FRESH_DOT_OFF_BORDER / 2.0,
            Color32::TRANSPARENT,
            Stroke::new(FRESH_DOT_OFF_BORDER, pal.text_3),
        ),
    }
}
