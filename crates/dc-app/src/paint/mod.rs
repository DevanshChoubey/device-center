//! The paint kit: what egui lacks for the mock's look (gradients, CSS shadows, SVG icons and
//! drawings, the spinner).

// Pixel and colour maths: float maths, float to integer conversions that are clamped or saturating by
// construction, and vertex index and point arithmetic over small fixed grids. Scoped to paint,
// the way rule A8 allows dc-app its float use.
#![expect(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::float_arithmetic,
    reason = "clamped colour and pixel conversions, mesh indices, point and float maths in paint code (rule A8)"
)]

pub mod glass;
pub mod gradient;
pub mod shadow;
pub mod skeleton;
pub mod spinner;
pub mod svg;
