//! The listening-mode control (mock `modesBlock`, design/mock/index.html:604-621, CSS :254-275).
//!
//! A pill of segments, one per mode; under it a status line, and for Ambient Sound the level
//! slider and the Focus on voice switch. The control draws what the [`ModeBlock`] says: a segment
//! is on only when the device confirmed it, and a change that is waiting shows a dashed outline
//! and a spinner. While any write is waiting (a mode, the level or the voice switch) nothing here
//! sends, so no second write goes out (rule A5).
//!
//! The non-compact form is meant to be drawn directly in a [`group`](super::group::group), with
//! the voice row a child of the group's `Ui`.

use std::f32::consts::FRAC_PI_2;

use std::sync::Arc;

use dc_api::ListeningMode;
use egui::{
    Align, Color32, CursorIcon, Galley, Layout, Pos2, Rect, Response, Sense, Shape, Stroke, Ui,
    UiBuilder, WidgetInfo, WidgetType, pos2, text::LayoutJob, vec2,
};

use super::button::btn_small_inked;
use super::row::{RowSpec, row_with};
use super::slider::{RangeOutcome, range, slider_row_columns};
use super::switch::{SwitchState, switch};
use super::{faded, galley, paint_icon_in, radius, square};
use crate::paint::shadow::css_shadow_shapes;
use crate::paint::spinner::spinner;
use crate::paint::svg::{Icon, Svgs};
use crate::theme::color::{Mix, mix};
use crate::theme::effect::{MODE_DISABLED_OPACITY, MODE_ON_HIGHLIGHT_ALPHA, MODE_ON_SHADOW};
use crate::theme::size::{
    BTN_SMALL_HEIGHT, BTN_SMALL_PAD_X, MODE_GAP, MODE_HEIGHT, MODE_ICON, MODE_ICONS_MIN_GROUP,
    MODE_OUTLINE, MODE_OUTLINE_DASH, MODE_OUTLINE_DASH_GAP, MODE_OUTLINE_INSET, MODE_PAD_X,
    MODE_SPIN, MODE_STATUS_GAP, MODE_STATUS_MIN_HEIGHT, MODE_STATUS_PAD_BOTTOM, MODE_STATUS_PAD_X,
    MODES_GAP, MODES_MARGIN, MODES_PAD, RANGE_MARGIN, RANGE_THUMB, SLIDER_ROW_GAP,
    SLIDER_ROW_PAD_BOTTOM, SLIDER_ROW_PAD_TOP, SLIDER_ROW_PAD_X, TRAY_MODE_GAP, TRAY_MODE_HEIGHT,
    TRAY_MODE_ICON, TRAY_MODE_PAD_X, TRAY_MODES_GAP, TRAY_MODES_MARGIN_BOTTOM,
    TRAY_MODES_MARGIN_LEFT, TRAY_MODES_MARGIN_TOP, TRAY_MODES_PAD,
};
use crate::theme::text::{
    self, BTN_SMALL, MODE_LABEL, MODE_STATUS, ROW_VALUE, SLIDER_LABEL, TRAY_MODE_LABEL, TextSpec,
};
use crate::theme::tokens::Palette;
use crate::view::labels::{Face, ModeBlock, ModeButton, ModeStatus, mode_label};

/// What the control reports in one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModesOutcome {
    /// Nothing to send.
    None,
    /// A mode button was clicked.
    Pick(ListeningMode),
    /// "Try again" was clicked.
    TryAgain,
    /// The ambient level slider reported.
    Ambient(RangeOutcome),
    /// "Focus on voice" was clicked.
    Voice,
}

/// The ambient level's range (`<input type="range" min="1" max="20">`, design/mock/index.html:618).
const AMBIENT_MIN: i8 = 1;
/// See [`AMBIENT_MIN`].
const AMBIENT_MAX: i8 = 20;

/// The "Focus on voice" row's title and sub line (design/mock/index.html:618).
const VOICE_TITLE: &str = "Focus on voice";
/// See [`VOICE_TITLE`].
const VOICE_SUB: &str = "Lets voices through, keeps other noise down";
/// The slider row's label (design/mock/index.html:618).
const LEVEL_LABEL: &str = "Ambient level";

