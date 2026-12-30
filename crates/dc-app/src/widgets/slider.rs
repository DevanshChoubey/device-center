//! The slider (mock `input[type=range]`, design/mock/index.html:193-196; the vertical form is
//! the EQ band, :312).

use egui::{Color32, Key, Pos2, Rect, Response, Sense, Ui, UiBuilder, WidgetInfo, pos2, vec2};

use super::group::not_a_row;
use super::{black_shadow, faded, radius};
use crate::theme::effect::{RANGE_DISABLED_OPACITY, RANGE_THUMB_SHADOW};
use crate::theme::size::{
    EQ_BAND_SLIDER_HEIGHT, RANGE_MARGIN, RANGE_THUMB, RANGE_TRACK_HEIGHT, RANGE_TRACK_RADIUS,
    SLIDER_LABEL_WIDTH, SLIDER_ROW_GAP, SLIDER_ROW_PAD_BOTTOM, SLIDER_ROW_PAD_TOP,
    SLIDER_ROW_PAD_X, SLIDER_VALUE_WIDTH,
};
use crate::theme::tokens::Palette;

/// The `.slider-row` under a row's title, which holds the slider `add` draws and nothing else. The
/// row is as high as the input with its margin, so the thumb overflows that; the row below it has
/// no separator (`.row + .row`, design/mock/index.html).
pub(crate) fn slider_under_row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let content = RANGE_TRACK_HEIGHT + 2.0 * RANGE_MARGIN;
    let height = SLIDER_ROW_PAD_TOP + content + SLIDER_ROW_PAD_BOTTOM;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let middle = rect.top() + SLIDER_ROW_PAD_TOP + content / 2.0;
    let side = SLIDER_ROW_PAD_X + RANGE_MARGIN;
    let slider = Rect::from_min_max(
        pos2(rect.left() + side, middle - RANGE_THUMB / 2.0),
        pos2(rect.right() - side, middle + RANGE_THUMB / 2.0),
    );
    let drawn = add(&mut ui.new_child(UiBuilder::new().max_rect(slider)));
    not_a_row(ui);
    drawn
}

/// The widths a `.slider-row` gives its label, track and value (design/mock/index.html:273-275).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderRowColumns {
    /// The label's width.
    pub label: f32,
    /// The track's width, without the range input's own margin.
    pub track: f32,
    /// The value's width.
    pub value: f32,
}

/// The columns of a slider row `inner` wide (its width inside the padding), as the browser's flex
/// layout sets them. The label is 100 wide, the range input is 100 % wide (plus its margin) and
/// the value is 28 wide, with a gap between, so the three do not fit: each shrinks in proportion
/// to its width, except that the value never goes below `value_min`, its text.
/// derived-doc: design/mock/index.html:273-275, commit 2428585. Observed in the Chrome capture,
/// 2026-11-30, for a 666 wide row: label 79.8, track 531.8, value 22.4.
#[must_use]
pub fn slider_row_columns(inner: f32, value_min: f32) -> SliderRowColumns {
    let fixed = 2.0 * SLIDER_ROW_GAP + 2.0 * RANGE_MARGIN;
    let label = SLIDER_LABEL_WIDTH;
    let value = SLIDER_VALUE_WIDTH;
    // Shrink all three by their share of the overflow (`flex-shrink: 1`, scaled by the width).
    let over = label + inner + value + fixed - inner;
    let total = label + inner + value;
    let shrunk = value - over * value / total;
    if shrunk >= value_min {
        return SliderRowColumns {
            label: label - over * label / total,
            track: inner - over * inner / total,
            value: shrunk,
        };
    }
    // The value stops at its text (`min-width: auto`); the others share what is left.
    let over = label + inner + value_min + fixed - inner;
    let total = label + inner;
    SliderRowColumns {
        label: label - over * label / total,
        track: inner - over * inner / total,
        value: value_min,
    }
}

/// What a slider reports in one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeOutcome<T = i8> {
    /// Nothing happened.
    Idle,
    /// The thumb is being dragged and is at this value. Not a write: nothing is sent yet.
    Dragging(T),
    /// The pointer was released (or a key pressed) at this value: the one moment to send.
    Released(T),
}

/// The value at distance `along` (0 to `length`) of a track whose thumb centre travels inset by
/// half the thumb at both ends, as the browser's range input does.
fn value_at(along: f32, length: f32, min: i16, max: i16) -> i16 {
    let travel = (length - RANGE_THUMB).max(f32::EPSILON);
    let fraction = ((along - RANGE_THUMB / 2.0) / travel).clamp(0.0, 1.0);
    let span = f32::from(max) - f32::from(min);
    let value = (f32::from(min) + (fraction * span).round()).clamp(f32::from(min), f32::from(max));
    #[expect(
        clippy::cast_possible_truncation,
        reason = "clamped to the i16 range above"
    )]
    {
        value as i16
    }
}

