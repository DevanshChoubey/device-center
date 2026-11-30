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

/// `.mode:disabled opacity` (design/mock/index.html:269).
pub const MODE_DISABLED_OPACITY: f32 = 0.45;
/// `.nav-chip background`, the tone's percent over transparent (design/mock/index.html:112,
/// commit 2428585).
pub const NAV_CHIP_BG_PERCENT: u8 = 26;
/// `.nav-chip color`, the tone's percent over `--text` (design/mock/index.html:112, commit 2428585).
pub const NAV_CHIP_INK_PERCENT: u8 = 65;
/// `.mode.on box-shadow`, the tone shadow `0 6px 20px color-mix(in srgb, var(--tone) 45%, ...)`
/// (design/mock/index.html:266): offset, blur and the tone's percent.
pub const MODE_ON_SHADOW: ToneShadow = ToneShadow {
    y: 6.0,
    blur: 20.0,
    percent: 45,
};
/// `.mode.on box-shadow`, the inset highlight `inset 0 1px 0 rgba(255,255,255,.3)`
/// (design/mock/index.html:266): its alpha.
pub const MODE_ON_HIGHLIGHT_ALPHA: f32 = 0.3;
/// `.scrim background`, `rgba(5,6,15,.35)` (design/mock/index.html:329): the colour's channels.
pub const SCRIM_RGB: [u8; 3] = [5, 6, 15];
/// `.scrim background`, the alpha (design/mock/index.html:329).
pub const SCRIM_ALPHA: f32 = 0.35;
/// `.nav-item.active` ring, `color-mix(in srgb, var(--tone) 38%, transparent)`
/// (design/mock/index.html:106): the tone's percent.
pub const NAV_ACTIVE_RING_PERCENT: u8 = 38;
/// `.nav-item.active` gradient start, `color-mix(in srgb, var(--tone) 30%, transparent)`
/// (design/mock/index.html:105): the tone's percent.
pub const NAV_ACTIVE_FROM_PERCENT: u8 = 30;
/// `.nav-item.active` gradient end, `color-mix(in srgb, var(--tone) 12%, transparent)`
/// (design/mock/index.html:105): the tone's percent.
pub const NAV_ACTIVE_TO_PERCENT: u8 = 12;
/// `.nav-item.active` gradient angle, `linear-gradient(100deg, ...)` (design/mock/index.html:105).
pub const NAV_ACTIVE_ANGLE_DEG: f32 = 100.0;

/// A CSS `box-shadow` in a device tone: `0 y blur color-mix(in srgb, var(--tone) percent%,
/// transparent)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToneShadow {
    /// Vertical offset in px.
    pub y: f32,
    /// Blur radius in px.
    pub blur: f32,
    /// The tone's share of the colour, in percent.
    pub percent: u8,
}

/// One layer of a CSS `box-shadow` that is not black: offsets, blur, and the colour as
/// unmultiplied RGBA.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RgbaShadow {
    /// Horizontal offset in px.
    pub x: f32,
    /// Vertical offset in px.
    pub y: f32,
    /// Blur radius in px.
    pub blur: f32,
    /// Spread in px.
    pub spread: f32,
    /// The colour's red, green and blue.
    pub rgb: [u8; 3],
    /// The colour's alpha, 0 to 1.
    pub alpha: f32,
}

/// `--shadow` of the light theme (design/mock/index.html:37), the dialog's `box-shadow`
/// (:330).
pub const DIALOG_SHADOW_LIGHT: [RgbaShadow; 2] = [
    RgbaShadow {
        x: 0.0,
        y: 40.0,
        blur: 100.0,
        spread: 0.0,
        rgb: [10, 12, 40],
        alpha: 0.45,
    },
    RgbaShadow {
        x: 0.0,
        y: 8.0,
        blur: 24.0,
        spread: 0.0,
        rgb: [10, 12, 40],
        alpha: 0.2,
    },
];
/// `--shadow` of the dark theme (design/mock/index.html:60), the dialog's `box-shadow` (:330).
pub const DIALOG_SHADOW_DARK: [RgbaShadow; 2] = [
    RgbaShadow {
        x: 0.0,
        y: 40.0,
        blur: 100.0,
        spread: 0.0,
        rgb: [0, 0, 0],
        alpha: 0.6,
    },
    RgbaShadow {
        x: 0.0,
        y: 0.0,
        blur: 0.0,
        spread: 1.0,
        rgb: [255, 255, 255],
        alpha: 0.08,
    },
];

/// `--float` of the light theme, its drop shadow (design/mock/index.html:38): the sidebar's and
/// the main bar capsules' `box-shadow`. The inset highlight that follows it in the CSS is
/// drawn as a line (gap G27).
pub const FLOAT_SHADOW_LIGHT: RgbaShadow = RgbaShadow {
    x: 0.0,
    y: 12.0,
    blur: 40.0,
    spread: 0.0,
    rgb: [10, 12, 40],
    alpha: 0.14,
};
/// `--float` of the dark theme, its drop shadow (design/mock/index.html:61).
pub const FLOAT_SHADOW_DARK: RgbaShadow = RgbaShadow {
    x: 0.0,
    y: 12.0,
    blur: 40.0,
    spread: 0.0,
    rgb: [0, 0, 0],
    alpha: 0.35,
};
/// `.add-btn.active, .gear-btn.active background`: the accent's share, in percent
/// (design/mock/index.html:138).
pub const FOOT_ACTIVE_BG_PERCENT: u8 = 25;
/// `.add-btn.active, .gear-btn.active border-color`: the accent's share, in percent
/// (design/mock/index.html:138).
pub const FOOT_ACTIVE_BORDER_PERCENT: u8 = 45;

/// `.chip[aria-pressed="true"] background`: the tone's percent over transparent
/// (design/mock/index.html:377, commit ad7aa27).
pub const CHIP_ON_FILL_PERCENT: u8 = 22;