/// The mode's icon (design/mock/index.html `I.nc`, `I.wind`, `I.ambient`, `I.off`).
fn icon_of(mode: ListeningMode) -> Icon {
    match mode {
        ListeningMode::NoiseCancelling => Icon::Nc,
        ListeningMode::Ambient => Icon::Ambient,
        ListeningMode::Off => Icon::Off,
        ListeningMode::Wind => Icon::Wind,
    }
}

/// The tray's shorter labels (design/mock/index.html:609).
fn short_label(mode: ListeningMode) -> &'static str {
    match mode {
        ListeningMode::NoiseCancelling => "Cancel",
        ListeningMode::Ambient => "Ambient",
        ListeningMode::Wind => "Wind",
        ListeningMode::Off => mode_label(mode),
    }
}

/// The strip's label when it has four modes or more (mock `modesBlock`: `short`, design/mock/
/// index.html:859, UX review P0-7): the long names drop to "Wind" and "Ambient"; the full name
/// stays in the tooltip, the accessible name and the status line. Any other face has the short
/// label it was given.
fn strip_label(button: &ModeButton, many: bool) -> &str {
    if !many {
        return button.label;
    }
    match (button.face, button.mode) {
        (Face::Mode, ListeningMode::Wind) => "Wind",
        (Face::Mode, ListeningMode::Ambient) => "Ambient",
        (Face::Mode, ListeningMode::NoiseCancelling | ListeningMode::Off)
        | (Face::Kept | Face::Adaptive, _) => button.short.unwrap_or(button.label),
    }
}

/// Whether a write is waiting for the device, whichever part of the control it is for.
fn write_in_flight(block: &ModeBlock) -> bool {
    block.buttons.iter().any(|b| b.pending)
        || matches!(block.status, ModeStatus::Waiting { .. })
        || block.ambient.is_some_and(|a| a.pending.any())
}

