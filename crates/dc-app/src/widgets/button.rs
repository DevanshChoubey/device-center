//! The pill button (mock `.btn`, design/mock/index.html:187-191).

use egui::{Color32, CornerRadius, Response, Sense, Ui, WidgetInfo, WidgetType, vec2};

use super::{faded, galley};
use crate::theme::effect::DISABLED_OPACITY;
use crate::theme::size::{BTN_HEIGHT, BTN_PAD_X, BTN_SMALL_HEIGHT, BTN_SMALL_PAD_X};
use crate::theme::text::{BTN, BTN_SMALL};
use crate::theme::tokens::Palette;

/// Which fill a button has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BtnKind {
    /// `--fill`, `--fill-2` on hover.
    Plain,
    /// `.btn.primary`: `--accent`, white text.
    Primary,
    /// `.btn.red`: `--red`, white text.
    Red,
}

/// Draws a button; `small` is `.btn.small`. A button that is not `enabled` is dimmed and reports
/// no click. The mock draws no disabled button, so it takes the dimming of the mock's disabled
/// controls (`.switch:disabled`, design/mock/index.html:185).
pub fn btn(
    ui: &mut Ui,
    text: &str,
    kind: BtnKind,
    small: bool,
    enabled: bool,
    pal: &Palette,
) -> Response {
    let (spec, height, pad) = if small {
        (BTN_SMALL, BTN_SMALL_HEIGHT, BTN_SMALL_PAD_X)
    } else {
        (BTN, BTN_HEIGHT, BTN_PAD_X)
    };
    let ink = match kind {
        BtnKind::Plain => pal.text,
        BtnKind::Primary | BtnKind::Red => Color32::WHITE,
    };
    let opacity = if enabled { 1.0 } else { DISABLED_OPACITY };
    let galley = galley(ui, text, spec, faded(ink, opacity), f32::INFINITY);
    let size = vec2(galley.size().x + 2.0 * pad, height);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, text));
    let fill = match kind {
        BtnKind::Plain if enabled && response.hovered() => pal.fill_2,
        BtnKind::Plain => pal.fill,
        BtnKind::Primary => pal.accent,
        BtnKind::Red => pal.red,
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(u8::MAX), faded(fill, opacity));
    painter.galley(rect.center() - galley.size() / 2.0, galley, ink);
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}
