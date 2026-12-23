//! A small text field for one value, as a number between "−" and "+" (mock `.in-num`,
//! design/mock/inputs.js). It gives its text once: on Enter, or when it is left.

use egui::{Align, FontId, Id, Key, Rect, TextEdit, Ui, UiBuilder, WidgetInfo, WidgetType};

use crate::theme::text::ROW_TITLE;
use crate::theme::tokens::Palette;

/// Draws the field in `rect` with `shown`, the value now. Returns what was typed, once it is entered; what the
/// field shows after that is `shown` again, so a text the caller does not take leaves no trace.
pub fn entry(
    ui: &mut Ui,
    rect: Rect,
    name: &str,
    shown: &str,
    enabled: bool,
    pal: &Palette,
) -> Option<String> {
    let key: Id = ui.id().with(("dc-entry", name));
    let mut text = ui
        .data(|d| d.get_temp::<String>(key))
        .unwrap_or_else(|| shown.to_owned());
    let ink = if enabled { pal.text } else { pal.text_2a };
    // A child of its own: the field is drawn in `rect` and moves nothing of what follows.
    let mut inner = ui.new_child(UiBuilder::new().id_salt(key).max_rect(rect));
    let response = inner
        .add_enabled_ui(enabled, |ui| {
            ui.add_sized(
                rect.size(),
                TextEdit::singleline(&mut text)
                    .id(key.with("field"))
                    .frame(egui::Frame::NONE)
                    .font(FontId::new(ROW_TITLE.size, egui::FontFamily::Proportional))
                    .text_color(ink)
                    .horizontal_align(Align::Center)
                    .vertical_align(Align::Center)
                    .char_limit(8),
            )
        })
        .inner;
    response.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, enabled, name));
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_value(text.clone()));
    super::focus::register(&response, 8.0);
    if response.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(key));
        let dropped = ui.input(|i| i.key_pressed(Key::Escape));
        return (!dropped && text != shown).then_some(text);
    }
    if response.has_focus() {
        ui.data_mut(|d| d.insert_temp(key, text));
    }
    None
}
