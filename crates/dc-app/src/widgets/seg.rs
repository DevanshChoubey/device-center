//! The segmented control (mock `.seg`, design/mock/index.html:315-317).

use egui::{CornerRadius, Rect, Sense, Ui, WidgetInfo, WidgetType, pos2, vec2};

use super::{black_shadow, faded, galley};
use crate::theme::effect::{DISABLED_OPACITY, SEG_ON_SHADOW};
use crate::theme::size::{SEG_BTN_PAD_X, SEG_BTN_PAD_Y, SEG_PAD};
use crate::theme::text::{SEG_BUTTON, SEG_BUTTON_ON};
use crate::theme::tokens::Palette;

/// Draws the control with `on` selected (what the device confirmed; `None` selects nothing) and
/// returns the index of the option clicked this frame. A control that is not `enabled` is dimmed
/// and reports nothing; the mock draws none, so it takes the dimming of its disabled controls
/// (design/mock/index.html:185).
pub fn seg(
    ui: &mut Ui,
    options: &[&str],
    on: Option<usize>,
    enabled: bool,
    pal: &Palette,
) -> Option<usize> {
    let opacity = if enabled { 1.0 } else { DISABLED_OPACITY };
    let galleys: Vec<_> = options
        .iter()
        .enumerate()
        .map(|(i, text)| {
            let (spec, ink) = if on == Some(i) {
                (SEG_BUTTON_ON, pal.text)
            } else {
                (SEG_BUTTON, pal.text)
            };
            galley(ui, text, spec, faded(ink, opacity), f32::INFINITY)
        })
        .collect();
    let text_height = galleys.iter().map(|g| g.size().y).fold(0.0, f32::max);
    let button_height = text_height + 2.0 * SEG_BTN_PAD_Y;
    let widths: Vec<f32> = galleys
        .iter()
        .map(|g| g.size().x + 2.0 * SEG_BTN_PAD_X)
        .collect();
    let total = vec2(
        widths.iter().sum::<f32>() + 2.0 * SEG_PAD,
        button_height + 2.0 * SEG_PAD,
    );
    let base = ui.auto_id_with("seg");
    let (outer, _) = ui.allocate_exact_size(total, Sense::hover());
    ui.painter()
        .rect_filled(outer, CornerRadius::same(u8::MAX), faded(pal.fill, opacity));
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let mut clicked = None;
    let mut x = outer.left() + SEG_PAD;
    for (i, (galley, width)) in galleys.into_iter().zip(widths).enumerate() {
        let rect = Rect::from_min_size(pos2(x, outer.top() + SEG_PAD), vec2(width, button_height));
        x += width;
        let response = ui.interact(rect, base.with(i), sense);
        let selected = on == Some(i);
        let label = options.get(i).copied().unwrap_or_default();
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::RadioButton, enabled, selected, label)
        });
        let painter = ui.painter();
        if selected {
            let pill = CornerRadius::same(u8::MAX);
            painter.add(black_shadow(SEG_ON_SHADOW, opacity).as_shape(rect, pill));
            painter.rect_filled(rect, pill, faded(pal.card, opacity));
        }
        painter.galley(rect.center() - galley.size() / 2.0, galley, pal.text);
        if enabled && response.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}
