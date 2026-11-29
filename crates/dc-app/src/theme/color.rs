//! CSS `color-mix(in srgb, ...)`.

use egui::Color32;

/// The second operand of [`mix`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mix {
    /// CSS `transparent`: premultiplied zero, so the result is the first colour at less alpha.
    Transparent,
    /// Another colour.
    Color(Color32),
}

/// A colour as premultiplied floats `[r, g, b, a]`, each in 0..=1.
fn premultiplied(color: Color32) -> [f32; 4] {
    let [red, green, blue, alpha] = color.to_srgba_unmultiplied().map(|v| f32::from(v) / 255.0);
    [red * alpha, green * alpha, blue * alpha, alpha]
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0..=255 before the cast"
)]
fn byte(v: f32) -> u8 {
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

/// `color-mix(in srgb, a pct%, b)`: `a` weighted `pct` percent (clamped to 100), `b` the rest,
/// mixed on premultiplied channels and un-premultiplied again, as CSS Color 5 specifies.
///
/// Spec: <https://www.w3.org/TR/css-color-5/#color-mix> (read 2026-11-30).
pub fn mix(a: Color32, pct: u8, b: Mix) -> Color32 {
    let p1 = f32::from(pct.min(100)) / 100.0;
    let p2 = 1.0 - p1;
    let [ar, ag, ab, aa] = premultiplied(a);
    let [br, bg, bb, ba] = match b {
        Mix::Transparent => [0.0; 4],
        Mix::Color(c) => premultiplied(c),
    };
    let blend = |x: f32, y: f32| x * p1 + y * p2;
    let (r, g, bl, alpha) = (blend(ar, br), blend(ag, bg), blend(ab, bb), blend(aa, ba));
    if alpha <= 0.0 {
        return Color32::TRANSPARENT;
    }
    Color32::from_rgba_unmultiplied(
        byte(r / alpha),
        byte(g / alpha),
        byte(bl / alpha),
        byte(alpha),
    )
}
