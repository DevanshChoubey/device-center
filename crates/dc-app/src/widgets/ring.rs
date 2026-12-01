//! The battery ring around a sidebar chip (mock `navRing`, design/mock/index.html:767-777).
//!
//! The track is a circle of radius 18.5 and stroke 2.5 in `--fill-2`; the arc starts at 12 o'clock
//! and runs clockwise for the lowest known charge, with round caps. When no part is known the
//! track is dashed (2.5 on, 3.5 off) and there is no arc: unknown is never drawn as empty.

use std::f32::consts::{FRAC_PI_2, TAU};

use egui::{Color32, Painter, Pos2, Shape, Stroke, pos2};

use super::steps;
use crate::theme::size::{RING_DASH, RING_GAP, RING_RADIUS, RING_STROKE};
use crate::theme::tokens::Palette;
use crate::view::nav::{RingColor, RingView};

/// Points per full turn of the polyline that approximates the circle.
const STEPS: u16 = 96;

/// The arc's colour (`stroke` of `navRing`'s arc).
fn arc_color(color: RingColor, pal: &Palette) -> Color32 {
    match color {
        RingColor::Green => pal.green,
        RingColor::Orange => pal.orange,
        RingColor::Red => pal.red,
        RingColor::Grey => pal.text_3a,
    }
}

/// The point at `fraction` of a turn clockwise from 12 o'clock.
fn on_circle(center: Pos2, fraction: f32) -> Pos2 {
    let angle = fraction * TAU - FRAC_PI_2;
    pos2(
        center.x + RING_RADIUS * angle.cos(),
        center.y + RING_RADIUS * angle.sin(),
    )
}

/// The polyline of the first `fraction` of a turn.
fn arc_points(center: Pos2, fraction: f32) -> Vec<Pos2> {
    let count = steps(f32::from(STEPS) * fraction).max(1);
    (0..=count)
        .map(|i| on_circle(center, fraction * f32::from(i) / f32::from(count)))
        .collect()
}

/// The track as dashes (`stroke-dasharray="2.5 3.5"`), the first starting at 12 o'clock; the
/// last is cut at the circumference like SVG's.
fn dashed_track(painter: &Painter, center: Pos2, stroke: Stroke) {
    let circumference = TAU * RING_RADIUS;
    let mut start = 0.0;
    while start < circumference {
        let end = (start + RING_DASH).min(circumference);
        let points = (0..=3_u8)
            .map(|i| {
                let along = start + (end - start) * f32::from(i) / 3.0;
                on_circle(center, along / circumference)
            })
            .collect();
        painter.add(Shape::line(points, stroke));
        start += RING_DASH + RING_GAP;
    }
}

/// Draws the ring centred at `center`.
pub fn ring(painter: &Painter, center: Pos2, view: &RingView, pal: &Palette) {
    let track = Stroke::new(RING_STROKE, pal.fill_2);
    if view.dashed {
        dashed_track(painter, center, track);
    } else {
        painter.circle_stroke(center, RING_RADIUS, track);
    }
    // No arc when nothing is known, and none for a charge that is not known.
    let Some(percent) = view.percent.filter(|_| !view.dashed) else {
        return;
    };
    let fraction = f32::from(percent.min(100)) / 100.0;
    if fraction <= 0.0 {
        return;
    }
    let color = arc_color(view.color, pal);
    let stroke = Stroke::new(RING_STROKE, color);
    if fraction >= 1.0 {
        painter.add(Shape::closed_line(arc_points(center, 1.0), stroke));
        return;
    }
    let points = arc_points(center, fraction);
    // `stroke-linecap: round`: a half circle of the stroke's radius past each end.
    let caps = [on_circle(center, 0.0), on_circle(center, fraction)];
    painter.add(Shape::line(points, stroke));
    for cap in caps {
        painter.circle_filled(cap, RING_STROKE / 2.0, color);
    }
}
