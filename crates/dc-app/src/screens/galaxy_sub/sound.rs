//! A Galaxy device's Sound page (mock `pageGSub` case `g-sound`, design/mock/index.html:1082-1083,
//! commit ad7aa27): the equalizer presets, the stereo balance and low latency.
//!
//! Every value comes from the snapshot ([`crate::view::galaxy::sound`]). A click on a preset, a
//! slider let go, or "Try again" is an [`Intent::Write`]; nothing is shown as applied until the
//! device confirms it (rule A5).

use std::f32::consts::FRAC_PI_2;

use dc_api::{DeviceSnapshot, GalaxyEq, GalaxySetting, Setting};
use dc_core::Timestamp;
use egui::{
    Align, Color32, CursorIcon, Layout, Pos2, Rect, Sense, Shape, Stroke, Ui, UiBuilder,
    WidgetInfo, WidgetType, pos2, text::LayoutJob, vec2,
};

use super::grp_gated;
use crate::core::AppCore;
use crate::paint::shadow::css_shadow_shapes;
use crate::paint::svg::Svgs;
use crate::screens::Intent;
use crate::screens::columns;
use crate::screens::headphones::footnote_of;
use crate::theme::color::{Mix, mix};
use crate::theme::effect::{MODE_DISABLED_OPACITY, MODE_ON_HIGHLIGHT_ALPHA, MODE_ON_SHADOW};
use crate::theme::size::{
    MODE_OUTLINE, MODE_OUTLINE_DASH, MODE_OUTLINE_DASH_GAP, MODE_OUTLINE_INSET, MODES_GAP,
    MODES_MARGIN, MODES_PAD, RANGE_MARGIN, RANGE_THUMB, SLIDER_LABEL_WIDTH, SLIDER_ROW_GAP,
    SLIDER_ROW_PAD_BOTTOM, SLIDER_ROW_PAD_TOP, SLIDER_ROW_PAD_X,
};
use crate::theme::text::{self, ROW_VALUE, SLIDER_LABEL, TextSpec};
use crate::theme::tokens::Palette;
use crate::view::galaxy::sound::{
    BALANCE_MAX, Balance, Equalizer, GAMES_GROUP, LOW_LATENCY_NOTE, LowLatency, balance, eq_note,
    eq_read_only_line, equalizer, low_latency, retry_balance,
};
use crate::view::galaxy::{Field, WriteLine, can_change_field, field_of, write_line};
use crate::view::time::{Now, clock_time};
use crate::widgets::group::{group, group_title};
use crate::widgets::modes::{ModeStatusLine, mode_status_line};
use crate::widgets::row::{RowSpec, row};
use crate::widgets::slider::{RangeOutcome, range};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};
use crate::widgets::{count, faded, galley, radius};

/// The preset's height (`.modes.six .mode { height: 38px }`, mock :382).
const PRESET_HEIGHT: f32 = 38.0;
/// The preset's side padding (`padding: 0 2px`, mock :382).
const PRESET_PAD_X: f32 = 2.0;
/// `.modes.six .mode span { font-size: 12.5px }` (mock :383) over `.mode span` (mock :265).
const PRESET_LABEL: TextSpec = TextSpec {
    size: 12.5,
    weight: 600,
    letter_spacing_em: 0.0,
    line_height: Some(1.15),
};
/// `.slider-row .val.wide { width: 52px }` (mock :384).
const WIDE_VALUE: f32 = 52.0;

/// A preset the page drew in the last frame (for tests; filled only with the `test-seams`
/// feature).
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnPreset {
    /// The button's label.
    pub label: String,
    /// Drawn as the confirmed value.
    pub on: bool,
    /// Drawn with the dashed outline of a write that waits.
    pub pending: bool,
    /// Given as usable.
    pub enabled: bool,
    /// Where it was drawn.
    pub rect: Rect,
}

/// Where the page leaves the presets it drew.
#[cfg(feature = "test-seams")]
const DRAWN: &str = "dc-galaxy-sound-presets";

