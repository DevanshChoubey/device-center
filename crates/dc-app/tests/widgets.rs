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
    clippy::wildcard_enum_match_arm,
    reason = "test code: layout maths in points and fixed fixtures; matches over egui's Shape \
              pick one kind of shape and skip the rest"
)]

use dc_app::paint::glass::{GlassSpec, glass, glass_shapes};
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

// derived-doc: design/mock/index.html:182, commit 2428585 (`.switch.on` is --green, opaque), :184
// (`.switch.pending { opacity: .55 }`): 255 x .55 = 140.25, so alpha 140.
#[test]
fn switch_pending_is_dimmed() {
    assert_eq!(switch_track_alpha(SwitchState::On, false, true), 255);
    assert_eq!(switch_track_alpha(SwitchState::On, true, true), 140);
}

// derived-doc: design/mock/index.html:185, commit 2428585 (`.switch:disabled { opacity: .4 }`): 255 x .4 = 102.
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

// derived-doc: design/mock/index.html:185, commit 2428585 (`.switch:disabled`, `disabled` on the button, :575).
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

// derived-doc: design/mock/index.html:180, commit 2428585 (44 x 26), :181 (knob 20, 3 from the edge), :183 (21).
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

// derived-doc: design/mock/index.html:187, commit 2428585 (height 32), :191 (small 26).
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

// derived-doc: design/mock/index.html:187, commit 2428585 (--fill), :189 (.primary --accent), :190 (.red --red).
#[test]
fn button_fills() {
    let pal = dark();
    for (kind, fill) in [
        (BtnKind::Plain, pal.fill),
        (BtnKind::Primary, pal.accent),
        (BtnKind::Red, pal.red_text),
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

// derived-doc: design/mock/index.html:708, commit 2428585 (the five presets).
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

// derived-doc: design/mock/index.html:708, commit 2428585 (`<button>` per preset, in order), :316.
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

// derived-doc: design/mock/index.html:315, commit 2428585 (padding 3), :316 (padding 5px 14px).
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

// derived-doc: design/mock/index.html:317, commit 2428585 (`.seg button.on { background: var(--card) }`), :315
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

// derived-doc: design/mock/index.html:194 (`input[type=range][orient=vertical]`), commit 2428585:
// a vertical range is 150 px long wherever it is put. It took the remaining height of its
// container once, so one drawn in a horizontal row (one text line high) collapsed.
#[test]
fn a_vertical_range_in_a_horizontal_row_keeps_its_length() {
    let pal = dark();
    let mut h = harness(vec2(80.0, 300.0), 0.0_f32, move |ui, height: &mut f32| {
        ui.horizontal(|ui| {
            range(ui, -4, -10, 10, true, true, &pal);
        });
        *height = ui.min_rect().height();
    });
    h.run();
    assert!(*h.state() >= size::EQ_BAND_SLIDER_HEIGHT, "{}", h.state());
}

// derived-doc: design/mock/index.html:194, commit 2428585 (thumb 24 px, travels inside the track: the pointer at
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

// derived-doc: design/mock/index.html:312, commit 2428585 (`writing-mode: vertical-lr; direction: rtl`: the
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

// derived-doc: design/mock/index.html:196, commit 2428585 (`input[type=range]:disabled`).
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

// derived-doc: design/mock/index.html:659, commit 2428585 (a `link` row: title "Controls & Gestures", sub, chevron).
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

// derived-doc: design/mock/index.html:165, commit 2428585 (only `.row.link` has `cursor: pointer`), :166.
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

// derived-doc: design/mock/index.html:162, commit 2428585 (`.row { min-height: 54px }`).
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

// derived-doc: design/mock/index.html:172, commit 2428585 (`.row-main { flex: 1; min-width: 0 }`), :174 (a long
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

// derived-doc: design/mock/index.html:177, commit 2428585 (`.danger { color: var(--red) }`), :175 (`.row-value`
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
    assert_eq!(text_color_of(&all, "Forget"), Some(pal.red_text));
    assert_eq!(text_color_of(&all, "On"), Some(pal.text_2a));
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

// derived-doc: design/mock/index.html:163, commit 2428585 (`.row + .row::before { right: 16px; left: 60px }`),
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

// derived-doc: design/mock/index.html:161, commit 2428585 (`.group` --surface, 1px --line, radius 22), :160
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

// derived-doc: design/mock/index.html:242-245, commit 2428585 (`.banner`: --surface, 1px --line, radius 18),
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

// derived-doc: design/mock/index.html:630, commit 2428585 (`<b>Not connected.</b> Last seen ...`): the bold part,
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

// derived-doc: design/mock/index.html:200, commit 2428585 (dot 7 px, --text-3), :201 (live: --green with a 3 px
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

// derived-doc: design/mock/index.html:199, commit 2428585 (`.fresh` --text-2), :202 (stale --orange), :223-226
// (`.hero .fresh` --text; `.hero .fresh.stale` --orange).
#[test]
fn fresh_text_colours() {
    let pal = dark();
    let colour = |kind, capsule| {
        let h = fresh_harness(kind, "Text", capsule, pal);
        text_color_of(&shapes(&h), "Text")
    };
    assert_eq!(colour(FreshKind::Live, false), Some(pal.text_2a));
    assert_eq!(colour(FreshKind::Off, false), Some(pal.text_2a));
    assert_eq!(colour(FreshKind::Stale, false), Some(pal.orange_text));
    assert_eq!(colour(FreshKind::Live, true), Some(pal.text));
    assert_eq!(colour(FreshKind::Plain, true), Some(pal.text));
    assert_eq!(colour(FreshKind::Stale, true), Some(pal.orange_text));
}

// A row that wrapped its text is one line high again when there is room, also with something at its right.
#[test]
fn a_row_gets_lower_again_when_it_gets_wider() {
    let sub = "The keys are heard in this window only, and only between the two clicks on Record";
    for (chevron, value) in [(false, None), (true, None), (false, Some("On"))] {
        let pal = dark();
        let state = (260.0_f32, Svgs::default());
        let mut h = harness(vec2(900.0, 200.0), state, move |ui, (width, svgs)| {
            ui.set_width(*width);
            let s = RowSpec {
                sub: Some(sub),
                chevron,
                value,
                ..spec("Row")
            };
            row(ui, svgs, &s, &pal);
        });
        h.run();
        let height = |h: &Harness<'_, (f32, Svgs)>| h.get_by_label("Row").rect().height();
        assert!(height(&h) > size::ROW_MIN_HEIGHT, "{chevron} {value:?}");
        h.state_mut().0 = 860.0;
        h.run();
        assert_eq!(height(&h), size::ROW_MIN_HEIGHT, "{chevron} {value:?}");
    }
}

// derived-doc: design/mock/index.html:224-225, commit 2428585 (`.hero .fresh`: height 28, --glass, 1px --line,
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
    let pills: Vec<_> = rect_shapes(&h)
        .into_iter()
        .filter(|r| r.rect.height() == 28.0)
        .collect();
    assert_eq!(pills.len(), 2, "tint, then border");
    assert_eq!(pills[0].fill, pal.glass);
    assert_eq!(pills[1].stroke.color, pal.line);
    assert_eq!(pills[1].stroke.width, 1.0);
    assert!(
        pills[0].corner_radius.nw >= 14,
        "{:?}",
        pills[0].corner_radius
    );
    // Not a capsule: no pill.
    let h = fresh_harness(FreshKind::Live, "Connected", false, pal);
    assert!(rect_shapes(&h).iter().all(|r| r.rect.height() != 28.0));
}

// ---- Glass ----

// derived-doc: design/mock/index.html:146-149, commit 2428585 (`.back, .main-title`: height 36, pill,
// `blur(24px) saturate(1.8)`; CSS `blur(r)` is a standard deviation), :223-225 (`.hero .fresh`:
// height 28, `blur(20px)`).
#[test]
fn glass_specs_carry_the_mocks_values() {
    for pal in [dark(), light()] {
        let bar = GlassSpec::main_bar(&pal);
        assert_eq!(
            (bar.radius, bar.blur_sigma, bar.saturate),
            (18.0, 24.0, 1.8)
        );
        assert_eq!((bar.tint, bar.border), (pal.glass, pal.line));
        let hero = GlassSpec::hero(&pal);
        assert_eq!(
            (hero.radius, hero.blur_sigma, hero.saturate),
            (14.0, 20.0, 1.0)
        );
        assert_eq!((hero.tint, hero.border), (pal.glass, pal.line));
    }
}

// The fallback (gap G36): the panel is a tint over the whole rect with the 1 px border inside it as a
// separate shape (the CSS background runs under the border), and no callback, so it draws the same on
// every renderer.
// derived-doc: design/mock/index.html:146-148, commit 2428585 (`.back, .main-title`: height 36, pill,
// `background: var(--glass)`, `border: 1px solid var(--line)`).
#[test]
fn glass_is_a_tint_and_a_border_with_no_callback() {
    let pal = dark();
    let rect = egui::Rect::from_min_size(Pos2::new(10.0, 10.0), vec2(120.0, 36.0));
    let h = harness(vec2(200.0, 80.0), (), move |ui, ()| {
        glass(ui, rect, &GlassSpec::main_bar(&pal));
    });
    assert!(shapes(&h).iter().all(|s| !matches!(s, Shape::Callback(_))));
    let rects = rect_shapes(&h);
    assert_eq!(rects.len(), 2, "a fill and a border");
    let (fill, border) = (&rects[0], &rects[1]);
    assert_eq!((fill.rect, fill.fill), (rect, pal.glass));
    assert_eq!(fill.stroke.width, 0.0, "the fill carries no stroke");
    assert_eq!(border.rect, rect);
    assert_eq!(border.fill, Color32::TRANSPARENT);
    assert_eq!((border.stroke.width, border.stroke.color), (1.0, pal.line));
    assert_eq!(border.stroke_kind, egui::StrokeKind::Inside);
    assert_eq!(fill.corner_radius, egui::CornerRadius::same(18));
    assert_eq!(border.corner_radius, egui::CornerRadius::same(18));
    assert!(matches!(
        glass_shapes(rect, &GlassSpec::hero(&pal)),
        [Shape::Rect(_), Shape::Rect(_)]
    ));
}

// ---- The spinner's phase can be frozen, so a snapshot does not depend on the frame count ----

/// The points of the spinner's ring after `frames` frames of the harness (0.25 s each), with its
/// clock frozen at `frozen` seconds when that is given.
fn spinner_ring(frames: usize, frozen: Option<f64>) -> Vec<Pos2> {
    let mut h = Harness::builder()
        .with_size(vec2(40.0, 40.0))
        .with_pixels_per_point(1.0)
        .build_ui(|ui| {
            dc_app::paint::spinner::spinner(ui.painter(), Pos2::new(20.0, 20.0), Color32::WHITE);
        });
    if let Some(seconds) = frozen {
        dc_app::testing::freeze_spinner(&h.ctx, seconds);
    }
    h.run_steps(frames);
    shapes(&h)
        .into_iter()
        .find_map(|s| match s {
            Shape::Path(path) => Some(path.points),
            _ => None,
        })
        .unwrap_or_default()
}

// The cause of the `*_pending_*` snapshot flake: the ring turns with the frame clock, which
// advances 0.25 s per harness frame, so the picture depends on how many frames ran before the
// capture, and a loaded CI machine runs one or two more. A frozen clock does not.
#[test]
fn a_frozen_spinner_does_not_depend_on_the_frame_count() {
    // The control: without the seam, three frames and seven frames draw different rings.
    assert_ne!(spinner_ring(3, None), spinner_ring(7, None));
    assert!(
        !spinner_ring(3, Some(0.0)).is_empty(),
        "the spinner draws a ring"
    );
    assert_eq!(spinner_ring(3, Some(0.0)), spinner_ring(7, Some(0.0)));
    // Frozen at another phase, the ring is elsewhere.
    assert_ne!(spinner_ring(3, Some(0.0)), spinner_ring(3, Some(0.2)));
}

// ---- Snapshots (feature `snapshots`): one image per widget state, dark and light ----

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    /// Draws `draw` on the theme's window colour and checks it against
    /// `tests/snapshots/widgets_<name>_<theme>.png`.
    fn shot(name: &str, size: Vec2, draw: impl Fn(&mut egui::Ui, &mut Svgs, &Palette)) {
        shot_steps(name, size, false, draw);
    }

    /// As [`shot`] for a drawing that asks for a repaint every frame (a spinner): the harness
    /// takes four fixed steps instead of waiting for it to settle.
    fn shot_animated(name: &str, size: Vec2, draw: impl Fn(&mut egui::Ui, &mut Svgs, &Palette)) {
        shot_steps(name, size, true, draw);
    }

    fn shot_steps(
        name: &str,
        size: Vec2,
        animated: bool,
        draw: impl Fn(&mut egui::Ui, &mut Svgs, &Palette),
    ) {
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
            if animated {
                h.run_steps(4);
            } else {
                h.run();
            }
            h.snapshot(format!("widgets_{name}_{theme}"));
            results.extend_harness(&mut h);
        }
    }

    // The glass capsules over striped content (gap G36: tint and border, no blur, so the stripes
    // read through the tint).
    #[test]
    fn glass_capsules() {
        // Drawn on the stripes with no shell window base under the capsules, unlike the shell's bar.
        shot("glass", vec2(300.0, 120.0), |ui, _, pal| {
            let area = ui.max_rect();
            for i in 0..15_u8 {
                let x = area.left() + 20.0 * f32::from(i);
                let band =
                    egui::Rect::from_min_size(Pos2::new(x, area.top()), vec2(10.0, area.height()));
                ui.painter()
                    .rect_filled(band, egui::CornerRadius::ZERO, pal.accent);
            }
            let bar = egui::Rect::from_min_size(Pos2::new(20.0, 16.0), vec2(160.0, 36.0));
            glass(ui, bar, &GlassSpec::main_bar(pal));
            let line = FreshLine {
                kind: FreshKind::Live,
                text: "Connected".to_owned(),
            };
            ui.scope_builder(
                egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(
                    Pos2::new(20.0, 70.0),
                    vec2(260.0, 28.0),
                )),
                |ui| {
                    fresh(ui, &line, true, pal);
                },
            );
        });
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

    fn three(
        on: ListeningMode,
        pending: Option<ListeningMode>,
        enabled: bool,
        status: ModeStatus,
        ambient: Option<AmbientView>,
    ) -> ModeBlock {
        mode_block(on, pending, enabled, status, ambient)
    }

    #[test]
    fn batteries_and_mini_batteries() {
        shot("batteries", vec2(420.0, 560.0), |ui, svgs, pal| {
            let two = [
                part("Left", Some(72), false, Level::Ok),
                part("Right", Some(12), false, Level::Low),
            ];
            batteries(ui, &two, svgs, pal);
            let more = [
                part("Left", Some(40), true, Level::Ok),
                part("Case", None, false, Level::Ok),
                part("Right", Some(25), false, Level::Mid),
            ];
            batteries(ui, &more, svgs, pal);
            batteries(
                ui,
                &[part("Headphones", Some(61), false, Level::Old)],
                svgs,
                pal,
            );
            mini_batteries(ui, &two, false, pal);
            mini_batteries(ui, &more, false, pal);
            mini_batteries(ui, &two, true, pal);
            mini_batteries(
                ui,
                &[part("Headphones", Some(72), false, Level::Ok)],
                false,
                pal,
            );
        });
    }

    #[test]
    fn rings() {
        shot("rings", vec2(330.0, 60.0), |ui, _, pal| {
            let views = [
                ring_view(Some(88), RingColor::Green, false),
                ring_view(Some(25), RingColor::Orange, false),
                ring_view(Some(12), RingColor::Red, false),
                ring_view(Some(60), RingColor::Grey, false),
                ring_view(None, RingColor::Grey, true),
                ring_view(Some(100), RingColor::Green, false),
            ];
            let mut x = 30.0;
            for view in &views {
                ring(ui.painter(), Pos2::new(x, 30.0), view, pal);
                x += 52.0;
            }
        });
    }

    #[test]
    fn nav_items() {
        shot("nav_items", vec2(256.0, 460.0), |ui, svgs, pal| {
            let full = ring_view(Some(72), RingColor::Green, false);
            let low = ring_view(Some(12), RingColor::Red, false);
            let grey = ring_view(Some(72), RingColor::Grey, false);
            let nothing = ring_view(None, RingColor::Grey, true);
            for (item, active) in [
                (nav(status(), false, false, full), true),
                (
                    nav(
                        NavSub::Status {
                            percent: Some(12),
                            what: "Noise Cancelling".to_owned(),
                        },
                        false,
                        true,
                        low,
                    ),
                    false,
                ),
                (
                    nav(
                        NavSub::Warn("Link lost at 14:29".to_owned()),
                        true,
                        false,
                        grey,
                    ),
                    false,
                ),
                (
                    nav(
                        NavSub::Seen("Last seen 19:05".to_owned()),
                        true,
                        false,
                        nothing,
                    ),
                    false,
                ),
                (
                    nav(
                        NavSub::Status {
                            percent: None,
                            what: "Noise Cancelling, with a very long name".to_owned(),
                        },
                        false,
                        false,
                        nothing,
                    ),
                    false,
                ),
            ] {
                nav_item(ui, svgs, &item, active, pal);
                ui.add_space(4.0);
            }
            badge(ui, 3, pal);
            ui.add_space(4.0);
            badge(ui, 1234, pal);
        });
    }

    #[test]
    fn modes_states() {
        shot_animated("modes", vec2(700.0, 1180.0), |ui, svgs, pal| {
            let nc = ListeningMode::NoiseCancelling;
            let failed = ModeStatus::Failed {
                requested: ListeningMode::Ambient,
                still: nc,
            };
            let blocks = [
                three(nc, None, true, confirmed(nc), None),
                three(
                    nc,
                    Some(ListeningMode::Ambient),
                    true,
                    ModeStatus::Waiting {
                        mode: ListeningMode::Ambient,
                    },
                    None,
                ),
                three(nc, None, true, failed, None),
                three(nc, None, false, ModeStatus::LastKnown, None),
                three(
                    ListeningMode::Ambient,
                    None,
                    true,
                    confirmed(ListeningMode::Ambient),
                    Some(ambient_view(true, false)),
                ),
                three(
                    ListeningMode::Ambient,
                    None,
                    false,
                    ModeStatus::LastKnown,
                    Some(ambient_view(false, false)),
                ),
            ];
            let blocks = blocks.into_iter().chain([four_segments(nc)]);
            for block in blocks {
                group(ui, pal, |ui| {
                    modes(ui, &block, "Studio Cans", TONE, false, svgs, pal);
                });
                ui.add_space(8.0);
            }
        });
    }

    // The real tray pill. derived-doc: design/mock/index.html:347, commit 2428585 (`.tray` is 330 wide with 8 px padding),
    // :348 (`.tray-dev` 10 px sides), :356 (`.tray .modes` margin-left 44): 330 - 2 x 8 - 2 x 10 = 294 px of
    // content, so the pill is 250 px wide. Three modes and four, a pending "Ambient" in each (G24).
    #[test]
    fn modes_tray_at_the_real_pill_width() {
        shot("modes_tray_250", vec2(294.0, 140.0), |ui, svgs, pal| {
            let nc = ListeningMode::NoiseCancelling;
            for block in [
                pending_ambient(three(nc, None, true, confirmed(nc), None)),
                pending_ambient(four_segments(nc)),
            ] {
                modes(ui, &block, "Studio Cans", TONE, true, svgs, pal);
            }
        });
    }

    #[test]
    fn modes_compact_states() {
        shot_animated("modes_compact", vec2(340.0, 200.0), |ui, svgs, pal| {
            let nc = ListeningMode::NoiseCancelling;
            modes(
                ui,
                &three(nc, None, true, confirmed(nc), None),
                "Studio Cans",
                TONE,
                true,
                svgs,
                pal,
            );
            modes(
                ui,
                &three(
                    nc,
                    Some(ListeningMode::Ambient),
                    true,
                    ModeStatus::Waiting {
                        mode: ListeningMode::Ambient,
                    },
                    None,
                ),
                "Studio Cans",
                TONE,
                true,
                svgs,
                pal,
            );
            modes(ui, &four_segments(nc), "Studio Cans", TONE, true, svgs, pal);
        });
    }

    // derived-doc: design/mock/index.html:818-822, commit 2428585 (the find dialog: speaker icon in --orange, "Play a
    // sound on <name>?", four facts, Cancel and the primary "Play Sound").
    const FIND_FACTS: [(&str, &str); 4] = [
        ("Device", "Studio Cans"),
        ("Model", "WH-1000XM4"),
        ("Plays on", "Left and right bud"),
        ("Stops", "When you press Stop"),
    ];

    fn find_spec<'a>(pal: &Palette) -> DialogSpec<'a> {
        DialogSpec {
            icon: Icon::Speaker,
            icon_color: pal.orange,
            title: "Play a sound on Studio Cans?",
            body: &FIND_BODY,
            facts: &FIND_FACTS,
            cancel: "Cancel",
            confirm: "Play Sound",
            confirm_kind: BtnKind::Primary,
        }
    }

    fn dialog_shot(name: &str, make: fn(&Palette) -> DialogSpec<'static>) {
        let mut results = egui_kittest::SnapshotResults::new();
        for (theme, pal) in [("dark", dark()), ("light", light())] {
            let mut svgs = Svgs::default();
            let mut h = Harness::builder()
                .with_size(vec2(520.0, 560.0))
                .with_pixels_per_point(1.0)
                .wgpu()
                .build_ui(|ui| {
                    ui.painter()
                        .rect_filled(ui.max_rect(), egui::CornerRadius::ZERO, pal.window);
                    dialog(ui.ctx(), &make(&pal), &mut svgs, &pal);
                });
            fonts::install(&h.ctx);
            h.run();
            h.snapshot(format!("widgets_{name}_{theme}"));
            results.extend_harness(&mut h);
        }
    }

    #[test]
    fn dialog_forget() {
        dialog_shot("dialog_forget", forget_spec);
    }

    #[test]
    fn dialog_find() {
        dialog_shot("dialog_find", find_spec);
    }
}

