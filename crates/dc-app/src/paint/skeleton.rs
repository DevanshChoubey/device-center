//! The skeleton placeholder: the mock's `.sk` (design/mock/index.html:428-458, `sk()` :660).
//!
//! A skeleton stands where a value is not read yet and a read is in flight. It is a rounded block
//! in `--fill-2` with one soft diagonal highlight (`--glass-hi`, 105 degrees, 380 px wide) that
//! sweeps left to right in 1.7 s (a 1.3 s sweep, then a rest). Every skeleton reads the same
//! sweep position, [`sweep_t`], from the one frame clock, and measures the band in window
//! coordinates, so the blocks of the sidebar, the page and the tray show slices of one band.
//!
//! Cost: a frame that paints an animating skeleton asks for the next frame about 16 ms later
//! ([`end_frame`]); a frame with none asks for nothing, so an idle app costs nothing. With reduced
//! motion ([`reduced_motion`]) the block is the still base shape and no frame is asked for.

use std::time::Duration;

use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{
    Color32, Context, Id, Painter, Pos2, Rect, Response, Sense, Ui, WidgetInfo, WidgetType,
};

use crate::theme::tokens::Palette;
use crate::widgets::radius;

/// Seconds per cycle (mock `sk-sweep 1.7s`).
pub const CYCLE_SECONDS: f64 = 1.7;
/// The part of a cycle the sweep takes (`78%` of the keyframes); the rest is a rest at the end.
const SWEEP_PART: f64 = 0.78;
/// The highlight's width (`--sk-band: 380`).
const BAND: f32 = 380.0;
/// `tan(15 degrees)`: how far the 105 degree band leans, in pixels across per pixel down
/// (the mock's `0.268` in `skSync`).
const SLANT: f32 = 0.268;
/// What the sweep travels past the window's width (`innerWidth + 260`).
const WINDOW_EXTRA: f32 = 260.0;
/// The highlight's stops: transparent to 22%, full at 50%, transparent from 78%.
const STOPS: (f32, f32, f32) = (0.22, 0.50, 0.78);
/// The next frame while a skeleton shimmers: 16 ms, about 60 frames a second at most.
pub const FRAME: Duration = Duration::from_millis(16);
/// Pixels between the columns the highlight mesh is cut into.
const COLUMN: f32 = 4.0;

/// Where the frame's skeleton count is kept.
const FRAME_STATE: &str = "dc-skeleton-frame";
/// Where the last finished frame's skeleton count is kept (for tests and the rig).
const LAST_COUNT: &str = "dc-skeleton-last-count";

/// What the frame so far painted.
#[derive(Clone, Copy, Default)]
struct Painted {
    /// Skeleton blocks painted.
    blocks: u32,
    /// Whether one of them sweeps (reduced motion paints none that do).
    sweeping: bool,
}

/// The sweep position, 0 to 1, at `seconds` on the frame clock: the mock's `--sk-t`. The sweep
/// takes 78% of the cycle with the `cubic-bezier(.45, .05, .45, .95)` easing, then rests at 1.
pub fn sweep_t(seconds: f64) -> f32 {
    let x = (seconds.rem_euclid(CYCLE_SECONDS)) / CYCLE_SECONDS;
    if x >= SWEEP_PART {
        return 1.0;
    }
    ease(x / SWEEP_PART)
}