/// The inverse of [`value_at`]: where the thumb centre is, from the track's start.
fn along_of(value: i16, length: f32, min: i16, max: i16) -> f32 {
    let span = f32::from(max) - f32::from(min);
    let fraction = if span > 0.0 {
        (f32::from(value) - f32::from(min)) / span
    } else {
        0.0
    };
    RANGE_THUMB / 2.0 + fraction.clamp(0.0, 1.0) * (length - RANGE_THUMB).max(0.0)
}

/// Draws the slider with its thumb at `value` (what the device confirmed) between `min` and `max`.
/// The thumb follows the pointer only while it is dragged and goes back to `value` after: the
/// caller sends the [`RangeOutcome::Released`] value and shows what the device confirms. The
/// horizontal slider is as wide as the space left; the vertical one has its minimum at the
/// bottom (`writing-mode: vertical-lr; direction: rtl`) and is as tall as the space left, at most
/// the EQ band's 150 (`height: 150px`, which the flex column may shrink). A slider that is not
/// `enabled` is dimmed and reports nothing.
pub fn range(
    ui: &mut Ui,
    value: i8,
    min: i8,
    max: i8,
    vertical: bool,
    enabled: bool,
    pal: &Palette,
) -> RangeOutcome {
    range_of_length(
        ui,
        value,
        min,
        max,
        vertical,
        enabled,
        EQ_BAND_SLIDER_HEIGHT,
        pal,
    )
}

/// [`range`] with the length of a vertical track given (the EQ bands' slot is a little shorter
/// than the default). A horizontal range ignores `length` and fills the width left.
#[expect(
    clippy::too_many_arguments,
    reason = "range's arguments plus the length"
)]
pub fn range_of_length(
    ui: &mut Ui,
    value: i8,
    min: i8,
    max: i8,
    vertical: bool,
    enabled: bool,
    length: f32,
    pal: &Palette,
) -> RangeOutcome {
    drawn(ui, (value, min, max), vertical, enabled, length, None, pal)
}

/// A horizontal [`range`] whose accessible value is `words`, as its row shows them ("+5 dB"), not
/// the number of its step.
pub fn range_in_words(
    ui: &mut Ui,
    (value, min, max): (i8, i8, i8),
    words: &str,
    enabled: bool,
    pal: &Palette,
) -> RangeOutcome {
    drawn(ui, (value, min, max), false, enabled, 0.0, Some(words), pal)
}

/// The same for things that have different values: it has no thumb until it is moved.
pub(crate) fn range_of_several(
    ui: &mut Ui,
    (min, max): (i8, i8),
    words: &str,
    enabled: bool,
    pal: &Palette,
) -> RangeOutcome {
    let hidden = Shown::OnlyWhileMoved;
    drawn_as(
        ui,
        (min, min, max),
        (false, 0.0),
        enabled,
        Some(words),
        hidden,
        pal,
    )
}

/// When the thumb of a range is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shown {
    Always,
    OnlyWhileMoved,
}

fn drawn(
    ui: &mut Ui,
    (value, min, max): (i8, i8, i8),
    vertical: bool,
    enabled: bool,
    length: f32,
    words: Option<&str>,
    pal: &Palette,
) -> RangeOutcome {
    let places = (value, min, max);
    drawn_as(
        ui,
        places,
        (vertical, length),
        enabled,
        words,
        Shown::Always,
        pal,
    )
}

/// Magnetic keys can have more than 127 places. Other sliders keep their signed byte API.
pub(crate) fn depth_range(
    ui: &mut Ui,
    places: (i16, i16, i16),
    words: &str,
    mixed: bool,
    enabled: bool,
    pal: &Palette,
) -> RangeOutcome<i16> {
    let (value, min, max) = places;
    let (at, thumb) = if mixed {
        (min, Shown::OnlyWhileMoved)
    } else {
        (value, Shown::Always)
    };
    drawn_wide(
        ui,
        (at, min, max),
        (false, 0.0),
        enabled,
        Some(words),
        thumb,
        pal,
    )
}

fn drawn_as(
    ui: &mut Ui,
    (value, min, max): (i8, i8, i8),
    layout: (bool, f32),
    enabled: bool,
    words: Option<&str>,
    thumb: Shown,
    pal: &Palette,
) -> RangeOutcome {
    let places = (value.into(), min.into(), max.into());
    // A release or drag always lies between the supplied i8 endpoints.
    let narrow = |v| i8::try_from(v).unwrap_or(value);
    match drawn_wide(ui, places, layout, enabled, words, thumb, pal) {
        RangeOutcome::Idle => RangeOutcome::Idle,
        RangeOutcome::Dragging(v) => RangeOutcome::Dragging(narrow(v)),
        RangeOutcome::Released(v) => RangeOutcome::Released(narrow(v)),
    }
}

