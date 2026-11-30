//! The on/off switch (mock `.switch`, design/mock/index.html:180-185).

use egui::{Response, Sense, Ui, WidgetInfo, WidgetType, pos2, vec2};

use super::{black_shadow, faded, radius};
use crate::theme::effect::{DISABLED_OPACITY, PENDING_OPACITY, SWITCH_KNOB_SHADOW};
use crate::theme::size::{
    SWITCH_HEIGHT, SWITCH_KNOB, SWITCH_KNOB_INSET, SWITCH_KNOB_LEFT_ON, SWITCH_WIDTH,
};
use crate::theme::tokens::Palette;

/// What the device last confirmed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchState {
    /// On (`.switch.on`).
    On,
    /// Off.
    Off,
}

/// The seconds the knob takes to move (`transition: left .2s`, design/mock/index.html:180-181).
const MOVE_SECONDS: f32 = 0.2;

/// Draws a switch showing `state`, which is only ever what the device confirmed: a click does
/// not move the knob, it is reported through the response. While `pending` the switch is dimmed
/// (`.switch.pending`) and reports no click, so a write is not sent twice; when not `enabled` it
/// is dimmed more and reports no click either.
pub fn switch(
    ui: &mut Ui,
    state: SwitchState,
    pending: bool,
    enabled: bool,
    pal: &Palette,
) -> Response {
    let live = enabled && !pending;
    let sense = if live { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(SWITCH_WIDTH, SWITCH_HEIGHT), sense);
    let on = state == SwitchState::On;
    // Named by the row it is drawn in (`row_with`), if any.
    let name: String = ui
        .data(|d| d.get_temp(super::row_title_key()))
        .unwrap_or_default();
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, enabled, on, name.clone()));
    let opacity = if pending {
        PENDING_OPACITY
    } else if enabled {
        1.0
    } else {
        DISABLED_OPACITY
    };
    // On the first frame of a page the knob is where the confirmed value puts it: a time of zero
    // moves the stored animation to it at once, so a value that changed while the page was away
    // is not seen sliding from the old one (and no repaint is asked for).
    let seconds = if super::page_entered(ui.ctx()) {
        0.0
    } else {
        MOVE_SECONDS
    };
    let t = ui.ctx().animate_bool_with_time(response.id, on, seconds);
    let track = pal.fill_2.lerp_to_gamma(pal.green, t);
    let painter = ui.painter();
    painter.rect_filled(rect, radius(SWITCH_HEIGHT / 2.0), faded(track, opacity));
    let left = SWITCH_KNOB_INSET + (SWITCH_KNOB_LEFT_ON - SWITCH_KNOB_INSET) * t;
    let knob = egui::Rect::from_min_size(
        pos2(rect.left() + left, rect.top() + SWITCH_KNOB_INSET),
        vec2(SWITCH_KNOB, SWITCH_KNOB),
    );
    painter
        .add(black_shadow(SWITCH_KNOB_SHADOW, opacity).as_shape(knob, radius(SWITCH_KNOB / 2.0)));
    painter.rect_filled(
        knob,
        radius(SWITCH_KNOB / 2.0),
        faded(egui::Color32::WHITE, opacity),
    );
    if live {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}
