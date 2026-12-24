//! The Galaxy widgets (Galaxy Task 16): the segmented control's Galaxy form and wrap, the toggle
//! chips, the status line and the mode buttons of a Galaxy page.
//!
//! Expected sizes, colours and behaviour come from the mock's CSS (`derived-doc:
//! design/mock/index.html:<line>, commit ad7aa27`), never from the widgets' own output.

#![expect(
    clippy::float_cmp,
    clippy::wildcard_enum_match_arm,
    reason = "test code: fixed fixtures and exact CSS sizes; matches over egui's Shape pick one \
              kind of shape and skip the rest"
)]

use dc_api::ListeningMode;
use dc_app::paint::svg::Svgs;
use dc_app::theme::color::{Mix, mix};
use dc_app::theme::fonts;
use dc_app::theme::tokens::{GALAXY_TONE, Material, Palette, ThemeMode, palette};
use dc_app::view::labels::{Face, ModeBlock, ModeButton, ModeStatus};
use dc_app::widgets::chips::{ChipSpec, chips};
use dc_app::widgets::modes::{ModesOutcome, StripOutcome, modes, modes_galaxy, modes_kit};
use dc_app::widgets::seg::{GalaxySeg, seg_galaxy};
use dc_app::widgets::status_line::{Retry, StatusLine, status_line};
use egui::{Color32, Shape, Vec2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn dark() -> Palette {
    palette(ThemeMode::Dark, Material::Solid)
}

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
    // A spinner asks for the next frame for ever: take two frames, not "until settled".
    h.run_steps(2);
    h
}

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

/// The colour a text was laid out in, or `None` when it is not drawn.
fn text_color<S>(h: &Harness<'_, S>, text: &str) -> Option<Color32> {
    shapes(h).into_iter().find_map(|s| match s {
        Shape::Text(t) if t.galley.text() == text => {
            t.galley.job.sections.first().map(|sec| sec.format.color)
        }
        _ => None,
    })
}

/// The points of the dashed outline of `tone` (2 px strokes) that were drawn.
fn dash_points<S>(h: &Harness<'_, S>, tone: Color32) -> Vec<egui::Pos2> {
    let mut out = Vec::new();
    for s in shapes(h) {
        match s {
            Shape::LineSegment { points, stroke }
                if stroke.color == tone && stroke.width == 2.0 =>
            {
                out.extend(points);
            }
            Shape::Path(p)
                if p.stroke.color == egui::epaint::ColorMode::Solid(tone)
                    && p.stroke.width == 2.0 =>
            {
                out.extend(p.points);
            }
            _ => {}
        }
    }
    out
}

/// How many points of the dashed outline were drawn.
fn dashes<S>(h: &Harness<'_, S>, tone: Color32) -> usize {
    dash_points(h, tone).len()
}

/// The rectangle a text was drawn in.
fn text_rect<S>(h: &Harness<'_, S>, text: &str) -> Option<egui::Rect> {
    shapes(h).into_iter().find_map(|s| match s {
        Shape::Text(t) if t.galley.text() == text => {
            Some(egui::Rect::from_min_size(t.pos, t.galley.size()))
        }
        _ => None,
    })
}

const OPTIONS: [&str; 3] = ["5 s", "10 s", "15 s"];

fn seg_state(
    enabled: bool,
    pending: Option<usize>,
    wrap: bool,
    width: f32,
) -> Harness<'static, Option<usize>> {
    let pal = dark();
    harness(vec2(width, 120.0), None, move |ui, got| {
        let g = GalaxySeg {
            pending,
            tone: GALAXY_TONE,
            wrap,
        };
        if let Some(i) = seg_galaxy(ui, &OPTIONS, Some(0), enabled, g, &pal) {
            *got = Some(i);
        }
    })
}

// derived-doc: design/mock/index.html:372-373 (`.seg.g button:disabled { opacity: .4 }`,
// `.seg.g button.pending:disabled { opacity: 1 }`): a disabled control dims its segments one by
// one and the pending one keeps full opacity.
#[test]
fn a_disabled_galaxy_seg_dims_each_segment_but_the_pending_one() {
    let pal = dark();
    let h = seg_state(false, Some(1), false, 400.0);
    assert_eq!(text_color(&h, "5 s"), Some(pal.text.gamma_multiply(0.4)));
    assert_eq!(text_color(&h, "10 s"), Some(pal.text));
    assert_eq!(text_color(&h, "15 s"), Some(pal.text.gamma_multiply(0.4)));
}