fn drawn_wide(
    ui: &mut Ui,
    (value, min, max): (i16, i16, i16),
    (vertical, length): (bool, f32),
    enabled: bool,
    words: Option<&str>,
    thumb: Shown,
    pal: &Palette,
) -> RangeOutcome<i16> {
    let size = if vertical {
        vec2(RANGE_THUMB, length)
    } else {
        vec2(ui.available_width(), RANGE_THUMB)
    };
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::slider(enabled, f64::from(value), ""));
    if let Some(words) = words {
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_value(words));
    }
    let length = if vertical {
        rect.height()
    } else {
        rect.width()
    };
    let at = |p: Pos2| {
        if vertical {
            value_at(rect.bottom() - p.y, length, min, max)
        } else {
            value_at(p.x - rect.left(), length, min, max)
        }
    };
    let held = ui.id().with(response.id).with("dc-range");
    let mut outcome = RangeOutcome::Idle;
    let mut shown = value;
    if enabled {
        outcome = outcome_of(ui, &response, held, &at, (value, min, max));
        if let RangeOutcome::Dragging(v) = outcome {
            shown = v;
        }
    }
    let moved = matches!(outcome, RangeOutcome::Dragging(_));
    if thumb == Shown::Always || moved {
        paint(ui, rect, (shown, min, max), vertical, enabled, pal);
    } else {
        paint_track(ui, track_of(rect, vertical), enabled, pal);
    }
    outcome
}

/// The frame's outcome, remembering the last dragged value so the release reports it even when
/// the pointer has left the window.
fn outcome_of(
    ui: &Ui,
    response: &Response,
    held: egui::Id,
    at: &impl Fn(Pos2) -> i16,
    (value, min, max): (i16, i16, i16),
) -> RangeOutcome<i16> {
    let pointer = response.interact_pointer_pos().map(at);
    if response.dragged()
        && let Some(v) = pointer
    {
        ui.data_mut(|d| d.insert_temp(held, v));
        return RangeOutcome::Dragging(v);
    }
    if response.drag_stopped() {
        let last: Option<i16> = ui.data_mut(|d| d.remove_temp(held));
        if let Some(v) = last.or(pointer) {
            return RangeOutcome::Released(v);
        }
    }
    if response.clicked()
        && let Some(v) = pointer
    {
        return RangeOutcome::Released(v);
    }
    if response.has_focus() {
        // Keep the arrow keys while focused: without a filter egui moves focus on them.
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..egui::EventFilter::default()
                },
            );
        });
        let step = ui.input(|i| {
            let up = i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::ArrowRight);
            let down = i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::ArrowLeft);
            i16::from(up) - i16::from(down)
        });
        if step != 0 {
            return RangeOutcome::Released(value.saturating_add(step).clamp(min, max));
        }
    }
    RangeOutcome::Idle
}

fn paint(
    ui: &Ui,
    rect: Rect,
    (shown, min, max): (i16, i16, i16),
    vertical: bool,
    enabled: bool,
    pal: &Palette,
) {
    let opacity = if enabled { 1.0 } else { RANGE_DISABLED_OPACITY };
    let painter = ui.painter();
    let thumb_center = if vertical {
        let y = rect.bottom() - along_of(shown, rect.height(), min, max);
        pos2(rect.center().x, y)
    } else {
        let x = rect.left() + along_of(shown, rect.width(), min, max);
        pos2(x, rect.center().y)
    };
    let thumb = Rect::from_center_size(thumb_center, vec2(RANGE_THUMB, RANGE_THUMB));
    let round = radius(RANGE_THUMB / 2.0);
    paint_track(ui, track_of(rect, vertical), enabled, pal);
    painter.add(black_shadow(RANGE_THUMB_SHADOW, opacity).as_shape(thumb, round));
    if !enabled {
        // `input:disabled { opacity: .4 }` fades the whole input (design/mock/index.html:196):
        // the opaque thumb still hides its own shadow and the track under it, so it reads as a
        // crisp pale disc. A disc of the group's colour under the faded thumb does the same here:
        // the slider sits on `.group`, `--surface` over the window (design/mock/index.html:161).
        painter.rect_filled(thumb, round, group_base(pal));
    }
    painter.rect_filled(thumb, round, faded(Color32::WHITE, opacity));
}

fn track_of(rect: Rect, vertical: bool) -> Rect {
    let size = if vertical {
        vec2(RANGE_TRACK_HEIGHT, rect.height())
    } else {
        vec2(rect.width(), RANGE_TRACK_HEIGHT)
    };
    Rect::from_center_size(rect.center(), size)
}

fn paint_track(ui: &Ui, track: Rect, enabled: bool, pal: &Palette) {
    let fill = if enabled {
        pal.fill_2
    } else {
        faded(pal.fill_2, RANGE_DISABLED_OPACITY)
    };
    ui.painter()
        .rect_filled(track, radius(RANGE_TRACK_RADIUS), fill);
}

/// The colour of a group's surface: `--surface` over the window, opaque.
fn group_base(pal: &Palette) -> Color32 {
    let [r, g, b, _] = pal.window.blend(pal.surface).to_srgba_unmultiplied();
    Color32::from_rgb(r, g, b)
}
