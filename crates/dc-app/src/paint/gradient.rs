//! CSS `radial-gradient()` and `linear-gradient()` for the mock's backgrounds, drawn as an egui
//! mesh.

use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{Color32, Painter, Pos2, Rect, Shape};

/// Grid cells per side of the mesh. The gradient is smooth, so a grid this fine shows no banding
/// at the sizes the mock draws it (a 1000 px hero is 40 px per cell, fading over hundreds).
const GRID: u32 = 32;
/// The widest thing with a gradient on a page of one column (Home's, 760), and how much finer the grid is over a
/// wider one.
const ONE_COLUMN: f32 = 760.0;
const FINER: u32 = 6;

/// An elliptical CSS radial gradient: `radial-gradient(W% H% at X% Y%, stops...)`
/// (CSS Images 3, "Radial Gradients").
///
/// The two sizes are the ellipse's radii as percentages of the box width and height, as in the
/// mock (`60% 70% at 15% 20%`).
#[derive(Clone, Debug, PartialEq)]
pub struct Radial {
    /// Horizontal radius, percent of the box width.
    pub w_pct: f32,
    /// Vertical radius, percent of the box height.
    pub h_pct: f32,
    /// Centre, percent of the box width from its left edge.
    pub at_x_pct: f32,
    /// Centre, percent of the box height from its top edge.
    pub at_y_pct: f32,
    /// Colour stops as (position, colour), the position a fraction of the radius (`0.62` is the
    /// CSS `62%`), in ascending order. Colours are egui's premultiplied `Color32`, so the
    /// interpolation is the premultiplied one CSS requires.
    pub stops: Vec<(f32, Color32)>,
}

impl Radial {
    /// The colour at `p` for a gradient filling `rect`.
    ///
    /// Before the first stop the first colour holds and after the last stop the last, as in CSS.
    /// No stops, or an ellipse with no size, is transparent.
    pub fn color_at(&self, rect: Rect, p: Pos2) -> Color32 {
        let rx = self.w_pct / 100.0 * rect.width();
        let ry = self.h_pct / 100.0 * rect.height();
        let cx = rect.min.x + self.at_x_pct / 100.0 * rect.width();
        let cy = rect.min.y + self.at_y_pct / 100.0 * rect.height();
        let t = if rx > 0.0 && ry > 0.0 {
            ((p.x - cx) / rx).hypot((p.y - cy) / ry)
        } else {
            // A degenerate ellipse: every point is past the end of the ray.
            f32::INFINITY
        };
        stop_color(&self.stops, t)
    }

    /// Draws the gradient over `rect`, clipped to its rounded corners of `radius`.
    ///
    /// A grid mesh whose vertices on the corners are pulled onto the corner arcs, so the fill
    /// ends on the rounded outline without a stencil or a texture.
    pub fn paint(&self, painter: &Painter, rect: Rect, radius: f32) {
        painter.add(self.shape(rect, radius));
    }

    /// The shape [`Radial::paint`] draws, for a caller that places it itself (under content
    /// whose height is only known once it is drawn).
    pub fn shape(&self, rect: Rect, radius: f32) -> Shape {
        mesh_shape(rect, radius, |p| self.color_at(rect, p))
    }
}

/// A CSS linear gradient of two colours: `linear-gradient(<angle>deg, from, to)` (CSS Images 3,
/// "Linear Gradients"), as the mock's active sidebar row (`100deg`, design/mock/index.html:104).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Linear {
    /// The CSS angle in degrees: 0 points up, 90 points right.
    pub angle_deg: f32,
    /// The colour at the start of the gradient line.
    pub from: Color32,
    /// The colour at its end.
    pub to: Color32,
}

impl Linear {
    /// The colour at `p` for a gradient filling `rect`.
    ///
    /// The gradient line passes through the centre of the box at the angle, and is as long as
    /// `|w sin a| + |h cos a|`, so its ends lie on the lines through the corners.
    pub fn color_at(&self, rect: Rect, p: Pos2) -> Color32 {
        let a = self.angle_deg.to_radians();
        let (sin, cos) = (a.sin(), -a.cos());
        let length = (rect.width() * sin).abs() + (rect.height() * cos).abs();
        let t = if length > 0.0 {
            let d = p - rect.center();
            (d.x * sin + d.y * cos) / length + 0.5
        } else {
            1.0
        };
        stop_color(&[(0.0, self.from), (1.0, self.to)], t)
    }

    /// Draws the gradient over `rect`, clipped to its rounded corners of `radius`.
    pub fn paint(&self, painter: &Painter, rect: Rect, radius: f32) {
        painter.add(mesh_shape(rect, radius, |p| self.color_at(rect, p)));
    }
}

/// How many cells the grid has along `length`. A length that no page of one column has gets more: a cell wider
/// than a corner is round would cut the corner off.
fn steps(length: f32) -> u32 {
    if length > ONE_COLUMN {
        GRID * FINER
    } else {
        GRID
    }
}

