//! Opacities and shadows of the widget kit, each named after its CSS rule in the mock and
//! checked against it by `tests/tokens.rs`.

/// A CSS `box-shadow` or `drop-shadow` of black: `x y blur rgba(0,0,0,alpha)`, no spread.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlackShadow {
    /// Horizontal offset in px.
    pub x: f32,
    /// Vertical offset in px.
    pub y: f32,
    /// Blur radius in px.
    pub blur: f32,
    /// The alpha of the black, 0 to 1.
    pub alpha: f32,
}

/// `.switch.pending opacity` (design/mock/index.html:184): a write waiting for the device.
pub const PENDING_OPACITY: f32 = 0.55;
/// `.switch:disabled opacity` (design/mock/index.html:185).
pub const DISABLED_OPACITY: f32 = 0.4;
/// `input[type=range]:disabled opacity` (design/mock/index.html:196).
pub const RANGE_DISABLED_OPACITY: f32 = 0.4;

/// `.switch::after box-shadow` (design/mock/index.html:181).
pub const SWITCH_KNOB_SHADOW: BlackShadow = BlackShadow {
    x: 0.0,
    y: 2.0,
    blur: 6.0,
    alpha: 0.25,
};
/// `input[type=range]::-webkit-slider-thumb box-shadow` (design/mock/index.html:194).
pub const RANGE_THUMB_SHADOW: BlackShadow = BlackShadow {
    x: 0.0,
    y: 2.0,
    blur: 8.0,
    alpha: 0.3,
};
/// `.seg button.on box-shadow` (design/mock/index.html:317).
pub const SEG_ON_SHADOW: BlackShadow = BlackShadow {
    x: 0.0,
    y: 2.0,
    blur: 8.0,
    alpha: 0.15,
};
