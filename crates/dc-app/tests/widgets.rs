//! The widget kit I (rows, switch, buttons, segmented control, slider, banner, freshness) draws
//! what the mock draws and reports clicks and drags the way the controls promise.
//!
//! Expected sizes, colours and positions come from the mock's CSS (`derived-doc:
//! design/mock/index.html:<line>`), never from the widgets' own output.

#![expect(
    clippy::float_arithmetic,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "test code: layout maths in points and fixed fixtures"
)]

use dc_app::paint::svg::{Icon, Svgs};
use dc_app::theme::color::{Mix, mix};
use dc_app::theme::tokens::{Material, Palette, ThemeMode, palette};
use dc_app::theme::{fonts, size};
use dc_app::view::device::{FreshKind, FreshLine};
use dc_app::widgets::banner::{BannerKind, banner};
use dc_app::widgets::button::{BtnKind, btn};
use dc_app::widgets::fresh::fresh;
use dc_app::widgets::group::{group, group_title};
use dc_app::widgets::row::{RowSpec, row};
use dc_app::widgets::seg::seg;
use dc_app::widgets::slider::{RangeOutcome, range};
use dc_app::widgets::switch::{SwitchState, switch};
use egui::accesskit::Role;
use egui::{Color32, Pos2, Shape, Vec2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn dark() -> Palette {
    palette(ThemeMode::Dark, Material::Solid)
}

fn light() -> Palette {
    palette(ThemeMode::Light, Material::Solid)
}

/// A harness around `ui` with the app's font installed.
fn harness<'a, S>(
    size: Vec2,
    state: S,
    mut f: impl FnMut(&mut egui::Ui, &mut S) + 'a,
) -> Harness<'a, S> {
    let mut h = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(1.0)
        .build_ui_state(
            move |ui: &mut egui::Ui, s: &mut S| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                f(ui, s);
            },
            state,
        );
    fonts::install(&h.ctx);
    h.run();
    h
}

