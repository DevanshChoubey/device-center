//! The Galaxy Ambient Sound sub page (Galaxy Task 6; mock `pageGSub` "g-ambient",
//! design/mock/index.html:1084-1087, commit ad7aa27). The view model is
//! `view::galaxy::ambient::page`. The custom ambient sound is always written as one set, built
//! from the value the earbuds last confirmed with the one change (mock :1295-1298).

use dc_api::{DeviceSnapshot, GalaxySetting, Setting};
use egui::{Align, Layout, Rect, Sense, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2};

use super::grp_gated;
use super::noise::switch_row;
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::screens::Intent;
use crate::theme::size::{
    RANGE_MARGIN, RANGE_THUMB, SLIDER_LABEL_WIDTH, SLIDER_ROW_GAP, SLIDER_ROW_PAD_BOTTOM,
    SLIDER_ROW_PAD_TOP, SLIDER_ROW_PAD_X,
};
use crate::theme::text::{ROW_VALUE, SLIDER_LABEL};
use crate::theme::tokens::Palette;
use crate::view::galaxy::ambient::{
    CALLS_GROUP, CUSTOM_GROUP, SliderRow, page, with_knob, with_switch,
};
use crate::view::galaxy::more::Place;
use crate::view::time::Now;
use crate::widgets::galley;
use crate::widgets::row::{RowSpec, row};
use crate::widgets::slider::{RangeOutcome, range};

/// `.slider-row .val.wide { width: 52px }` (design/mock/index.html:384).
const SLIDER_VALUE_WIDE: f32 = 52.0;

/// The widths of a wide slider row's label and track, as the browser's flex layout shrinks them
/// (the formula of `slider_row_columns`, with the 52 wide value box). `inner` is the row's width
/// inside its padding; the value never goes below `value_min`, its text.
/// derived-doc: design/mock/index.html:273-275, :384, commit ad7aa27.
fn columns(inner: f32, value_min: f32) -> (f32, f32) {
    let fixed = 2.0 * SLIDER_ROW_GAP + 2.0 * RANGE_MARGIN;
    let (label, value) = (SLIDER_LABEL_WIDTH, SLIDER_VALUE_WIDE);
    let over = label + inner + value + fixed - inner;
    let total = label + inner + value;
    if value - over * value / total >= value_min {
        return (label - over * label / total, inner - over * inner / total);
    }
    let over = label + inner + value_min + fixed - inner;
    let total = label + inner;
    (label - over * label / total, inner - over * inner / total)
}

fn named_text(ui: &Ui, key: &str, rect: Rect, text: &str) {
    let id = ui.id().with(("dc-galaxy-slider-text", key));
    ui.interact(rect, id, Sense::hover())
        .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
}

