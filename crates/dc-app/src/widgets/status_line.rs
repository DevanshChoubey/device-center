//! The status line under a Galaxy group (mock `.status-line`, `.spin-s`, design/mock/index.html
//! :385-386, commit ad7aa27): 12 px, `text-2` (`red` for an error), with an optional spinner
//! before it and an optional "Try again" small button after it.

use egui::{Rect, Sense, Ui, UiBuilder, pos2, vec2};

use super::button::{BtnKind, btn};
use super::galley;
use crate::paint::spinner::spinner;
use crate::theme::size::{
    BTN_SMALL_HEIGHT, BTN_SMALL_PAD_X, STATUS_LINE_GAP, STATUS_LINE_PAD_TOP, STATUS_LINE_PAD_X,
    STATUS_LINE_SPIN,
};
use crate::theme::text::{BTN_SMALL, STATUS_LINE};
use crate::theme::tokens::Palette;

/// What the line draws.
#[derive(Clone, Copy, Debug)]
pub struct StatusLine<'a> {
    /// The words.
    pub text: &'a str,
    /// An error: the words are red (`.status-line.err`).
    pub error: bool,
    /// A spinner before the words (a write that waits).
    pub spinning: bool,
    /// A "Try again" button after the words.
    pub retry: bool,
}

/// Draws the line and returns whether "Try again" was clicked.
pub fn status_line(ui: &mut Ui, line: &StatusLine<'_>, pal: &Palette) -> bool {
    let ink = if line.error { pal.red } else { pal.text_2 };
    let retry_width = if line.retry {
        galley(ui, "Try again", BTN_SMALL, pal.text, f32::INFINITY)
            .size()
            .x
            + 2.0 * BTN_SMALL_PAD_X
    } else {
        0.0
    };
    let width = ui.available_width();
    let mut taken = 0.0;
    if line.spinning {
        taken += STATUS_LINE_SPIN + STATUS_LINE_GAP;
    }
    if line.retry {
        taken += retry_width + STATUS_LINE_GAP;
    }
    let text = galley(
        ui,
        line.text,
        STATUS_LINE,
        ink,
        width - 2.0 * STATUS_LINE_PAD_X - taken,
    );
    let content = text
        .size()
        .y
        .max(if line.spinning { STATUS_LINE_SPIN } else { 0.0 })
        .max(if line.retry { BTN_SMALL_HEIGHT } else { 0.0 });
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, STATUS_LINE_PAD_TOP + content), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, line.text));
    let middle = rect.top() + STATUS_LINE_PAD_TOP + content / 2.0;
    let mut x = rect.left() + STATUS_LINE_PAD_X;
    if line.spinning {
        spinner(
            ui.painter(),
            pos2(x + STATUS_LINE_SPIN / 2.0, middle),
            pal.accent,
        );
        x += STATUS_LINE_SPIN + STATUS_LINE_GAP;
    }
    let text_width = text.size().x;
    ui.painter()
        .galley(pos2(x, middle - text.size().y / 2.0), text, ink);
    if !line.retry {
        return false;
    }
    let button = Rect::from_min_size(
        pos2(
            x + text_width + STATUS_LINE_GAP,
            middle - BTN_SMALL_HEIGHT / 2.0,
        ),
        vec2(retry_width, BTN_SMALL_HEIGHT),
    );
    ui.scope_builder(UiBuilder::new().max_rect(button), |ui| {
        btn(ui, "Try again", BtnKind::Plain, true, true, pal).clicked()
    })
    .inner
}