// derived-doc: design/mock/index.html:575, commit 2428585 (a switch is a button in a row; the row's title names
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

// ======== Widget kit II (Task 13): battery, ring, listening mode, nav item, badge, dialog ========

use dc_api::ListeningMode;
use dc_app::paint::svg::Art;
use dc_app::theme::effect;
use dc_app::view::device::{BatteryView, Level};
use dc_app::view::labels::{
    AmbientPending, AmbientView, Face, ModeBlock, ModeButton, ModeStatus, mode_label,
};
use dc_app::view::nav::{NavItem, NavSub, RingColor, RingView};
use dc_app::widgets::badge::badge;
use dc_app::widgets::battery::{batteries, mini_batteries};
use dc_app::widgets::dialog::{DialogOutcome, DialogSpec, dialog};
use dc_app::widgets::modes::{ModesOutcome, modes};
use dc_app::widgets::nav_item::nav_item;
use dc_app::widgets::ring::ring;
use egui::Key;

/// A harness whose frames are run a fixed number of times: a pending segment's spinner asks for
/// a repaint every frame, so `run()` would never settle.
fn steady<'a, S>(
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
    h.run_steps(4);
    h
}

/// The text shapes of the last frame: the text, its colour, its weight and where it is.
fn texts<S>(h: &Harness<'_, S>) -> Vec<(String, Color32, f32, egui::Pos2)> {
    shapes(h)
        .into_iter()
        .filter_map(|s| match s {
            Shape::Text(t) => {
                let section = t.galley.job.sections.first()?;
                let weight = section
                    .format
                    .coords
                    .as_ref()
                    .iter()
                    .find(|(tag, _)| tag.to_be_bytes() == *b"wght")
                    .map_or(0.0, |(_, v)| *v);
                Some((
                    t.galley.text().to_owned(),
                    section.format.color,
                    weight,
                    t.pos,
                ))
            }
            _ => None,
        })
        .collect()
}

