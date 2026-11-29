//! CSS `box-shadow` / `drop-shadow()` values as egui shadows.

use egui::Color32;
use egui::epaint::Shadow;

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