/// The CSS `cubic-bezier(.45, .05, .45, .95)` at progress `p` (0 to 1).
fn ease(p: f64) -> f32 {
    const X1: f64 = 0.45;
    const Y1: f64 = 0.05;
    const X2: f64 = 0.45;
    const Y2: f64 = 0.95;
    let bez = |a: f64, b: f64, s: f64| {
        let u = 1.0 - s;
        3.0 * u * u * s * a + 3.0 * u * s * s * b + s * s * s
    };
    // Bisect the curve's parameter for the progress, then read its output.
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for _ in 0..40 {
        let mid = f64::midpoint(lo, hi);
        if bez(X1, X2, mid) < p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    bez(Y1, Y2, f64::midpoint(lo, hi)) as f32
}

/// How much of the highlight colour shows at `pos` (0 to 1) along the gradient: the mock's
/// `linear-gradient(105deg, transparent 0%, transparent 22%, hi 50%, transparent 78%, ...)`.
pub fn intensity(pos: f32) -> f32 {
    let (a, b, c) = STOPS;
    if pos <= a || pos >= c {
        0.0
    } else if pos <= b {
        (pos - a) / (b - a)
    } else {
        (c - pos) / (c - b)
    }
}

/// How much highlight shows at window point `at` on a block `height` tall, at sweep `t`, in a
/// window `window` wide. The band's centre line is `x + 0.268 y = t (window + 380) - 190` in
/// window coordinates (derived from the mock's `background-position` and `--ox`).
pub fn highlight_at(at: Pos2, height: f32, t: f32, window: f32) -> f32 {
    let centre = t * (window + BAND) - BAND / 2.0;
    let along = at.x + SLANT * at.y - centre;
    intensity(0.5 + along / (BAND + SLANT * height))
}

/// Whether the user asked for no animation. egui and winit give no `prefers-reduced-motion`
/// hint (checked in 0.36), so the one switch is egui's own: an animation time of zero
/// (`Style::animation_time`). Nothing in the app sets it yet: see the gap in the checklist.
pub fn reduced_motion(ctx: &Context) -> bool {
    ctx.global_style().animation_time <= 0.0
}

/// The frame clock every skeleton reads, in seconds.
fn clock(ctx: &Context) -> f64 {
    let time = ctx.input(|i| i.time);
    // A test can freeze the phase (see `testing::freeze_skeleton`); the app never does.
    #[cfg(feature = "test-seams")]
    let time = crate::testing::skeleton_clock(ctx).unwrap_or(time);
    time
}

/// The window's width plus the travel past it, the mock's `--sk-win`.
fn window(ctx: &Context) -> f32 {
    ctx.content_rect().width() + WINDOW_EXTRA
}

fn note(ctx: &Context, sweeping: bool) {
    ctx.data_mut(|d| {
        let p = d.get_temp_mut_or_default::<Painted>(Id::new(FRAME_STATE));
        p.blocks = p.blocks.saturating_add(1);
        p.sweeping |= sweeping;
    });
}

/// Closes the frame's skeleton bookkeeping: asks for the next frame about 16 ms later when a
/// skeleton that sweeps was painted, and for none otherwise. Call once a frame, after the screens.
pub fn end_frame(ctx: &Context) {
    let painted = ctx.data_mut(|d| {
        let p = d
            .get_temp::<Painted>(Id::new(FRAME_STATE))
            .unwrap_or_default();
        d.insert_temp(Id::new(FRAME_STATE), Painted::default());
        d.insert_temp(Id::new(LAST_COUNT), p.blocks);
        p
    });
    if painted.sweeping {
        ctx.request_repaint_after(FRAME);
    }
}

/// How many skeleton blocks the last finished frame painted.
pub fn painted_last_frame(ctx: &Context) -> u32 {
    ctx.data(|d| d.get_temp::<u32>(Id::new(LAST_COUNT)))
        .unwrap_or(0)
}

/// The columns of a rounded block: x and the inset of the top and bottom edge there.
fn columns(rect: Rect, r: f32) -> Vec<(f32, f32)> {
    let w = rect.width();
    let count = ((w / COLUMN).ceil() as usize).max(1);
    (0..=count)
        .map(|i| {
            let dx = (w * i as f32 / count as f32).clamp(0.0, w);
            let edge = dx.min(w - dx);
            let inset = if edge >= r {
                0.0
            } else {
                r - (r * r - (r - edge) * (r - edge)).max(0.0).sqrt()
            };
            (rect.left() + dx, inset)
        })
        .collect()
}

/// The highlight over a rounded block as a mesh of columns, each corner coloured by how much of
/// the band falls on it (the gradient is linear, so a column of 4 px is exact enough).
fn highlight(rect: Rect, r: f32, t: f32, window: f32, hi: Color32) -> Mesh {
    let mut mesh = Mesh::default();
    let mut previous: Option<u32> = None;
    for (x, inset) in columns(rect, r) {
        let top = Pos2::new(x, rect.top() + inset);
        let bottom = Pos2::new(x, rect.bottom() - inset);
        let tint = |p: Pos2| hi.gamma_multiply(highlight_at(p, rect.height(), t, window));
        let index = u32::try_from(mesh.vertices.len()).unwrap_or(u32::MAX);
        for (pos, color) in [(top, tint(top)), (bottom, tint(bottom))] {
            mesh.vertices.push(Vertex {
                pos,
                uv: WHITE_UV,
                color,
            });
        }
        if let Some(before) = previous {
            mesh.add_triangle(before, before + 1, index);
            mesh.add_triangle(before + 1, index + 1, index);
        }
        previous = Some(index);
    }
    mesh
}

/// Paints one skeleton block into `rect` with corner radius `r` (points).
pub fn paint_block(painter: &Painter, rect: Rect, r: f32, pal: &Palette) {
    let ctx = painter.ctx();
    let r = r.min(rect.width() / 2.0).min(rect.height() / 2.0).max(0.0);
    painter.rect_filled(rect, radius(r), pal.fill_2);
    let sweeping = !reduced_motion(ctx);
    note(ctx, sweeping);
    if sweeping && rect.width() > 0.0 && rect.height() > 0.0 {
        let t = sweep_t(clock(ctx));
        painter.add(highlight(rect, r, t, window(ctx), pal.glass_hi));
    }
}

/// Paints the sidebar's ring placeholder (mock `.sk-ring`: a 40 px circle masked to a ring from
/// radius 17.6 to 19.7) centred at `center`.
pub fn paint_ring(painter: &Painter, center: Pos2, pal: &Palette) {
    const INNER: f32 = 17.6;
    const OUTER: f32 = 19.7;
    const STEPS: usize = 72;
    let ctx = painter.ctx();
    let middle = f32::midpoint(INNER, OUTER);
    painter.circle_stroke(center, middle, egui::Stroke::new(OUTER - INNER, pal.fill_2));
    let sweeping = !reduced_motion(ctx);
    note(ctx, sweeping);
    if !sweeping {
        return;
    }
    let (t, win) = (sweep_t(clock(ctx)), window(ctx));
    let mut mesh = Mesh::default();
    for i in 0..=STEPS {
        let angle = std::f32::consts::TAU * i as f32 / STEPS as f32;
        let dir = egui::vec2(angle.cos(), angle.sin());
        for edge in [INNER, OUTER] {
            let pos = center + dir * edge;
            let color = pal.glass_hi.gamma_multiply(highlight_at(pos, 40.0, t, win));
            mesh.vertices.push(Vertex {
                pos,
                uv: WHITE_UV,
                color,
            });
        }
        if i > 0 {
            let at = u32::try_from(2 * i).unwrap_or(0);
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at + 1, at);
        }
    }
    painter.add(mesh);
}

