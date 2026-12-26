//! The status line under a Galaxy group (mock `.status-line`, `.spin-s`, design/mock/index.html
//! :385-386, commit ad7aa27): 12 px, `text-2` (`red` for an error), with an optional spinner
//! before it and an optional "Try again" small button after it.

use egui::{Rect, Sense, Ui, UiBuilder, pos2, vec2};

use super::button::{BtnKind, btn};
use super::galley;
use crate::paint::spinner::spinner;
use crate::theme::size::{
    BTN_SMALL_HEIGHT, BTN_SMALL_PAD_X, STATUS_LINE_GAP, STATUS_LINE_PAD_BOTTOM,
    STATUS_LINE_PAD_TOP, STATUS_LINE_PAD_X, STATUS_LINE_SPIN,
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
    /// The "Try again" button after the words, if any.
    pub retry: Retry,
}

/// The "Try again" button of a [`StatusLine`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Retry {
    /// No button.
    None,
    /// The button, drawn disabled: it reports no click. While the link is not live or any write
    /// waits, every control on every Galaxy page is off (plan :727).
    Off,
    /// The button, usable.
    On,
}

impl Retry {
    /// Whether the button is drawn at all.
    fn shown(self) -> bool {
        match self {
            Retry::None => false,
            Retry::Off | Retry::On => true,
        }
    }

    /// Whether the button can be clicked.
    fn enabled(self) -> bool {
        match self {
            Retry::None | Retry::Off => false,
            Retry::On => true,
        }
    }
}

/// [`status_line`] inside a card, which keeps it clear of the card's edge.
pub fn status_line_in_card(ui: &mut Ui, line: &StatusLine<'_>, pal: &Palette) -> bool {
    let clicked = status_line(ui, line, pal);
    ui.add_space(STATUS_LINE_PAD_BOTTOM);
    clicked
}

/// Draws the line and returns whether "Try again" was clicked. A disabled "Try again" is never
/// clicked.
pub fn status_line(ui: &mut Ui, line: &StatusLine<'_>, pal: &Palette) -> bool {
    let ink = if line.error {
        pal.red_text
    } else {
        pal.text_2a
    };
    drawn(ui, line, ink, pal)
}

/// A warning inside a card (`.status-line.warn`): nothing failed, but the person should know it.
pub fn caution_in_card(ui: &mut Ui, text: &str, pal: &Palette) {
    let line = StatusLine {
        text,
        error: false,
        spinning: false,
        retry: Retry::None,
    };
    drawn(ui, &line, pal.orange_text, pal);
    ui.add_space(STATUS_LINE_PAD_BOTTOM);
}

fn drawn(ui: &mut Ui, line: &StatusLine<'_>, ink: egui::Color32, pal: &Palette) -> bool {
    let retry_width = if line.retry.shown() {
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
    if line.retry.shown() {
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
        .max(if line.retry.shown() {
            BTN_SMALL_HEIGHT
        } else {
            0.0
        });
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
    if !line.retry.shown() {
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
        btn(
            ui,
            "Try again",
            BtnKind::Plain,
            true,
            line.retry.enabled(),
            pal,
        )
        .clicked()
    })
    .inner
        && line.retry.enabled()
}
