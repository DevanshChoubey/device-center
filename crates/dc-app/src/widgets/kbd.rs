//! Keys as the mock draws them (`.f-keys kbd`, design/mock/index.html:552-553): one chip per key,
//! 11.5 px, weight 600, padding 3px 8px, radius 7, `--fill` with a `--line` border, 4 px apart.

use egui::{CornerRadius, Response, Sense, Stroke, StrokeKind, Ui, WidgetInfo, WidgetType, vec2};

use super::galley;
use crate::theme::text::TextSpec;
use crate::theme::tokens::Palette;

/// `.f-keys kbd` type (:553).
const KBD: TextSpec = TextSpec {
    size: 11.5,
    weight: 600,
    letter_spacing_em: 0.0,
    line_height: None,
};
/// Padding: top and bottom, then the sides (:553).
const PAD: (f32, f32) = (3.0, 8.0);
/// Corner radius (:553).
const RADIUS: u8 = 7;
/// Gap between keys (`.f-keys`, :552).
const GAP: f32 = 4.0;

/// Draws `keys` side by side; read out as one label, the keys joined by spaces.
pub fn kbd(ui: &mut Ui, keys: &[String], pal: &Palette) -> Response {
    let laid: Vec<_> = keys
        .iter()
        .map(|k| galley(ui, k, KBD, pal.text, f32::INFINITY))
        .collect();
    let (pad_y, pad_x) = PAD;
    let height = laid.iter().map(|g| g.size().y).fold(0.0, f32::max) + 2.0 * pad_y;
    let widths: Vec<f32> = laid.iter().map(|g| g.size().x + 2.0 * pad_x).collect();
    let gaps: f32 = widths.iter().skip(1).map(|_| GAP).sum();
    let total = widths.iter().sum::<f32>() + gaps;
    let (rect, response) = ui.allocate_exact_size(vec2(total, height), Sense::hover());
    let label = keys.join(" ");
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &label));
    let mut x = rect.min.x;
    for (g, w) in laid.into_iter().zip(widths) {
        let key = egui::Rect::from_min_size(egui::pos2(x, rect.min.y), vec2(w, height));
        ui.painter().rect(
            key,
            CornerRadius::same(RADIUS),
            pal.fill,
            Stroke::new(1.0, pal.line),
            StrokeKind::Inside,
        );
        ui.painter()
            .galley(key.center() - g.size() / 2.0, g, pal.text);
        x += w + GAP;
    }
    response
}
