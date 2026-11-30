//! CSS `box-shadow` / `drop-shadow()` values as egui shadows.

use egui::epaint::Shadow;
use egui::{Color32, CornerRadius, Rect, Shape, Vec2};

/// A CSS shadow `x y blur color` (no spread) as an egui [`Shadow`].
///
/// egui 0.36 documents `Shadow::blur` as "the width of the fuzzy penumbra" and reaches only
/// `0.5 * blur` past the caster's edge (`Shadow::margin`), so it is the full width of the fade.
/// CSS Backgrounds 3 defines the blur radius as a Gaussian with sigma = radius / 2, which fades
/// over one radius on each side of the edge: a width of `2 * radius`. So the egui blur is twice
/// the CSS blur. Offsets are whole points in egui; values past `i8`/`u8` saturate, and a negative
/// or NaN blur is a sharp shadow.
pub fn css_shadow(x: f32, y: f32, blur: f32, color: Color32) -> Shadow {
    Shadow {
        offset: [saturate_i8(x), saturate_i8(y)],
        blur: saturate_u8(2.0 * blur),
        spread: 0,
        color,
    }
}

/// Layers in [`css_shadow_shapes`]'s fallback.
const SOFT_LAYERS: u8 = 10;

/// A CSS shadow `x y blur color` cast by `rect` as shapes, for any size of caster.
///
/// egui's blurred rectangle cannot fade over more than the smallest side of its caster: it clamps
/// the blur, grows the corner radius past half the height and draws fan artefacts at the corners
/// (a 30 px tray segment under a 20 px CSS blur). When the caster is too small for the shadow's
/// blur, the shadow is drawn as stacked feathered rounded rectangles that follow the same fade,
/// a Gaussian of sigma = blur / 2 across the edge, flattened as far as a caster narrower than the
/// fade really flattens it.
pub fn css_shadow_shapes(
    rect: Rect,
    corner: impl Into<CornerRadius>,
    x: f32,
    y: f32,
    blur: f32,
    color: Color32,
) -> Vec<Shape> {
    let corner = corner.into();
    let shadow = css_shadow(x, y, blur, color);
    let side = rect.width().min(rect.height());
    if f32::from(shadow.blur) <= side {
        return vec![Shape::from(shadow.as_shape(rect, corner))];
    }
    let sigma = (blur / 2.0).max(f32::EPSILON);
    let reach = 2.0 * sigma;
    let cast = rect.translate(Vec2::new(
        f32::from(shadow.offset[0]),
        f32::from(shadow.offset[1]),
    ));
    // The share of the full shadow that reaches the middle of a caster `side` wide.
    let peak = 2.0 * cdf(side / (2.0 * sigma)) - 1.0;
    let ds: Vec<f32> = (0..=SOFT_LAYERS)
        .map(|j| reach - 2.0 * reach * f32::from(j) / f32::from(SOFT_LAYERS))
        // Inside this the layer has no area.
        .filter(|d| *d > -side / 2.0)
        .collect();
    let Some(innermost) = ds.last().copied() else {
        return Vec::new();
    };
    let full = f32::from(color.a()) / 255.0;
    let scale = peak / (1.0 - cdf(innermost / sigma)).max(f32::EPSILON);
    let mut shapes = Vec::new();
    let mut before = 0.0_f32;
    for d in ds {
        let cumulative = (full * scale * (1.0 - cdf(d / sigma))).clamp(0.0, full);
        let alpha = (1.0 - (1.0 - cumulative) / (1.0 - before).max(f32::EPSILON)).clamp(0.0, 1.0);
        before = cumulative;
        // `r()/g()/b()` are premultiplied: take the straight channels, then apply this layer's alpha.
        let [cr, cg, cb, _] = color.to_srgba_unmultiplied();
        let layer = Color32::from_rgba_unmultiplied(cr, cg, cb, to_alpha(alpha));
        // The shadow's corners follow the caster's (uniform) radius, grown or shrunk with `d`.
        let radius = CornerRadius::same(to_radius(f32::from(corner.nw) + d));
        shapes.push(Shape::rect_filled(cast.expand(d), radius, layer));
    }
    shapes
}

/// The normal distribution's cumulative function, as the logistic curve that approximates it.
fn cdf(x: f32) -> f32 {
    1.0 / (1.0 + (-1.702 * x).exp())
}

fn to_radius(v: f32) -> u8 {
    v.max(0.0).round() as u8
}

fn to_alpha(v: f32) -> u8 {
    (v * 255.0).round() as u8
}

fn saturate_i8(v: f32) -> i8 {
    // `as` saturates for floats and maps NaN to 0, which is the behaviour wanted here.
    v.round() as i8
}

fn saturate_u8(v: f32) -> u8 {
    v.round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Color32;

    // derived-doc: https://www.w3.org/TR/css-backgrounds-3/#shadow-blur, read 2026-11-30: the
    // shadow is a Gaussian blur with sigma = blur / 2, so it fades over blur px each side of the
    // edge (2 * blur wide); egui's `blur` is the whole penumbra width (epaint 0.36 `Shadow`
    // docs, and `margin()` reaching 0.5 * blur past the edge).
    // Mock: `drop-shadow(0 18px 30px rgba(0,0,0,.28))`, design/mock/index.html:217.
    #[test]
    fn css_blur_is_twice_as_wide_in_egui() {
        let c = Color32::from_black_alpha(71);
        let s = css_shadow(0.0, 18.0, 30.0, c);
        assert_eq!(s.offset, [0, 18]);
        assert_eq!(s.blur, 60);
        assert_eq!(s.spread, 0);
        assert_eq!(s.color, c);
    }

    // I5: egui's `r()/g()/b()` are premultiplied by alpha, so a layer drawn in the tone at alpha `a`
    // has premultiplied channels tone x a / 255. (Applying alpha twice drew a dark halo.)
    #[test]
    fn fallback_layers_keep_the_colour_of_the_shadow() {
        let tone = Color32::from_rgb(108, 123, 255);
        let color = tone.gamma_multiply(0.45);
        let layers = css_shadow_shapes(
            egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(100.0, 30.0)),
            15,
            0.0,
            6.0,
            20.0,
            color,
        );
        assert!(layers.len() > 1, "the fallback was not taken");
        for shape in layers {
            let Shape::Rect(r) = shape else {
                panic!("a layer is a rect")
            };
            let a = f32::from(r.fill.a()) / 255.0;
            for (got, tone) in [
                (r.fill.r(), tone.r()),
                (r.fill.g(), tone.g()),
                (r.fill.b(), tone.b()),
            ] {
                let want = f32::from(tone) * a;
                assert!(
                    (f32::from(got) - want).abs() <= 1.0,
                    "{:?} is not the tone at {a}",
                    r.fill
                );
            }
        }
    }

    #[test]
    fn out_of_range_values_saturate() {
        let s = css_shadow(-500.0, 500.0, 500.0, Color32::BLACK);
        assert_eq!(s.offset, [i8::MIN, i8::MAX]);
        assert_eq!(s.blur, u8::MAX);
        // A negative or NaN blur is a sharp shadow.
        assert_eq!(css_shadow(0.0, 0.0, -3.0, Color32::BLACK).blur, 0);
        assert_eq!(css_shadow(0.0, 0.0, f32::NAN, Color32::BLACK).blur, 0);
    }
}