// derived-doc: design/mock/index.html:371 (`outline: 2px dashed var(--tone)`): only the pending
// segment has the dashed outline.
#[test]
fn only_the_pending_segment_has_a_dashed_tone_outline() {
    let h = seg_state(false, Some(1), false, 400.0);
    let points = dash_points(&h, GALAXY_TONE);
    assert_ne!(points.len(), 0);
    // Every point of the outline is inside the second segment, between the first and the third.
    let left = text_rect(&h, "5 s").expect("the first text");
    let mid = text_rect(&h, "10 s").expect("the second text");
    let right = text_rect(&h, "15 s").expect("the third text");
    assert!(
        points
            .iter()
            .all(|p| p.x > left.right() && p.x < right.left()),
        "the outline stays within the pending segment"
    );
    assert!(points.iter().any(|p| p.x < mid.left()) && points.iter().any(|p| p.x > mid.right()));
    assert_eq!(dashes(&seg_state(true, None, false, 400.0), GALAXY_TONE), 0);
}

#[test]
fn a_disabled_galaxy_seg_reports_no_click_and_an_enabled_one_does() {
    for (enabled, want) in [(false, None), (true, Some(2))] {
        let mut h = seg_state(enabled, None, false, 400.0);
        h.get_by_label("15 s").click();
        h.run();
        assert_eq!(*h.state(), want, "enabled: {enabled}");
    }
}

// derived-doc: design/mock/index.html:381 (`.seg.wrap { flex-wrap: wrap; ... }`): a control
// wider than its room breaks into lines.
#[test]
fn a_wrapping_seg_breaks_into_lines_when_it_does_not_fit() {
    let height_of = |width: f32| {
        let pal = dark();
        let mut h = harness(vec2(width, 200.0), 0.0_f32, move |ui, height| {
            let g = GalaxySeg {
                pending: None,
                tone: GALAXY_TONE,
                wrap: true,
            };
            let options = [
                "Voice assistant",
                "Noise control",
                "Volume",
                "Spotify",
                "Other (left action)",
            ];
            let top = ui.cursor().top();
            seg_galaxy(ui, &options, Some(0), true, g, &pal);
            *height = ui.min_rect().bottom() - top;
        });
        h.run();
        *h.state()
    };
    let wide = height_of(900.0);
    let narrow = height_of(300.0);
    assert!(narrow > wide + 10.0, "narrow {narrow} wide {wide}");
}

fn chip_state(on: bool, pending: bool, enabled: bool) -> Harness<'static, Option<usize>> {
    let pal = dark();
    harness(vec2(400.0, 80.0), None, move |ui, got| {
        let items = [ChipSpec {
            label: "Ambient Sound",
            on,
            pending,
            enabled,
            dot: None,
        }];
        if let Some(i) = chips(ui, &items, GALAXY_TONE, &pal) {
            *got = Some(i);
        }
    })
}

// derived-doc: design/mock/index.html:376-378: 28 px tall, pill, 1 px `line` border; pressed is
// a 22 % tone fill, a tone border and a leading "✓".
#[test]
fn a_pressed_chip_has_the_tone_fill_border_and_check() {
    let pal = dark();
    let on = chip_state(true, false, true);
    let rects: Vec<_> = shapes(&on)
        .into_iter()
        .filter_map(|s| match s {
            Shape::Rect(r) => Some(r),
            _ => None,
        })
        .collect();
    let chip = rects
        .iter()
        .find(|r| r.stroke.width == 1.0)
        .expect("the chip's rectangle");
    assert_eq!(chip.rect.height(), 28.0);
    assert_eq!(chip.fill, mix(GALAXY_TONE, 22, Mix::Transparent));
    assert_eq!(chip.stroke.color, GALAXY_TONE);
    assert_eq!(chip.stroke.width, 1.0);
    assert!(text_color(&on, "\u{2713}").is_some(), "the check is drawn");
    assert_eq!(text_color(&on, "Ambient Sound"), Some(pal.text));

    let off = chip_state(false, false, true);
    let rects: Vec<_> = shapes(&off)
        .into_iter()
        .filter_map(|s| match s {
            Shape::Rect(r) => Some(r),
            _ => None,
        })
        .collect();
    let chip = rects
        .iter()
        .find(|r| r.stroke.width == 1.0)
        .expect("the chip's rectangle");
    assert_eq!(chip.fill, Color32::TRANSPARENT);
    assert_eq!(chip.stroke.color, pal.line);
    assert!(text_color(&off, "\u{2713}").is_none(), "no check when off");
    assert_eq!(text_color(&off, "Ambient Sound"), Some(pal.text_2a));
}

