//! The pill button (mock `.btn`, design/mock/index.html:187-191).

use egui::{Color32, CornerRadius, Response, Sense, Ui, Vec2, WidgetInfo, WidgetType, vec2};

use super::{faded, galley};
use crate::theme::effect::DISABLED_OPACITY;
use crate::theme::size::{BTN_HEIGHT, BTN_PAD_X, BTN_SMALL_HEIGHT, BTN_SMALL_PAD_X};
use crate::theme::text::{BTN, BTN_SMALL, TextSpec};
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
    draw(ui, text, (kind, spec), None, enabled, pal, |text_width| {
        vec2(text_width + 2.0 * pad, height)
    })
}

/// A small plain button whose text takes `ink` instead of `--text`: the mock's `.btn` sets no text
/// colour, so a button inside a coloured line takes that line's colour (`.mode-status.err .btn`
/// is red, design/mock/index.html:272, :615).
pub fn btn_small_inked(
    ui: &mut Ui,
    text: &str,
    ink: Color32,
    enabled: bool,
    pal: &Palette,
) -> Response {
    draw(
        ui,
        text,
        (BtnKind::Plain, BTN_SMALL),
        Some(ink),
        enabled,
        pal,
        |text_width| vec2(text_width + 2.0 * BTN_SMALL_PAD_X, BTN_SMALL_HEIGHT),
    )
}

/// As [`btn`] for a button of a given `size` (`.dialog-actions .btn`: `flex: 1; height: 38px`,
/// design/mock/index.html:339-340), its text centred.
pub fn btn_sized(
    ui: &mut Ui,
    text: &str,
    kind: BtnKind,
    size: Vec2,
    enabled: bool,
    pal: &Palette,
) -> Response {
    draw(ui, text, (kind, BTN), None, enabled, pal, |_| size)
}

/// A small plain button of a given `size`, its text centred (`.btn.small` with a width of its own).
pub(crate) fn btn_small_sized(
    ui: &mut Ui,
    text: &str,
    size: Vec2,
    enabled: bool,
    pal: &Palette,
) -> Response {
    let look = (BtnKind::Plain, BTN_SMALL);
    draw(ui, text, look, None, enabled, pal, |_| size)
}

/// Lays out, paints and senses one button; `size_of` gives its size from the width of its text.
fn draw(
    ui: &mut Ui,
    text: &str,
    (kind, spec): (BtnKind, TextSpec),
    ink_override: Option<Color32>,
    enabled: bool,
    pal: &Palette,
    size_of: impl FnOnce(f32) -> Vec2,
) -> Response {
    let ink = ink_override.unwrap_or(match kind {
        BtnKind::Plain => pal.text,
        BtnKind::Primary => pal.on_accent,
        BtnKind::Red => pal.on_status,
    });
    let opacity = if enabled { 1.0 } else { DISABLED_OPACITY };
    let galley = galley(ui, text, spec, faded(ink, opacity), f32::INFINITY);
    let size = size_of(galley.size().x);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, text));
    super::focus::register(&response, rect.height() / 2.0);
    let fill = match kind {
        BtnKind::Plain if enabled && response.hovered() => pal.fill_2,
        BtnKind::Plain => pal.fill,
        BtnKind::Primary => pal.accent,
        BtnKind::Red => pal.red_text,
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