/// The presets the Sound page drew in the last frame, in order. Read from the page, never rebuilt
/// in a test. Empty in a build without `test-seams`.
pub fn drawn_presets(ctx: &egui::Context) -> Vec<DrawnPreset> {
    #[cfg(feature = "test-seams")]
    {
        ctx.data(|d| d.get_temp(egui::Id::new(DRAWN)))
            .unwrap_or_default()
    }
    #[cfg(not(feature = "test-seams"))]
    {
        let _ = ctx;
        Vec::new()
    }
}

/// "as of 14:29" for a value that went stale (the link dropped), or `None` (as the Noise page).
fn as_of(stale: Option<Timestamp>, now: &Now) -> Option<String> {
    stale.map(|at| format!("as of {}", clock_time(at, &now.tz)))
}

/// `a` and `b` on one line, with the mock's separator, whichever of them there is.
fn joined(a: Option<&str>, b: Option<String>) -> Option<String> {
    match (a, b) {
        (Some(a), Some(b)) => Some(format!("{a} \u{b7} {b}")),
        (Some(a), None) => Some(a.to_owned()),
        (None, b) => b,
    }
}

/// How many groups the page of `device` has: Games is there only on some models.
pub(super) fn groups(device: &DeviceSnapshot) -> usize {
    let games = |g| low_latency(device, g, &crate::writes::Writes::default()).is_some();
    if device.galaxy.as_ref().is_some_and(games) {
        3
    } else {
        2
    }
}

/// Draws the page into the page's column (see [`super::super`]).
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let g = device.galaxy.as_ref()?;
    #[cfg(feature = "test-seams")]
    ui.ctx()
        .data_mut(|d| d.remove::<Vec<DrawnPreset>>(egui::Id::new(DRAWN)));
    let refusal = |f: Field| {
        core.write_refusal(device.id).and_then(|(setting, error)| {
            if let Setting::Galaxy(s) = setting
                && field_of(s) == f
            {
                Some(error)
            } else {
                None
            }
        })
    };
    let tone = super::page_tone(core, device);
    // "Try again" follows every other control: off while the link is not live or any write
    // waits (plan :727).
    let bal_can = can_change_field(device, Field::Bal, &g.stereo_balance, &core.writes);
    let (at, tz) = core.now();
    let now = Now { at, tz };
    let eq = equalizer(device, g, &core.writes, &now);
    let bal = balance(device, g, &core.writes);

    let mut picked: Option<GalaxySetting> = None;
    // Presets that can be set have their own status line inside the card (`gxEq`).
    let eq_line = if eq_read_only_line(device).is_none() {
        WriteLine::None
    } else {
        write_line(device, g, refusal(Field::Eq), &[Field::Eq])
    };
    grp_gated(
        ui,
        "Equalizer",
        pal,
        |ui| {
            picked = presets(ui, &eq, tone, pal).map(GalaxySetting::Eq);
            // The line under the presets: why there is no preset, and when a stale value is from.
            let line = joined(eq.status.as_deref(), as_of(eq.stale, &now));
            if let Some(text) = &line {
                let line = ModeStatusLine {
                    text,
                    error: eq.error,
                    retry: eq.retry.as_ref().map(|_| eq.usable),
                };
                if status(ui, &line, pal) && eq.usable {
                    picked = eq.retry;
                }
            }
        },
        (&eq_line, false),
        Some(&eq_note(device)),
    );

    let mut released = None;
    let bal_line = write_line(device, g, refusal(Field::Bal), &[Field::Bal]);
    let retry = grp_gated(
        ui,
        "Balance",
        pal,
        |ui| released = balance_group(ui, svgs, &bal, &now, pal),
        (&bal_line, bal_can),
        None,
    );
    if picked.is_none() {
        picked = released.or_else(|| {
            if retry && bal_can {
                retry_balance(g)
            } else {
                None
            }
        });
    }
    if let Some(m) = low_latency(device, g, &core.writes) {
        let asked = games(ui, svgs, &m, &now, pal);
        picked = picked.or(asked);
    }
    picked.map(|s| Intent::Write(device.id, Setting::Galaxy(s)))
}