/// Every shape the last frame drew, flattened.
fn shapes<S>(h: &Harness<'_, S>) -> Vec<Shape> {
    fn walk(shape: &Shape, out: &mut Vec<Shape>) {
        if let Shape::Vec(inner) = shape {
            for s in inner {
                walk(s, out);
            }
        } else {
            out.push(shape.clone());
        }
    }
    let mut out = Vec::new();
    for clipped in &h.output().shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// The rectangles the widgets drew: not the harness's own panel background.
fn rect_shapes<S>(h: &Harness<'_, S>) -> Vec<egui::epaint::RectShape> {
    let panel = h.ctx.global_style().visuals.panel_fill;
    shapes(h)
        .into_iter()
        .filter_map(|s| match s {
            Shape::Rect(r) if r.fill != panel => Some(r),
            Shape::Rect(_)
            | Shape::Noop
            | Shape::Vec(_)
            | Shape::Circle(_)
            | Shape::Ellipse(_)
            | Shape::LineSegment { .. }
            | Shape::Path(_)
            | Shape::Text(_)
            | Shape::Mesh(_)
            | Shape::QuadraticBezier(_)
            | Shape::CubicBezier(_)
            | Shape::Callback(_) => None,
        })
        .collect()
}

// ---- Switch ----

fn switch_track_alpha(state: SwitchState, pending: bool, enabled: bool) -> u8 {
    let pal = dark();
    let h = harness(vec2(200.0, 80.0), (), move |ui, ()| {
        switch(ui, state, pending, enabled, &pal);
    });
    let tracks: Vec<_> = rect_shapes(&h)
        .into_iter()
        .filter(|r| r.rect.size() == vec2(size::SWITCH_WIDTH, size::SWITCH_HEIGHT))
        .collect();
    assert_eq!(tracks.len(), 1, "one 44 x 26 track");
    tracks[0].fill.a()
}

// derived-doc: design/mock/index.html:182 (`.switch.on` is --green, opaque), :184
// (`.switch.pending { opacity: .55 }`): 255 x .55 = 140.25, so alpha 140.
#[test]
fn switch_pending_is_dimmed() {
    assert_eq!(switch_track_alpha(SwitchState::On, false, true), 255);
    assert_eq!(switch_track_alpha(SwitchState::On, true, true), 140);
}

// derived-doc: design/mock/index.html:185 (`.switch:disabled { opacity: .4 }`): 255 x .4 = 102.
#[test]
fn switch_disabled_is_dimmed() {
    assert_eq!(switch_track_alpha(SwitchState::On, false, false), 102);
}

fn switch_clicks(pending: bool, enabled: bool) -> u32 {
    let pal = dark();
    let mut h = harness(vec2(200.0, 80.0), 0_u32, move |ui, clicks| {
        if switch(ui, SwitchState::Off, pending, enabled, &pal).clicked() {
            *clicks += 1;
        }
    });
    h.get_by_role(Role::CheckBox).click();
    h.run();
    *h.state()
}

// derived-doc: design/mock/index.html:185 (`.switch:disabled`, `disabled` on the button, :575).
// A pending switch also reports no click: the write is not sent twice (rule A5; the mock's
// pending state is dimmed and waits for the device, :184, :863-867).
#[test]
fn switch_disabled_ignores_click() {
    assert_eq!(
        switch_clicks(false, true),
        1,
        "an enabled switch is clicked"
    );
    assert_eq!(switch_clicks(false, false), 0, "a disabled one is not");
    assert_eq!(switch_clicks(true, true), 0, "a pending one is not");
}

// derived-doc: design/mock/index.html:180 (44 x 26), :181 (knob 20, 3 from the edge), :183 (21).
#[test]
fn switch_is_44_by_26_and_the_knob_moves_to_21() {
    let pal = dark();
    for (state, left) in [(SwitchState::Off, 3.0), (SwitchState::On, 21.0)] {
        let h = harness(vec2(200.0, 80.0), (), move |ui, ()| {
            switch(ui, state, false, true, &pal);
        });
        let node = h.get_by_role(Role::CheckBox).rect();
        assert_eq!(node.size(), vec2(44.0, 26.0));
        let knobs: Vec<_> = rect_shapes(&h)
            .into_iter()
            .filter(|r| r.rect.size() == vec2(20.0, 20.0) && r.fill == Color32::WHITE)
            .collect();
        assert_eq!(knobs.len(), 1);
        assert_eq!(knobs[0].rect.left() - node.left(), left, "{state:?}");
        assert_eq!(knobs[0].rect.top() - node.top(), 3.0);
    }
}

// ---- Button ----

// derived-doc: design/mock/index.html:187 (height 32), :191 (small 26).
#[test]
fn button_heights() {
    let pal = dark();
    for (small, height) in [(false, 32.0), (true, 26.0)] {
        let h = harness(vec2(300.0, 80.0), (), move |ui, ()| {
            btn(ui, "Reconnect", BtnKind::Primary, small, true, &pal);
        });
        assert_eq!(h.get_by_label("Reconnect").rect().height(), height);
    }
}

// derived-doc: design/mock/index.html:187 (--fill), :189 (.primary --accent), :190 (.red --red).
#[test]
fn button_fills() {
    let pal = dark();
    for (kind, fill) in [
        (BtnKind::Plain, pal.fill),
        (BtnKind::Primary, pal.accent),
        (BtnKind::Red, pal.red),
    ] {
        let h = harness(vec2(300.0, 80.0), (), move |ui, ()| {
            btn(ui, "Stop", kind, false, true, &pal);
        });
        let pill = rect_shapes(&h)
            .into_iter()
            .find(|r| r.rect.height() == 32.0)
            .unwrap();
        assert_eq!(pill.fill, fill, "{kind:?}");
    }
}

#[test]
fn button_click_and_disabled() {
    for (enabled, expect) in [(true, 1), (false, 0)] {
        let pal = dark();
        let mut h = harness(vec2(300.0, 80.0), 0_u32, move |ui, n| {
            if btn(ui, "Connect", BtnKind::Plain, false, enabled, &pal).clicked() {
                *n += 1;
            }
        });
        h.get_by_label("Connect").click();
        h.run();
        assert_eq!(*h.state(), expect);
    }
}

// ---- Segmented control ----

// derived-doc: design/mock/index.html:708 (the five presets).
const PRESETS: [&str; 5] = ["Off", "Bright", "Excited", "Mellow", "Custom"];

fn seg_click(label: &str, enabled: bool) -> Option<usize> {
    let pal = dark();
    let mut h = harness(
        vec2(500.0, 80.0),
        None,
        move |ui, got: &mut Option<usize>| {
            if let Some(i) = seg(ui, &PRESETS, Some(0), enabled, &pal) {
                *got = Some(i);
            }
        },
    );
    h.get_by_label(label).click();
    h.run();
    *h.state()
}

// derived-doc: design/mock/index.html:708 (`<button>` per preset, in order), :316.
#[test]
fn seg_click_reports_index() {
    assert_eq!(seg_click("Bright", true), Some(1));
    assert_eq!(seg_click("Custom", true), Some(4));
    assert_eq!(
        seg_click("Bright", false),
        None,
        "a disabled control reports nothing"
    );
}

// derived-doc: design/mock/index.html:315 (padding 3), :316 (padding 5px 14px).
#[test]
fn seg_button_has_the_mock_padding() {
    let pal = dark();
    let h = harness(vec2(500.0, 80.0), (), move |ui, ()| {
        seg(ui, &PRESETS, Some(0), true, &pal);
    });
    let off = h.get_by_label("Off").rect();
    let bright = h.get_by_label("Bright").rect();
    // The buttons touch (no gap in `.seg`), and each is its text plus 14 each side.
    assert_eq!(off.right(), bright.left());
    let galley_w = |text: &str, weight: u16| {
        let spec = if weight == 600 {
            dc_app::theme::text::SEG_BUTTON_ON
        } else {
            dc_app::theme::text::SEG_BUTTON
        };
        let job = egui::text::LayoutJob::single_section(
            text.to_owned(),
            dc_app::theme::text::format(spec, Color32::WHITE),
        );
        h.ctx.fonts_mut(|f| f.layout_job(job).size().x)
    };
    assert!(
        (off.width() - (galley_w("Off", 600) + 28.0)).abs() < 0.01,
        "Off is on: bold"
    );
    assert!((bright.width() - (galley_w("Bright", 500) + 28.0)).abs() < 0.01);
}

// derived-doc: design/mock/index.html:317 (`.seg button.on { background: var(--card) }`), :315
// (`.seg { background: var(--fill) }`).
#[test]
fn seg_on_button_is_card_on_fill() {
    let pal = dark();
    let h = harness(vec2(500.0, 80.0), (), move |ui, ()| {
        seg(ui, &PRESETS, Some(2), true, &pal);
    });
    let rects = rect_shapes(&h);
    assert!(rects.iter().any(|r| r.fill == pal.fill), "the pill");
    let on = h.get_by_label("Excited").rect();
    assert!(
        rects.iter().any(|r| r.fill == pal.card && r.rect == on),
        "the selected button fills with --card"
    );
}

// ---- Range ----

fn drag(h: &mut Harness<'_, Vec<RangeOutcome>>, from: Pos2, to: Pos2) {
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    h.hover_at(to);
    h.run();
    h.hover_at(to + vec2(1.0, 0.0));
    h.run();
    h.drop_at(to);
    h.run();
}

fn range_harness<'a>(vertical: bool, enabled: bool) -> Harness<'a, Vec<RangeOutcome>> {
    let pal = dark();
    let size = if vertical {
        vec2(80.0, 300.0)
    } else {
        vec2(320.0, 100.0)
    };
    harness(size, Vec::new(), move |ui, seen: &mut Vec<RangeOutcome>| {
        ui.add_space(40.0);
        let out = ui
            .allocate_ui(vec2(200.0, 150.0), |ui| {
                range(ui, 0, -10, 10, vertical, enabled, &pal)
            })
            .inner;
        if out != RangeOutcome::Idle {
            seen.push(out);
        }
        // Focusable widgets above and to the right of the slider, so a stray arrow press has
        // somewhere to move focus to.
        for at in [(8.0, 6.0), (250.0, 44.0)] {
            let rect = egui::Rect::from_min_size(Pos2::new(at.0, at.1), vec2(24.0, 24.0));
            ui.put(rect, egui::Button::new("n"));
        }
    })
}

// derived-doc: design/mock/index.html:194 (thumb 24 px, travels inside the track: the pointer at
// the thumb's centre limit 12 px from each end is the min and the max), and plan Task 12 / global
// constraints: "sends once on release".
#[test]
fn range_sends_on_release_only() {
    let mut h = range_harness(false, true);
    let r = h.get_by_role(Role::Slider).rect();
    let (w, y) = (r.width(), r.center().y);
    // Press on the thumb at the middle (value 0), drag to 3/4 of the usable width: value 5.
    let from = Pos2::new(r.left() + w / 2.0, y);
    let to = Pos2::new(r.left() + 12.0 + (w - 24.0) * 0.75, y);
    drag(&mut h, from, to);
    let seen = h.state().clone();
    let released: Vec<_> = seen
        .iter()
        .filter(|o| matches!(o, RangeOutcome::Released(_)))
        .collect();
    assert_eq!(released, [&RangeOutcome::Released(5)], "{seen:?}");
    assert_eq!(
        seen.last(),
        Some(&RangeOutcome::Released(5)),
        "released last"
    );
    assert!(seen.contains(&RangeOutcome::Dragging(5)), "{seen:?}");
    assert!(
        seen.iter()
            .take_while(|o| !matches!(o, RangeOutcome::Released(_)))
            .all(|o| matches!(o, RangeOutcome::Dragging(_))),
        "only Dragging before the release: {seen:?}"
    );
}

#[test]
fn range_end_stops_clamp_to_min_and_max() {
    let mut h = range_harness(false, true);
    let r = h.get_by_role(Role::Slider).rect();
    let y = r.center().y;
    drag(&mut h, r.center(), Pos2::new(r.right() + 40.0, y));
    assert_eq!(h.state().last(), Some(&RangeOutcome::Released(10)));
}

// derived-doc: design/mock/index.html:313 (`writing-mode: vertical-lr; direction: rtl`: the
// minimum is at the bottom, the maximum at the top).
#[test]
fn vertical_range_has_its_minimum_at_the_bottom() {
    let mut h = range_harness(true, true);
    let r = h.get_by_role(Role::Slider).rect();
    let x = r.center().x;
    drag(&mut h, r.center(), Pos2::new(x, r.bottom() + 40.0));
    assert_eq!(h.state().last(), Some(&RangeOutcome::Released(-10)));
    let mut h = range_harness(true, true);
    drag(&mut h, r.center(), Pos2::new(x, r.top() - 40.0));
    assert_eq!(h.state().last(), Some(&RangeOutcome::Released(10)));
}

// derived-doc: design/mock/index.html:196 (`input[type=range]:disabled`).
#[test]
fn disabled_range_reports_nothing() {
    let mut h = range_harness(false, false);
    let r = h.get_by_role(Role::Slider).rect();
    drag(
        &mut h,
        r.center(),
        Pos2::new(r.right() - 30.0, r.center().y),
    );
    assert!(h.state().is_empty(), "{:?}", h.state());
}

// derived-doc: plan Task 12 / global constraints: a slider sends on release; a key press is a
// release at the new value. Each arrow press must move the value once, press after press (the
// slider keeps arrow keys while focused, instead of focus moving to the next widget).
#[test]
fn range_arrow_keys_report_each_press() {
    for (vertical, keys) in [
        (false, [egui::Key::ArrowRight, egui::Key::ArrowRight]),
        (true, [egui::Key::ArrowUp, egui::Key::ArrowUp]),
    ] {
        let mut h = range_harness(vertical, true);
        h.get_by_role(Role::Slider).focus();
        h.run();
        for key in keys {
            h.key_press(key);
            h.run();
        }
        assert_eq!(
            h.state(),
            &[RangeOutcome::Released(1), RangeOutcome::Released(1)],
            "the harness keeps the value at 0, so each press reports 0 + 1"
        );
    }
}

// ---- Row and group ----

fn spec(title: &str) -> RowSpec<'_> {
    RowSpec {
        icon: None,
        title,
        sub: None,
        value: None,
        chevron: false,
        danger: false,
    }
}

