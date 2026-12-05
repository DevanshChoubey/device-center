//! The empty state (mock `emptyState`, `.empty`, design/mock/index.html:1134 and :387-392, commit
//! ad7aa27): a group holding a round icon, a heading, a line and, optionally, a small extra line.

use egui::text::LayoutJob;
use egui::{Align, Rect, Response, Sense, Ui, WidgetInfo, WidgetType, pos2, vec2};

use super::group::group;
use super::{paint_icon, square};
use crate::paint::svg::{Icon, Svgs};
use crate::theme::text::{self, DIALOG_BODY, TextSpec};
use crate::theme::tokens::Palette;

/// `.empty` padding: top, sides, bottom (:387).
const PAD: (f32, f32, f32) = (54.0, 28.0, 50.0);
/// `.empty .ico` size and the margin under it (:388-390).
const ICON: (f32, f32) = (56.0, 14.0);
/// `.empty .ico svg` (:391).
const GLYPH: f32 = 26.0;
/// `.empty h2`: 18 px, bold, `letter-spacing -0.01em`; the margin under it is 6 (:392).
const H2: TextSpec = TextSpec {
    size: 18.0,
    weight: 700,
    letter_spacing_em: -0.01,
    line_height: None,
};
/// The margin under the heading.
const H2_MARGIN_BOTTOM: f32 = 6.0;
/// `.empty p max-width` (:392).
const P_MAX_WIDTH: f32 = 420.0;
/// The extra line's margin-top and type: `margin-top:12px; font-size:12px` (:1158).
const EXTRA_MARGIN_TOP: f32 = 12.0;
/// The extra line's type.
const EXTRA: TextSpec = TextSpec {
    size: 12.0,
    weight: 400,
    letter_spacing_em: 0.0,
    line_height: Some(1.5),
};

/// Draws an empty state: `icon`, `title`, `text` and an `extra` line in `--text-3`.
pub fn empty_state(
    ui: &mut Ui,
    svgs: &mut Svgs,
    icon: Icon,
    title: &str,
    text: &str,
    extra: Option<&str>,
    pal: &Palette,
) -> Response {
    group(ui, pal, |ui| {
        let (top, side, bottom) = PAD;
        let width = ui.available_width();
        let inner = (width - 2.0 * side).max(0.0);
        ui.add_space(top);
        // The round icon, centred.
        let (area, _) = ui.allocate_exact_size(vec2(width, ICON.0 + ICON.1), Sense::hover());
        let center = pos2(area.center().x, area.top() + ICON.0 / 2.0);
        ui.painter().circle_filled(center, ICON.0 / 2.0, pal.fill);
        paint_icon(
            ui,
            svgs,
            icon,
            pal.text_2a,
            Rect::from_center_size(center, square(GLYPH)),
        );
        centred(ui, title, H2, pal.text, inner, H2_MARGIN_BOTTOM);
        centred(
            ui,
            text,
            DIALOG_BODY,
            pal.text_2a,
            inner.min(P_MAX_WIDTH),
            0.0,
        );
        if let Some(extra) = extra {
            ui.add_space(EXTRA_MARGIN_TOP);
            centred(ui, extra, EXTRA, pal.text_3a, inner, 0.0);
        }
        ui.add_space(bottom);
    })
}

/// One centred paragraph, `margin_bottom` under it.
pub(crate) fn centred(
    ui: &mut Ui,
    text: &str,
    spec: TextSpec,
    ink: egui::Color32,
    wrap: f32,
    margin_bottom: f32,
) {
    let width = ui.available_width();
    let mut job = LayoutJob::single_section(text.to_owned(), text::format(spec, ink));
    job.halign = Align::Center;
    job.wrap.max_width = wrap;
    let laid = ui.ctx().fonts_mut(|f| f.layout_job(job));
    let (area, response) = ui.allocate_exact_size(vec2(width, laid.size().y), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
    ui.painter()
        .galley(pos2(area.center().x, area.top()), laid, ink);
    ui.add_space(margin_bottom);
}
