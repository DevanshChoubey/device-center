//! The banner (mock `.banner`, design/mock/index.html:242-252).

use egui::text::LayoutJob;
use egui::{Response, Sense, Shape, StrokeKind, Ui, WidgetInfo, WidgetType, pos2, vec2};

use super::button::{BtnKind, btn};
use super::{galley, paint_icon, radius};
use crate::paint::svg::{Icon, Svgs};
use crate::theme::color::{Mix, mix};
use crate::theme::size::{
    BANNER_BORDER_RADIUS, BANNER_GAP, BANNER_ICON, BANNER_ICON_TOP, BANNER_MARGIN_TOP,
    BANNER_PAD_X, BANNER_PAD_Y, BTN_SMALL_HEIGHT, BTN_SMALL_PAD_X, GROUP_BORDER_WIDTH,
};
use crate::theme::text::{self, BANNER, BANNER_BOLD, BTN_SMALL};
use crate::theme::tokens::Palette;

/// The banner's tone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerKind {
    /// `.banner.warn`: orange tint and icon.
    Warn,
    /// `.banner.info`: plain, grey icon.
    Info,
    /// `.banner.err`: red icon. The mock draws no error banner; it uses the warning icon.
    Err,
}

/// Draws a banner: `bold` in weight 600, a space, then `rest`. The mock's Reconnect, Stop and
/// Connect buttons are not drawn (docs/m2-mock-gaps.md, G6); a banner that hands over to the
/// system's Bluetooth settings uses [`banner_with_action`].
pub fn banner(
    ui: &mut Ui,
    kind: BannerKind,
    bold: &str,
    rest: &str,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Response {
    banner_with_action(ui, kind, bold, rest, None, svgs, pal).0
}

/// As [`banner`], with a small button at the right end of the banner when `action` is a label
/// (`.banner .grow` then `.btn.small`, design/mock/index.html:884, :887). Returns the banner's
/// response and whether the button was clicked.
pub fn banner_with_action(
    ui: &mut Ui,
    kind: BannerKind,
    bold: &str,
    rest: &str,
    action: Option<&str>,
    svgs: &mut Svgs,
    pal: &Palette,
) -> (Response, bool) {
    ui.add_space(BANNER_MARGIN_TOP);
    let (icon, icon_color) = match kind {
        BannerKind::Warn => (Icon::Warn, pal.orange_text),
        BannerKind::Info => (Icon::Info, pal.text_2a),
        BannerKind::Err => (Icon::Warn, pal.red_text),
    };
    let (fill, border) = match kind {
        BannerKind::Warn => (
            mix(pal.orange, 12, Mix::Color(pal.surface)),
            mix(pal.orange, 30, Mix::Transparent),
        ),
        BannerKind::Info | BannerKind::Err => (pal.surface, pal.line),
    };
    let width = ui.available_width();
    let inset = GROUP_BORDER_WIDTH + BANNER_PAD_X;
    let text_x = inset + BANNER_ICON + BANNER_GAP;
    let mut job = LayoutJob::default();
    job.append(bold, 0.0, text::format(BANNER_BOLD, pal.text));
    let tail = if rest.is_empty() {
        String::new()
    } else {
        format!(" {rest}")
    };
    job.append(&tail, 0.0, text::format(BANNER, pal.text));
    // The button, when there is one, takes its own width and a gap off the text's.
    let button_width = action.map_or(0.0, |label| {
        galley(ui, label, BTN_SMALL, pal.text, f32::INFINITY)
            .size()
            .x
            + 2.0 * BTN_SMALL_PAD_X
    });
    let reserved = if action.is_some() {
        button_width + BANNER_GAP
    } else {
        0.0
    };
    job.wrap.max_width = (width - text_x - inset - reserved).max(0.0);
    let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
    let content = galley
        .size()
        .y
        .max(BANNER_ICON + BANNER_ICON_TOP)
        .max(if action.is_some() {
            BTN_SMALL_HEIGHT
        } else {
            0.0
        });
    let height = content + 2.0 * (BANNER_PAD_Y + GROUP_BORDER_WIDTH);
    let (area, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, format!("{bold}{tail}")));
    let top = area.top() + GROUP_BORDER_WIDTH + BANNER_PAD_Y;
    let painter = ui.painter();
    painter.add(Shape::Rect(egui::epaint::RectShape::new(
        area,
        radius(BANNER_BORDER_RADIUS),
        fill,
        egui::Stroke::new(GROUP_BORDER_WIDTH, border),
        StrokeKind::Inside,
    )));
    let icon_rect = egui::Rect::from_min_size(
        pos2(area.left() + inset, top + BANNER_ICON_TOP),
        vec2(BANNER_ICON, BANNER_ICON),
    );
    paint_icon(ui, svgs, icon, icon_color, icon_rect);
    ui.painter()
        .galley(pos2(area.left() + text_x, top), galley, pal.text);
    let clicked = action.is_some_and(|label| {
        // `align-items: flex-start`: the button's top is the content's top.
        let button_rect = egui::Rect::from_min_size(
            pos2(area.right() - inset - button_width, top),
            vec2(button_width, BTN_SMALL_HEIGHT),
        );
        // A child that never advances this ui: the banner is already allocated, and a scope
        // would move the cursor back up to the button's bottom edge.
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(button_rect));
        btn(&mut child, label, BtnKind::Plain, true, true, pal).clicked()
    });
    (response, clicked)
}
