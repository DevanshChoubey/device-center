//! The note "Caps Lock on" at the bottom of the screen (design/mock/key-notes.js `kn-caps`): a small window that takes no focus and lets every
//! click through.
//!
//! Like the window beside the tray icon it is a second egui viewport, made hidden with a drawing of the app's window and then only shown and hidden.

// Layout maths in points and pixels (rule A8 allows floats in dc-app).
#![expect(
    clippy::float_arithmetic,
    reason = "where the note stands is layout maths; rule A8 allows it in dc-app"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use egui::viewport::X11WindowType;
use egui::{
    Align2, Color32, Context, Pos2, Shape, Stroke, Ui, Vec2, ViewportBuilder, ViewportCommand,
    ViewportId, WidgetInfo, WidgetType, pos2, vec2,
};

use crate::theme::text::{ROW_TITLE, TextSpec};
use crate::theme::tokens::{Material, Palette, ThemeMode, palette};
use crate::tray_window::Screen;
use crate::widgets::galley;

/// The window: the note with room for its edge.
const SIZE: Vec2 = vec2(220.0, 56.0);
/// `.kno-note { bottom: 84px }`.
const ABOVE: f32 = 84.0;
/// `.kno-note { font-size: 15px; font-weight: 600 }`.
const WORDS: TextSpec = TextSpec {
    size: 15.0,
    weight: 600,
    ..ROW_TITLE
};

/// The window of the note.
#[derive(Default)]
pub struct CapsNote {
    /// What it says.
    on: Arc<AtomicBool>,
    /// What it says while it is on screen.
    shown: Option<bool>,
}

fn id() -> ViewportId {
    ViewportId::from_hash_of("dc-caps-note")
}

/// What the note says.
#[must_use]
pub fn words(on: bool) -> &'static str {
    if on { "Caps Lock on" } else { "Caps Lock off" }
}

impl CapsNote {
    /// Keeps the window in being: call it in every drawing of the app's window while a note is wanted.
    pub fn keep(&self, ctx: &Context) {
        if ctx.embed_viewports() {
            return;
        }
        let on = Arc::clone(&self.on);
        let builder = ViewportBuilder::default()
            .with_title("Caps Lock")
            .with_inner_size(SIZE)
            .with_decorations(false)
            .with_resizable(false)
            .with_transparent(true)
            .with_taskbar(false)
            .with_always_on_top()
            .with_active(false)
            .with_mouse_passthrough(true)
            // X11: no window manager gives it the focus or a frame.
            .with_window_type(X11WindowType::Notification)
            .with_override_redirect(true)
            .with_visible(false);
        ctx.show_viewport_deferred(id(), builder, move |ui, _| {
            let _ui_frame = dc_api::ui_guard::Frame::enter();
            let mode = ThemeMode::from_system(Some(ui.ctx().theme()));
            let pal = palette(mode, Material::Solid);
            draw(ui, on.load(Ordering::Relaxed), &pal);
        });
    }

    /// Shows what `says` says, or hides the note with `None`.
    pub fn step(
        &mut self,
        ctx: &Context,
        says: Option<bool>,
        screens: impl FnOnce() -> Vec<Screen>,
    ) {
        if says == self.shown || !ctx.input(|i| i.raw.viewports.contains_key(&id())) {
            return;
        }
        let was = std::mem::replace(&mut self.shown, says);
        let Some(on) = says else {
            ctx.send_viewport_cmd_to(id(), ViewportCommand::Visible(false));
            return;
        };
        self.on.store(on, Ordering::Relaxed);
        if was.is_none() {
            if let Some(at) = place(&screens(), ctx.zoom_factor()) {
                ctx.send_viewport_cmd_to(id(), ViewportCommand::OuterPosition(at));
            }
            ctx.send_viewport_cmd_to(id(), ViewportCommand::Visible(true));
        }
        ctx.request_repaint_of(id());
    }
}

/// The note's top left corner in points of the first screen, which is the main one: in the middle, above the lower edge.
fn place(screens: &[Screen], zoom: f32) -> Option<Pos2> {
    let screen = screens.first()?;
    let per_point = screen.scale * zoom;
    let left = screen.min.x + (screen.size.x - SIZE.x * per_point) / 2.0;
    let top = screen.min.y + screen.size.y - (ABOVE + SIZE.y) * per_point;
    Some(pos2(left / per_point, top.max(screen.min.y) / per_point))
}

/// `.kno-note`, in the middle of the window.
pub fn draw(ui: &mut Ui, on: bool, pal: &Palette) {
    let room = ui.max_rect();
    let text = galley(ui, words(on), WORDS, pal.text, f32::INFINITY);
    let ink = if on { pal.text } else { pal.text_2a };
    // The arrow of 20, a gap of 12, and 22 at each side.
    let size = vec2(text.size().x + 20.0 + 12.0 + 2.0 * 22.0, 48.0);
    let rect = Align2::CENTER_CENTER.align_size_within_rect(size, room);
    let painter = ui.painter();
    let round = crate::widgets::radius(24.0);
    painter.rect_filled(rect, round, solid(pal.window));
    let edge = Stroke::new(1.0, pal.line);
    painter.rect_stroke(rect, round, edge, egui::StrokeKind::Inside);
    arrow(
        painter,
        pos2(rect.left() + 22.0, rect.center().y - 10.0),
        ink,
    );
    let at = pos2(rect.left() + 54.0, rect.center().y - text.size().y / 2.0);
    painter.galley_with_override_text_color(at, text, ink);
    let response = ui.allocate_rect(rect, egui::Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, words(on)));
}

/// Nothing is behind it that it could be drawn over.
fn solid(color: Color32) -> Color32 {
    let [r, g, b, _] = color.to_srgba_unmultiplied();
    Color32::from_rgb(r, g, b)
}

/// The sign of the key, in a box of 20.
// derived-doc: design/mock/key-notes.js `A`
fn arrow(painter: &egui::Painter, at: Pos2, ink: Color32) {
    let stroke = Stroke::new(1.7, ink);
    let within = |x: f32, y: f32| pos2(at.x + x, at.y + y);
    let points = [
        (10.0, 3.2),
        (16.0, 9.4),
        (12.8, 9.4),
        (12.8, 12.8),
        (7.2, 12.8),
        (7.2, 9.4),
        (4.0, 9.4),
    ];
    let points = points.map(|(x, y)| within(x, y));
    painter.add(Shape::closed_line(points.to_vec(), stroke));
    let line = [within(7.2, 16.4), within(12.8, 16.4)];
    painter.line_segment(line, stroke);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stands_in_the_middle_above_the_lower_edge() {
        let screen = |x: f32, scale: f32| Screen {
            min: pos2(x, 0.0),
            size: vec2(1920.0, 1080.0),
            scale,
        };
        assert_eq!(place(&[screen(0.0, 1.0)], 1.0), Some(pos2(850.0, 940.0)));
        // Twice as many pixels to a point: the same place in points of a screen of 960 by 540.
        assert_eq!(place(&[screen(0.0, 2.0)], 1.0), Some(pos2(370.0, 400.0)));
        // The first one is the main one.
        let two = [screen(1920.0, 1.0), screen(0.0, 1.0)];
        assert_eq!(place(&two, 1.0), Some(pos2(2770.0, 940.0)));
        assert_eq!(place(&[], 1.0), None);
    }
}
