//! A Sony protocol v2 device's Touch Controls page (feature 7, gap G124; design/mock/index.html
//! `pageSonyTouch`, approved 2026-12-06 as drawn in 4376cc1).
//!
//! The page draws the view model of [`crate::view::sony_touch`] and returns one
//! [`Intent::Write`] built from it. A click never moves a chip: the page shows what the device
//! last confirmed (rule A5). The sub page's link banner and its "values from" banner are drawn by
//! `screens::sub` before this.

use dc_api::{DeviceSnapshot, Setting};
use egui::{Color32, Ui, UiBuilder, vec2};

use super::Intent;
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::screens::columns;
use crate::screens::headphones::footnote_of;
use crate::theme::tokens::Palette;
use crate::view::galaxy::WriteLine;
use crate::view::headphones::hero_tone;
use crate::view::sony_touch::{
    Body, CYCLE_GROUP, CYCLE_ROW, Chip, CycleChips, READING_WIDTHS, SideRow, TOUCH_GROUP,
    TouchChips, page, side_title,
};
use crate::view::time::Now;
use crate::widgets::chips::{ChipSpec, chips_left};
use crate::widgets::group::{group, group_title, not_a_row};
use crate::widgets::row::{RowLoading, RowSpec, row, row_loading};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};

/// `.f-pick` padding: sides, bottom (design/mock/index.html:554).
const PICK_PAD: (f32, f32) = (16.0, 14.0);
/// The dash of a row with no value (`fdash`).
const DASH: &str = "\u{2014}";

fn spec<'a>(title: &'a str, sub: Option<&'a str>, value: Option<&'a str>) -> RowSpec<'a> {
    RowSpec {
        icon: None,
        title,
        sub,
        value,
        chevron: false,
        danger: false,
    }
}

/// Draws the page into the page's column (see [`super`]).
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (at, tz) = core.now();
    let now = Now { at, tz };
    let model = page(device, &core.writes, &now)?;
    let tone = hero_tone(core.devices(), device);
    let mut write = None;
    if let Some(body) = &model.touch {
        let ui = &mut *columns::next(ui);
        group_title(ui, TOUCH_GROUP, pal);
        group(ui, pal, |ui| {
            write = touch_rows(ui, svgs, body, tone, pal);
        });
        if let Some(note) = model.touch_note {
            footnote_of(ui, note, pal);
        }
    }
    if let Some(body) = &model.cycle {
        let ui = &mut *columns::next(ui);
        group_title(ui, CYCLE_GROUP, pal);
        group(ui, pal, |ui| {
            if let Some(w) = cycle_rows(ui, svgs, body, tone, pal) {
                write = Some(w);
            }
        });
        if let Some(note) = model.cycle_note {
            footnote_of(ui, note, pal);
        }
    }
    write.map(|w| Intent::Write(device.id, w))
}

/// The rows of a group without chips: each a skeleton or a dash with the line.
fn no_value_rows<C>(
    ui: &mut Ui,
    svgs: &mut Svgs,
    body: &Body<C>,
    rows: &[(&str, f32)],
    pal: &Palette,
) {
    for (title, width) in rows {
        match body {
            Body::Reading => {
                row_loading(
                    ui,
                    svgs,
                    &spec(title, None, None),
                    RowLoading::Value(*width),
                    pal,
                );
            }
            Body::Dash(line) => {
                row(ui, svgs, &spec(title, Some(line), Some(DASH)), pal);
            }
            Body::Chips(_) => {}
        }
    }
}

/// "Touch sensor": a row and a chip picker per earbud, with the lines under each.
fn touch_rows(
    ui: &mut Ui,
    svgs: &mut Svgs,
    body: &Body<TouchChips>,
    tone: Color32,
    pal: &Palette,
) -> Option<Setting> {
    let (left, right, _) = READING_WIDTHS;
    let Body::Chips(chips) = body else {
        no_value_rows(
            ui,
            svgs,
            body,
            &[
                (side_title(crate::view::galaxy::Side::Left), left),
                (side_title(crate::view::galaxy::Side::Right), right),
            ],
            pal,
        );
        return None;
    };
    let mut write = None;
    for side in &chips.sides {
        if let Some(w) = side_rows(ui, svgs, chips, side, tone, pal) {
            write = Some(w);
        }
    }
    // A refusal offers no "Try again", so nothing comes back.
    write_line::<Setting>(ui, &chips.refused, None, pal);
    write
}

fn side_rows(
    ui: &mut Ui,
    svgs: &mut Svgs,
    chips: &TouchChips,
    side: &SideRow,
    tone: Color32,
    pal: &Palette,
) -> Option<Setting> {
    row(ui, svgs, &spec(side.title, None, None), pal);
    let clicked = pick(ui, &side.chips, &side.names, side.enabled, tone, pal);
    let mut write = clicked.and_then(|i| chips.write(side.side, i));
    for note in [&side.lock, &side.unrecognised].into_iter().flatten() {
        note_line(ui, note, pal);
    }
    if let Some(retry) = write_line(ui, &side.line, side.retry.as_ref(), pal) {
        write = Some(retry);
    }
    write
}