/// One slider row (`.slider-row`, mock :1034-1037): the label, the slider and "<n> of 4".
/// Returns the value the slider was released at, when it differs from the shown one.
fn slider_row(ui: &mut Ui, svgs: &mut Svgs, m: &SliderRow, pal: &Palette) -> Option<u8> {
    let Some(value) = m.value else {
        let spec = RowSpec {
            icon: None,
            title: m.label,
            sub: m.reason.as_deref(),
            value: Some("\u{2014}"),
            chevron: false,
            danger: false,
        };
        row(ui, svgs, &spec, pal);
        return None;
    };
    let width = ui.available_width();
    let text = format!("{value} of {}", m.max);
    let value_galley = galley(ui, &text, ROW_VALUE, pal.text_2a, f32::INFINITY);
    let (label_w, track_w) = columns(width - 2.0 * SLIDER_ROW_PAD_X, value_galley.size().x);
    let label = galley(ui, m.label, SLIDER_LABEL, pal.text_2a, label_w);
    let content = label.size().y.max(value_galley.size().y);
    let (rect, _) = ui.allocate_exact_size(
        vec2(width, SLIDER_ROW_PAD_TOP + content + SLIDER_ROW_PAD_BOTTOM),
        Sense::hover(),
    );
    let middle = rect.top() + SLIDER_ROW_PAD_TOP + content / 2.0;
    let left = rect.left() + SLIDER_ROW_PAD_X;
    let right = rect.right() - SLIDER_ROW_PAD_X;
    let label_at = pos2(left, middle - label.size().y / 2.0);
    named_text(
        ui,
        m.label,
        Rect::from_min_size(label_at, label.size()),
        m.label,
    );
    ui.painter().galley(label_at, label, pal.text_2a);
    let value_at = pos2(
        right - value_galley.size().x,
        middle - value_galley.size().y / 2.0,
    );
    named_text(
        ui,
        &format!("{}-value", m.label),
        Rect::from_min_size(value_at, value_galley.size()),
        &text,
    );
    ui.painter().galley(value_at, value_galley, pal.text_2a);
    let track_left = left + label_w + SLIDER_ROW_GAP + RANGE_MARGIN;
    let slider = Rect::from_min_max(
        pos2(track_left, middle - RANGE_THUMB / 2.0),
        pos2(track_left + track_w, middle + RANGE_THUMB / 2.0),
    );
    let mut track = ui.new_child(
        UiBuilder::new()
            .id_salt(("galaxy-slider", m.label))
            .max_rect(slider)
            .layout(Layout::left_to_right(Align::Center)),
    );
    let shown = i8::try_from(value).unwrap_or(0);
    let max = i8::try_from(m.max).unwrap_or(4);
    match range(&mut track, shown, 0, max, false, m.enabled, pal) {
        RangeOutcome::Released(v) if v != shown => u8::try_from(v).ok(),
        RangeOutcome::Released(_) | RangeOutcome::Dragging(_) | RangeOutcome::Idle => None,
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
    let model = page(device, &core.writes)?;
    let (at, tz) = core.now();
    let now = Now { at, tz };
    let write = |setting: GalaxySetting| Intent::Write(device.id, Setting::Galaxy(setting));
    let mut intent = None;
    #[cfg(feature = "test-seams")]
    crate::testing::clear_drawn_switches(ui.ctx());
    ui.push_id(("galaxy-ambient", device.id), |ui| {
        let custom = &model.custom;
        let retry = grp_gated(
            ui,
            CUSTOM_GROUP,
            pal,
            |ui| {
                let clicked = switch_row(ui, svgs, &custom.switch, &now, pal);
                if let (true, Some(shown)) = (clicked, custom.shown) {
                    intent = Some(write(GalaxySetting::AmbientCustom(with_switch(shown))));
                }
                for slider in &custom.sliders {
                    let moved = slider_row(ui, svgs, slider, pal);
                    if let (Some(v), Some(shown)) = (moved, custom.shown) {
                        let set = with_knob(shown, slider.knob, v);
                        intent = Some(write(GalaxySetting::AmbientCustom(set)));
                    }
                }
            },
            (&custom.line.line, custom.line.retry_enabled),
            Some(custom.note),
        );
        if retry
            && custom.line.retry_enabled
            && let Some(setting) = &custom.line.retry
        {
            intent = Some(write(*setting));
        }
        let retry = grp_gated(
            ui,
            CALLS_GROUP,
            pal,
            |ui| {
                let clicked = switch_row(ui, svgs, &model.sidetone, &now, pal);
                if let (true, Some(on)) = (clicked, model.sidetone.state) {
                    intent = Some(write(GalaxySetting::Sidetone(!on)));
                }
            },
            (&model.sidetone_line.line, model.sidetone_line.retry_enabled),
            None,
        );
        if retry
            && model.sidetone_line.retry_enabled
            && let Some(setting) = &model.sidetone_line.retry
        {
            intent = Some(write(*setting));
        }
    });
    intent.or(super::more(ui, core, device, Place::Ambient, svgs, pal))
}
