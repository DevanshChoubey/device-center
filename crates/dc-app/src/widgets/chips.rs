//! Toggle chips for the Galaxy pages (mock `.chips`, `.chip`, design/mock/index.html:375-380,
//! commit ad7aa27).
//!
//! A chip is on only when the device confirmed it. A chip whose write waits draws a dashed
//! outline and keeps full opacity; every other chip of a control that cannot change is dimmed.

use egui::{
    Color32, CursorIcon, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo,
    WidgetType, pos2, vec2,
};

use super::modes::outline_points;
use super::{count, faded, galley, radius};
use crate::theme::color::{Mix, mix};
use crate::theme::effect::{CHIP_ON_FILL_PERCENT, DISABLED_OPACITY};
use crate::theme::size::{
    CHIP_CHECK_GAP, CHIP_HEIGHT, CHIP_OUTLINE_OFFSET, CHIP_PAD_X, CHIPS_GAP, MODE_OUTLINE,
    MODE_OUTLINE_DASH, MODE_OUTLINE_DASH_GAP,
};
use crate::theme::text::{CHIP, CHIP_CHECK};
use crate::theme::tokens::Palette;

/// The mark before the label of a chip that is on (`.chip[aria-pressed="true"]::before`).
const CHECK: &str = "\u{2713}";
/// `.in-prof i`: the dot, and the space after it (`.in-prof { gap: 7px; }`).
const DOT: f32 = 11.0;
const DOT_GAP: f32 = 7.0;

/// One chip.
#[derive(Clone, Copy, Debug)]
pub struct ChipSpec<'a> {
    /// The label.
    pub label: &'a str,
    /// Whether the device confirmed it on (`aria-pressed`).
    pub on: bool,
    /// Whether a write for it waits for the device (`.chip.pending`).
    pub pending: bool,
    /// Whether it can be clicked (`:disabled` when not).
    pub enabled: bool,
    /// The colour it stands for, as a dot before the label (`.in-prof i`).
    pub dot: Option<Color32>,
}

/// `outline: 2px dashed var(--tone); outline-offset: 2px` round a control of its own shape: a write of it
/// waits for the device.
pub(crate) fn outline(painter: &egui::Painter, rect: Rect, corner: f32, tone: Color32) {
    let out = CHIP_OUTLINE_OFFSET + 1.0 + MODE_OUTLINE / 2.0;
    painter.extend(Shape::dashed_line(
        &outline_points(rect.expand(out), corner + out),
        Stroke::new(MODE_OUTLINE, tone),
        MODE_OUTLINE_DASH,
        MODE_OUTLINE_DASH_GAP,
    ));
}