fn text_named<S>(h: &Harness<'_, S>, text: &str) -> Option<(Color32, f32, egui::Pos2)> {
    texts(h)
        .into_iter()
        .find(|(t, ..)| t == text)
        .map(|(_, c, w, p)| (c, w, p))
}

/// The harness's own 8 point margin: where its `Ui` starts.
const ORIGIN: f32 = 8.0;

const TONE: Color32 = Color32::from_rgb(0x6c, 0x7b, 0xff);

// ---- Listening mode ----

fn mode_button(mode: ListeningMode, on: bool, pending: bool, enabled: bool) -> ModeButton {
    ModeButton {
        mode,
        label: mode_label(mode),
        short: None,
        face: Face::Mode,
        on,
        pending,
        enabled,
    }
}

/// The three buttons of the mock with `on` confirmed and `pending` waiting.
fn mode_block(
    on: ListeningMode,
    pending: Option<ListeningMode>,
    enabled: bool,
    status: ModeStatus,
    ambient: Option<AmbientView>,
) -> ModeBlock {
    let buttons = [
        ListeningMode::NoiseCancelling,
        ListeningMode::Ambient,
        ListeningMode::Off,
    ]
    .map(|mode| mode_button(mode, mode == on, pending == Some(mode), enabled))
    .to_vec();
    ModeBlock {
        buttons,
        status,
        retry_enabled: enabled,
        ambient,
    }
}

/// NC, Wind, Ambient, Off: the XM4 with the segments the view model gives it.
fn four_segments(on: ListeningMode) -> ModeBlock {
    let buttons = [
        ListeningMode::NoiseCancelling,
        ListeningMode::Wind,
        ListeningMode::Ambient,
        ListeningMode::Off,
    ]
    .map(|mode| mode_button(mode, mode == on, false, true))
    .to_vec();
    ModeBlock {
        buttons,
        status: confirmed(on),
        retry_enabled: true,
        ambient: None,
    }
}

fn ambient_view(enabled: bool, pending: bool) -> AmbientView {
    AmbientView {
        level: 2,
        voice: false,
        enabled,
        pending: if pending {
            AmbientPending::Level
        } else {
            AmbientPending::Idle
        },
    }
}

fn confirmed(mode: ListeningMode) -> ModeStatus {
    ModeStatus::Confirmed { mode }
}

fn modes_harness<'a>(
    block: ModeBlock,
    compact: bool,
    pal: Palette,
) -> Harness<'a, Vec<ModesOutcome>> {
    let mut svgs = Svgs::default();
    steady(
        vec2(700.0, 420.0),
        Vec::new(),
        move |ui, seen: &mut Vec<ModesOutcome>| {
            let mut draw = |ui: &mut egui::Ui| {
                let out = modes(ui, &block, "Studio Cans", TONE, compact, &mut svgs, &pal);
                if out != ModesOutcome::None {
                    seen.push(out);
                }
            };
            if compact {
                draw(ui);
            } else {
                group(ui, &pal, draw);
            }
        },
    )
}

fn click_mode(h: &mut Harness<'_, Vec<ModesOutcome>>, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(4);
}

// derived-doc: design/mock/index.html:883-887, commit 2428585 (a mode button does nothing while a write is
// pending, `!(S.pending && S.pending.state === "pending")`), rule A5 (no second write).
#[test]
fn modes_click_while_pending_returns_none() {
    // A mode change is waiting: no button sends, and neither do the ambient controls.
    let waiting = ModeStatus::Waiting {
        mode: ListeningMode::Ambient,
    };
    let block = mode_block(
        ListeningMode::NoiseCancelling,
        Some(ListeningMode::Ambient),
        true,
        waiting,
        None,
    );
    let mut h = modes_harness(block, false, dark());
    click_mode(&mut h, "Off");
    click_mode(&mut h, "Noise Cancelling");
    assert_eq!(
        h.state(),
        &[],
        "a click while a mode is pending sends nothing"
    );

    // The ambient level or voice is waiting: no button has `pending`, still nothing is sent.
    let block = mode_block(
        ListeningMode::Ambient,
        None,
        true,
        confirmed(ListeningMode::Ambient),
        Some(ambient_view(true, true)),
    );
    let mut h = modes_harness(block, false, dark());
    click_mode(&mut h, "Off");
    h.get_by_role(Role::CheckBox).click();
    h.run_steps(4);
    assert_eq!(h.state(), &[], "an ambient write is waiting");

    // A change away from Ambient is waiting: the ambient controls are still drawn, and
    // `ambient.pending` is false, but the slider and the switch must not send either.
    let block = mode_block(
        ListeningMode::Ambient,
        Some(ListeningMode::Off),
        true,
        ModeStatus::Waiting {
            mode: ListeningMode::Off,
        },
        Some(ambient_view(true, false)),
    );
    let mut h = modes_harness(block, false, dark());
    h.get_by_role(Role::CheckBox).click();
    h.run_steps(4);
    h.get_by_role(Role::Slider).focus();
    h.run_steps(2);
    h.key_press(Key::ArrowRight);
    h.run_steps(4);
    assert_eq!(h.state(), &[], "a mode write is waiting");
}

#[test]
fn modes_click_sends_the_mode_once_it_is_allowed() {
    let block = mode_block(
        ListeningMode::NoiseCancelling,
        None,
        true,
        confirmed(ListeningMode::NoiseCancelling),
        None,
    );
    let mut h = modes_harness(block, false, dark());
    click_mode(&mut h, "Ambient Sound");
    assert_eq!(h.state(), &[ModesOutcome::Pick(ListeningMode::Ambient)]);
}

// derived-doc: design/mock/index.html:885, commit 2428585 (`D[dev].mode !== m`): the mode already on is not sent.
#[test]
fn modes_click_on_the_confirmed_mode_sends_nothing() {
    let block = mode_block(
        ListeningMode::NoiseCancelling,
        None,
        true,
        confirmed(ListeningMode::NoiseCancelling),
        None,
    );
    let mut h = modes_harness(block, false, dark());
    click_mode(&mut h, "Noise Cancelling");
    assert_eq!(h.state(), &[]);
}

// derived-doc: design/mock/index.html:609, commit 2428585 (`${can ? "" : "disabled"}`), :269 (`.mode:disabled`).
#[test]
fn modes_click_on_a_disabled_button_returns_none() {
    let block = mode_block(
        ListeningMode::NoiseCancelling,
        None,
        false,
        ModeStatus::LastKnown,
        None,
    );
    let mut h = modes_harness(block, false, dark());
    click_mode(&mut h, "Off");
    assert_eq!(h.state(), &[]);
}

// derived-doc: design/mock/index.html:615, commit 2428585 (the "Try again" button is in the failed line only),
// :888 (`data-retry` writes the pending value again).
#[test]
fn modes_try_again_only_when_failed() {
    let failed = ModeStatus::Failed {
        requested: ListeningMode::Ambient,
        still: ListeningMode::NoiseCancelling,
    };
    let block = mode_block(ListeningMode::NoiseCancelling, None, true, failed, None);
    let mut h = modes_harness(block, false, dark());
    h.get_by_label("Try again").click();
    h.run_steps(4);
    assert_eq!(h.state(), &[ModesOutcome::TryAgain]);

    for status in [
        ModeStatus::LastKnown,
        ModeStatus::Waiting {
            mode: ListeningMode::Ambient,
        },
        confirmed(ListeningMode::NoiseCancelling),
        ModeStatus::Refused("the device refused".to_owned()),
    ] {
        let block = mode_block(ListeningMode::NoiseCancelling, None, true, status, None);
        let h = modes_harness(block, false, dark());
        assert!(
            h.query_by_label("Try again").is_none(),
            "no Try again outside a failed write"
        );
    }
}

// derived-doc: plan :727 ("every control ... disabled"), review wf4 N1: while the mode cannot be
// changed, the status line's own "Try again" is drawn disabled like the write lines' and a click
// reports nothing.
#[test]
fn modes_try_again_is_disabled_when_the_mode_cannot_change() {
    let failed = ModeStatus::Failed {
        requested: ListeningMode::Ambient,
        still: ListeningMode::NoiseCancelling,
    };
    let block = ModeBlock {
        retry_enabled: false,
        ..mode_block(ListeningMode::NoiseCancelling, None, true, failed, None)
    };
    let mut h = modes_harness(block, false, dark());
    assert!(
        egui_kittest::kittest::NodeT::accesskit_node(&h.get_by_label("Try again")).is_disabled(),
        "the gated Try again is drawn disabled"
    );
    h.get_by_label("Try again").click();
    h.run_steps(4);
    assert_eq!(h.state(), &[], "a disabled Try again reports nothing");
}

// derived-doc: design/mock/index.html:613-616, commit 2428585 (the status line's copy), :272 (`.mode-status.err`
// is --red).
#[test]
fn modes_status_line_says_what_the_view_says() {
    let failed = ModeStatus::Failed {
        requested: ListeningMode::Ambient,
        still: ListeningMode::NoiseCancelling,
    };
    let block = mode_block(ListeningMode::NoiseCancelling, None, true, failed, None);
    let text = block.status_text("Studio Cans");
    for pal in [dark(), light()] {
        let h = modes_harness(block.clone(), false, pal);
        let (color, _, _) = text_named(&h, &text).expect("the status text is drawn");
        assert_eq!(color, pal.red_text);
    }
    let block = mode_block(
        ListeningMode::Ambient,
        None,
        true,
        confirmed(ListeningMode::Ambient),
        None,
    );
    let h = modes_harness(block, false, dark());
    let (color, ..) = text_named(&h, "Ambient Sound · confirmed by the device").unwrap();
    assert_eq!(color, dark().text_2a);
}

// derived-doc: design/mock/index.html:272, commit 2428585 (`.mode-status.err { color: var(--red) }`); the
// mock's buttons take their text colour from the parent (`.btn` sets none), so "Try again" in the
// error line is red too. Task 22 comparison, `headphones.*.failed`.
#[test]
fn modes_try_again_takes_the_error_colour() {
    let failed = ModeStatus::Failed {
        requested: ListeningMode::Ambient,
        still: ListeningMode::NoiseCancelling,
    };
    let block = mode_block(ListeningMode::NoiseCancelling, None, true, failed, None);
    for pal in [dark(), light()] {
        let h = modes_harness(block.clone(), false, pal);
        let (color, _, _) = text_named(&h, "Try again").expect("Try again is drawn");
        assert_eq!(color, pal.red_text);
    }
}

// derived-doc: design/mock/index.html:255-258, commit 2428585 (`.modes`: padding 5, margin 14, border 1 --line,
// --fill), :260 (`.mode` 46 high), :266 (`.mode.on` is --tone with white text), :269 (disabled
// .45), :256 (gap 4, three 1fr columns).
#[test]
fn modes_geometry_and_colours() {
    let pal = dark();
    let block = mode_block(
        ListeningMode::Ambient,
        None,
        true,
        confirmed(ListeningMode::Ambient),
        None,
    );
    let h = modes_harness(block, false, pal);
    let rects = rect_shapes(&h);
    let pill = rects
        .iter()
        .find(|r| r.fill == pal.fill && r.rect.height() == 58.0)
        .expect("the 58 px pill (46 + 2 x 5 + 2 x 1)");
    // 700 wide, less the harness's margin, the group's 1 px border and the 14 px margin, each
    // side.
    let wide = 700.0 - 2.0 * ORIGIN - 2.0 - 28.0;
    assert_eq!(pill.rect.width(), wide);
    assert_eq!(pill.rect.left(), ORIGIN + 1.0 + 14.0);
    assert_eq!(pill.stroke.width, 1.0);
    assert_eq!(pill.stroke.color, pal.line);
    let on: Vec<_> = rects.iter().filter(|r| r.fill == TONE).collect();
    assert_eq!(on.len(), 1, "one segment is on");
    assert_eq!(on[0].rect.height(), 46.0);
    assert!((on[0].rect.width() - (wide - 2.0 - 10.0 - 8.0) / 3.0).abs() < 0.5);
    // The second of three: after the first and a 4 px gap.
    assert!(
        (on[0].rect.left() - (pill.rect.left() + 1.0 + 5.0 + on[0].rect.width() + 4.0)).abs() < 0.5
    );
    let (ink, ..) = text_named(&h, "Ambient Sound").unwrap();
    assert_eq!(ink, pal.on_tone);
    let (ink, ..) = text_named(&h, "Off").unwrap();
    assert_eq!(ink, pal.text_2a);
}