// derived-doc: design/mock/index.html:657 (a `link` row: title "Controls & Gestures", sub, chevron).
#[test]
fn row_with_chevron_is_clickable() {
    let pal = dark();
    let mut h = harness(
        vec2(700.0, 200.0),
        (0_u32, Svgs::default()),
        move |ui, st| {
            let (n, svgs) = st;
            let s = RowSpec {
                icon: Some((Icon::Hand, pal.accent)),
                sub: Some("Touch and hold: switch noise control"),
                chevron: true,
                ..spec("Controls & Gestures")
            };
            if row(ui, svgs, &s, &pal).clicked() {
                *n += 1;
            }
        },
    );
    h.get_by_label("Controls & Gestures").click();
    h.run();
    assert_eq!(h.state().0, 1);
}

// derived-doc: design/mock/index.html:165 (only `.row.link` has `cursor: pointer`), :166.
#[test]
fn row_without_chevron_is_not_clickable() {
    let pal = dark();
    let mut h = harness(
        vec2(700.0, 200.0),
        (0_u32, Svgs::default()),
        move |ui, st| {
            let (n, svgs) = st;
            if row(ui, svgs, &spec("Auto power off"), &pal).clicked() {
                *n += 1;
            }
        },
    );
    h.get_by_label("Auto power off").click();
    h.run();
    assert_eq!(h.state().0, 0);
}