/// Draws one chip at `top_left` and returns its response. `tone` is the device's colour.
fn paint_chip(
    ui: &Ui,
    id: egui::Id,
    at: Pos2,
    spec: &ChipSpec<'_>,
    tone: Color32,
    pal: &Palette,
) -> Response {
    let opacity = if spec.enabled || spec.pending {
        1.0
    } else {
        DISABLED_OPACITY
    };
    let ink = if spec.on { pal.text } else { pal.text_2a };
    let text = galley(ui, spec.label, CHIP, faded(ink, opacity), f32::INFINITY);
    let check = spec
        .on
        .then(|| galley(ui, CHECK, CHIP_CHECK, faded(ink, opacity), f32::INFINITY));
    let check_width = check.as_ref().map_or(0.0, |c| c.size().x + CHIP_CHECK_GAP);
    let dot_width = spec.dot.map_or(0.0, |_| DOT + DOT_GAP);
    let size = vec2(
        text.size().x + check_width + dot_width + 2.0 * CHIP_PAD_X + 2.0,
        CHIP_HEIGHT,
    );
    let rect = Rect::from_min_size(at, size);
    let sense = if spec.enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    super::focus::register(&response, CHIP_HEIGHT / 2.0);
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::Checkbox, spec.enabled, spec.on, spec.label)
    });
    let painter = ui.painter();
    let round = radius(CHIP_HEIGHT);
    let (fill, border) = if spec.on {
        (mix(tone, CHIP_ON_FILL_PERCENT, Mix::Transparent), tone)
    } else {
        (Color32::TRANSPARENT, pal.line)
    };
    painter.rect(
        rect,
        round,
        faded(fill, opacity),
        Stroke::new(1.0, faded(border, opacity)),
        StrokeKind::Inside,
    );
    if spec.pending {
        // `outline: 2px dashed var(--tone); outline-offset: 1px`: the band lies outside the
        // border, so its centre line is 2 px out.
        let band = rect.expand(CHIP_OUTLINE_OFFSET + MODE_OUTLINE / 2.0);
        painter.extend(Shape::dashed_line(
            &outline_points(band, band.height() / 2.0),
            Stroke::new(MODE_OUTLINE, tone),
            MODE_OUTLINE_DASH,
            MODE_OUTLINE_DASH_GAP,
        ));
    }
    let mut x = rect.left() + 1.0 + CHIP_PAD_X;
    let middle = rect.center().y;
    if let Some(check) = check {
        let width = check.size().x;
        painter.galley(pos2(x, middle - check.size().y / 2.0), check, ink);
        x += width + CHIP_CHECK_GAP;
    }
    if let Some(dot) = spec.dot {
        let at = pos2(x + DOT / 2.0, middle);
        let ring = Stroke::new(1.0, faded(pal.text_3a, opacity));
        painter.circle(at, DOT / 2.0 - 0.5, faded(dot, opacity), ring);
        x += DOT + DOT_GAP;
    }
    painter.galley(pos2(x, middle - text.size().y / 2.0), text, ink);
    if spec.enabled {
        response.clone().on_hover_cursor(CursorIcon::PointingHand);
    }
    response
}

/// Draws a chip that fills `rect`, with its label in the middle (`.chip` with `flex: 1; justify-content: center`). `opacity` is that of one
/// that can be clicked, and `says` is what a screen reader hears.
pub(crate) fn chip_in(
    ui: &Ui,
    rect: Rect,
    (spec, says): (&ChipSpec<'_>, &str),
    opacity: f32,
    tone: Color32,
    pal: &Palette,
) -> Response {
    let opacity = if spec.enabled {
        opacity
    } else {
        opacity * DISABLED_OPACITY
    };
    let id = ui.id().with(("dc-chip-in", says));
    let sense = if spec.enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    super::focus::register(&response, rect.height() / 2.0);
    response
        .widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, spec.enabled, spec.on, says));
    let (fill, border, ink) = if spec.on {
        let fill = mix(tone, CHIP_ON_FILL_PERCENT, Mix::Transparent);
        (fill, tone, pal.text)
    } else {
        (Color32::TRANSPARENT, pal.line, pal.text_2a)
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        radius(CHIP_HEIGHT),
        faded(fill, opacity),
        Stroke::new(1.0, faded(border, opacity)),
        StrokeKind::Inside,
    );
    let ink = faded(ink, opacity);
    let text = galley(ui, spec.label, CHIP, ink, f32::INFINITY);
    let check = spec
        .on
        .then(|| galley(ui, CHECK, CHIP_CHECK, ink, f32::INFINITY));
    let before = check.as_ref().map_or(0.0, |c| c.size().x + CHIP_CHECK_GAP);
    let middle = rect.center();
    let x = middle.x - f32::midpoint(before, text.size().x);
    if let Some(check) = check {
        painter.galley(pos2(x, middle.y - check.size().y / 2.0), check, ink);
    }
    painter.galley(pos2(x + before, middle.y - text.size().y / 2.0), text, ink);
    if spec.enabled {
        response.clone().on_hover_cursor(CursorIcon::PointingHand);
    }
    response
}