// derived-doc: design/mock/index.html:256, commit 2428585 (`grid-template-columns: repeat(n, 1fr)`, gap 4): the
// segments come from the view model, so four buttons (NC, Wind, Ambient, Off) get four equal
// columns (`minmax(0, 1fr)`); Wind draws `I.wind` (G2, resolved by the owner, 2026-11-30).
#[test]
fn modes_lays_out_four_equal_segments_with_the_wind_icon() {
    let pal = dark();
    let h = modes_harness(four_segments(ListeningMode::NoiseCancelling), false, pal);
    let rects = rect_shapes(&h);
    let pill = rects
        .iter()
        .find(|r| r.fill == pal.fill && r.rect.height() == 58.0)
        .expect("the pill");
    let inner = pill.rect.shrink(1.0 + 5.0);
    let each = (inner.width() - 3.0 * 4.0) / 4.0;
    let on: Vec<_> = rects.iter().filter(|r| r.fill == TONE).collect();
    assert_eq!(on.len(), 1, "one segment is on");
    assert!((on[0].rect.width() - each).abs() < 0.5);
    assert!((on[0].rect.left() - inner.left()).abs() < 0.5);
    let segment = |i: usize| {
        let left = inner.left() + (each + 4.0) * f32::from(u8::try_from(i).unwrap_or(0));
        egui::Rect::from_min_size(Pos2::new(left, inner.top()), vec2(each, 46.0))
    };
    let icons_in = |rect: egui::Rect| {
        shapes(&h)
            .iter()
            .filter(|s| {
                matches!(s, Shape::Mesh(m) if m.texture_id != egui::TextureId::default()
                    && rect.contains_rect(m.calc_bounds()))
            })
            .count()
    };
    assert_eq!(icons_in(segment(0)), 1, "Noise Cancelling has its icon");
    assert_eq!(icons_in(segment(1)), 1, "Wind has its icon (I.wind)");
    assert_eq!(icons_in(segment(2)), 1, "Ambient has its icon");
    assert_eq!(icons_in(segment(3)), 1, "Off has its icon");
    // P0-7 (design/mock/index.html:859, commit 49b3c2b): four modes use the short labels; the full
    // name is the accessible name (checked in tests/layout.rs).
    for (i, label) in ["Noise Cancelling", "Wind", "Ambient", "Off"]
        .into_iter()
        .enumerate()
    {
        let (.., pos) = text_named(&h, label).expect("the label is drawn");
        assert!(segment(i).contains(pos), "{label} sits in its own segment");
    }
}

// derived-doc: design/mock/index.html:609, commit 2428585 (compact Wind label is "Wind"), :611 (`many` when more
// than three modes), CSS `.tray .modes.many .mode svg { display: none }`: the tray draws text only.
#[test]
fn modes_tray_with_four_modes_is_text_only_and_says_wind() {
    let pal = dark();
    let h = modes_harness(four_segments(ListeningMode::NoiseCancelling), true, pal);
    let icons = shapes(&h)
        .iter()
        .filter(|s| matches!(s, Shape::Mesh(m) if m.texture_id != egui::TextureId::default()))
        .count();
    assert_eq!(icons, 0, "no icons with four modes");
    for label in ["Cancel", "Wind", "Ambient", "Off"] {
        assert!(text_named(&h, label).is_some(), "{label}");
    }
    // Three modes keep their icons.
    let nc = ListeningMode::NoiseCancelling;
    let h = modes_harness(mode_block(nc, None, true, confirmed(nc), None), true, pal);
    let icons = shapes(&h)
        .iter()
        .filter(|s| matches!(s, Shape::Mesh(m) if m.texture_id != egui::TextureId::default()))
        .count();
    assert_eq!(icons, 3);
}

// derived-doc: design/mock/index.html:306, commit 49b3c2b (P0-7: `.mode span { min-width: 0;
// white-space: nowrap; overflow: hidden; text-overflow: ellipsis }`): a label that does not fit its
// segment stays on one line and is cut with an ellipsis; it never wraps and never leaves its cell.
// This replaces the old test that pinned two wrapped rows (commit 2428585, :265).
#[test]
fn modes_label_is_one_line_and_cut_inside_a_narrow_segment() {
    let pal = dark();
    let mut svgs = Svgs::default();
    // 330 pt of window: the strip is about 270 pt, so an 80 pt cell cannot hold the long names.
    let h = steady(vec2(330.0, 120.0), (), move |ui, (): &mut ()| {
        group(ui, &pal, |ui| {
            modes(
                ui,
                &four_segments(ListeningMode::NoiseCancelling),
                "Studio Cans",
                TONE,
                false,
                &mut svgs,
                &pal,
            );
        });
    });
    let rows: Vec<(String, usize)> = shapes(&h)
        .into_iter()
        .filter_map(|s| match s {
            Shape::Text(t)
                if t.galley
                    .job
                    .sections
                    .first()
                    .is_some_and(|s| s.format.font_id.size == 13.0) =>
            {
                Some((t.galley.text().to_owned(), t.galley.rows.len()))
            }
            _ => None,
        })
        .collect();
    assert!(!rows.is_empty(), "the labels are drawn");
    for (text, n) in rows {
        assert_eq!(n, 1, "{text:?} is on one line");
    }
    assert!(
        shapes(&h)
            .iter()
            .any(|s| matches!(s, Shape::Text(t) if t.galley.elided)),
        "the label that does not fit ends in an ellipsis"
    );
}

// Two blocks in one `Ui` must not share segment ids: a click in the second yields one pick.
// Regression: the ids were derived from the parent `Ui` id alone, so both blocks answered.
#[test]
fn modes_two_blocks_in_one_ui_answer_only_their_own_clicks() {
    let pal = dark();
    let mut svgs = Svgs::default();
    let nc = ListeningMode::NoiseCancelling;
    let mut h = steady(
        vec2(700.0, 300.0),
        Vec::<ModesOutcome>::new(),
        move |ui, seen: &mut Vec<ModesOutcome>| {
            for _ in 0..2 {
                let block = mode_block(nc, None, true, confirmed(nc), None);
                let out = modes(ui, &block, "Studio Cans", TONE, false, &mut svgs, &pal);
                if out != ModesOutcome::None {
                    seen.push(out);
                }
            }
        },
    );
    h.get_all_by_label("Ambient Sound")
        .nth(1)
        .expect("two blocks, two Ambient segments")
        .click();
    h.run_steps(4);
    assert_eq!(
        h.state().as_slice(),
        &[ModesOutcome::Pick(ListeningMode::Ambient)]
    );
}

/// The compact control at the width the tray gives it. derived-doc: design/mock/index.html:347,
/// :348, :356, commit 2428585: `.tray` 330 less padding 8 each side, `.tray-dev` padding 10 each
/// side, so 294 for `.tray-dev`'s content; `.modes` margin-left 44 leaves a 250 px pill.
fn tray_harness<'a>(block: ModeBlock, pal: Palette) -> Harness<'a, ()> {
    let mut svgs = Svgs::default();
    steady(
        vec2(294.0 + 2.0 * ORIGIN, 80.0),
        (),
        move |ui, (): &mut ()| {
            modes(ui, &block, "Studio Cans", TONE, true, &mut svgs, &pal);
        },
    )
}

fn pending_ambient(block: ModeBlock) -> ModeBlock {
    let buttons = block
        .buttons
        .into_iter()
        .map(|b| ModeButton {
            pending: b.mode == ListeningMode::Ambient,
            ..b
        })
        .collect();
    ModeBlock { buttons, ..block }
}

// Controller ruling 2026-11-30 (NOTES.md, G24): in the tray a pending segment is the dashed outline
// and its label, no spinner. At the real 250 px pill a segment is (250 - 2 x 4 - 6) / 4 = 59 px
// (four modes, text only) or (242 - 4) / 3 = 79.3 px (three), and "Ambient" (11 px, 600, about
// 44 px) must stay on one row in it.
#[test]
fn tray_pending_segment_keeps_its_label_unbroken_at_the_real_width() {
    let nc = ListeningMode::NoiseCancelling;
    let three = mode_block(nc, None, true, confirmed(nc), None);
    for block in [three, four_segments(nc)] {
        let n = block.buttons.len();
        let h = tray_harness(pending_ambient(block), dark());
        let pill = rect_shapes(&h)
            .into_iter()
            .find(|r| r.rect.height() == 38.0)
            .expect("the 250 px pill (30 + 2 x 3 + 2 x 1 = 38)");
        assert_eq!(pill.rect.width(), 250.0, "{n} modes");
        let rows = shapes(&h)
            .into_iter()
            .find_map(|s| match s {
                Shape::Text(t) if t.galley.text() == "Ambient" => Some(t.galley.rows.len()),
                _ => None,
            })
            .expect("the label");
        assert_eq!(rows, 1, "{n} modes: Ambient breaks");
    }
}

// The tray's pending segment draws no spinner: with the icon and label centred (three modes), the
// icon starts where icon + gap + label centred in the segment put it.
#[test]
fn tray_pending_segment_has_no_spinner() {
    let nc = ListeningMode::NoiseCancelling;
    let h = tray_harness(
        pending_ambient(mode_block(nc, None, true, confirmed(nc), None)),
        dark(),
    );
    let (.., label) = text_named(&h, "Ambient").expect("the label");
    let width = shapes(&h)
        .into_iter()
        .find_map(|s| match s {
            Shape::Text(t) if t.galley.text() == "Ambient" => Some(t.galley.rect.width()),
            _ => None,
        })
        .expect("label width");
    // Segment 2 of 3: left = pill.left + 4 + 79.33 + 2, width 79.33.
    let each = (250.0 - 8.0 - 4.0) / 3.0;
    let left = ORIGIN + 44.0 + 4.0 + each + 2.0;
    let total = 15.0 + 3.0 + width;
    let want_icon_left = left + (each - total) / 2.0;
    let icon = shapes(&h).into_iter().find_map(|s| match s {
        Shape::Mesh(m)
            if m.texture_id != egui::TextureId::default()
                && (m.calc_bounds().left() - want_icon_left).abs() < 1.0 =>
        {
            Some(())
        }
        _ => None,
    });
    assert!(
        icon.is_some(),
        "icon at {want_icon_left}; label at {label:?}"
    );
}

// derived-doc: design/mock/index.html:618, commit 2428585 (the switch has `pending` only for its own
// write, `.switch.pending`): a mode write in flight does not dim "Focus on voice", but a click on it
// sends nothing (rule A5, one write at a time).
#[test]
fn modes_voice_switch_is_pending_only_for_its_own_write() {
    let pal = dark();
    let ambient = ListeningMode::Ambient;
    let track_fill = |h: &Harness<'_, Vec<ModesOutcome>>| {
        rect_shapes(h)
            .iter()
            .find(|r| r.rect.size() == vec2(size::SWITCH_WIDTH, size::SWITCH_HEIGHT))
            .map(|r| r.fill)
    };
    let calm = mode_block(
        ambient,
        None,
        true,
        confirmed(ambient),
        Some(ambient_view(true, false)),
    );
    let calm = track_fill(&modes_harness(calm, false, pal));
    let busy = mode_block(
        ambient,
        Some(ListeningMode::Off),
        true,
        ModeStatus::Waiting {
            mode: ListeningMode::Off,
        },
        Some(ambient_view(true, false)),
    );
    let mut h = modes_harness(busy, false, pal);
    assert_eq!(
        track_fill(&h),
        calm,
        "the switch is not dimmed by a mode write"
    );
    h.get_by_role(Role::CheckBox).click();
    h.run_steps(4);
    assert!(h.state().is_empty(), "and a click on it sends nothing");
    // Its own write dims it.
    let own = mode_block(
        ambient,
        None,
        true,
        confirmed(ambient),
        Some(AmbientView {
            pending: AmbientPending::Voice,
            ..ambient_view(true, false)
        }),
    );
    assert_ne!(track_fill(&modes_harness(own, false, pal)), calm);
}