/// The balance group's row: the slider (with the line saying when a stale value is from), or "\u{2014}"
/// and why there is no value. Returns the balance a slider let go chose.
fn balance_group(
    ui: &mut Ui,
    svgs: &mut Svgs,
    bal: &Balance,
    now: &Now,
    pal: &Palette,
) -> Option<GalaxySetting> {
    match bal {
        Balance::Slider {
            value,
            text,
            usable,
            stale,
        } => {
            let released = balance_row(ui, *value, text, *usable, pal);
            if let Some(text) = as_of(*stale, now) {
                mode_status(ui, &text, pal);
            }
            released
        }
        Balance::NoValue { why, stale } => {
            let sub = joined(Some(why), as_of(*stale, now));
            let spec = RowSpec {
                icon: None,
                title: "Left to right",
                sub: sub.as_deref(),
                value: Some("\u{2014}"),
                chevron: false,
                danger: false,
            };
            row(ui, svgs, &spec, pal);
            None
        }
    }
}

/// The six presets in one pill (`.modes.six`, mock :382-383, :1082). Returns the preset clicked
/// while the group is usable and the preset is not already on.
fn presets(ui: &mut Ui, eq: &Equalizer, tone: Color32, pal: &Palette) -> Option<GalaxyEq> {
    let pill_height = PRESET_HEIGHT + 2.0 * (MODES_PAD + 1.0);
    let width = ui.available_width();
    let (outer, _) = ui.allocate_exact_size(
        vec2(width, MODES_MARGIN + pill_height + MODES_MARGIN),
        Sense::hover(),
    );
    let pill = Rect::from_min_max(
        pos2(outer.left() + MODES_MARGIN, outer.top() + MODES_MARGIN),
        pos2(outer.right() - MODES_MARGIN, outer.bottom() - MODES_MARGIN),
    );
    ui.painter().rect(
        pill,
        radius(pill_height),
        pal.fill,
        Stroke::new(1.0, pal.line),
        egui::StrokeKind::Inside,
    );
    let inner = pill.shrink(MODES_PAD + 1.0);
    let n = count(eq.presets.len().max(1));
    let each = (inner.width() - MODES_GAP * (n - 1.0)) / n;
    let base = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let mut picked = None;
    #[cfg(feature = "test-seams")]
    let mut drawn = Vec::new();
    for (index, preset) in eq.presets.iter().enumerate() {
        let left = inner.left() + (each + MODES_GAP) * count(index);
        let rect = Rect::from_min_size(pos2(left, inner.top()), vec2(each, PRESET_HEIGHT));
        let response = ui.interact(rect, base.with(("dc-preset", index)), Sense::click());
        crate::widgets::focus::register(&response, rect.height() / 2.0);
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::RadioButton, eq.usable, preset.on, &preset.label)
        });
        let hovered = response.hovered() && eq.usable;
        paint_preset(
            ui,
            rect,
            (&preset.label, preset.on, preset.pending),
            (eq.usable, hovered),
            tone,
            pal,
        );
        if eq.usable {
            response.clone().on_hover_cursor(CursorIcon::PointingHand);
        }
        if response.clicked() && eq.usable && !preset.on {
            picked = Some(preset.eq);
        }
        #[cfg(feature = "test-seams")]
        drawn.push(DrawnPreset {
            label: preset.label.clone(),
            on: preset.on,
            pending: preset.pending,
            enabled: eq.usable,
            rect,
        });
    }
    #[cfg(feature = "test-seams")]
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::new(DRAWN), drawn));
    picked
}