// derived-doc: design/mock/index.html:162 (`.row { min-height: 54px }`).
#[test]
fn row_is_54_high_at_least() {
    let pal = dark();
    let h = harness(vec2(700.0, 200.0), Svgs::default(), move |ui, svgs| {
        row(ui, svgs, &spec("Model"), &pal);
    });
    assert_eq!(
        h.get_by_label("Model").rect().height(),
        size::ROW_MIN_HEIGHT
    );
}

// derived-doc: design/mock/index.html:172 (`.row-main { flex: 1; min-width: 0 }`), :174 (a long
// sub line wraps): the row grows past 54 and its sub stays inside the row.
#[test]
fn row_with_a_long_sub_grows_and_wraps() {
    let pal = dark();
    let sub = "Battery and settings below are from then and may have changed. Controls are off until it reconnects.";
    let h = harness(vec2(420.0, 300.0), Svgs::default(), move |ui, svgs| {
        let s = RowSpec {
            sub: Some(sub),
            chevron: true,
            ..spec("Connection")
        };
        row(ui, svgs, &s, &pal);
    });
    let r = h.get_by_label("Connection").rect();
    assert!(r.height() > size::ROW_MIN_HEIGHT, "{r:?}");
    assert!(r.right() <= 420.0);
}

fn text_color_of(shapes: &[Shape], text: &str) -> Option<Color32> {
    shapes.iter().find_map(|s| match s {
        Shape::Text(t) if t.galley.text() == text => {
            t.galley.job.sections.first().map(|s| s.format.color)
        }
        Shape::Noop
        | Shape::Vec(_)
        | Shape::Circle(_)
        | Shape::Ellipse(_)
        | Shape::LineSegment { .. }
        | Shape::Path(_)
        | Shape::Rect(_)
        | Shape::Text(_)
        | Shape::Mesh(_)
        | Shape::QuadraticBezier(_)
        | Shape::CubicBezier(_)
        | Shape::Callback(_) => None,
    })
}