// An ambient level the control cannot represent is not drawn as a made-up number: no value, and
// the slider is disabled (rules A1 and A2). The protocol allows 0 where the mock's range starts at
// 1 (G25); the control shows the level it is given.
#[test]
fn modes_unrepresentable_ambient_level_shows_no_value_and_disables_the_slider() {
    let pal = dark();
    let ambient = ListeningMode::Ambient;
    let block = mode_block(
        ambient,
        None,
        true,
        confirmed(ambient),
        Some(AmbientView {
            level: 200,
            ..ambient_view(true, false)
        }),
    );
    let mut h = modes_harness(block, false, pal);
    let numbers: Vec<_> = texts(&h)
        .into_iter()
        .filter(|(t, ..)| !t.is_empty() && t.chars().all(|c| c.is_ascii_digit()))
        .collect();
    assert!(numbers.is_empty(), "no value is shown: {numbers:?}");
    h.key_press(Key::ArrowRight);
    h.run_steps(3);
    assert_eq!(h.state().len(), 0, "the slider sent nothing");
    assert!(
        egui_kittest::kittest::NodeT::accesskit_node(&h.get_by_role(Role::Slider)).is_disabled()
    );
}

// derived-doc: design/mock/index.html:266, commit 2428585 (`.mode.on { box-shadow: 0 6px 20px ... }`
// applies unchanged to the 30 px tray segment). egui's blurred rectangle cannot fade over more than
// its smallest side: past that it draws fan artefacts at the corners (review I1). So no rectangle
// drawn for a segment may ask for more blur than the segment is high.
#[test]
fn modes_compact_on_segment_never_over_blurs_its_shadow() {
    for pal in [dark(), light()] {
        let nc = ListeningMode::NoiseCancelling;
        let h = modes_harness(mode_block(nc, None, true, confirmed(nc), None), true, pal);
        for shape in shapes(&h) {
            if let Shape::Rect(r) = shape {
                let side = r.rect.width().min(r.rect.height());
                assert!(
                    r.blur_width <= side - 0.1,
                    "blur {} on a rect {side} px thick",
                    r.blur_width
                );
            }
        }
    }
}

// The shadow of a caster smaller than its blur still fades over the whole penumbra, like the big
// one: its mesh reaches the same hull (CSS blur 20 each side, offset y 6) and never leaves it.
#[test]
fn css_shadow_shapes_cover_the_hull_for_small_and_large_casters() {
    use dc_app::paint::shadow::css_shadow_shapes;
    use egui::epaint::{TessellationOptions, Tessellator};
    for height in [30.0_f32, 46.0] {
        let rect = egui::Rect::from_min_size(Pos2::new(100.0, 100.0), vec2(80.0, height));
        let shapes = css_shadow_shapes(
            rect,
            egui::CornerRadius::same(15),
            0.0,
            6.0,
            20.0,
            Color32::from_black_alpha(100),
        );
        let mut mesh = egui::Mesh::default();
        let mut t = Tessellator::new(1.0, TessellationOptions::default(), [1, 1], vec![]);
        for shape in shapes {
            t.tessellate_shape(shape, &mut mesh);
        }
        let hull = rect.translate(vec2(0.0, 6.0)).expand(20.0);
        let b = mesh.calc_bounds();
        assert!(
            hull.expand(1.0).contains_rect(b),
            "{height}: {b:?} leaves {hull:?}"
        );
        assert!(
            b.expand(2.0).contains_rect(hull),
            "{height}: {b:?} stops short of {hull:?}"
        );
    }
}

// derived-doc: design/mock/index.html:269, commit 2428585 (`.mode:disabled { opacity: .45 }`): 255 x .45 = 114.75,
// so alpha 115.
#[test]
fn modes_disabled_buttons_are_dimmed_to_45_percent() {
    let block = mode_block(
        ListeningMode::NoiseCancelling,
        None,
        false,
        ModeStatus::LastKnown,
        None,
    );
    let h = modes_harness(block, false, dark());
    // The segment's fill is the tone at alpha 115 (the shadow under it is fainter).
    let want = Color32::from_rgba_unmultiplied(TONE.r(), TONE.g(), TONE.b(), 115);
    let on = rect_shapes(&h)
        .into_iter()
        .find(|r| r.rect.height() == 46.0 && r.fill.a() == 115)
        .expect("the on segment");
    assert_eq!(on.fill.a(), 115);
    for (got, expect) in [
        (on.fill.r(), want.r()),
        (on.fill.g(), want.g()),
        (on.fill.b(), want.b()),
    ] {
        assert!(got.abs_diff(expect) <= 1, "{:?} is not {want:?}", on.fill);
    }
}

// derived-doc: design/mock/index.html:267-268, commit 2428585 (`.mode.pending`: a 2 px dashed outline in --tone,
// and a spinner in --tone), :609 (the pending button shows the spinner before the icon).
#[test]
fn modes_pending_segment_has_a_dashed_outline_and_a_spinner() {
    let waiting = ModeStatus::Waiting {
        mode: ListeningMode::Ambient,
    };
    let pending = mode_block(
        ListeningMode::NoiseCancelling,
        Some(ListeningMode::Ambient),
        true,
        waiting,
        None,
    );
    let h = modes_harness(pending, false, dark());
    let outline = |h: &Harness<'_, Vec<ModesOutcome>>| {
        shapes(h)
            .iter()
            .filter(|s| match s {
                Shape::LineSegment { stroke, .. } => stroke.width == 2.0 && stroke.color == TONE,
                Shape::Path(p) => {
                    matches!(&p.stroke, egui::epaint::PathStroke { width, .. } if *width == 2.0)
                }
                _ => false,
            })
            .count()
    };
    assert!(outline(&h) > 10, "a dashed outline and the spinner arc");
    let block = mode_block(
        ListeningMode::NoiseCancelling,
        None,
        true,
        confirmed(ListeningMode::NoiseCancelling),
        None,
    );
    let h = modes_harness(block, false, dark());
    assert_eq!(outline(&h), 0, "nothing pending draws neither");
}

// derived-doc: design/mock/index.html:609, commit 2428585 (compact labels "Cancel" and "Ambient"), :611 (compact
// returns the buttons only), :356-358 (`.tray .modes`: margin 8 0 6 44, padding 3; `.mode` 30 high).
#[test]
fn compact_modes_are_the_tray_size_with_short_labels_and_no_status() {
    let block = mode_block(
        ListeningMode::NoiseCancelling,
        None,
        true,
        confirmed(ListeningMode::NoiseCancelling),
        Some(ambient_view(true, false)),
    );
    let pal = dark();
    let mut h = modes_harness(block, true, pal);
    let pill = rect_shapes(&h)
        .into_iter()
        .find(|r| r.fill == pal.fill)
        .expect("the pill");
    assert_eq!(pill.rect.height(), 30.0 + 2.0 * 3.0 + 2.0);
    assert_eq!(pill.rect.left(), ORIGIN + 44.0);
    assert_eq!(pill.rect.top(), ORIGIN + 8.0);
    for label in ["Cancel", "Ambient", "Off"] {
        assert!(text_named(&h, label).is_some(), "{label}");
    }
    assert!(text_named(&h, "Noise Cancelling").is_none());
    assert!(
        texts(&h).iter().all(|(t, ..)| !t.contains("confirmed")),
        "no status line in the tray"
    );
    assert!(h.query_by_label("Focus on voice").is_none(), "no extra");
    click_mode(&mut h, "Ambient Sound");
    assert_eq!(h.state(), &[ModesOutcome::Pick(ListeningMode::Ambient)]);
}

// derived-doc: design/mock/index.html:618, commit 2428585 (the extra: "Ambient level" with the value, and the
// "Focus on voice" row with its sub line), :273-275 (`.slider-row`).
#[test]
fn ambient_extra_reports_the_level_and_the_voice_switch() {
    let block = mode_block(
        ListeningMode::Ambient,
        None,
        true,
        confirmed(ListeningMode::Ambient),
        Some(ambient_view(true, false)),
    );
    let pal = dark();
    let mut h = modes_harness(block, false, pal);
    let (ink, ..) = text_named(&h, "Ambient level").expect("the label");
    assert_eq!(ink, pal.text_2a);
    assert!(text_named(&h, "2").is_some(), "the confirmed level");
    assert!(text_named(&h, "Lets voices through, keeps other noise down").is_some());
    h.get_by_role(Role::CheckBox).click();
    h.run_steps(4);
    assert_eq!(h.state(), &[ModesOutcome::Voice]);
    h.get_by_role(Role::Slider).focus();
    h.run_steps(2);
    h.key_press(Key::ArrowRight);
    h.run_steps(4);
    assert_eq!(
        h.state().last(),
        Some(&ModesOutcome::Ambient(RangeOutcome::Released(3))),
        "the level is 1 to 20, and a key press moves it by one"
    );
}

// derived-doc: design/mock/index.html:618, commit 2428585 (the extra is drawn only for Ambient Sound).
#[test]
fn no_extra_without_the_ambient_view() {
    let block = mode_block(
        ListeningMode::Off,
        None,
        true,
        confirmed(ListeningMode::Off),
        None,
    );
    let h = modes_harness(block, false, dark());
    assert!(h.query_by_label("Ambient level").is_none());
    assert!(h.query_by_role(Role::Slider).is_none());
}

// ---- Battery ----

fn part(label: &str, percent: Option<u8>, charging: bool, level: Level) -> BatteryView {
    let note = match (percent, charging) {
        (None, _) => Some("the device did not reply".to_owned()),
        (Some(_), true) => Some("charging".to_owned()),
        (Some(_), false) => None,
    };
    BatteryView {
        label: label.to_owned(),
        percent,
        word: None,
        charging,
        level,
        note,
    }
}

fn batteries_harness<'a>(parts: Vec<BatteryView>, width: f32, pal: Palette) -> Harness<'a> {
    let mut svgs = Svgs::default();
    harness(vec2(width, 200.0), (), move |ui, ()| {
        batteries(ui, &parts, &mut svgs, &pal);
    })
    .into_unit()
}

/// The y of the baseline of the text `text`.
fn baseline(h: &Harness<'_>, text: &str) -> f32 {
    shapes(h)
        .iter()
        .find_map(|s| match s {
            Shape::Text(t) if t.galley.text() == text => {
                let row = t.galley.rows.first()?;
                let glyph = row.glyphs.first()?;
                Some(t.pos.y + row.pos.y + glyph.pos.y)
            }
            _ => None,
        })
        .unwrap_or(f32::NAN)
}

/// The meshes drawn with vertex colours only (a gradient), not with a texture.
fn gradients<S>(h: &Harness<'_, S>) -> usize {
    shapes(h)
        .iter()
        .filter(|s| matches!(s, Shape::Mesh(m) if m.texture_id == egui::TextureId::default()))
        .count()
}

fn meshes<S>(h: &Harness<'_, S>) -> usize {
    shapes(h)
        .iter()
        .filter(|s| matches!(s, Shape::Mesh(_)))
        .count()
}