/// One preset: the fill and shadow of the one that is on, the dashed outline of the one that
/// waits, the label centred. A preset that is not usable is dimmed, except the pending one
/// (`.modes .mode.pending:disabled { opacity: 1 }`, mock :373).
fn paint_preset(
    ui: &Ui,
    rect: Rect,
    (label, on, pending): (&str, bool, bool),
    (usable, hovered): (bool, bool),
    tone: Color32,
    pal: &Palette,
) {
    let opacity = if usable || pending {
        1.0
    } else {
        MODE_DISABLED_OPACITY
    };
    let corner = radius(rect.height());
    let ink = if on {
        pal.on_tone
    } else if pending || hovered {
        pal.text
    } else {
        pal.text_2a
    };
    if on {
        ui.painter().extend(css_shadow_shapes(
            rect,
            corner,
            0.0,
            MODE_ON_SHADOW.y,
            MODE_ON_SHADOW.blur,
            faded(mix(tone, MODE_ON_SHADOW.percent, Mix::Transparent), opacity),
        ));
        ui.painter().rect_filled(rect, corner, faded(tone, opacity));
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
    if pending {
        // `outline: 2px dashed; outline-offset: -3px`: the band lies 1 to 3 px inside the edge,
        // so its centre line is 2 px in (as the main mode buttons draw it).
        let outline = rect.shrink(MODE_OUTLINE_INSET - MODE_OUTLINE / 2.0);
        ui.painter().extend(Shape::dashed_line(
            &outline_points(outline, outline.height() / 2.0),
            Stroke::new(MODE_OUTLINE, faded(tone, opacity)),
            MODE_OUTLINE_DASH,
            MODE_OUTLINE_DASH_GAP,
        ));
    }
    // The label is one centred line cut with an ellipsis inside the button's padding and clipped
    // at the cell (`.mode span`: `nowrap`, `text-overflow: ellipsis`; `.mode`: `overflow: hidden`;
    // mock :306, P0-7).
    let room = (rect.width() - 2.0 * PRESET_PAD_X).max(0.0);
    let mut job = LayoutJob::single_section(
        label.to_owned(),
        text::format(PRESET_LABEL, faded(ink, opacity)),
    );
    job.wrap.max_width = room;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.halign = Align::Center;
    let laid = ui.ctx().fonts_mut(|f| f.layout_job(job));
    let at = pos2(rect.center().x, rect.center().y - laid.size().y / 2.0);
    ui.painter()
        .with_clip_rect(rect.intersect(ui.clip_rect()))
        .galley(at, laid, ink);
}

/// The points of a rounded rectangle's outline, clockwise from the top of its left edge (as the
/// main mode buttons' outline).
fn outline_points(rect: Rect, r: f32) -> Vec<Pos2> {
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

/// The line under the presets (`.mode-status`, mock :271).
fn mode_status(ui: &mut Ui, text: &str, pal: &Palette) {
    let line = ModeStatusLine {
        text,
        error: false,
        retry: None,
    };
    status(ui, &line, pal);
}

/// [`mode_status_line`] with its words for a screen reader. Returns whether "Try again" was
/// clicked.
fn status(ui: &mut Ui, line: &ModeStatusLine<'_>, pal: &Palette) -> bool {
    let (response, retry) = mode_status_line(ui, line, pal);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, line.text));
    retry
}

/// The low latency group (`gxLatency`, G128): a switch, or the value and why it cannot be changed.
/// The lines sit inside the card. Returns the setting a click asks for.
fn games(
    ui: &mut Ui,
    svgs: &mut Svgs,
    m: &LowLatency,
    now: &Now,
    pal: &Palette,
) -> Option<GalaxySetting> {
    let mut picked = None;
    let ui = &mut *columns::next(ui);
    group_title(ui, GAMES_GROUP, pal);
    group(ui, pal, |ui| {
        match (&m.read_only, m.row.state) {
            (Some(why), Some(on)) => {
                let sub = joined(m.row.sub.as_deref(), as_of(m.row.stale, now));
                let spec = RowSpec {
                    icon: None,
                    title: m.row.title,
                    sub: sub.as_deref(),
                    value: Some(if on { "On" } else { "Off" }),
                    chevron: false,
                    danger: false,
                };
                row(ui, svgs, &spec, pal);
                let line = StatusLine {
                    text: why,
                    error: false,
                    spinning: false,
                    retry: Retry::None,
                };
                status_line_in_card(ui, &line, pal);
            }
            (None, Some(on)) => {
                if super::noise::switch_row(ui, svgs, &m.row, now, pal) {
                    picked = Some(GalaxySetting::LowLatency(!on));
                }
            }
            (Some(_) | None, None) => {
                super::noise::switch_row(ui, svgs, &m.row, now, pal);
            }
        }
        if let Some(line) = super::status_of(&m.line.line, m.line.retry_enabled)
            && status_line_in_card(ui, &line, pal)
            && m.line.retry_enabled
        {
            picked = m.line.retry;
        }
    });
    footnote_of(ui, LOW_LATENCY_NOTE, pal);
    picked
}