// derived-doc: design/mock/index.html:177 (`.danger { color: var(--red) }`), :175 (`.row-value`
// is --text-2).
#[test]
fn row_danger_title_is_red_and_value_is_text_2() {
    let pal = dark();
    let h = harness(vec2(700.0, 200.0), Svgs::default(), move |ui, svgs| {
        let s = RowSpec {
            danger: true,
            value: Some("On"),
            ..spec("Forget")
        };
        row(ui, svgs, &s, &pal);
    });
    let all = shapes(&h);
    assert_eq!(text_color_of(&all, "Forget"), Some(pal.red));
    assert_eq!(text_color_of(&all, "On"), Some(pal.text_2));
}

/// The x extent of the group separators (1 px --sep lines) of a group of rows, relative to the
/// first row's left edge.
fn separators(rows: [RowSpec<'static>; 3]) -> (Vec<(f32, f32)>, f32) {
    let pal = dark();
    let h = harness(vec2(700.0, 400.0), Svgs::default(), move |ui, svgs| {
        group(ui, &pal, |ui| {
            for s in &rows {
                row(ui, svgs, s, &pal);
            }
        });
    });
    let left = h.get_by_label("A").rect().left();
    let lines = shapes(&h)
        .into_iter()
        .filter_map(|s| match s {
            Shape::LineSegment { points, stroke } if stroke.color == pal.sep => {
                Some((points[0].x - left, points[1].x - left))
            }
            Shape::Noop
            | Shape::Vec(_)
            | Shape::Circle(_)
            | Shape::Ellipse(_)
            | Shape::LineSegment { .. }
            | Shape::Path(_)
            | Shape::Rect(_)
            | Shape::Text(_)
            | Shape::Mesh(_)
            | Shape::QuadraticBezier(_)
            | Shape::CubicBezier(_)
            | Shape::Callback(_) => None,
        })
        .collect();
    (lines, h.get_by_label("A").rect().width())
}

fn with_icon(title: &'static str) -> RowSpec<'static> {
    RowSpec {
        icon: Some((Icon::Info, Color32::BLUE)),
        ..spec(title)
    }
}

// derived-doc: design/mock/index.html:163 (`.row + .row::before { right: 16px; left: 60px }`),
// :164 (`.row.noicon + .row::before, .row + .row.noicon::before { left: 16px }`).
#[test]
fn separators_are_inset_60_with_icons_and_16_without() {
    let (lines, w) = separators([with_icon("A"), with_icon("B"), with_icon("C")]);
    assert_eq!(lines, [(60.0, w - 16.0), (60.0, w - 16.0)]);
    let (lines, w) = separators([spec("A"), spec("B"), spec("C")]);
    assert_eq!(lines, [(16.0, w - 16.0), (16.0, w - 16.0)]);
    // An icon row next to a row without one: 16 on both sides of the pair.
    let (lines, w) = separators([with_icon("A"), spec("B"), with_icon("C")]);
    assert_eq!(lines, [(16.0, w - 16.0), (16.0, w - 16.0)]);
}

// derived-doc: design/mock/index.html:161 (`.group` --surface, 1px --line, radius 22), :160
// (`.group-title` margin 30px 6px 10px).
#[test]
fn group_is_a_surface_with_a_line_border() {
    let pal = dark();
    let h = harness(vec2(700.0, 300.0), Svgs::default(), move |ui, svgs| {
        group_title(ui, "Settings", &pal);
        group(ui, &pal, |ui| {
            row(ui, svgs, &spec("A"), &pal);
        });
    });
    let rects = rect_shapes(&h);
    let g = rects
        .iter()
        .find(|r| r.corner_radius == egui::CornerRadius::same(22))
        .unwrap();
    assert_eq!(g.fill, pal.surface);
    assert_eq!(g.stroke.color, pal.line);
    assert_eq!(g.stroke.width, 1.0);
    let title = h.get_by_label("Settings").rect();
    assert_eq!(title.left() - g.rect.left(), 6.0);
    // The gap from the title's box to the group is the 10 px margin below it.
    assert_eq!(g.rect.top() - title.bottom(), 10.0);
}

// ---- Banner ----

fn banner_harness<'a>(kind: BannerKind, pal: Palette) -> Harness<'a> {
    let mut svgs = Svgs::default();
    harness(vec2(700.0, 200.0), (), move |ui, ()| {
        banner(
            ui,
            kind,
            "Not connected.",
            "Last seen 19:05.",
            &mut svgs,
            &pal,
        );
    })
    .into_unit()
}

trait IntoUnit<'a> {
    fn into_unit(self) -> Harness<'a>;
}
impl<'a> IntoUnit<'a> for Harness<'a, ()> {
    fn into_unit(self) -> Harness<'a> {
        self
    }
}