// derived-doc: design/mock/index.html:379-380: a pending chip has a dashed outline and keeps
// full opacity; a disabled chip is at 0.4.
#[test]
fn a_pending_chip_is_dashed_and_a_disabled_one_is_dimmed() {
    let pal = dark();
    let pending = chip_state(false, true, false);
    assert!(dashes(&pending, GALAXY_TONE) > 0);
    assert_eq!(text_color(&pending, "Ambient Sound"), Some(pal.text_2a));
    let disabled = chip_state(false, false, false);
    assert_eq!(dashes(&disabled, GALAXY_TONE), 0);
    assert_eq!(
        text_color(&disabled, "Ambient Sound"),
        Some(pal.text_2a.gamma_multiply(0.4))
    );
}

#[test]
fn a_chip_reports_its_click_only_when_enabled() {
    for (enabled, want) in [(false, None), (true, Some(0))] {
        let mut h = chip_state(false, false, enabled);
        h.get_by_label("Ambient Sound").click();
        h.run();
        assert_eq!(*h.state(), want, "enabled: {enabled}");
    }
}

// derived-doc: design/mock/index.html:385-386 (`.status-line`, `.status-line.err`, `.spin-s`,
// the "Try again" `.btn.small` of :1024).
#[test]
fn the_status_line_is_red_for_an_error_and_reports_try_again() {
    let pal = dark();
    let line = |error: bool, retry: bool| {
        harness(vec2(500.0, 80.0), false, move |ui, clicked| {
            let l = StatusLine {
                text: "Galaxy Buds Pro did not confirm Equalizer.",
                error,
                spinning: false,
                retry: if retry { Retry::On } else { Retry::None },
            };
            if status_line(ui, &l, &dark()) {
                *clicked = true;
            }
        })
    };
    let plain = line(false, false);
    assert_eq!(
        text_color(&plain, "Galaxy Buds Pro did not confirm Equalizer."),
        Some(pal.text_2a)
    );
    let mut failed = line(true, true);
    assert_eq!(
        text_color(&failed, "Galaxy Buds Pro did not confirm Equalizer."),
        Some(pal.red_text)
    );
    failed.get_by_label("Try again").click();
    failed.run();
    assert!(*failed.state());
}

fn block(pending_enabled: bool) -> ModeBlock {
    let button = |mode, label, pending| ModeButton {
        mode,
        label,
        short: None,
        face: Face::Mode,
        on: false,
        pending,
        enabled: pending && pending_enabled,
    };
    ModeBlock {
        buttons: vec![
            button(ListeningMode::NoiseCancelling, "Noise Cancelling", false),
            button(ListeningMode::Ambient, "Ambient Sound", true),
            button(ListeningMode::Off, "Off", false),
        ],
        status: ModeStatus::Waiting {
            mode: ListeningMode::Ambient,
        },
        retry_enabled: true,
        ambient: None,
    }
}