/// The columns of the balance row: label, track and value, as the browser's flex layout sets
/// them with the value box 52 wide (`.val.wide`, mock :384) and not narrower than its text. The
/// shrink is that of `widgets::slider::slider_row_columns` (mock :273-275) with the value's
/// basis 52 instead of 28.
fn columns(inner: f32, value_min: f32) -> (f32, f32) {
    let fixed = 2.0 * SLIDER_ROW_GAP + 2.0 * RANGE_MARGIN;
    let (label, value) = (SLIDER_LABEL_WIDTH, WIDE_VALUE);
    let over = label + inner + value + fixed - inner;
    let total = label + inner + value;
    if value - over * value / total >= value_min {
        return (label - over * label / total, inner - over * inner / total);
    }
    let over = label + inner + value_min + fixed - inner;
    let total = label + inner;
    (label - over * label / total, inner - over * inner / total)
}

/// The "Left to right" slider row (`.slider-row`, mock :273-275, :1083) with its value ("16 of
/// 32"). Returns the new balance when the slider is let go somewhere new.
fn balance_row(
    ui: &mut Ui,
    value: u8,
    text: &str,
    usable: bool,
    pal: &Palette,
) -> Option<GalaxySetting> {
    let width = ui.available_width();
    let shown = galley(ui, text, ROW_VALUE, pal.text_2a, f32::INFINITY);
    let (label_w, track_w) = columns(width - 2.0 * SLIDER_ROW_PAD_X, shown.size().x);
    let label = galley(ui, "Left to right", SLIDER_LABEL, pal.text_2a, label_w);
    let content = label.size().y.max(shown.size().y);
    let (rect, _) = ui.allocate_exact_size(
        vec2(width, SLIDER_ROW_PAD_TOP + content + SLIDER_ROW_PAD_BOTTOM),
        Sense::hover(),
    );
    let middle = rect.top() + SLIDER_ROW_PAD_TOP + content / 2.0;
    let left = rect.left() + SLIDER_ROW_PAD_X;
    let right = rect.right() - SLIDER_ROW_PAD_X;
    let label_at = pos2(left, middle - label.size().y / 2.0);
    ui.interact(
        Rect::from_min_size(label_at, label.size()),
        ui.id().with("galaxy-balance-label"),
        Sense::hover(),
    )
    .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, "Left to right"));
    ui.painter().galley(label_at, label, pal.text_2a);
    let value_at = pos2(right - shown.size().x, middle - shown.size().y / 2.0);
    ui.interact(
        Rect::from_min_size(value_at, shown.size()),
        ui.id().with("galaxy-balance-value"),
        Sense::hover(),
    )
    .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
    ui.painter().galley(value_at, shown, pal.text_2a);
    let track_left = left + label_w + SLIDER_ROW_GAP + RANGE_MARGIN;
    let slider = Rect::from_min_max(
        pos2(track_left, middle - RANGE_THUMB / 2.0),
        pos2(track_left + track_w, middle + RANGE_THUMB / 2.0),
    );
    let mut track = ui.new_child(
        UiBuilder::new()
            .id_salt("galaxy-balance")
            .max_rect(slider)
            .layout(Layout::left_to_right(Align::Center)),
    );
    // The thumb follows the pointer while dragged; the write is made when it is let go, never
    // mid-drag (carry-over: slider drags).
    let max = i8::try_from(BALANCE_MAX).unwrap_or(i8::MAX);
    let at = i8::try_from(value).unwrap_or(max);
    match range(&mut track, at, 0, max, false, usable, pal) {
        RangeOutcome::Released(v) if usable => u8::try_from(v)
            .ok()
            .filter(|v| *v != value)
            .map(GalaxySetting::StereoBalance),
        RangeOutcome::Released(_) | RangeOutcome::Dragging(_) | RangeOutcome::Idle => None,
    }
}