/// The points of a rounded rectangle's outline, clockwise from the top of its left edge.
pub(super) fn outline_points(rect: Rect, r: f32) -> Vec<Pos2> {
    const STEPS: u8 = 10;
    let r = r.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let corners = [
        (pos2(rect.right() - r, rect.top() + r), -FRAC_PI_2),
        (pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (pos2(rect.left() + r, rect.bottom() - r), FRAC_PI_2),
        (pos2(rect.left() + r, rect.top() + r), 2.0 * FRAC_PI_2),
    ];
    let mut points = Vec::new();
    for (center, start) in corners {
        for i in 0..=STEPS {
            let a = start + FRAC_PI_2 * f32::from(i) / f32::from(STEPS);
            points.push(center + vec2(a.cos(), a.sin()) * r);
        }
    }
    if let Some(first) = points.first().copied() {
        points.push(first);
    }
    points
}

/// The sizes a form of the control is drawn with.
struct Form {
    height: f32,
    icon: f32,
    gap: f32,
    label: TextSpec,
    /// `.button` padding, left and right.
    pad_x: f32,
    /// Whether the mode icons are drawn (`.tray .modes.many .mode svg { display: none }`).
    icons: bool,
    /// Whether a pending segment shows the spinner (not in the tray: controller ruling
    /// 2026-11-30, docs/m2-mock-gaps.md G24).
    spinner: bool,
    /// The Galaxy form: a button that is not enabled but is pending keeps full opacity
    /// (`.modes .mode.pending:disabled`, design/mock/index.html:373).
    galaxy: bool,
}

/// Draws the control and reports what was clicked. `name` is the device's name (the status line
/// says "Waiting for `name` to confirm ..."); `tone` is the device's colour. `compact` is the
/// tray's form: the buttons only, shorter labels, smaller.
pub fn modes(
    ui: &mut Ui,
    block: &ModeBlock,
    name: &str,
    tone: Color32,
    compact: bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> ModesOutcome {
    modes_in(ui, block, name, (tone, compact, false), svgs, pal)
}

/// As [`modes`] for a Galaxy page: while a write waits every button is disabled by the
/// [`ModeBlock`], and the pending one keeps full opacity (design/mock/index.html:373, :677).
pub fn modes_galaxy(
    ui: &mut Ui,
    block: &ModeBlock,
    name: &str,
    tone: Color32,
    svgs: &mut Svgs,
    pal: &Palette,
) -> ModesOutcome {
    modes_in(ui, block, name, (tone, false, true), svgs, pal)
}

/// What [`modes_kit`] reports in one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripOutcome {
    /// Nothing to send.
    None,
    /// The segment at this place was clicked.
    Pick(usize),
    /// "Try again" was clicked.
    TryAgain,
}

/// As [`modes_galaxy`], for a strip whose segments are not all listening modes: a click names the
/// segment by its place. The ambient controls are not drawn.
pub fn modes_kit(
    ui: &mut Ui,
    block: &ModeBlock,
    name: &str,
    tone: Color32,
    svgs: &mut Svgs,
    pal: &Palette,
) -> StripOutcome {
    let busy = write_in_flight(block);
    let picked = segments(ui, block, (tone, false, true), busy, svgs, pal);
    if status(ui, block, name, pal) {
        return StripOutcome::TryAgain;
    }
    picked.map_or(StripOutcome::None, StripOutcome::Pick)
}

/// [`modes`] and [`modes_galaxy`]: `(tone, compact, galaxy)`.
fn modes_in(
    ui: &mut Ui,
    block: &ModeBlock,
    name: &str,
    (tone, compact, galaxy): (Color32, bool, bool),
    svgs: &mut Svgs,
    pal: &Palette,
) -> ModesOutcome {
    let busy = write_in_flight(block);
    let mut outcome = ModesOutcome::None;
    if let Some(button) = segments(ui, block, (tone, compact, galaxy), busy, svgs, pal)
        .and_then(|i| block.buttons.get(i))
    {
        outcome = ModesOutcome::Pick(button.mode);
    }
    if compact {
        return outcome;
    }
    if status(ui, block, name, pal) {
        outcome = ModesOutcome::TryAgain;
    }
    if let Some(ambient) = block.ambient {
        let usable = ambient.enabled && !busy;
        // A level that is not a number the slider can hold is not drawn as one: no value, and the
        // slider is disabled (rules A1 and A2).
        let level = i8::try_from(ambient.level).ok();
        let slider = level_row(ui, level, usable && level.is_some(), pal);
        if slider != RangeOutcome::Idle {
            outcome = ModesOutcome::Ambient(slider);
        }
        let spec = RowSpec {
            icon: None,
            title: VOICE_TITLE,
            sub: Some(VOICE_SUB),
            value: None,
            chevron: false,
            danger: false,
        };
        let mut clicked = false;
        row_with(ui, svgs, &spec, pal, |ui| {
            let state = if ambient.voice {
                SwitchState::On
            } else {
                SwitchState::Off
            };
            clicked =
                switch(ui, state, ambient.pending.voice(), ambient.enabled, pal).clicked() && !busy;
        });
        if clicked {
            outcome = ModesOutcome::Voice;
        }
    }
    outcome
}

/// The listening mode strip while its read is in flight (mock `skModes`, design/mock/index.html:
/// 662-666): the pill with one skeleton per mode, and, unless `compact`, a skeleton for the status
/// line. `count` is the number of modes the model has.
pub fn modes_loading(ui: &mut Ui, count: usize, compact: bool, pal: &Palette) {
    let (form, pad, gap) = pill_form(compact);
    let pill = allocate_pill(ui, form.height + 2.0 * (pad + 1.0), compact, pal);
    let inner = pill.shrink(pad + 1.0);
    let n = super::count(count.max(1));
    let each = (inner.width() - gap * (n - 1.0)) / n;
    let base = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    for index in 0..count.max(1) {
        let left = inner.left() + (each + gap) * super::count(index);
        let rect = Rect::from_min_size(pos2(left, inner.top()), vec2(each, form.height));
        // Only the strip as a whole is announced: "Listening mode: not read yet".
        let response = ui.interact(rect, base.with(("dc-mode-skeleton", index)), Sense::hover());
        if index == 0 {
            response.widget_info(|| {
                WidgetInfo::labeled(
                    WidgetType::Label,
                    true,
                    crate::view::skeleton::MODE_STRIP_NOT_READ_YET,
                )
            });
        }
        crate::paint::skeleton::paint_block(ui.painter(), rect, form.height, pal);
    }
    if compact {
        return;
    }
    let width = ui.available_width();
    let total = MODE_STATUS_MIN_HEIGHT + MODE_STATUS_PAD_BOTTOM;
    let (rect, _) = ui.allocate_exact_size(vec2(width, total), Sense::hover());
    let line = Rect::from_min_size(
        pos2(
            rect.left() + MODE_STATUS_PAD_X,
            rect.top() + (MODE_STATUS_MIN_HEIGHT - LOADING_STATUS.1) / 2.0,
        ),
        vec2(LOADING_STATUS.0, LOADING_STATUS.1),
    );
    let response = ui.interact(line, base.with("dc-mode-status-skeleton"), Sense::hover());
    crate::paint::skeleton::paint_labelled(
        ui,
        &response,
        line,
        LOADING_STATUS.2,
        crate::view::skeleton::NOT_READ_YET,
        pal,
    );
}

/// The status line skeleton: width, height, radius (`sk(170, 10, 5)`, mock :665).
const LOADING_STATUS: (f32, f32, f32) = (170.0, 10.0, 5.0);

/// The sizes of the pill for a form: the form, its padding and the gap between segments.
fn pill_form(compact: bool) -> (Form, f32, f32) {
    if compact {
        (
            Form {
                height: TRAY_MODE_HEIGHT,
                icon: TRAY_MODE_ICON,
                gap: TRAY_MODE_GAP,
                label: TRAY_MODE_LABEL,
                pad_x: TRAY_MODE_PAD_X,
                icons: true,
                spinner: false,
                galaxy: false,
            },
            TRAY_MODES_PAD,
            TRAY_MODES_GAP,
        )
    } else {
        (
            Form {
                height: MODE_HEIGHT,
                icon: MODE_ICON,
                gap: MODE_GAP,
                label: MODE_LABEL,
                pad_x: MODE_PAD_X,
                icons: true,
                spinner: true,
                galaxy: false,
            },
            MODES_PAD,
            MODES_GAP,
        )
    }
}

/// Allocates the pill with its margins (`.modes`; `.tray .modes` for the tray's form) and paints
/// it: `--fill` with a 1 px `--line` border, as round as it is high. Returns its rectangle.
fn allocate_pill(ui: &mut Ui, height: f32, compact: bool, pal: &Palette) -> Rect {
    let (top, bottom, left, right) = if compact {
        (
            TRAY_MODES_MARGIN_TOP,
            TRAY_MODES_MARGIN_BOTTOM,
            TRAY_MODES_MARGIN_LEFT,
            0.0,
        )
    } else {
        (MODES_MARGIN, MODES_MARGIN, MODES_MARGIN, MODES_MARGIN)
    };
    let width = ui.available_width();
    let (outer, _) = ui.allocate_exact_size(vec2(width, top + height + bottom), Sense::hover());
    let pill = Rect::from_min_max(
        pos2(outer.left() + left, outer.top() + top),
        pos2(outer.right() - right, outer.top() + top + height),
    );
    ui.painter().rect(
        pill,
        radius(height),
        pal.fill,
        Stroke::new(1.0, pal.line),
        egui::StrokeKind::Inside,
    );
    pill
}

/// The pill of segments. Returns the place of the one picked, if a click is allowed to send one.
fn segments(
    ui: &mut Ui,
    block: &ModeBlock,
    (tone, compact, galaxy): (Color32, bool, bool),
    busy: bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<usize> {
    let (mut form, pad, gap) = pill_form(compact);
    form.galaxy = galaxy;
    // `.tray .modes.many .mode svg { display: none }`: four modes or more drop the icons.
    form.icons = !(compact && block.buttons.len() > 3);
    // `@container grp (max-width: 640px) { .modes .mode svg { display: none } }`: under 640 pt of
    // group content the full strip drops its icons (P0-7), so a label never has to share a cell.
    if !compact && ui.available_width() <= MODE_ICONS_MIN_GROUP {
        form.icons = false;
    }
    // `.modes`: padding and a 1 px border around the segments.
    let pill = allocate_pill(ui, form.height + 2.0 * (pad + 1.0), compact, pal);
    let inner = pill.shrink(pad + 1.0);
    let n = super::count(block.buttons.len().max(1));
    let each = (inner.width() - gap * (n - 1.0)) / n;
    let mut picked = None;
    // One auto id per block, so two blocks in the same `Ui` never share segment ids.
    let base = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    for (index, button) in block.buttons.iter().enumerate() {
        let left = inner.left() + (each + gap) * super::count(index);
        let rect = Rect::from_min_size(pos2(left, inner.top()), vec2(each, form.height));
        let label = if compact && button.face == Face::Mode {
            short_label(button.mode)
        } else if compact {
            button.label
        } else {
            strip_label(button, block.buttons.len() > 3)
        };
        let response = ui.interact(rect, base.with(("dc-mode", index)), Sense::click());
        super::focus::register(&response, rect.height() / 2.0);
        response.widget_info(|| {
            WidgetInfo::selected(
                WidgetType::RadioButton,
                button.enabled,
                button.on,
                button.label,
            )
        });
        // The one that is on has nothing to send: full strength, and no hover, pointer or click.
        let clickable = button.enabled && !button.on;
        let hovered = response.hovered() && clickable;
        paint_segment(ui, svgs, rect, button, (label, &form), tone, hovered, pal);
        // The full name, as the mock's `title`, for the short label.
        let response = response.on_hover_text(button.label);
        if clickable {
            response.clone().on_hover_cursor(CursorIcon::PointingHand);
        }
        if response.clicked() && clickable && !busy {
            picked = Some(index);
        }
    }
    picked
}

/// One segment: the fill and shadow of the one that is on, the dashed outline of the one that
/// is pending, then the spinner, icon and label centred with a gap between them.
#[expect(clippy::too_many_arguments, reason = "one segment's paint inputs")]
fn paint_segment(
    ui: &Ui,
    svgs: &mut Svgs,
    rect: Rect,
    button: &ModeButton,
    (label, form): (&str, &Form),
    tone: Color32,
    hovered: bool,
    pal: &Palette,
) {
    let opacity = if button.enabled || (form.galaxy && button.pending) {
        1.0
    } else {
        MODE_DISABLED_OPACITY
    };
    let corner = radius(rect.height());
    let ink = if button.on {
        pal.on_tone
    } else if button.pending || hovered {
        pal.text
    } else {
        pal.text_2a
    };
    if button.on {
        ui.painter().extend(css_shadow_shapes(
            rect,
            corner,
            0.0,
            MODE_ON_SHADOW.y,
            MODE_ON_SHADOW.blur,
            faded(mix(tone, MODE_ON_SHADOW.percent, Mix::Transparent), opacity),
        ));
        ui.painter().rect_filled(rect, corner, faded(tone, opacity));
        // `inset 0 1px 0 rgba(255,255,255,.3)`: the lit top edge, inside the ends.
        let y = rect.top() + 0.5;
        let inset = rect.height() / 2.0;
        ui.painter().line_segment(
            [pos2(rect.left() + inset, y), pos2(rect.right() - inset, y)],
            Stroke::new(
                1.0,
                faded(
                    Color32::WHITE.gamma_multiply(MODE_ON_HIGHLIGHT_ALPHA),
                    opacity,
                ),
            ),
        );
    }
    if button.pending {
        // `outline: 2px dashed; outline-offset: -3px`: the band lies 1 to 3 px inside the
        // edge, so its centre line is 2 px in. Chromium dashes it 3 widths on, 2 off.
        let outline = rect.shrink(MODE_OUTLINE_INSET - MODE_OUTLINE / 2.0);
        let points = outline_points(outline, outline.height() / 2.0);
        ui.painter().extend(Shape::dashed_line(
            &points,
            Stroke::new(MODE_OUTLINE, faded(tone, opacity)),
            MODE_OUTLINE_DASH,
            MODE_OUTLINE_DASH_GAP,
        ));
    }
    let icon = form.icons.then(|| match button.face {
        Face::Mode | Face::Kept => icon_of(button.mode),
        Face::Adaptive => Icon::Adaptive,
    });
    let mut fixed: Vec<f32> = Vec::new();
    let spin = button.pending && form.spinner;
    if spin {
        fixed.push(MODE_SPIN);
    }
    if icon.is_some() {
        fixed.push(form.icon);
    }
    // The label is a flex item with `min-width: 0`, `white-space: nowrap` and an ellipsis: it takes
    // what the spinner, the icon, the gaps and the button's padding leave and is cut there.
    let taken = fixed.iter().sum::<f32>() + form.gap * super::count(fixed.len());
    let room = (rect.width() - 2.0 * form.pad_x - taken).max(0.0);
    let text = label_galley(ui, label, form.label, faded(ink, opacity), room);
    let slot = text.rect.width();
    let total = taken + slot;
    // `.mode { overflow: hidden }`: nothing leaves its own cell, whatever the content's width.
    let clipped = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let mut x = rect.center().x - total / 2.0;
    let y = rect.center().y;
    if spin {
        spinner(&clipped, pos2(x + MODE_SPIN / 2.0, y), faded(tone, opacity));
        x += MODE_SPIN + form.gap;
    }
    if let Some(icon) = icon {
        let icon_rect = Rect::from_center_size(pos2(x + form.icon / 2.0, y), square(form.icon));
        paint_icon_in(ui, &clipped, svgs, icon, faded(ink, opacity), icon_rect);
        x += form.icon + form.gap;
    }
    // A centred galley's rect straddles its anchor, which is the middle of the slot.
    let top = y - text.size().y / 2.0;
    clipped.galley(pos2(x + slot / 2.0, top), text, ink);
}

/// The label as one centred line, cut with an ellipsis where `room` ends
/// (`white-space: nowrap; text-overflow: ellipsis`, design/mock/index.html:306).
fn label_galley(ui: &Ui, label: &str, spec: TextSpec, color: Color32, room: f32) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(label.to_owned(), text::format(spec, color));
    job.wrap.max_width = room;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.halign = Align::Center;
    ui.ctx().fonts_mut(|f| f.layout_job(job))
}

/// The status line under the pill. Returns whether "Try again" was clicked.
fn status(ui: &mut Ui, block: &ModeBlock, name: &str, pal: &Palette) -> bool {
    let retry = matches!(
        block.status,
        ModeStatus::Failed { .. } | ModeStatus::Line { failed: true, .. }
    );
    let line = ModeStatusLine {
        text: &block.status_text(name),
        error: block.status_is_error(),
        retry: retry.then_some(block.retry_enabled),
    };
    mode_status_line(ui, &line, pal).1
}

/// A line under a strip of segments (`.mode-status`).
#[derive(Clone, Copy, Debug)]
pub struct ModeStatusLine<'a> {
    /// The words.
    pub text: &'a str,
    /// An error: the words are red (`.mode-status.err`).
    pub error: bool,
    /// Whether "Try again" is drawn after the words, and whether it can be clicked.
    pub retry: Option<bool>,
}

