//! The theme: the mock's tokens, colour mixing and type, point to point (`design/mock/index.html`).
//!
//! Colours and sizes are the mock's CSS values; `tests/tokens.rs` reads the mock itself and
//! checks every one. Floats live here because layout and colour mixing are float maths (rule A8).

#![expect(
    clippy::float_arithmetic,
    reason = "colour mixing and type metrics are float maths; rule A8 allows it in dc-app layout code"
)]

pub mod color;
pub mod effect;
pub mod fonts;
pub mod frame;
pub mod notices;
pub mod size;
pub mod text;
pub mod tokens;
