//! Type styles: one [`TextSpec`] per text style of the mock, and the egui format they make.

use egui::{Color32, FontFamily, FontId, TextFormat};

/// The narrowest optical size of Inter's `opsz` axis (the mock's body text).
const OPSZ_MIN: f32 = 14.0;
/// The widest optical size of Inter's `opsz` axis.
const OPSZ_MAX: f32 = 32.0;

/// One text style of the mock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextSpec {
    /// `font-size` in logical px.
    pub size: f32,
    /// `font-weight`, the `wght` axis value.
    pub weight: u16,
    /// `letter-spacing` in em (a multiple of the size).
    pub letter_spacing_em: f32,
    /// `line-height` as the CSS unitless multiple of the size, or `None` for `normal`.
    pub line_height: Option<f32>,
}

const fn spec(
    size: f32,
    weight: u16,
    letter_spacing_em: f32,
    line_height: Option<f32>,
) -> TextSpec {
    TextSpec {
        size,
        weight,
        letter_spacing_em,
        line_height,
    }
}

/// `body`: design/mock/index.html:66.
pub const BODY: TextSpec = spec(13.0, 400, 0.0, None);
/// `.nav-name`: design/mock/index.html:74-340.
pub const NAV_NAME: TextSpec = spec(13.5, 600, 0.0, None);
/// `.nav-sub`: design/mock/index.html:74-340.
pub const NAV_SUB: TextSpec = spec(11.5, 400, 0.0, None);
/// `.nav-label`: design/mock/index.html:74-340.
pub const NAV_LABEL: TextSpec = spec(12.0, 600, 0.0, None);
/// `.nav-badge`: design/mock/index.html:74-340.
pub const NAV_BADGE: TextSpec = spec(11.0, 700, 0.0, None);
/// `.main-title`: design/mock/index.html:74-340.
pub const MAIN_TITLE: TextSpec = spec(13.0, 600, 0.0, None);
/// `.group-title`: design/mock/index.html:74-340.
pub const GROUP_TITLE: TextSpec = spec(17.0, 650, -0.01, None);
/// `.row-title`: design/mock/index.html:74-340.
pub const ROW_TITLE: TextSpec = spec(13.5, 500, 0.0, None);
/// `.row-sub`: design/mock/index.html:74-340.
pub const ROW_SUB: TextSpec = spec(12.0, 400, 0.0, Some(1.35));
/// `.footnote`: design/mock/index.html:74-340.
pub const FOOTNOTE: TextSpec = spec(12.0, 400, 0.0, Some(1.45));
/// `.fresh`: design/mock/index.html:74-340.
pub const FRESH: TextSpec = spec(12.0, 400, 0.0, None);
/// `.hero-name`: design/mock/index.html:74-340.
pub const HERO_NAME: TextSpec = spec(36.0, 700, -0.03, Some(1.05));
/// `.hero-model`: design/mock/index.html:74-340.
pub const HERO_MODEL: TextSpec = spec(14.0, 400, 0.0, None);
/// `.batt-num`: design/mock/index.html:74-340.
pub const BATT_NUM: TextSpec = spec(40.0, 300, -0.04, Some(1.0));
/// `.batt-num small`: design/mock/index.html:74-340.
pub const BATT_NUM_UNIT: TextSpec = spec(17.0, 500, 0.0, None);
/// `.batt-label`: design/mock/index.html:74-340.
pub const BATT_LABEL: TextSpec = spec(12.0, 400, 0.0, None);
/// `.mode span`: design/mock/index.html:74-340.
pub const MODE_LABEL: TextSpec = spec(13.0, 600, 0.0, None);
/// `.mode-status`: design/mock/index.html:74-340.
pub const MODE_STATUS: TextSpec = spec(12.0, 400, 0.0, None);
/// `.slider-row .lbl`: design/mock/index.html:74-340.
pub const SLIDER_LABEL: TextSpec = spec(12.5, 400, 0.0, None);
/// `.home-head h1`: design/mock/index.html:74-340.
pub const HOME_TITLE: TextSpec = spec(34.0, 700, -0.03, None);
/// `.home-head p`: design/mock/index.html:74-340.
pub const HOME_SUB: TextSpec = spec(14.0, 400, 0.0, None);
/// `.card-name`: design/mock/index.html:74-340.
pub const CARD_NAME: TextSpec = spec(16.0, 650, -0.01, None);
/// `.card-mode`: design/mock/index.html:74-340.
pub const CARD_MODE: TextSpec = spec(12.5, 400, 0.0, None);
/// `.mb`: design/mock/index.html:74-340.
pub const MINIBATT: TextSpec = spec(12.0, 400, 0.0, None);
/// `.metric b`: design/mock/index.html:74-340.
pub const METRIC_VALUE: TextSpec = spec(30.0, 300, -0.03, None);
/// `.dialog h2 (bold by default)`: design/mock/index.html:74-340.
pub const DIALOG_TITLE: TextSpec = spec(18.0, 700, -0.01, None);
/// `.facts div`: design/mock/index.html:74-340.
pub const FACTS_ROW: TextSpec = spec(12.5, 400, 0.0, None);
/// `.tray-foot button`: design/mock/index.html:74-340.
pub const TRAY_FOOT_BUTTON: TextSpec = spec(12.0, 600, 0.0, None);

/// The egui format of a style in `color`, set in Inter: `wght` is the weight and `opsz` the size
/// clamped to the axis range (14 to 32), as a browser sets `font-optical-sizing: auto`; letter
/// spacing is `em x size`; the line height is the multiple times the size.
pub fn format(spec: TextSpec, color: Color32) -> TextFormat {
    let mut format = TextFormat {
        font_id: FontId::new(spec.size, FontFamily::Proportional),
        extra_letter_spacing: spec.letter_spacing_em * spec.size,
        line_height: spec.line_height.map(|multiple| multiple * spec.size),
        color,
        ..TextFormat::default()
    };
    format
        .coords
        .push(u32::from_be_bytes(*b"wght"), f32::from(spec.weight));
    format.coords.push(
        u32::from_be_bytes(*b"opsz"),
        spec.size.clamp(OPSZ_MIN, OPSZ_MAX),
    );
    format
}