/// Draws a [`ModeStatusLine`]. Returns the line's response and whether "Try again" was clicked.
pub(crate) fn mode_status_line(
    ui: &mut Ui,
    line: &ModeStatusLine<'_>,
    pal: &Palette,
) -> (Response, bool) {
    let ink = if line.error {
        pal.red_text
    } else {
        pal.text_2a
    };
    let retry = line.retry.is_some();
    let retry_width = if retry {
        galley(ui, "Try again", BTN_SMALL, pal.text, f32::INFINITY)
            .size()
            .x
            + 2.0 * BTN_SMALL_PAD_X
    } else {
        0.0
    };
    let width = ui.available_width();
    let room = width - 2.0 * MODE_STATUS_PAD_X;
    let text_room = if retry {
        room - retry_width - MODE_STATUS_GAP
    } else {
        room
    };
    let text = galley(ui, line.text, MODE_STATUS, ink, text_room);
    let content = text
        .size()
        .y
        .max(if retry { BTN_SMALL_HEIGHT } else { 0.0 });
    // `.mode-status { min-height: 18px; padding-bottom: 14px }` under `* { box-sizing:
    // border-box }` (design/mock/index.html:63, :271): the minimum includes the padding.
    let total = (content + MODE_STATUS_PAD_BOTTOM).max(MODE_STATUS_MIN_HEIGHT);
    let content = total - MODE_STATUS_PAD_BOTTOM;
    let (rect, response) = ui.allocate_exact_size(vec2(width, total), Sense::hover());
    let center_y = rect.top() + content / 2.0;
    let left = rect.left() + MODE_STATUS_PAD_X;
    let text_width = text.size().x;
    ui.painter()
        .galley(pos2(left, center_y - text.size().y / 2.0), text, ink);
    let Some(enabled) = line.retry else {
        return (response, false);
    };
    let button = Rect::from_min_size(
        pos2(
            left + text_width + MODE_STATUS_GAP,
            center_y - BTN_SMALL_HEIGHT / 2.0,
        ),
        vec2(retry_width, BTN_SMALL_HEIGHT),
    );
    let clicked = ui
        .scope_builder(UiBuilder::new().max_rect(button), |ui| {
            btn_small_inked(ui, "Try again", ink, enabled, pal).clicked()
        })
        .inner;
    (response, clicked)
}