/// Allocates a skeleton block of `size`, paints it and gives it the accessible `label`
/// (`aria-busy` plus a hidden label in the mock). Returns where it is.
pub fn block(ui: &mut Ui, size: egui::Vec2, r: f32, label: &str, pal: &Palette) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    paint_labelled(ui, &response, rect, r, label, pal);
    response
}

/// Paints a skeleton in an already allocated `rect` and labels `response` for screen readers.
pub fn paint_labelled(
    ui: &Ui,
    response: &Response,
    rect: Rect,
    r: f32,
    label: &str,
    pal: &Palette,
) {
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, label));
    paint_block(ui.painter(), rect, r, pal);
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-doc: design/mock/index.html:434-435, commit c447411: `sk-sweep 1.7s` with
    // `0% { --sk-t: 0 } 78% { --sk-t: 1 } 100% { --sk-t: 1 }`, easing cubic-bezier(.45,.05,.45,.95).
    #[test]
    fn the_sweep_runs_for_78_percent_of_1_7_seconds_then_rests() {
        assert!(sweep_t(0.0).abs() < 1e-4);
        // 78% of 1.7 s is 1.326 s: the sweep has arrived at 1 and rests there until the cycle ends.
        assert!((sweep_t(1.326) - 1.0).abs() < 1e-3);
        assert!((sweep_t(1.5) - 1.0).abs() < 1e-6);
        assert!((sweep_t(1.699) - 1.0).abs() < 1e-6);
        // The next cycle starts again at 0.
        assert!(sweep_t(1.7).abs() < 1e-3);
        assert!(sweep_t(3.4).abs() < 1e-3);
    }

    // cubic-bezier(.45,.05,.45,.95) eases in and out: behind the straight line at the start,
    // ahead of it near the end, and never going back.
    #[test]
    fn the_sweep_eases_in_and_out() {
        assert!(sweep_t(0.13) < 0.13 / 1.326);
        assert!(sweep_t(1.2) > 1.2 / 1.326);
        let mut last = 0.0;
        for i in 0..=132 {
            let t = sweep_t(f64::from(i) * 0.01);
            assert!(t >= last, "not monotonic at {i}");
            last = t;
        }
    }

    // derived-doc: design/mock/index.html:440: transparent to 22%, highlight at 50%, transparent
    // from 78%.
    #[test]
    fn the_highlight_has_the_mocks_stops() {
        assert_eq!(intensity(0.0), 0.0);
        assert_eq!(intensity(0.22), 0.0);
        assert!((intensity(0.36) - 0.5).abs() < 1e-5);
        assert_eq!(intensity(0.5), 1.0);
        assert!((intensity(0.64) - 0.5).abs() < 1e-5);
        assert_eq!(intensity(0.78), 0.0);
        assert_eq!(intensity(1.0), 0.0);
    }

    // derived-doc: design/mock/index.html:442 and :672-673: the band's centre moves from
    // -190 to window + 190 along `x + 0.268 y`, the same for every block.
    #[test]
    fn the_band_is_one_line_across_blocks() {
        let window = 1400.0;
        // At t = 0.5 the centre is at 0.5 * (1400 + 380) - 190 = 700 on the line y = 0.
        assert!((highlight_at(Pos2::new(700.0, 0.0), 10.0, 0.5, window) - 1.0).abs() < 1e-4);
        // A block lower down meets the same line further left by 0.268 per pixel.
        let y = 100.0;
        assert!((highlight_at(Pos2::new(700.0 - 26.8, y), 10.0, 0.5, window) - 1.0).abs() < 1e-4);
        // Far from the band nothing shows.
        assert_eq!(highlight_at(Pos2::new(0.0, 0.0), 10.0, 0.5, window), 0.0);
        // At rest (t = 1) the band has left the window.
        assert_eq!(highlight_at(Pos2::new(1200.0, 0.0), 10.0, 1.0, window), 0.0);
    }

    #[test]
    fn the_columns_of_a_pill_round_both_ends() {
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(100.0, 20.0));
        let cols = columns(rect, 10.0);
        assert!((cols[0].1 - 10.0).abs() < 1e-4, "{:?}", cols[0]);
        assert!(cols[cols.len() / 2].1.abs() < 1e-4);
        assert!((cols[cols.len() - 1].1 - 10.0).abs() < 1e-4);
    }
}