// derived-doc: design/mock/index.html:229, commit 2428585 (`.batt { flex: 1; max-width: 150px }`), :228
// (`.batteries { gap: 14px }`, margin-top 10), :230-231 (the numeral 40 px, weight 300, then the
// `%` 17 px, weight 500, --text-2, baseline aligned), :234-235 (`.batt-bar` 5 px, radius 3,
// --fill-2, the fill is --green and as wide as the percent), :239 (`.batt-label` --text-2).
#[test]
fn batteries_numerals_bar_and_label() {
    for pal in [dark(), light()] {
        let parts = vec![
            part("Left", Some(72), false, Level::Ok),
            part("Right", Some(61), false, Level::Ok),
        ];
        let h = batteries_harness(parts, 700.0, pal);
        let (ink, weight, pos) = text_named(&h, "72").expect("the numeral");
        assert_eq!((ink, weight), (pal.text, 300.0));
        let left = pos.x;
        let (ink, weight, _) = text_named(&h, "%").expect("the unit");
        assert_eq!((ink, weight), (pal.text_2a, 500.0));
        assert!((baseline(&h, "72") - baseline(&h, "%")).abs() < 0.5);
        // Two parts: 150 wide each, 14 apart.
        let (_, _, right) = text_named(&h, "61").unwrap();
        assert_eq!(right.x - left, 150.0 + 14.0);
        let rects = rect_shapes(&h);
        let tracks: Vec<_> = rects.iter().filter(|r| r.fill == pal.fill_2).collect();
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].rect.size(), vec2(150.0, 5.0));
        let fills: Vec<_> = rects.iter().filter(|r| r.fill == pal.green).collect();
        assert_eq!(fills.len(), 2);
        assert!((fills[0].rect.width() - 0.72 * 150.0).abs() < 0.01);
        assert_eq!(fills[0].rect.height(), 5.0);
        assert_eq!(fills[0].rect.left(), tracks[0].rect.left());
        let (ink, ..) = text_named(&h, "Left").expect("the label");
        assert_eq!(ink, pal.text_2a);
        // The numeral, then the bar 10 px under its 40 px line, then the label 7 px under the bar.
        // The numeral is drawn 4 px above its line box (`line-height: 1` is 8 px shorter than
        // the font's own line: half-leading, design/mock/index.html:230), so its origin is 4 px
        // above the line's top; Task 22 comparison, `headphones.dark` (the ink rows match the mock).
        assert_eq!(tracks[0].rect.top() - pos.y, 40.0 + 10.0 + 4.0);
        let (_, _, label) = text_named(&h, "Left").unwrap();
        assert_eq!(label.y - tracks[0].rect.bottom(), 7.0);
    }
}

// derived-doc: design/mock/index.html:229, commit 2428585 (`flex: 1`): the parts share the width when it is under
// 2 x 150 + 14.
#[test]
fn batteries_share_a_narrow_width() {
    let parts = vec![
        part("Left", Some(72), false, Level::Ok),
        part("Right", Some(61), false, Level::Ok),
    ];
    let h = batteries_harness(parts, 200.0, dark());
    let tracks: Vec<_> = rect_shapes(&h)
        .into_iter()
        .filter(|r| r.fill == dark().fill_2)
        .collect();
    // The harness's panel has 8 points of margin on each side.
    assert_eq!(tracks[0].rect.width(), (200.0 - 16.0 - 14.0) / 2.0);
}

// derived-doc: design/mock/index.html:236-238, commit 2428585 (`mid` --orange, `low` --red, `old` --text-3), :554
// (15 and 30 are the thresholds, which the view model applies).
#[test]
fn battery_bar_colours() {
    let pal = dark();
    for (level, color) in [
        (Level::Ok, pal.green),
        (Level::Mid, pal.orange),
        (Level::Low, pal.red),
        (Level::Old, pal.text_3),
    ] {
        let h = batteries_harness(vec![part("Left", Some(50), false, level)], 700.0, pal);
        let fills: Vec<_> = rect_shapes(&h)
            .into_iter()
            .filter(|r| r.fill != pal.fill_2 && r.rect.height() == 5.0)
            .collect();
        assert_eq!(fills.len(), 1, "{level:?}");
        assert_eq!(fills[0].fill, color, "{level:?}");
        assert_eq!(fills[0].rect.width(), 75.0);
    }
}

// derived-doc: design/mock/index.html:240, commit 2428585 (`.batt.stale .batt-num { color: var(--text-2) }`).
#[test]
fn old_numerals_are_text_2() {
    let pal = dark();
    let h = batteries_harness(vec![part("Left", Some(50), false, Level::Old)], 700.0, pal);
    let (ink, ..) = text_named(&h, "50").unwrap();
    assert_eq!(ink, pal.text_2a);
}

// derived-doc: design/mock/index.html:556-558, commit 2428585 (unknown: "—", `.unknown` is --text-3, an empty bar,
// the label with " · " and why), rule A1 (unknown is not 0%). The reason is the view's note:
// dc-core reading.rs:54 (`NoReply`, "the device did not reply").
#[test]
fn battery_unknown_draws_dash() {
    for pal in [dark(), light()] {
        let h = batteries_harness(vec![part("Case", None, false, Level::Ok)], 700.0, pal);
        let (ink, weight, _) = text_named(&h, "—").expect("a dash");
        assert_eq!((ink, weight), (pal.text_3a, 300.0));
        assert!(
            texts(&h)
                .iter()
                .all(|(t, ..)| !t.starts_with('0') && t != "%"),
            "no 0 and no unit for an unknown charge"
        );
        let rects = rect_shapes(&h);
        assert_eq!(
            rects.iter().filter(|r| r.rect.height() == 5.0).count(),
            1,
            "the empty track only, no fill"
        );
        assert!(text_named(&h, "Case · the device did not reply").is_some());
    }
    // An unknown charge on an old reading is --text-2, as the mock's more specific rule says.
    let pal = dark();
    let h = batteries_harness(vec![part("Case", None, false, Level::Old)], 700.0, pal);
    let (ink, ..) = text_named(&h, "—").unwrap();
    assert_eq!(ink, pal.text_2a);
}

// derived-doc: design/mock/index.html:232, commit 2428585 (the bolt, 16 px, --green, beside the numeral), :558
// (" · charging").
#[test]
fn charging_draws_the_bolt_and_says_so() {
    let with = batteries_harness(vec![part("Left", Some(40), true, Level::Ok)], 700.0, dark());
    assert_eq!(meshes(&with), 1);
    assert!(text_named(&with, "Left · charging").is_some());
    let without = batteries_harness(
        vec![part("Left", Some(40), false, Level::Ok)],
        700.0,
        dark(),
    );
    assert_eq!(meshes(&without), 0);
    assert!(text_named(&without, "Left").is_some());
}

fn mini_harness<'a>(parts: Vec<BatteryView>, stale: bool, pal: Palette) -> Harness<'a> {
    harness(vec2(400.0, 100.0), (), move |ui, ()| {
        mini_batteries(ui, &parts, stale, &pal);
    })
    .into_unit()
}

// derived-doc: design/mock/index.html:298, commit 2428585 (`gap: 12px`, margin-top 9), :299 (`.mb` gap 5), :300
// (`.mb-bar` 24 x 11, radius 4, border 1.5 --text-3, padding 1), :301 (the cap 2 x 3 at right
// -4, top 2.5), :302 (the fill is 100% of the padding box, radius 2, --green), :305 (`strong`
// is --text, 600), :564 (the first letter of the part before its value when there are several;
// the trailing space of the template is dropped between flex items).
#[test]
fn mini_batteries_bar_cap_and_text() {
    for pal in [dark(), light()] {
        let parts = vec![
            part("Left", Some(64), false, Level::Ok),
            part("Right", Some(61), false, Level::Ok),
        ];
        let h = mini_harness(parts, false, pal);
        let rects = rect_shapes(&h);
        let bars: Vec<_> = rects
            .iter()
            .filter(|r| r.rect.size() == vec2(24.0, 11.0))
            .collect();
        assert_eq!(bars.len(), 2);
        assert_eq!(bars[0].stroke.width, 1.5);
        assert_eq!(bars[0].stroke.color, pal.text_3);
        assert_eq!(bars[0].corner_radius, egui::CornerRadius::same(4));
        // The 9 px margin, then the bar centred on the text row (`align-items: center`).
        let (_, _, value) = text_named(&h, "64%").expect("the value");
        assert!(bars[0].rect.top() >= 8.0 + 9.0);
        assert!((bars[0].rect.center().y - (value.y + 7.5)).abs() < 2.0);
        let fills: Vec<_> = rects.iter().filter(|r| r.fill == pal.green).collect();
        assert_eq!(fills.len(), 2);
        // 24 less the 1.5 border and 1 padding of each side.
        assert!((fills[0].rect.width() - 0.64 * 19.0).abs() < 0.01);
        assert_eq!(fills[0].rect.height(), 6.0);
        let caps: Vec<_> = rects
            .iter()
            .filter(|r| r.rect.size() == vec2(2.0, 3.0))
            .collect();
        assert_eq!(caps.len(), 2);
        assert_eq!(caps[0].fill, pal.text_3);
        // Its right edge is 4 px past the padding box, 2.5 past the bar.
        assert_eq!(caps[0].rect.right(), bars[0].rect.right() + 2.5);
        assert_eq!(caps[0].rect.top(), bars[0].rect.top() + 1.5 + 2.5);
        let (ink, weight, _) = text_named(&h, "64%").unwrap();
        assert_eq!((ink, weight), (pal.text, 600.0));
        let (ink, weight, _) = text_named(&h, "L").unwrap();
        assert_eq!((ink, weight), (pal.text_2a, 400.0));
        // The second part starts after the first, its text, and 12 px.
        let (_, _, second) = text_named(&h, "R").unwrap();
        let (_, _, first) = text_named(&h, "L").unwrap();
        assert!(second.x > first.x + 24.0 + 12.0);
    }
}

// derived-doc: design/mock/index.html:790-795 `mini()`, commit 49b3c2b and NOTES "Unknown parts":
// with several parts an unknown bud is a muted "R —" with no empty outline and the name "Right
// battery not reported"; the unknown case is left out; every pill has an accessible name.
#[test]
fn mini_battery_unknown_bud_is_a_muted_letter_and_a_dash() {
    let pal = dark();
    let parts = vec![
        part("Left", Some(64), false, Level::Ok),
        part("Right", None, false, Level::Ok),
    ];
    let h = mini_harness(parts, false, pal);
    assert!(text_named(&h, "R —").is_some());
    assert_eq!(
        rect_shapes(&h)
            .iter()
            .filter(|r| r.rect.size() == vec2(24.0, 11.0))
            .count(),
        1,
        "only the known bud has a bar"
    );
    assert!(h.query_by_label("Left 64%").is_some());
    assert!(h.query_by_label("Right battery not reported").is_some());
}

#[test]
fn mini_battery_of_one_part_has_no_letter() {
    let h = mini_harness(
        vec![part("Headphones", Some(72), false, Level::Ok)],
        false,
        dark(),
    );
    assert!(texts(&h).iter().all(|(t, ..)| t != "H"));
    assert!(text_named(&h, "72%").is_some());
}

// derived-doc: design/mock/index.html:792, commit 49b3c2b and NOTES "Unknown parts" (an unknown
// part is a muted "Battery —" for a single part, no empty outline), :306 (`b.old` is --text-3),
// :307 (`.minibatt.stale .mb strong` is --text-2, 500).
#[test]
fn mini_battery_unknown_and_stale() {
    let pal = dark();
    let h = mini_harness(vec![part("Case", None, false, Level::Ok)], false, pal);
    assert!(text_named(&h, "Battery —").is_some());
    assert_eq!(
        rect_shapes(&h)
            .iter()
            .filter(|r| r.rect.size() == vec2(24.0, 11.0))
            .count(),
        0,
        "no empty outline"
    );
    assert!(h.query_by_label("Battery not reported").is_some());
    let h = mini_harness(vec![part("Left", Some(64), false, Level::Ok)], true, pal);
    let (ink, weight, _) = text_named(&h, "64%").unwrap();
    assert_eq!((ink, weight), (pal.text_2a, 500.0));
    let fills: Vec<_> = rect_shapes(&h)
        .into_iter()
        .filter(|r| r.fill == pal.text_3 && r.rect.height() == 6.0)
        .collect();
    assert_eq!(fills.len(), 1, "an old fill is --text-3");
    // A part that is old on a live link is old too.
    let h = mini_harness(vec![part("Left", Some(64), false, Level::Old)], false, pal);
    let (ink, ..) = text_named(&h, "64%").unwrap();
    assert_eq!(ink, pal.text_2a);
}

// ---- Ring ----

fn ring_harness<'a>(view: RingView, pal: Palette) -> Harness<'a> {
    harness(vec2(60.0, 60.0), (), move |ui, ()| {
        ring(ui.painter(), egui::pos2(30.0, 30.0), &view, &pal);
    })
    .into_unit()
}