/// The ambient level row: the label, the slider, the value. Returns the slider's outcome.
fn level_row(ui: &mut Ui, level: Option<i8>, usable: bool, pal: &Palette) -> RangeOutcome {
    let width = ui.available_width();
    let shown = level.map_or_else(String::new, |l| l.to_string());
    let value = galley(ui, &shown, ROW_VALUE, pal.text_2a, f32::INFINITY);
    let columns = slider_row_columns(width - 2.0 * SLIDER_ROW_PAD_X, value.size().x);
    let label = galley(ui, LEVEL_LABEL, SLIDER_LABEL, pal.text_2a, columns.label);
    // The thumb overflows the row: `.slider-row` is as tall as its text (design/mock/index.html:273).
    let content = label.size().y.max(value.size().y);
    let (rect, _) = ui.allocate_exact_size(
        vec2(width, SLIDER_ROW_PAD_TOP + content + SLIDER_ROW_PAD_BOTTOM),
        Sense::hover(),
    );
    let middle = rect.top() + SLIDER_ROW_PAD_TOP + content / 2.0;
    let left = rect.left() + SLIDER_ROW_PAD_X;
    let right = rect.right() - SLIDER_ROW_PAD_X;
    ui.painter().galley(
        pos2(left, middle - label.size().y / 2.0),
        label,
        pal.text_2a,
    );
    let value_left = right - value.size().x;
    ui.painter().galley(
        pos2(value_left, middle - value.size().y / 2.0),
        value,
        pal.text_2a,
    );
    // The browser's flex layout shrinks the label, the track and the value box to fit; the track
    // has the range input's own 2 px margin.
    let track_left = left + columns.label + SLIDER_ROW_GAP + RANGE_MARGIN;
    let slider = Rect::from_min_max(
        pos2(track_left, middle - RANGE_THUMB / 2.0),
        pos2(track_left + columns.track, middle + RANGE_THUMB / 2.0),
    );
    // A child `Ui`, not `scope_builder`, which would move the parent's cursor back up into the
    // row and put the voice row below it that much too high.
    let mut track = ui.new_child(
        UiBuilder::new()
            .max_rect(slider)
            .layout(Layout::left_to_right(Align::Center)),
    );
    range(
        &mut track,
        level.unwrap_or(AMBIENT_MIN),
        AMBIENT_MIN,
        AMBIENT_MAX,
        false,
        usable,
        pal,
    )
}
