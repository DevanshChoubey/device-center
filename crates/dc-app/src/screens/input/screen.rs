//! Keyboard screen on the existing device page (design/mock/inputs.js, in-screen-*).
//! The preview is the local bitmap. No request reads the keyboard's screen.

use dc_api::input_devices::picture::Picture;
use dc_api::input_devices::{InputState, SCREEN_SECONDS, has_screen};
use egui::{Align, Color32, FontId, Rect, Sense, TextEdit, Ui, WidgetInfo, WidgetType, vec2};

use super::{Intent, Page, Shown, footnote_of, plain};
use crate::core::AppCore;
use crate::input_devices::{ScreenIntent, ScreenState};
use crate::paint::svg::Svgs;
use crate::theme::text::ROW_TITLE;
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::focus;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{row, row_with};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};

const UNCONFIRMED: &str = "The keyboard can’t confirm what it shows.";
const PATH: &str = "PNG file path";

impl Page<'_> {
    pub(super) fn screen(
        &self,
        ui: &mut Ui,
        core: &AppCore,
        device: &Shown,
        svgs: &mut Svgs,
    ) -> Option<Intent> {
        if device.state != InputState::On || !has_screen(device) {
            return None;
        }
        let hub = &core.input_devices;
        let state = hub.screen(self.device);
        let enabled = !hub.screen_busy(self.device);
        let mut step = None;
        group_title(ui, "Keyboard screen", self.pal);
        group(ui, self.pal, |ui| {
            step = match state {
                None | Some(ScreenState::Failed(_) | ScreenState::ClearSent) => {
                    let step = self.file(ui, svgs);
                    if let Some(ScreenState::Failed(why)) = state {
                        let line = StatusLine {
                            text: why,
                            error: true,
                            spinning: false,
                            retry: Retry::None,
                        };
                        status_line_in_card(ui, &line, self.pal);
                    }
                    step
                }
                Some(ScreenState::Loading(_)) => self.cancel(ui, svgs, "Reading PNG…"),
                Some(ScreenState::Ready(picture)) => self.ready(ui, svgs, picture, enabled),
                Some(ScreenState::Active { stopping: true, .. } | ScreenState::Clearing(_)) => {
                    row(
                        ui,
                        svgs,
                        &plain("Returning control to the keyboard…", None, None),
                        self.pal,
                    );
                    return;
                }
                Some(ScreenState::Active { sent: false, .. }) => {
                    step = self.cancel(ui, svgs, "Sending picture…");
                    return;
                }
                Some(ScreenState::Active { sent: true, .. } | ScreenState::ClearFailed(_)) => None,
            };
            let (title, sub) = match state {
                Some(ScreenState::Active { .. }) => ("Picture sent", UNCONFIRMED),
                Some(ScreenState::ClearSent) => ("Clear request sent", UNCONFIRMED),
                Some(ScreenState::ClearFailed(why)) => {
                    ("Couldn’t return control to the keyboard", why.as_str())
                }
                None
                | Some(
                    ScreenState::Ready(_)
                    | ScreenState::Loading(_)
                    | ScreenState::Failed(_)
                    | ScreenState::Clearing(_),
                ) => (
                    "Return control to the keyboard",
                    "Use this if a picture stays on the screen.",
                ),
            };
            let clear = enabled || matches!(state, Some(ScreenState::Active { .. }));
            row_with(ui, svgs, &plain(title, Some(sub), None), self.pal, |ui| {
                if btn(ui, "Clear screen", BtnKind::Plain, false, clear, self.pal).clicked() {
                    step = Some(ScreenIntent::Clear);
                }
            });
        });
        let note = format!(
            "Not yet tested with Device Center. Keep the keyboard plugged in and Device Center open for {SCREEN_SECONDS} seconds. A picture left on the screen can cause burn-in. {UNCONFIRMED}"
        );
        footnote_of(ui, &note, self.pal);
        step.map(|step| Intent::Screen(self.device, step))
    }

    fn cancel(&self, ui: &mut Ui, svgs: &mut Svgs, title: &str) -> Option<ScreenIntent> {
        let mut step = None;
        row_with(ui, svgs, &plain(title, None, None), self.pal, |ui| {
            if btn(ui, "Cancel", BtnKind::Plain, false, true, self.pal).clicked() {
                step = Some(ScreenIntent::Cancel);
            }
        });
        step
    }

    fn ready(
        &self,
        ui: &mut Ui,
        svgs: &mut Svgs,
        picture: &Picture,
        enabled: bool,
    ) -> Option<ScreenIntent> {
        let mut step = None;
        let spec = plain("Preview", Some("128 × 40 pixels"), None);
        row_with(ui, svgs, &spec, self.pal, |ui| preview(ui, picture));
        let spec = plain("Temporary picture", None, None);
        row_with(ui, svgs, &spec, self.pal, |ui| {
            let send = format!("Send for {SCREEN_SECONDS} seconds");
            if btn(ui, &send, BtnKind::Primary, false, enabled, self.pal).clicked() {
                step = Some(ScreenIntent::Send);
            }
            if btn(ui, "Cancel", BtnKind::Plain, false, true, self.pal).clicked() {
                step = Some(ScreenIntent::Cancel);
            }
        });
        step
    }

    fn file(&self, ui: &mut Ui, svgs: &mut Svgs) -> Option<ScreenIntent> {
        let spec = plain("Drop a PNG here or paste its path below", None, None);
        row(ui, svgs, &spec, self.pal);
        let id = self.id.with("screen-path");
        let mut path: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        let mut dropped = ui.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
        row_with(ui, svgs, &plain("", None, None), self.pal, |ui| {
            let enabled = !path.trim().is_empty();
            let clicked = btn(ui, "Preview", BtnKind::Plain, false, enabled, self.pal).clicked();
            // TextEdit takes its hint colour from the row's visual style.
            ui.visuals_mut().weak_text_color = Some(self.pal.text_2a);
            let field = TextEdit::singleline(&mut path)
                .id(id.with("field"))
                .hint_text(PATH)
                .margin(egui::Margin::symmetric(10, 6))
                .font(FontId::proportional(ROW_TITLE.size))
                .text_color(self.pal.text)
                .background_color(self.pal.fill)
                .vertical_align(Align::Center)
                .char_limit(4096);
            let response = ui.add_sized([ui.available_width(), 30.0], field);
            response.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, PATH));
            focus::register(&response, 6.0);
            let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (clicked || enter) && !path.trim().is_empty() {
                dropped = Some(path.trim().into());
            }
        });
        if dropped.is_some() {
            path.clear();
        }
        ui.data_mut(|d| d.insert_temp(id, path));
        dropped.map(ScreenIntent::Preview)
    }
}

/// Draw runs of lit pixels as rectangles, so even at fractional scale no filtering blurs the edges.
fn preview(ui: &mut Ui, picture: &Picture) {
    let (rect, response) = ui.allocate_exact_size(vec2(256.0, 80.0), Sense::hover());
    response
        .widget_info(|| WidgetInfo::labeled(WidgetType::Image, true, "Black and white preview"));
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, Color32::BLACK);
    for (y, line) in (0_u8..).zip(picture.as_bytes().as_chunks::<16>().0) {
        let bits = line
            .iter()
            .flat_map(|byte| (0..8).map(move |i| byte & (128_u8 >> i) != 0));
        let mut start = None;
        for (x, lit) in (0_u8..).zip(bits.chain([false])) {
            if lit {
                start.get_or_insert(x);
            } else if let Some(first) = start.take() {
                let pos = rect.min + vec2(f32::from(first), f32::from(y)) * 2.0;
                let size = vec2(f32::from(x - first) * 2.0, 2.0);
                painter.rect_filled(Rect::from_min_size(pos, size), 0.0, Color32::WHITE);
            }
        }
    }
}