// derived-doc: design/mock/index.html:373, :677 (`.modes .mode.pending:disabled { opacity: 1 }`):
// on a Galaxy page the pending mode button keeps full opacity although it is disabled; the XM4's
// control is unchanged and dims it.
#[test]
fn a_galaxy_pending_mode_button_keeps_full_opacity_while_disabled() {
    let pal = dark();
    let draw = |galaxy: bool| {
        harness(vec2(600.0, 160.0), Svgs::default(), move |ui, svgs| {
            let b = block(false);
            let out = if galaxy {
                modes_galaxy(ui, &b, "Galaxy Buds Pro", GALAXY_TONE, svgs, &pal)
            } else {
                modes(ui, &b, "Galaxy Buds Pro", GALAXY_TONE, false, svgs, &pal)
            };
            assert_eq!(out, ModesOutcome::None);
        })
    };
    let galaxy = draw(true);
    let other = draw(false);
    let ink = |h: &Harness<'_, Svgs>, label: &str| {
        text_color(h, label)
            .unwrap_or_else(|| panic!("{label} is drawn"))
            .a()
    };
    assert_eq!(ink(&galaxy, "Ambient Sound"), pal.text.a());
    assert!(ink(&other, "Ambient Sound") < pal.text.a());
    assert!(ink(&galaxy, "Off") < pal.text_2a.a());
}

/// A kit strip of four with "Noise Cancelling" on, and what a click picked.
fn kit_strip(enabled: bool) -> Harness<'static, (Svgs, Option<usize>)> {
    let pal = dark();
    let button = |mode, label, short, on| ModeButton {
        mode,
        label,
        short,
        face: Face::Kept,
        on,
        pending: false,
        enabled,
    };
    let block = ModeBlock {
        buttons: vec![
            button(
                ListeningMode::NoiseCancelling,
                "Noise Cancelling",
                None,
                true,
            ),
            button(
                ListeningMode::Wind,
                "Wind Noise Reduction",
                Some("Wind"),
                false,
            ),
            button(
                ListeningMode::Ambient,
                "Ambient Sound",
                Some("Ambient"),
                false,
            ),
            button(ListeningMode::Off, "Off", None, false),
        ],
        status: ModeStatus::Note("Noise Cancelling".to_owned()),
        retry_enabled: enabled,
        ambient: None,
    };
    harness(
        vec2(900.0, 160.0),
        (Svgs::default(), None),
        move |ui, (svgs, picked)| {
            if let StripOutcome::Pick(i) =
                modes_kit(ui, &block, "Rail Buds", GALAXY_TONE, svgs, &pal)
            {
                *picked = Some(i);
            }
        },
    )
}

// Coordinator's ruling 2026-12-21 (design/mock/NOTES.md): the segment that is on has full strength
// while the strip can be used and is dimmed with the whole strip (`.mode:disabled { opacity:
// .45 }`); it has no pointer and sends nothing.
#[test]
fn the_segment_that_is_on_is_full_strength_and_not_a_button_to_press() {
    let pal = dark();
    let mut h = kit_strip(true);
    // The pill's text, not the status line's: the segment's own ink.
    let on_tone = |h: &Harness<'_, (Svgs, Option<usize>)>| {
        shapes(h).iter().any(|s| {
            matches!(s, Shape::Text(t) if t.galley.text() == "Noise Cancelling"
                && t.fallback_color == pal.on_tone
                && t.galley.job.sections[0].format.color == pal.on_tone)
        })
    };
    assert!(on_tone(&h));
    assert!(!on_tone(&kit_strip(false)), "off as a whole: dimmed");

    h.get_by_role_and_label(egui::accesskit::Role::RadioButton, "Noise Cancelling")
        .hover();
    h.run_steps(2);
    assert_ne!(
        h.output().platform_output.cursor_icon,
        egui::CursorIcon::PointingHand
    );
    h.get_by_role_and_label(egui::accesskit::Role::RadioButton, "Noise Cancelling")
        .click();
    h.run_steps(4);
    assert_eq!(h.state().1, None);
    h.get_by_role_and_label(egui::accesskit::Role::RadioButton, "Off")
        .click();
    h.run_steps(4);
    assert_eq!(h.state().1, Some(3));
}

// Coordinator's ruling 2026-12-21 (design/mock/NOTES.md): from four segments on the short label is
// drawn; the accessible name keeps the full one.
#[test]
fn a_strip_of_four_draws_the_short_labels_and_keeps_the_names() {
    let h = kit_strip(true);
    for (drawn, name) in [
        ("Wind", "Wind Noise Reduction"),
        ("Ambient", "Ambient Sound"),
    ] {
        assert!(text_color(&h, drawn).is_some(), "{drawn}");
        assert!(text_color(&h, name).is_none(), "{name}");
        assert!(h.query_by_label(name).is_some(), "{name}");
    }
}
