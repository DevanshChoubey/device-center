//! A step of the pairing progress (mock `stepRow`, `.step-ico`, design/mock/index.html:1135-1139
//! and :393-396, commit ad7aa27): a `.row.noicon` with a 22 px round mark before its text.

use egui::{Color32, Rect, Response, Sense, Stroke, Ui, WidgetInfo, WidgetType, pos2, vec2};

use super::group::{GroupState, state_id};
use super::{faded, galley, paint_icon, square};
use crate::paint::spinner::spinner;
use crate::paint::svg::{Icon, Svgs};
use crate::theme::color::{Mix, mix};
use crate::theme::effect::PENDING_OPACITY;
use crate::theme::size::{
    ROW_GAP, ROW_MIN_HEIGHT, ROW_PAD_X, ROW_PAD_Y, ROW_SEP_INSET, ROW_SUB_MARGIN_TOP,
};
use crate::theme::text::{ROW_SUB, ROW_TITLE};
use crate::theme::tokens::Palette;
use crate::view::add::StepKind;

/// `.step-ico` width and height (:393).
const STEP_ICON: f32 = 22.0;
/// The glyph inside it (:394).
const STEP_GLYPH: f32 = 12.0;
/// The tint of `.done` and `.bad`, percent over transparent (:395-396).
const STEP_TINT: (u8, u8) = (22, 20);

/// Draws a step. Inside a group it draws the separator above it, as a row does.
pub fn step_row(
    ui: &mut Ui,
    svgs: &mut Svgs,
    kind: StepKind,
    title: &str,
    sub: Option<&str>,
    pal: &Palette,
) -> Response {
    let opacity = if kind == StepKind::Todo {
        PENDING_OPACITY
    } else {
        1.0
    };
    let width = ui.available_width();
    let text_width = width - 2.0 * ROW_PAD_X - STEP_ICON - ROW_GAP;
    let title_g = galley(ui, title, ROW_TITLE, faded(pal.text, opacity), text_width);
    let sub_g = sub.map(|s| galley(ui, s, ROW_SUB, faded(pal.text_2a, opacity), text_width));
    let text_height = title_g.size().y
        + sub_g
            .as_ref()
            .map_or(0.0, |g| ROW_SUB_MARGIN_TOP + g.size().y);
    let height = (text_height.max(STEP_ICON) + 2.0 * ROW_PAD_Y).max(ROW_MIN_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, title));
    if let Some(sub) = sub {
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_description(sub));
    }
    separator(ui, rect, pal);
    let middle = rect.center().y;
    let center = pos2(rect.left() + ROW_PAD_X + STEP_ICON / 2.0, middle);
    mark(ui, svgs, kind, center, opacity, pal);
    let left = rect.left() + ROW_PAD_X + STEP_ICON + ROW_GAP;
    let top = middle - text_height / 2.0;
    let sub_top = top + title_g.size().y + ROW_SUB_MARGIN_TOP;
    ui.painter()
        .galley(pos2(left, top), title_g, faded(pal.text, opacity));
    if let Some(sub_g) = sub_g {
        ui.painter()
            .galley(pos2(left, sub_top), sub_g, faded(pal.text_2a, opacity));
    }
    response
}

/// The 22 px mark centred at `center`.
fn mark(
    ui: &mut Ui,
    svgs: &mut Svgs,
    kind: StepKind,
    center: egui::Pos2,
    opacity: f32,
    pal: &Palette,
) {
    let (fill, ink, icon): (Color32, Color32, Option<Icon>) = match kind {
        StepKind::Done => (
            mix(pal.green, STEP_TINT.0, Mix::Transparent),
            pal.green_text,
            Some(Icon::Check),
        ),
        StepKind::Bad => (
            mix(pal.red, STEP_TINT.1, Mix::Transparent),
            pal.red_text,
            Some(Icon::Cross),
        ),
        StepKind::Todo => (pal.fill, pal.text_3a, Some(Icon::Dot)),
        // `style="background:none"`: the spinner alone.
        StepKind::Busy => (Color32::TRANSPARENT, pal.accent, None),
    };
    ui.painter()
        .circle_filled(center, STEP_ICON / 2.0, faded(fill, opacity));
    match icon {
        Some(icon) => paint_icon(
            ui,
            svgs,
            icon,
            faded(ink, opacity),
            Rect::from_center_size(center, square(STEP_GLYPH)),
        ),
        None => spinner(ui.painter(), center, ink),
    }
}

/// The separator above a step inside a group (as a row without an icon draws it).
fn separator(ui: &mut Ui, rect: Rect, pal: &Palette) {
    let key = state_id(ui);
    let Some(mut state) = ui.data(|d| d.get_temp::<GroupState>(key)) else {
        return;
    };
    if state.prev_icon.is_some() {
        let y = rect.top() + 0.5;
        ui.painter().line_segment(
            [
                pos2(rect.left() + ROW_SEP_INSET, y),
                pos2(rect.right() - ROW_SEP_INSET, y),
            ],
            Stroke::new(1.0, pal.sep),
        );
    }
    state.prev_icon = Some(false);
    ui.data_mut(|d| d.insert_temp(key, state));
}