fn ring_view(percent: Option<u8>, color: RingColor, dashed: bool) -> RingView {
    RingView {
        percent,
        color,
        dashed,
    }
}

// derived-doc: design/mock/index.html:768-772, commit 2428585 (r 18.5, stroke 2.5, the track --fill-2, the arc
// from 12 o'clock clockwise, `stroke-dashoffset = c x (1 - p / 100)`, round caps; red at 15 or
// less, orange at 30 or less, green, `--text-3` when not live).
#[test]
fn ring_arc_starts_at_twelve_and_runs_clockwise() {
    let pal = dark();
    let h = ring_harness(ring_view(Some(50), RingColor::Orange, false), pal);
    let circles: Vec<_> = shapes(&h)
        .into_iter()
        .filter_map(|s| match s {
            Shape::Circle(c) if c.radius == 18.5 => Some(c),
            _ => None,
        })
        .collect();
    assert_eq!(circles.len(), 1, "the track");
    assert_eq!(circles[0].stroke.width, 2.5);
    assert_eq!(circles[0].stroke.color, pal.fill_2);
    assert_eq!(circles[0].center, egui::pos2(30.0, 30.0));
    let arc = shapes(&h)
        .into_iter()
        .find_map(|s| match s {
            Shape::Path(p) if p.stroke.width == 2.5 => Some(p),
            _ => None,
        })
        .expect("the arc");
    let first = arc.points[0];
    let last = arc.points[arc.points.len() - 1];
    assert!(
        (first - egui::pos2(30.0, 30.0 - 18.5)).length() < 0.01,
        "12 o'clock: {first:?}"
    );
    assert!(
        (last - egui::pos2(30.0, 30.0 + 18.5)).length() < 0.05,
        "half way round: {last:?}"
    );
    assert!(arc.points[1].x > first.x, "clockwise on screen");
    for p in &arc.points {
        assert!(((*p - egui::pos2(30.0, 30.0)).length() - 18.5).abs() < 0.05);
    }
}

#[test]
fn ring_colours_follow_the_view() {
    let pal = dark();
    for (color, expect) in [
        (RingColor::Green, pal.green),
        (RingColor::Orange, pal.orange),
        (RingColor::Red, pal.red),
        (RingColor::Grey, pal.text_3),
    ] {
        let h = ring_harness(ring_view(Some(40), color, false), pal);
        let found = shapes(&h).into_iter().any(|s| match s {
            Shape::Path(p) => {
                matches!(&p.stroke.color, egui::epaint::ColorMode::Solid(c) if *c == expect)
            }
            _ => false,
        });
        assert!(found, "{color:?}");
    }
}

// derived-doc: design/mock/index.html:772, commit 2428585 (`stroke-dasharray="2.5 3.5"` on the track when nothing
// is known) and :774 (no arc then).
#[test]
fn ring_with_nothing_known_is_a_dashed_track_without_an_arc() {
    let pal = dark();
    let h = ring_harness(ring_view(None, RingColor::Grey, true), pal);
    let all = shapes(&h);
    assert!(
        !all.iter().any(|s| matches!(s, Shape::Circle(_))),
        "a dashed track is not a full circle"
    );
    let dashes: Vec<_> = all
        .iter()
        .filter(|s| matches!(s, Shape::Path(_) | Shape::LineSegment { .. }))
        .collect();
    // 2 pi x 18.5 = 116.2 long, one dash and gap per 6.
    assert!((19..=20).contains(&dashes.len()), "{}", dashes.len());
}

// ---- Nav item ----

fn nav(sub: NavSub, dim: bool, charging: bool, ring: RingView) -> NavItem {
    NavItem {
        id: dc_core::DeviceId::from_bytes([1; 16]),
        name: "Studio Cans".to_owned(),
        sub,
        art: Art::Headphones,
        ring,
        charging,
        dim,
        tone: if dim {
            dc_app::theme::tokens::OFF_TONE
        } else {
            TONE
        },
    }
}

fn status() -> NavSub {
    NavSub::Status {
        percent: Some(72),
        what: "Noise Cancelling".to_owned(),
    }
}

fn nav_harness<'a>(item: NavItem, active: bool, pal: Palette) -> Harness<'a, Vec<()>> {
    let mut svgs = Svgs::default();
    harness(
        vec2(256.0, 120.0),
        Vec::new(),
        move |ui, clicks: &mut Vec<()>| {
            ui.add_space(20.0);
            if nav_item(ui, &mut svgs, &item, active, &pal).clicked() {
                clicks.push(());
            }
        },
    )
}

// derived-doc: design/mock/index.html:100, commit 2428585 (min-height 52, padding 6 10 6 7, gap 11), :108 (avatar
// 40), :111-112 (chip 30, tone 26%), :117-120 (name 13.5 / 600, sub 11.5, `b` 600 --text), :121
// (`.warn` is --orange).
#[test]
fn nav_item_layout_and_text() {
    for pal in [dark(), light()] {
        let ring_view = ring_view(Some(72), RingColor::Green, false);
        let mut h = nav_harness(nav(status(), false, false, ring_view), false, pal);
        let (ink, weight, name) = text_named(&h, "Studio Cans").unwrap();
        assert_eq!((ink, weight), (pal.text, 600.0));
        // 7 + 40 + 11 from the left.
        assert_eq!(name.x, ORIGIN + 7.0 + 40.0 + 11.0);
        let (ink, weight, _) = text_named(&h, "72%").unwrap();
        assert_eq!((ink, weight), (pal.text, 600.0));
        let (ink, weight, _) = text_named(&h, " · Noise Cancelling").unwrap();
        assert_eq!((ink, weight), (pal.text_2a, 400.0));
        let node = h.get_by_label("Studio Cans, 72% · Noise Cancelling");
        let rect = node.rect();
        assert_eq!(rect.height(), 52.0);
        assert_eq!(rect.width(), 256.0 - 2.0 * ORIGIN);
        let chip = shapes(&h)
            .into_iter()
            .find_map(|s| match s {
                Shape::Circle(c) if c.radius == 15.0 => Some(c),
                _ => None,
            })
            .expect("the 30 px chip");
        assert_eq!(chip.fill, mix(TONE, 26, Mix::Transparent));
        assert_eq!(
            chip.center,
            egui::pos2(ORIGIN + 7.0 + 20.0, ORIGIN + 20.0 + 26.0)
        );
        node.click();
        h.run();
        assert_eq!(h.state().len(), 1);
    }
}

// derived-doc: design/mock/index.html:121, commit 2428585 (`.nav-sub.warn { color: var(--orange) }`), :786.
#[test]
fn nav_item_warning_line_is_orange() {
    let pal = dark();
    let h = nav_harness(
        nav(
            NavSub::Warn("Link lost at 14:29".to_owned()),
            true,
            false,
            ring_view(Some(72), RingColor::Grey, false),
        ),
        false,
        pal,
    );
    let (ink, weight, _) = text_named(&h, "Link lost at 14:29").unwrap();
    assert_eq!((ink, weight), (pal.orange_text, 400.0));
}

// derived-doc: design/mock/index.html:123-124, commit 2428585 (`.nav-item.dim`: the name and the `b` are --text-2,
// weight 500), :788 (the chip takes the grey tone).
#[test]
fn dim_nav_item_is_grey_and_lighter() {
    let pal = dark();
    let h = nav_harness(
        nav(
            status(),
            true,
            false,
            ring_view(Some(72), RingColor::Grey, false),
        ),
        false,
        pal,
    );
    let (ink, weight, _) = text_named(&h, "Studio Cans").unwrap();
    assert_eq!((ink, weight), (pal.text_2a, 500.0));
    let (ink, weight, _) = text_named(&h, "72%").unwrap();
    assert_eq!((ink, weight), (pal.text_2a, 500.0));
}

// derived-doc: design/mock/index.html:782, commit 2428585 (the unknown percent is "—" in the `b`).
#[test]
fn nav_item_unknown_percent_is_a_dash() {
    let h = nav_harness(
        nav(
            NavSub::Status {
                percent: None,
                what: "Noise Cancelling".to_owned(),
            },
            false,
            false,
            ring_view(None, RingColor::Grey, true),
        ),
        false,
        dark(),
    );
    assert!(text_named(&h, "—").is_some());
}

// derived-doc: design/mock/index.html:115-116, commit 2428585 (`.bolt`: 15 px --green circle at right -1 bottom
// -1 of the avatar, a white 10 px bolt).
#[test]
fn charging_nav_item_has_the_bolt_badge() {
    let pal = dark();
    let ring_view = ring_view(Some(72), RingColor::Green, false);
    let with = nav_harness(nav(status(), false, true, ring_view), false, pal);
    let bolt = shapes(&with)
        .into_iter()
        .find_map(|s| match s {
            Shape::Circle(c) if c.radius == 7.5 => Some(c),
            _ => None,
        })
        .expect("the bolt badge");
    assert_eq!(bolt.fill, pal.green_text);
    assert_eq!(
        bolt.center,
        egui::pos2(
            ORIGIN + 7.0 + 40.0 + 1.0 - 7.5,
            ORIGIN + 20.0 + 6.0 + 40.0 + 1.0 - 7.5
        )
    );
    let without = nav_harness(nav(status(), false, false, ring_view), false, pal);
    assert!(
        !shapes(&without)
            .iter()
            .any(|s| matches!(s, Shape::Circle(c) if c.radius == 7.5))
    );
}

// derived-doc: design/mock/index.html:104-107, commit 2428585 (`.nav-item.active`: a 100deg gradient of the tone
// 30% to 12% and an inset 1 px ring of the tone at 38%), :103 (hover is --fill).
#[test]
fn active_nav_item_has_the_tone_gradient_and_ring() {
    let pal = dark();
    let ring_view = ring_view(Some(72), RingColor::Green, false);
    let active = nav_harness(nav(status(), false, false, ring_view), true, pal);
    let ring_color = mix(TONE, effect::NAV_ACTIVE_RING_PERCENT, Mix::Transparent);
    let has_ring = rect_shapes(&active)
        .iter()
        .any(|r| r.stroke.width == 1.0 && r.stroke.color == ring_color && r.rect.height() == 52.0);
    assert!(has_ring, "the inset ring");
    assert!(gradients(&active) >= 1, "the gradient");
    let idle = nav_harness(nav(status(), false, false, ring_view), false, pal);
    assert_eq!(gradients(&idle), 0);
    assert!(!rect_shapes(&idle).iter().any(|r| r.rect.height() == 52.0));
}

// m8: a screen reader hears the device and what the row says about it, not the name alone. The mock's
// row is a button whose text is its two lines (design/mock/index.html:788-790, commit 2428585).
#[test]
fn nav_item_is_named_by_the_device_and_its_status() {
    let ring_view = ring_view(Some(72), RingColor::Green, false);
    let mut h = nav_harness(nav(status(), false, false, ring_view), false, dark());
    h.get_by_label("Studio Cans, 72% · Noise Cancelling")
        .click();
    h.run_steps(2);
    assert_eq!(h.state().len(), 1);
}

// ---- Badge ----

fn badge_harness<'a>(count: usize, pal: Palette) -> Harness<'a> {
    harness(vec2(200.0, 60.0), (), move |ui, ()| {
        badge(ui, count, &pal);
    })
    .into_unit()
}

// derived-doc: design/mock/index.html:795, commit 2428585 (`title="Needs attention"` on the badge): the
// accessible name says what the number means.
#[test]
fn badge_is_named_needs_attention() {
    let h = badge_harness(3, dark());
    h.get_by_label("Needs attention");
}

// derived-doc: design/mock/index.html:128, commit 2428585 (`.nav-badge`: min-width 20, height 20, padding 0 6,
// radius 999, --orange, white 11 px / 700), :795 (the mock draws it only when the count is not 0).
#[test]
fn badge_is_an_orange_pill_with_the_count() {
    for pal in [dark(), light()] {
        let h = badge_harness(3, pal);
        let pill = rect_shapes(&h).into_iter().next().expect("the pill");
        assert_eq!(pill.fill, pal.orange);
        assert_eq!(pill.rect.height(), 20.0);
        assert_eq!(
            pill.rect.width(),
            20.0,
            "one digit is narrower than the minimum"
        );
        let (ink, weight, _) = text_named(&h, "3").unwrap();
        assert_eq!((ink, weight), (pal.on_orange, 700.0));
        let h = badge_harness(1234, pal);
        let pill = rect_shapes(&h).into_iter().next().unwrap();
        let wide = shapes(&h)
            .into_iter()
            .find_map(|s| match s {
                Shape::Text(t) => Some(t.galley.size().x),
                _ => None,
            })
            .unwrap();
        assert!((pill.rect.width() - (wide + 12.0)).abs() < 0.01);
    }
}