// derived-doc: design/mock/index.html:242-245 (`.banner`: --surface, 1px --line, radius 18),
// :247 (`.warn`: 12% orange over --surface, border 30% orange).
#[test]
fn banner_colours() {
    for pal in [dark(), light()] {
        let h = banner_harness(BannerKind::Info, pal);
        let rects = rect_shapes(&h);
        let b = rects
            .iter()
            .find(|r| r.corner_radius == egui::CornerRadius::same(18))
            .unwrap();
        assert_eq!(b.fill, pal.surface);
        assert_eq!(b.stroke.color, pal.line);
        let h = banner_harness(BannerKind::Warn, pal);
        let rects = rect_shapes(&h);
        let b = rects
            .iter()
            .find(|r| r.corner_radius == egui::CornerRadius::same(18))
            .unwrap();
        assert_eq!(b.fill, mix(pal.orange, 12, Mix::Color(pal.surface)));
        assert_eq!(b.stroke.color, mix(pal.orange, 30, Mix::Transparent));
    }
}

// derived-doc: design/mock/index.html:628 (`<b>Not connected.</b> Last seen ...`): the bold part,
// a space, then the rest, in one block; :243 (margin-top 14), :246 (icon 18).
#[test]
fn banner_text_and_margin() {
    let pal = dark();
    let mut svgs = Svgs::default();
    let h = harness(vec2(700.0, 200.0), (), move |ui, ()| {
        banner(
            ui,
            BannerKind::Info,
            "Not connected.",
            "Last seen 19:05.",
            &mut svgs,
            &pal,
        );
    });
    let node = h.get_by_label("Not connected. Last seen 19:05.").rect();
    // Top margin 14 from the top of the ui (the harness ui starts at its own margin).
    let all = shapes(&h);
    assert!(text_color_of(&all, "Not connected. Last seen 19:05.").is_some());
    assert!(node.height() >= 2.0 * 14.0 + 18.0 + 2.0, "{node:?}");
}

// ---- Freshness ----

fn fresh_harness<'a>(kind: FreshKind, text: &str, capsule: bool, pal: Palette) -> Harness<'a> {
    let line = FreshLine {
        kind,
        text: text.to_owned(),
    };
    harness(vec2(700.0, 200.0), (), move |ui, ()| {
        fresh(ui, &line, capsule, &pal);
    })
    .into_unit()
}

fn circles(h: &Harness<'_>) -> Vec<egui::epaint::CircleShape> {
    shapes(h)
        .into_iter()
        .filter_map(|s| match s {
            Shape::Circle(c) => Some(c),
            Shape::Noop
            | Shape::Vec(_)
            | Shape::Ellipse(_)
            | Shape::LineSegment { .. }
            | Shape::Path(_)
            | Shape::Rect(_)
            | Shape::Text(_)
            | Shape::Mesh(_)
            | Shape::QuadraticBezier(_)
            | Shape::CubicBezier(_)
            | Shape::Callback(_) => None,
        })
        .collect()
}