/// "Noise control cycle": the row "Modes in the cycle" and its chip picker.
fn cycle_rows(
    ui: &mut Ui,
    svgs: &mut Svgs,
    body: &Body<CycleChips>,
    tone: Color32,
    pal: &Palette,
) -> Option<Setting> {
    let (_, _, width) = READING_WIDTHS;
    let Body::Chips(chips) = body else {
        no_value_rows(ui, svgs, body, &[(CYCLE_ROW, width)], pal);
        return None;
    };
    row(ui, svgs, &spec(CYCLE_ROW, None, None), pal);
    let names: Vec<String> = chips
        .chips
        .iter()
        .map(|c| format!("{CYCLE_ROW}: {}", c.label))
        .collect();
    let clicked = pick(ui, &chips.chips, &names, chips.enabled, tone, pal);
    let mut write = clicked.and_then(|i| chips.write(i));
    if let Some(note) = &chips.unrecognised {
        note_line(ui, note, pal);
    }
    if let Some(retry) = write_line(ui, &chips.line, chips.retry.as_ref(), pal) {
        write = Some(retry);
    }
    write
}

/// The chip picker under a row (`.f-pick`, design/mock/index.html:554-555): the chips from the
/// left, each named for the screen reader. Returns the chip clicked. Shared with the OPPO page.
pub(crate) fn pick<V>(
    ui: &mut Ui,
    items: &[Chip<V>],
    names: &[String],
    enabled: bool,
    tone: Color32,
    pal: &Palette,
) -> Option<usize> {
    let specs: Vec<ChipSpec<'_>> = items
        .iter()
        .map(|c| ChipSpec {
            label: c.label,
            on: c.on,
            pending: c.pending,
            enabled,
            dot: None,
        })
        .collect();
    pick_specs(ui, &specs, names, tone, pal)
}

/// [`pick`] of chips that are ready to draw. Shared with the page kit.
pub(crate) fn pick_specs(
    ui: &mut Ui,
    specs: &[ChipSpec<'_>],
    names: &[String],
    tone: Color32,
    pal: &Palette,
) -> Option<usize> {
    let (side, bottom) = PICK_PAD;
    let width = ui.available_width();
    let top_left = ui.cursor().min + vec2(side, 0.0);
    let mut inner = ui.new_child(
        UiBuilder::new()
            .max_rect(egui::Rect::from_min_size(
                top_left,
                vec2((width - 2.0 * side).max(0.0), f32::INFINITY),
            ))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let clicked = chips_left(&mut inner, specs, tone, pal);
    // `chips_left` ids its chips from the id the next widget of this `ui` would take (after its
    // own allocation), so that id still names them here.
    let base = inner.auto_id_with("chips");
    for (i, name) in names.iter().enumerate() {
        inner.ctx().accesskit_node_builder(base.with(i), |node| {
            node.set_label(name.clone());
        });
    }
    let used = inner.min_rect().height();
    ui.allocate_exact_size(vec2(width, used + bottom), egui::Sense::hover());
    not_a_row(ui);
    clicked
}

/// A plain status line inside the card (`.status-line`).
pub(crate) fn note_line(ui: &mut Ui, text: &str, pal: &Palette) {
    let line = StatusLine {
        text,
        error: false,
        spinning: false,
        retry: Retry::None,
    };
    status_line_in_card(ui, &line, pal);
    not_a_row(ui);
}

/// The line about a write inside the card (`fmsg`): waiting, not confirmed with "Try again", or
/// refused. Returns what "Try again" sends when it was clicked.
pub(crate) fn write_line<S: Clone>(
    ui: &mut Ui,
    line: &WriteLine,
    retry: Option<&S>,
    pal: &Palette,
) -> Option<S> {
    let (text, error, spinning, button) = match line {
        WriteLine::None => return None,
        WriteLine::Waiting(text) => (text, false, true, Retry::None),
        WriteLine::NotConfirmed { text } => (
            text,
            true,
            false,
            if retry.is_some() {
                Retry::On
            } else {
                Retry::Off
            },
        ),
        WriteLine::Refused(text) => (text, true, false, Retry::None),
        WriteLine::NotOffered(text) => (text, false, false, Retry::None),
    };
    let status = StatusLine {
        text,
        error,
        spinning,
        retry: button,
    };
    let clicked = status_line_in_card(ui, &status, pal);
    not_a_row(ui);
    clicked.then(|| retry.cloned()).flatten()
}