#[test]
fn badge_of_zero_draws_nothing() {
    let h = badge_harness(0, dark());
    assert_eq!(rect_shapes(&h).len(), 0);
    assert_eq!(texts(&h).len(), 0);
}

// ---- Dialog ----

const FORGET_BODY: [(&str, bool); 1] = [(
    "This unpairs it from this computer. To use it again you will have to pair it again.",
    false,
)];
const FIND_BODY: [(&str, bool); 2] = [
    ("The buds will play a loud, rising sound. ", false),
    ("Take them out of your ears first.", true),
];
const FACTS: [(&str, &str); 2] = [("Device", "Studio Cans"), ("Model", "WH-1000XM4")];

fn forget_spec<'a>(pal: &Palette) -> DialogSpec<'a> {
    DialogSpec {
        icon: Icon::Warn,
        icon_color: pal.red,
        title: "Forget Studio Cans?",
        body: &FORGET_BODY,
        facts: &FACTS,
        cancel: "Cancel",
        confirm: "Forget Device",
        confirm_kind: BtnKind::Red,
    }
}

type DialogState = (Vec<DialogOutcome>, u32);

fn dialog_harness<'a>(body: &'a [(&'a str, bool)], pal: Palette) -> Harness<'a, DialogState> {
    let mut svgs = Svgs::default();
    steady(
        vec2(700.0, 560.0),
        (Vec::new(), 0),
        move |ui, state: &mut DialogState| {
            // Something under the scrim that a click must not reach.
            let rect = egui::Rect::from_min_size(Pos2::new(10.0, 10.0), vec2(120.0, 30.0));
            if ui.put(rect, egui::Button::new("Under")).clicked() {
                state.1 += 1;
            }
            let spec = DialogSpec {
                body,
                ..forget_spec(&pal)
            };
            let out = dialog(ui.ctx(), &spec, &mut svgs, &pal);
            if out != DialogOutcome::Open {
                state.0.push(out);
            }
        },
    )
}

// derived-doc: design/mock/index.html:831, commit 2428585 (the dialog's buttons carry `data-close`) / :895 (only they close it), and the
// platform habit that Escape cancels a dialog (the plan, Task 13: `dialog_escape_cancels`).
#[test]
fn dialog_escape_cancels() {
    let mut h = dialog_harness(&FORGET_BODY, dark());
    assert!(h.state().0.is_empty(), "open until told otherwise");
    h.key_press(Key::Escape);
    h.run_steps(4);
    // Round 2, M8: Escape is its own outcome, so a dialog whose "Cancel" button says something (the
    // compare dialog's "They don't match") can tell the key from the button.
    assert_eq!(h.state().0, [DialogOutcome::Escape]);
}

// derived-doc: design/mock/index.html:831, commit 2428585 (Cancel and the confirm button are the only ways out);
// a stray Enter must not confirm a sensitive action (rule A4).
#[test]
fn dialog_buttons_report_and_other_input_does_not() {
    let mut h = dialog_harness(&FORGET_BODY, dark());
    h.key_press(Key::Enter);
    h.run_steps(4);
    // A click on the scrim, away from the card and over the widget under it.
    h.hover_at(Pos2::new(20.0, 20.0));
    h.run_steps(2);
    h.drag_at(Pos2::new(20.0, 20.0));
    h.run_steps(2);
    h.drop_at(Pos2::new(20.0, 20.0));
    h.run_steps(4);
    assert_eq!(h.state().0, [], "Enter and the scrim do nothing");
    assert_eq!(h.state().1, 0, "the widget under the scrim got no click");
    h.get_by_label("Forget Device").click();
    h.run_steps(4);
    assert_eq!(h.state().0, [DialogOutcome::Confirm]);

    let mut h = dialog_harness(&FORGET_BODY, dark());
    h.get_by_label("Cancel").click();
    h.run_steps(4);
    assert_eq!(h.state().0, [DialogOutcome::Cancel]);
}

// A confirmation is modal for the keyboard too (rule A4, review I3): a widget that had focus
// before the dialog opened takes no Enter or Space click while it is open.
#[test]
fn dialog_is_keyboard_modal() {
    let pal = dark();
    let mut svgs = Svgs::default();
    let mut h = steady(
        vec2(700.0, 560.0),
        (0_u32, false),
        move |ui, state: &mut (u32, bool)| {
            let rect = egui::Rect::from_min_size(Pos2::new(10.0, 10.0), vec2(120.0, 30.0));
            if ui.put(rect, egui::Button::new("Under")).clicked() {
                state.0 += 1;
            }
            if state.1 {
                let spec = forget_spec(&pal);
                dialog(ui.ctx(), &spec, &mut svgs, &pal);
            }
        },
    );
    h.get_by_label("Under").focus();
    h.run_steps(2);
    h.state_mut().1 = true;
    h.run_steps(3);
    h.key_press(Key::Enter);
    h.run_steps(3);
    h.key_press(Key::Space);
    h.run_steps(3);
    assert_eq!(
        h.state().0,
        0,
        "Enter and Space did not reach the widget under the scrim"
    );
}

// derived-doc: design/mock/index.html:329, commit 2428585 (`.scrim`: rgba(5,6,15,.35), the whole window), :330
// (`.dialog`: 380 wide, --window, 1px --line, radius 28, centred), :331 (icon 58), :333 (h2 18),
// :335-338 (`.facts`), :339-340 (two buttons, 38 high, gap 8, flex 1), :334 (`p b`).
#[test]
fn dialog_card_scrim_facts_and_buttons() {
    for pal in [dark(), light()] {
        let h = dialog_harness(&FIND_BODY, pal);
        let rects = rect_shapes(&h);
        let screen = egui::Rect::from_min_size(Pos2::ZERO, vec2(700.0, 560.0));
        let scrim = rects.iter().find(|r| r.rect == screen).expect("the scrim");
        assert_eq!(
            scrim.fill,
            // .35 x 255 = 89.25
            Color32::from_rgba_unmultiplied(5, 6, 15, 89)
        );
        let card = rects
            .iter()
            .find(|r| r.rect.width() == 380.0 && r.fill == pal.window)
            .expect("the card");
        assert_eq!(card.rect.center().x, 350.0);
        assert!((card.rect.center().y - 280.0).abs() <= 1.0);
        assert_eq!(card.stroke.width, 1.0);
        assert_eq!(card.stroke.color, pal.line);
        assert_eq!(card.corner_radius, egui::CornerRadius::same(28));
        let (ink, weight, title) = text_named(&h, "Forget Studio Cans?").unwrap();
        assert_eq!((ink, weight), (pal.text, 700.0));
        // The title is centred in the card.
        assert!(shapes(&h).iter().any(|s| matches!(s, Shape::Text(t) if t.galley.text() == "Forget Studio Cans?" && (t.pos.x + t.galley.rect.center().x - 350.0).abs() < 1.0)), "{title:?}");
        let facts = rects
            .iter()
            .find(|r| r.fill == pal.surface)
            .expect("the facts box");
        assert_eq!(facts.corner_radius, egui::CornerRadius::same(16));
        // The card is 380 wide with its 1 px border inside; the content is 24 px in from that.
        assert_eq!(facts.rect.width(), 380.0 - 2.0 - 48.0);
        assert_eq!(facts.rect.left() - card.rect.left(), 1.0 + 24.0);
        let (ink, weight, _) = text_named(&h, "Device").unwrap();
        assert_eq!((ink, weight), (pal.text_2a, 400.0));
        let (ink, weight, _) = text_named(&h, "Studio Cans").unwrap();
        assert_eq!((ink, weight), (pal.text, 700.0));
        let buttons: Vec<_> = rects
            .iter()
            .filter(|r| r.rect.height() == 38.0 && r.rect.width() > 100.0)
            .collect();
        assert_eq!(buttons.len(), 2);
        assert_eq!(buttons[0].rect.width(), (380.0 - 2.0 - 48.0 - 8.0) / 2.0);
        assert_eq!(buttons[0].fill, pal.fill);
        assert_eq!(buttons[1].fill, pal.red_text);
        assert_eq!(buttons[1].rect.left() - buttons[0].rect.right(), 8.0);
    }
}

// derived-doc: design/mock/index.html:334, commit 2428585 (`.dialog p` is centred), :330 (`.dialog` centres its
// content). Regression: the body was painted half its width to the left of the card's centre.
#[test]
fn dialog_body_is_centred_on_the_card() {
    for body in [&FIND_BODY[..], &FORGET_BODY[..]] {
        let h = dialog_harness(body, dark());
        let galley_centres: Vec<f32> = shapes(&h)
            .into_iter()
            .filter_map(|s| match s {
                Shape::Text(t) if t.galley.text().starts_with(body[0].0) => {
                    Some(t.pos.x + t.galley.rect.center().x)
                }
                Shape::Text(_)
                | Shape::Noop
                | Shape::Vec(_)
                | Shape::Circle(_)
                | Shape::Ellipse(_)
                | Shape::LineSegment { .. }
                | Shape::Path(_)
                | Shape::Rect(_)
                | Shape::Mesh(_)
                | Shape::QuadraticBezier(_)
                | Shape::CubicBezier(_)
                | Shape::Callback(_) => None,
            })
            .collect();
        assert_eq!(galley_centres.len(), 1);
        assert!(
            (galley_centres[0] - 350.0).abs() < 1.0,
            "{galley_centres:?}"
        );
    }
}

// derived-doc: design/mock/index.html:331, commit 2428585 (`.dialog h3` inherits `text-align: center` from
// `.dialog`, :330): every line of a wrapped title is centred, not only the block.
#[test]
fn dialog_title_lines_are_each_centred_when_it_wraps() {
    let pal = dark();
    let mut svgs = Svgs::default();
    let h = steady(vec2(700.0, 560.0), (), move |ui, ()| {
        let spec = DialogSpec {
            title: "Forget Studio Cans with a very long name that wraps?",
            ..forget_spec(&pal)
        };
        dialog(ui.ctx(), &spec, &mut svgs, &pal);
    });
    let title = shapes(&h)
        .into_iter()
        .find_map(|s| match s {
            Shape::Text(t) if t.galley.text().starts_with("Forget Studio") => Some(t.galley),
            _ => None,
        })
        .expect("the title");
    assert!(title.rows.len() > 1, "it wraps");
    assert_eq!(title.job.halign, egui::Align::Center);
}

// derived-doc: design/mock/index.html:334, commit 2428585 (`.dialog p`: --text-2, line-height 1.5, centred),
// :817-818 (`<b>` inside the paragraph is bold, 700).
#[test]
fn dialog_body_is_one_paragraph_of_runs() {
    let pal = dark();
    let h = dialog_harness(&FIND_BODY, pal);
    let galley = shapes(&h)
        .into_iter()
        .find_map(|s| match s {
            Shape::Text(t) if t.galley.job.sections.len() == 2 => Some(t.galley),
            _ => None,
        })
        .expect("one galley of two runs");
    let weight = |i: usize| {
        galley.job.sections[i]
            .format
            .coords
            .as_ref()
            .iter()
            .find(|(tag, _)| tag.to_be_bytes() == *b"wght")
            .map(|(_, v)| *v)
    };
    assert_eq!((weight(0), weight(1)), (Some(400.0), Some(700.0)));
    assert_eq!(galley.job.sections[0].format.color, pal.text_2a);
    assert_eq!(galley.job.sections[1].format.color, pal.text_2a);
    assert_eq!(galley.job.sections[0].format.line_height, Some(13.0 * 1.5));
    assert_eq!(galley.job.halign, egui::Align::Center);
}