// derived-doc: design/mock/index.html:200 (dot 7 px, --text-3), :201 (live: --green with a 3 px
// ring of 25% green), :203 (stale: --orange), :204 (off: transparent, 1.5 px --text-3 border).
#[test]
fn fresh_dots() {
    for pal in [dark(), light()] {
        let live = circles(&fresh_harness(FreshKind::Live, "Connected", false, pal));
        assert!(
            live.iter().any(|c| c.radius == 3.5 && c.fill == pal.green),
            "{live:?}"
        );
        assert!(
            live.iter()
                .any(|c| c.radius == 6.5 && c.fill == mix(pal.green, 25, Mix::Transparent)),
            "{live:?}"
        );
        let plain = circles(&fresh_harness(
            FreshKind::Plain,
            "Read 1 min ago",
            false,
            pal,
        ));
        assert!(
            plain
                .iter()
                .any(|c| c.radius == 3.5 && c.fill == pal.text_3)
        );
        let stale = circles(&fresh_harness(FreshKind::Stale, "Link lost", false, pal));
        assert!(
            stale
                .iter()
                .any(|c| c.radius == 3.5 && c.fill == pal.orange)
        );
        let off = circles(&fresh_harness(FreshKind::Off, "Not connected", false, pal));
        let ring = off.iter().find(|c| c.stroke.color == pal.text_3).unwrap();
        assert_eq!(ring.fill, Color32::TRANSPARENT);
        assert_eq!(ring.stroke.width, 1.5);
        // Border-box: the 7 px dot includes its border, so the stroke's centre line is inset by
        // half of it.
        assert_eq!(ring.radius, 3.5 - 0.75);
    }
}

// derived-doc: design/mock/index.html:199 (`.fresh` --text-2), :202 (stale --orange), :223-226
// (`.hero .fresh` --text; `.hero .fresh.stale` --orange).
#[test]
fn fresh_text_colours() {
    let pal = dark();
    let colour = |kind, capsule| {
        let h = fresh_harness(kind, "Text", capsule, pal);
        text_color_of(&shapes(&h), "Text")
    };
    assert_eq!(colour(FreshKind::Live, false), Some(pal.text_2));
    assert_eq!(colour(FreshKind::Off, false), Some(pal.text_2));
    assert_eq!(colour(FreshKind::Stale, false), Some(pal.orange));
    assert_eq!(colour(FreshKind::Live, true), Some(pal.text));
    assert_eq!(colour(FreshKind::Plain, true), Some(pal.text));
    assert_eq!(colour(FreshKind::Stale, true), Some(pal.orange));
}

// derived-doc: design/mock/index.html:224-225 (`.hero .fresh`: height 28, --glass, 1px --line,
// radius 999 [a pill]); G15 keeps its blur, which egui cannot draw (docs/m2-mock-gaps.md).
#[test]
fn fresh_capsule_is_a_28_high_glass_pill() {
    let pal = dark();
    let h = fresh_harness(FreshKind::Live, "Connected · live, updated now", true, pal);
    assert_eq!(
        h.get_by_label("Connected · live, updated now")
            .rect()
            .height(),
        28.0
    );
    let pill = rect_shapes(&h)
        .into_iter()
        .find(|r| r.rect.height() == 28.0)
        .unwrap();
    assert_eq!(pill.fill, pal.glass);
    assert_eq!(pill.stroke.color, pal.line);
    assert_eq!(pill.stroke.width, 1.0);
    assert!(pill.corner_radius.nw >= 14, "{:?}", pill.corner_radius);
    // Not a capsule: no pill.
    let h = fresh_harness(FreshKind::Live, "Connected", false, pal);
    assert!(rect_shapes(&h).iter().all(|r| r.rect.height() != 28.0));
}

