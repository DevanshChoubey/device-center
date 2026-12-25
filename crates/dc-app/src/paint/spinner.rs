//! The pending spinner: the mock's `.mode .spin`.

use std::f32::consts::{FRAC_PI_4, TAU};

use egui::{Color32, Painter, Pos2, Shape, Stroke};

/// Seconds per turn (mock `animation: spin .8s linear infinite`).
const TURN_SECONDS: f64 = 0.8;
/// Stroke width: the mock's `border: 2px`.
const STROKE: f32 = 2.0;
/// Radius of the stroke's centre line: half the 14 px box, less half the border.
const RADIUS: f32 = 6.0;
/// Segments of the 270 degree arc.
const SEGMENTS: u32 = 24;

/// The rotation, in radians clockwise on screen, at `seconds` since an arbitrary start.
pub fn turn_angle(seconds: f64) -> f32 {
    ((seconds % TURN_SECONDS) / TURN_SECONDS * f64::from(TAU)) as f32
}

/// The ring's points at rotation `angle`: the 270 degrees that are not the clear right quarter
/// (`border-right-color: transparent`), which is centred on `angle` (0 is to the right).
fn arc_points(center: Pos2, angle: f32) -> Vec<Pos2> {
    let start = angle + FRAC_PI_4;
    let sweep = TAU - 2.0 * FRAC_PI_4;
    (0..=SEGMENTS)
        .map(|i| {
            let a = start + sweep * i as f32 / SEGMENTS as f32;
            center + egui::vec2(a.cos(), a.sin()) * RADIUS
        })
        .collect()
}

/// Draws the spinner (a 14 px ring) at `center` in `tone`, and asks for the next frame, so it
/// turns only while it is on screen.
pub fn spinner(painter: &Painter, center: Pos2, tone: Color32) {
    let ctx = painter.ctx();
    let time = ctx.input(|i| i.time);
    // A test can freeze the clock (see `testing::freeze_spinner`); the app never does.
    #[cfg(feature = "test-seams")]
    let time = crate::testing::spinner_clock(ctx).unwrap_or(time);
    #[cfg(feature = "test-seams")]
    crate::testing::spinner_was_drawn(ctx);
    let angle = turn_angle(time);
    painter.add(Shape::line(
        arc_points(center, angle),
        Stroke::new(STROKE, tone),
    ));
    ctx.request_repaint();
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Pos2;
    use std::f32::consts::TAU;

    // derived-doc: design/mock/index.html:268, commit 2428585 (`animation: spin .8s linear infinite`), :270.
    #[test]
    fn one_turn_takes_0_8_seconds() {
        // A whole turn is back at the start.
        assert!(turn_angle(0.8).abs() < 1e-5);
        assert!((turn_angle(0.6) - 0.75 * TAU).abs() < 1e-5);
        assert!((turn_angle(1.0) - 0.25 * TAU).abs() < 1e-5);
        assert!((turn_angle(0.4) - TAU / 2.0).abs() < 1e-5);
        assert!(turn_angle(0.0).abs() < 1e-6);
    }

    // derived-doc: design/mock/index.html:268, commit 2428585: 14 px box, `border: 2px solid`, so the stroke's
    // centre line is at radius 7 - 1 = 6; `border-right-color: transparent` clears the right
    // quarter, the 90 degrees between -45 and +45 (the diagonal border joins).
    #[test]
    fn ring_has_radius_6_and_a_clear_right_quarter() {
        let c = Pos2::new(100.0, 50.0);
        let pts = arc_points(c, 0.0);
        assert!(pts.len() > 8);
        for p in &pts {
            assert!(((*p - c).length() - 6.0).abs() < 1e-3);
            let ang = (p.y - c.y).atan2(p.x - c.x).to_degrees();
            assert!(
                !(-44.9..44.9).contains(&ang),
                "point inside the clear quarter: {ang}"
            );
        }
        // It runs the other 270 degrees to the diagonals.
        let first = (pts[0].y - c.y).atan2(pts[0].x - c.x).to_degrees();
        let last = pts[pts.len() - 1];
        let last = (last.y - c.y).atan2(last.x - c.x).to_degrees();
        assert!(
            (first - 45.0).abs() < 0.1 && (last + 45.0).abs() < 0.1,
            "{first} {last}"
        );
    }

    #[test]
    fn rotation_turns_the_gap() {
        let c = Pos2::ZERO;
        let turned = arc_points(c, std::f32::consts::FRAC_PI_2);
        // A quarter turn (clockwise on screen, y down) moves the gap to the bottom.
        for p in &turned {
            let ang = (p.y - c.y).atan2(p.x - c.x).to_degrees();
            assert!(!(45.1..134.9).contains(&ang), "{ang}");
        }
    }
}