/// Draws one chip where the next thing of `ui` goes.
pub(crate) fn chip_here(
    ui: &mut Ui,
    spec: &ChipSpec<'_>,
    tone: Color32,
    pal: &Palette,
) -> Response {
    let text = galley(ui, spec.label, CHIP, pal.text, f32::INFINITY)
        .size()
        .x;
    let check = galley(ui, CHECK, CHIP_CHECK, pal.text, f32::INFINITY)
        .size()
        .x;
    let check = if spec.on { check + CHIP_CHECK_GAP } else { 0.0 };
    let dot = spec.dot.map_or(0.0, |_| DOT + DOT_GAP);
    let size = vec2(text + check + dot + 2.0 * CHIP_PAD_X + 2.0, CHIP_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let id = ui.id().with(("dc-chip", spec.label));
    paint_chip(ui, id, rect.min, spec, tone, pal)
}

/// Draws the chips in lines that end at the right (`.chips`: `flex-wrap: wrap; justify-content:
/// flex-end; gap: 6px`) and returns the index of the one clicked this frame. A chip that is not
/// `enabled` reports nothing.
pub fn chips(ui: &mut Ui, items: &[ChipSpec<'_>], tone: Color32, pal: &Palette) -> Option<usize> {
    chips_in_lines(ui, items, tone, pal, false)
}

/// As [`chips`], in lines that start at the left (`.f-pick .chips { justify-content:
/// flex-start }`, design/mock/index.html:555).
pub fn chips_left(
    ui: &mut Ui,
    items: &[ChipSpec<'_>],
    tone: Color32,
    pal: &Palette,
) -> Option<usize> {
    chips_in_lines(ui, items, tone, pal, true)
}

fn chips_in_lines(
    ui: &mut Ui,
    items: &[ChipSpec<'_>],
    tone: Color32,
    pal: &Palette,
    from_left: bool,
) -> Option<usize> {
    let widths: Vec<f32> = items
        .iter()
        .map(|c| {
            let text = galley(ui, c.label, CHIP, pal.text, f32::INFINITY).size().x;
            let check = if c.on {
                galley(ui, CHECK, CHIP_CHECK, pal.text, f32::INFINITY)
                    .size()
                    .x
                    + CHIP_CHECK_GAP
            } else {
                0.0
            };
            let dot = c.dot.map_or(0.0, |_| DOT + DOT_GAP);
            text + check + dot + 2.0 * CHIP_PAD_X + 2.0
        })
        .collect();
    let room = ui.available_width();
    // Greedy lines, each as wide as the room allows.
    let mut rows: Vec<std::ops::Range<usize>> = Vec::new();
    let (mut start, mut used) = (0, 0.0);
    for (i, w) in widths.iter().enumerate() {
        let add = if i > start { CHIPS_GAP + w } else { *w };
        if i > start && used + add > room {
            rows.push(start..i);
            start = i;
            used = *w;
        } else {
            used += add;
        }
    }
    rows.push(start..widths.len());
    let height = CHIP_HEIGHT * count(rows.len()) + CHIPS_GAP * count(rows.len().saturating_sub(1));
    let line_width = |range: &std::ops::Range<usize>| {
        widths
            .get(range.clone())
            .map_or(0.0, |w| w.iter().sum::<f32>())
            + CHIPS_GAP * count(range.len().saturating_sub(1))
    };
    // Chips at the right of a row take no more than they need: the text beside them has the rest.
    let widest = if from_left {
        room
    } else {
        rows.iter().map(line_width).fold(0.0, f32::max).min(room)
    };
    let (outer, _) = ui.allocate_exact_size(vec2(widest, height), Sense::hover());
    let base = ui.auto_id_with("chips");
    let mut clicked = None;
    for (line, range) in rows.iter().enumerate() {
        let mut x = if from_left {
            outer.left()
        } else {
            outer.right() - line_width(range)
        };
        let y = outer.top() + (CHIP_HEIGHT + CHIPS_GAP) * count(line);
        for i in range.clone() {
            let (Some(spec), Some(width)) = (items.get(i), widths.get(i)) else {
                continue;
            };
            let response = paint_chip(ui, base.with(i), pos2(x, y), spec, tone, pal);
            x += width + CHIPS_GAP;
            if spec.enabled && response.clicked() {
                clicked = Some(i);
            }
        }
    }
    clicked
}