/// A grid mesh over `rect` whose vertices on the corners are pulled onto the corner arcs, so the
/// fill ends on the rounded outline without a stencil or a texture; `color_at` colours each.
fn mesh_shape(rect: Rect, radius: f32, color_at: impl Fn(Pos2) -> Color32) -> Shape {
    if !(rect.width() > 0.0 && rect.height() > 0.0) {
        return Shape::Noop;
    }
    let mut mesh = Mesh::default();
    let (columns, rows) = (steps(rect.width()), steps(rect.height()));
    let side = columns + 1;
    for j in 0..=rows {
        for i in 0..=columns {
            let fx = i as f32 / columns as f32;
            let fy = j as f32 / rows as f32;
            let raw = Pos2::new(
                rect.min.x + fx * rect.width(),
                rect.min.y + fy * rect.height(),
            );
            let pos = clamp_to_rounded(rect, radius, raw);
            mesh.vertices.push(Vertex {
                pos,
                uv: WHITE_UV,
                color: color_at(pos),
            });
        }
    }
    for j in 0..rows {
        for i in 0..columns {
            let a = j * side + i;
            let b = a + 1;
            let c = a + side;
            let d = c + 1;
            mesh.indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }
    Shape::mesh(mesh)
}

/// The colour on the gradient ray at `t` (0 at the centre, 1 at the radius).
fn stop_color(stops: &[(f32, Color32)], t: f32) -> Color32 {
    let Some(&(first_at, first)) = stops.first() else {
        return Color32::TRANSPARENT;
    };
    if t <= first_at {
        return first;
    }
    for pair in stops.windows(2) {
        let [(a_at, a), (b_at, b)] = pair else {
            continue;
        };
        if t <= *b_at {
            let span = b_at - a_at;
            let k = if span > 0.0 { (t - a_at) / span } else { 1.0 };
            return lerp_premultiplied(*a, *b, k);
        }
    }
    stops.last().map_or(Color32::TRANSPARENT, |&(_, c)| c)
}

/// Linear interpolation of the four premultiplied components (CSS Images 3, "Color Stop Lists":
/// gradients interpolate in premultiplied space).
fn lerp_premultiplied(a: Color32, b: Color32, k: f32) -> Color32 {
    let mix = |x: u8, y: u8| {
        let v = f32::from(x) + (f32::from(y) - f32::from(x)) * k;
        v.round().clamp(0.0, 255.0) as u8
    };
    Color32::from_rgba_premultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

/// The point of the rounded rectangle nearest `p`, for a point in the rectangle's sharp
/// corners; points elsewhere are unchanged.
fn clamp_to_rounded(rect: Rect, radius: f32, p: Pos2) -> Pos2 {
    let r = radius.clamp(0.0, rect.width().min(rect.height()) / 2.0);
    let cx = p.x.clamp(rect.min.x + r, rect.max.x - r);
    let cy = p.y.clamp(rect.min.y + r, rect.max.y - r);
    let centre = Pos2::new(cx, cy);
    let off = p - centre;
    let len = off.length();
    if len > r && len > 0.0 {
        centre + off * (r / len)
    } else {
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Color32, Pos2, Rect};

    // The mock's hero: `radial-gradient(90% 120% at 0% 0%, <tone> 0%, transparent 62%)`.
    // derived-doc: design/mock/index.html:212, commit 2428585
    fn hero() -> Radial {
        Radial {
            w_pct: 90.0,
            h_pct: 120.0,
            at_x_pct: 0.0,
            at_y_pct: 0.0,
            stops: vec![
                (0.0, Color32::from_rgb(59, 75, 216)),
                (0.62, Color32::TRANSPARENT),
            ],
        }
    }

    const RECT: fn() -> Rect =
        || Rect::from_min_size(Pos2::new(10.0, 20.0), egui::vec2(400.0, 200.0));

    // derived-doc: https://www.w3.org/TR/css-images-3/#radial-gradients, read 2026-11-30:
    // the gradient ray starts at the centre, where the colour is the first stop.
    #[test]
    fn radial_hero_corner_and_edge() {
        let r = RECT();
        assert_eq!(hero().color_at(r, r.min), Color32::from_rgb(59, 75, 216));
        // The 62% stop lies where the ellipse (radii 90% of 400 = 360, 120% of 200 = 240)
        // has scaled by 0.62: x = 0.62 * 360 = 223.2 along the top edge.
        let at_stop = Pos2::new(r.min.x + 223.2, r.min.y);
        assert_eq!(hero().color_at(r, at_stop), Color32::TRANSPARENT);
        // Past the last stop the last colour continues.
        let far = Pos2::new(r.max.x, r.max.y);
        assert_eq!(hero().color_at(r, far), Color32::TRANSPARENT);
    }

    // Premultiplied interpolation (css-images-3 "Color Stop" interpolation): halfway between an
    // opaque colour and transparent is that colour at half alpha, so every premultiplied
    // component halves: (59, 75, 216, 255) -> (29.5, 37.5, 108, 127.5), rounded.
    #[test]
    fn halfway_to_transparent_halves_the_premultiplied_components() {
        let r = RECT();
        let half = Pos2::new(r.min.x + 0.31 * 360.0, r.min.y);
        let c = hero().color_at(r, half);
        let near = |a: u8, b: u8| a.abs_diff(b) <= 1;
        assert!(
            near(c.r(), 30) && near(c.g(), 38) && near(c.b(), 108) && near(c.a(), 128),
            "{c:?}"
        );
    }

    // The centre is `at_x_pct`/`at_y_pct` of the box: 100% 100% is the bottom right corner.
    // derived-doc: design/mock/index.html:213 (`at 100% 100%`), commit 2428585
    #[test]
    fn centre_follows_at_percentages() {
        let r = RECT();
        let g = Radial {
            w_pct: 70.0,
            h_pct: 90.0,
            at_x_pct: 100.0,
            at_y_pct: 100.0,
            stops: vec![(0.0, Color32::WHITE), (0.7, Color32::TRANSPARENT)],
        };
        assert_eq!(g.color_at(r, r.max), Color32::WHITE);
        assert_eq!(g.color_at(r, r.min), Color32::TRANSPARENT);
    }

    // derived-doc: https://www.w3.org/TR/css-images-3/#linear-gradients, read 2026-11-30: at 90deg
    // the line runs left to right across the width, so the first colour holds at the left edge
    // and the last at the right edge; at 180deg it runs top to bottom.
    #[test]
    fn linear_runs_along_the_angle() {
        let r = RECT();
        let g = Linear {
            angle_deg: 90.0,
            from: Color32::WHITE,
            to: Color32::TRANSPARENT,
        };
        assert_eq!(
            g.color_at(r, Pos2::new(r.min.x, r.center().y)),
            Color32::WHITE
        );
        assert_eq!(
            g.color_at(r, Pos2::new(r.max.x, r.center().y)),
            Color32::TRANSPARENT
        );
        let mid = g.color_at(r, r.center());
        assert!(mid.a().abs_diff(128) <= 1, "{mid:?}");
        let down = Linear {
            angle_deg: 180.0,
            ..g
        };
        assert_eq!(
            down.color_at(r, Pos2::new(r.center().x, r.min.y)),
            Color32::WHITE
        );
        assert_eq!(
            down.color_at(r, Pos2::new(r.center().x, r.max.y)),
            Color32::TRANSPARENT
        );
    }

    // derived-doc: https://www.w3.org/TR/css-images-3/#linear-gradients, read 2026-11-30: "the
    // gradient line's length is such that the 0% and 100% points lie on the lines through the
    // corners": for 100deg, which points right and a little down, the top left corner is the 0%
    // point and the bottom right corner the 100% one.
    #[test]
    fn linear_corners_are_the_ends_of_the_line() {
        let r = Rect::from_min_size(Pos2::ZERO, egui::vec2(200.0, 50.0));
        let g = Linear {
            angle_deg: 100.0,
            from: Color32::WHITE,
            to: Color32::TRANSPARENT,
        };
        assert_eq!(g.color_at(r, Pos2::ZERO), Color32::WHITE);
        assert_eq!(g.color_at(r, Pos2::new(200.0, 50.0)), Color32::TRANSPARENT);
    }

    // The hero across two columns (design/mock/NOTES.md, "Wide windows"): its fill ends on the same rounded corner.
    #[test]
    fn a_wide_fill_reaches_its_round_corners() {
        let r = Rect::from_min_size(Pos2::ZERO, egui::vec2(1464.0, 230.0));
        let Shape::Mesh(mesh) = hero().shape(r, 29.0) else {
            panic!("a mesh");
        };
        let covered = |p: Pos2| {
            mesh.indices.chunks(3).any(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.vertices[i as usize].pos);
                let side = |a: Pos2, b: Pos2| (b - a).rot90().dot(p - a);
                let sides = [side(a, b), side(b, c), side(c, a)];
                sides.iter().all(|s| *s >= -0.01) || sides.iter().all(|s| *s <= 0.01)
            })
        };
        // Along the arc of the first corner, one point inside.
        for degrees in (5..90_u8).step_by(5) {
            let (sin, cos) = f32::from(degrees).to_radians().sin_cos();
            let p = Pos2::new(29.0 - 28.0 * cos, 29.0 - 28.0 * sin);
            assert!(covered(p), "{degrees}: {p:?}");
        }
    }

    #[test]
    fn rounded_clamp_pulls_corner_points_inside() {
        let r = RECT();
        let p = clamp_to_rounded(r, 14.0, r.min);
        // The corner circle's centre is 14 in from both edges; the nearest boundary point to
        // the sharp corner lies on the circle, 14 away from that centre.
        let c = Pos2::new(r.min.x + 14.0, r.min.y + 14.0);
        assert!(((p - c).length() - 14.0).abs() < 1e-3);
        // Points already inside do not move.
        let inside = r.center();
        assert_eq!(clamp_to_rounded(r, 14.0, inside), inside);
    }
}
