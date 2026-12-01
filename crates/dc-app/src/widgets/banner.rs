//! The banner (mock `.banner`, design/mock/index.html:242-252).

use egui::text::LayoutJob;
use egui::{Response, Sense, Shape, StrokeKind, Ui, WidgetInfo, WidgetType, pos2, vec2};

use super::{paint_icon, radius};
use crate::paint::svg::{Icon, Svgs};
use crate::theme::color::{Mix, mix};
use crate::theme::size::{
    BANNER_BORDER_RADIUS, BANNER_GAP, BANNER_ICON, BANNER_ICON_TOP, BANNER_MARGIN_TOP,
    BANNER_PAD_X, BANNER_PAD_Y, GROUP_BORDER_WIDTH,
};
use crate::theme::text::{self, BANNER, BANNER_BOLD};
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

/// Draws a banner: `bold` in weight 600, a space, then `rest`. The mock's banner buttons are not
/// drawn (docs/m2-mock-gaps.md, G6).
pub fn banner(
    ui: &mut Ui,
    kind: BannerKind,
    bold: &str,
    rest: &str,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Response {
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
    job.wrap.max_width = (width - text_x - inset).max(0.0);
    let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
    let content = galley.size().y.max(BANNER_ICON + BANNER_ICON_TOP);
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
    response
}
