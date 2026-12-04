//! The tag pill (mock `.tag`, `.tag.ok`, `.tag.warn`, `.tag.likely`, design/mock/index.html:
//! 367-374, commit ad7aa27): 11 px, weight 600, padding 2px 9px, fully round.

use egui::{Response, Sense, Ui, WidgetInfo, WidgetType, vec2};

use super::{galley, radius};
use crate::theme::color::{Mix, mix};
use crate::theme::text::TextSpec;
use crate::theme::tokens::Palette;
use crate::view::add::TagKind;

/// `.tag` type (design/mock/index.html:367).
const TAG: TextSpec = TextSpec {
    size: 11.0,
    weight: 600,
    letter_spacing_em: 0.0,
    line_height: None,
};
/// `.tag` padding: top and bottom, then the sides (:367).
const TAG_PAD: (f32, f32) = (2.0, 9.0);
/// The tinted tags' fill, percent of the colour over transparent (`.tag.ok`, `.warn`: 20%, :368).
const TAG_FILL_PERCENT: u8 = 20;
/// `.tag.likely` fill percent (:372).
const TAG_LIKELY_PERCENT: u8 = 16;

/// Draws a tag of `kind` with `text`.
pub fn tag(ui: &mut Ui, text: &str, kind: TagKind, pal: &Palette) -> Response {
    let (fill, ink) = match kind {
        TagKind::Plain => (pal.fill, pal.text_2a),
        TagKind::Ok => (
            mix(pal.green, TAG_FILL_PERCENT, Mix::Transparent),
            pal.green_text,
        ),
        TagKind::Warn => (
            mix(pal.orange, TAG_FILL_PERCENT, Mix::Transparent),
            pal.orange_text,
        ),
        TagKind::Likely => (
            mix(pal.accent, TAG_LIKELY_PERCENT, Mix::Transparent),
            pal.accent,
        ),
    };
    let laid = galley(ui, text, TAG, ink, f32::INFINITY);
    let (pad_y, pad_x) = TAG_PAD;
    let size = vec2(laid.size().x + 2.0 * pad_x, laid.size().y + 2.0 * pad_y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
    ui.painter().rect_filled(rect, radius(size.y), fill);
    ui.painter()
        .galley(rect.center() - laid.size() / 2.0, laid, ink);
    response
}
