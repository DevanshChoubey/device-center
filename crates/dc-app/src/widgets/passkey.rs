//! The passkey and the code field of the Add flow's dialogs (mock `.passkey`, `.code-field`,
//! design/mock/index.html:398-399, commit ad7aa27).
//!
//! The code field's text is the user's to type and is never logged; the field draws "Code" in
//! `--text-3` while it is empty (the mock's `.code-field` shows that word as its placeholder).

use egui::text::LayoutJob;
use egui::{
    Align, FontId, Response, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, WidgetInfo,
    WidgetType, pos2, vec2,
};

use super::radius;
use crate::theme::text::{self, TextSpec};
use crate::theme::tokens::Palette;

/// `.passkey` type: 42 px, weight 300, `letter-spacing: .1em` (:398).
const PASSKEY: TextSpec = TextSpec {
    size: 42.0,
    weight: 300,
    letter_spacing_em: 0.1,
    line_height: None,
};
/// `.passkey` margin: top and bottom (:398).
const PASSKEY_MARGIN: (f32, f32) = (6.0, 12.0);
/// `.code-field` height (:399).
const FIELD_HEIGHT: f32 = 44.0;
/// `.code-field` corner radius (:399).
const FIELD_RADIUS: f32 = 14.0;
/// `.code-field` side padding (:399).
const FIELD_PAD_X: f32 = 14.0;
/// `.code-field` margin: top and bottom (:399). The paragraph's 10 px margin above collapses into
/// the larger top margin, so the dialog gives 10 and the field adds the rest.
const FIELD_MARGIN: (f32, f32) = (14.0, 6.0);
/// The paragraph margin that collapses into [`FIELD_MARGIN`]'s top (`.dialog p`, :334).
const PARAGRAPH_MARGIN: f32 = 10.0;
/// The field's text: the body's size (13 px).
const FIELD_TEXT: TextSpec = text::BODY;

/// Draws a code to read or compare, centred.
pub fn passkey(ui: &mut Ui, code: &str, pal: &Palette) -> Response {
    let (top, bottom) = PASSKEY_MARGIN;
    let width = ui.available_width();
    // `.passkey`'s top margin collapses into the paragraph's 10 px above it, which the dialog
    // already gave: only what is larger than that is added.
    ui.add_space((top - PARAGRAPH_MARGIN).max(0.0));
    let mut job = LayoutJob::single_section(code.to_owned(), text::format(PASSKEY, pal.text));
    job.halign = Align::Center;
    job.wrap.max_width = width;
    let laid = ui.ctx().fonts_mut(|f| f.layout_job(job));
    let (area, response) = ui.allocate_exact_size(vec2(width, laid.size().y), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, code));
    ui.painter()
        .galley(pos2(area.center().x, area.top()), laid, pal.text);
    ui.add_space(bottom);
    response
}

/// Draws the code field and edits `value`. Returns the field's response; Enter does nothing here
/// (a code is sent with the Continue button only).
pub fn code_field(ui: &mut Ui, value: &mut String, pal: &Palette) -> Response {
    let (top, bottom) = FIELD_MARGIN;
    let width = ui.available_width();
    ui.add_space(top - PARAGRAPH_MARGIN);
    let (rect, _) = ui.allocate_exact_size(vec2(width, FIELD_HEIGHT), Sense::hover());
    ui.painter().rect(
        rect,
        radius(FIELD_RADIUS),
        pal.fill,
        Stroke::new(1.0, pal.line),
        StrokeKind::Inside,
    );
    let inner = rect.shrink2(vec2(FIELD_PAD_X, 0.0));
    let font = FontId::new(FIELD_TEXT.size, egui::FontFamily::Proportional);
    let response = ui
        .scope_builder(UiBuilder::new().max_rect(inner), |ui| {
            ui.add_sized(
                inner.size(),
                TextEdit::singleline(value)
                    .frame(egui::Frame::NONE)
                    .font(font)
                    .text_color(pal.text)
                    .hint_text(egui::RichText::new("Code").color(pal.text_2a))
                    .vertical_align(Align::Center)
                    .id_salt("dc-add-code"),
            )
        })
        .inner;
    response.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, "Code"));
    ui.add_space(bottom);
    response
}