// ---- Snapshots (feature `snapshots`): one image per widget state, dark and light ----

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    /// Draws `draw` on the theme's window colour and checks it against
    /// `tests/snapshots/widgets_<name>_<theme>.png`.
    fn shot(name: &str, size: Vec2, draw: impl Fn(&mut egui::Ui, &mut Svgs, &Palette)) {
        let mut results = egui_kittest::SnapshotResults::new();
        for (theme, pal) in [("dark", dark()), ("light", light())] {
            let mut svgs = Svgs::default();
            let mut h = Harness::builder()
                .with_size(size)
                .with_pixels_per_point(1.0)
                .wgpu()
                .build_ui(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    ui.painter()
                        .rect_filled(ui.max_rect(), egui::CornerRadius::ZERO, pal.window);
                    draw(ui, &mut svgs, &pal);
                });
            fonts::install(&h.ctx);
            h.run();
            h.snapshot(format!("widgets_{name}_{theme}"));
            results.extend_harness(&mut h);
        }
    }

    #[test]
    fn switches() {
        shot("switches", vec2(260.0, 190.0), |ui, _, pal| {
            for (state, pending, enabled) in [
                (SwitchState::On, false, true),
                (SwitchState::Off, false, true),
                (SwitchState::On, true, true),
                (SwitchState::Off, false, false),
            ] {
                switch(ui, state, pending, enabled, pal);
                ui.add_space(10.0);
            }
        });
    }

    #[test]
    fn buttons() {
        shot("buttons", vec2(300.0, 260.0), |ui, _, pal| {
            for (kind, small, enabled) in [
                (BtnKind::Plain, false, true),
                (BtnKind::Primary, false, true),
                (BtnKind::Red, false, true),
                (BtnKind::Primary, true, true),
                (BtnKind::Plain, true, true),
                (BtnKind::Primary, false, false),
            ] {
                btn(ui, "Reconnect", kind, small, enabled, pal);
                ui.add_space(8.0);
            }
        });
    }

    #[test]
    fn segmented() {
        shot("segmented", vec2(420.0, 190.0), |ui, _, pal| {
            seg(ui, &PRESETS, Some(2), true, pal);
            ui.add_space(12.0);
            seg(ui, &PRESETS, None, true, pal);
            ui.add_space(12.0);
            seg(ui, &PRESETS, Some(0), false, pal);
        });
    }

    #[test]
    fn ranges() {
        shot("ranges", vec2(360.0, 260.0), |ui, _, pal| {
            range(ui, 3, 0, 10, false, true, pal);
            ui.add_space(12.0);
            range(ui, 3, 0, 10, false, false, pal);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                range(ui, -4, -10, 10, true, true, pal);
            });
        });
    }

    #[test]
    fn rows() {
        shot("rows", vec2(700.0, 420.0), |ui, svgs, pal| {
            group_title(ui, "Sound", pal);
            group(ui, pal, |ui| {
                let link = RowSpec {
                    icon: Some((Icon::Hand, pal.accent)),
                    sub: Some("Touch and hold: switch noise control"),
                    chevron: true,
                    ..spec("Controls & Gestures")
                };
                row(ui, svgs, &link, pal);
                let value = RowSpec {
                    value: Some("On"),
                    ..spec("Auto power off")
                };
                row(ui, svgs, &value, pal);
                let danger = RowSpec {
                    danger: true,
                    ..spec("Forget")
                };
                row(ui, svgs, &danger, pal);
                let switch_row = RowSpec {
                    icon: Some((Icon::Ear, pal.green)),
                    ..spec("Focus on voice")
                };
                dc_app::widgets::row::row_with(ui, svgs, &switch_row, pal, |ui| {
                    switch(ui, SwitchState::On, false, true, pal);
                });
            });
        });
    }

    #[test]
    fn banners() {
        shot("banners", vec2(700.0, 320.0), |ui, svgs, pal| {
            banner(
                ui,
                BannerKind::Warn,
                "Connection lost at 14:29.",
                "Battery and settings below are from then and may have changed.",
                svgs,
                pal,
            );
            banner(
                ui,
                BannerKind::Info,
                "Not connected.",
                "Last seen 19:05.",
                svgs,
                pal,
            );
            banner(
                ui,
                BannerKind::Err,
                "Another app holds the control channel.",
                "",
                svgs,
                pal,
            );
        });
    }

    #[test]
    fn freshness() {
        shot("freshness", vec2(360.0, 290.0), |ui, _, pal| {
            for (kind, text, capsule) in [
                (FreshKind::Live, "Connected · live, updated now", false),
                (FreshKind::Plain, "Read 2 min ago", false),
                (FreshKind::Stale, "Link lost 14:29", false),
                (FreshKind::Off, "Not connected", false),
                (FreshKind::Live, "Connected · live, updated now", true),
                (FreshKind::Stale, "Link lost 14:29", true),
            ] {
                let line = FreshLine {
                    kind,
                    text: text.to_owned(),
                };
                fresh(ui, &line, capsule, pal);
                ui.add_space(10.0);
            }
        });
    }
}

// derived-doc: design/mock/index.html:575 (a switch is a button in a row; the row's title names
// it). A switch drawn in `row_with` takes the row title as its accessible name.
#[test]
fn switch_in_a_row_is_named_by_the_row() {
    let pal = dark();
    let h = harness(vec2(700.0, 200.0), Svgs::default(), move |ui, svgs| {
        let s = spec("Ear Detection");
        dc_app::widgets::row::row_with(ui, svgs, &s, &pal, |ui| {
            switch(ui, SwitchState::On, false, true, &pal);
        });
    });
    h.get_by_role_and_label(Role::CheckBox, "Ear Detection");
}

// A click on the frame in which a row changes height is handled once, not once per pass.
#[test]
fn row_click_fires_once_when_the_row_changes_height() {
    let pal = dark();
    let long = "Battery and settings below are from then and may have changed. Controls are off until it reconnects.";
    let mut h = harness(
        vec2(420.0, 300.0),
        (0_u32, false, Svgs::default()),
        move |ui, st| {
            let (n, grown, svgs) = st;
            let s = RowSpec {
                sub: grown.then_some(long),
                chevron: true,
                ..spec("Connection")
            };
            if row(ui, svgs, &s, &pal).clicked() {
                *n += 1;
            }
        },
    );
    h.get_by_label("Connection").click();
    h.state_mut().1 = true;
    h.run();
    assert_eq!(h.state().0, 1);
}
