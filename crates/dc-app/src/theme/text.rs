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
/// `.nav-name`: design/mock/index.html:118.
pub const NAV_NAME: TextSpec = spec(13.5, 600, 0.0, None);
/// `.nav-sub`: design/mock/index.html:119.
pub const NAV_SUB: TextSpec = spec(11.5, 400, 0.0, None);
/// `.nav-label`: design/mock/index.html:97.
pub const NAV_LABEL: TextSpec = spec(12.0, 600, 0.0, None);
/// `.nav-badge`: design/mock/index.html:128.
pub const NAV_BADGE: TextSpec = spec(11.0, 700, 0.0, None);
/// `body[data-rail] .nav-badge`: design/mock/index.html:457.
pub const NAV_BADGE_RAIL: TextSpec = spec(10.5, 700, 0.0, None);
/// `.main-title`: design/mock/index.html:154.
pub const MAIN_TITLE: TextSpec = spec(13.0, 600, 0.0, None);
/// `.group-title`: design/mock/index.html:160.
pub const GROUP_TITLE: TextSpec = spec(17.0, 650, -0.01, None);
/// `.row-title`: design/mock/index.html:173.
pub const ROW_TITLE: TextSpec = spec(13.5, 500, 0.0, None);
/// `.row-sub`: design/mock/index.html:174.
pub const ROW_SUB: TextSpec = spec(12.0, 400, 0.0, Some(1.35));
/// `.footnote`: design/mock/index.html:178.
pub const FOOTNOTE: TextSpec = spec(12.0, 400, 0.0, Some(1.45));
/// `.fresh`: design/mock/index.html:199.
pub const FRESH: TextSpec = spec(12.0, 400, 0.0, None);
/// `.hero-name`: design/mock/index.html:221.
pub const HERO_NAME: TextSpec = spec(36.0, 700, -0.03, Some(1.05));
/// `.hero-model`: design/mock/index.html:222.
pub const HERO_MODEL: TextSpec = spec(14.0, 400, 0.0, None);
/// `.batt-num`: design/mock/index.html:230.
pub const BATT_NUM: TextSpec = spec(40.0, 300, -0.04, Some(1.0));
/// `.batt-num` of a level that is a word: `font-size:26px` (design/mock/index.html `batteries()`).
pub const BATT_WORD: TextSpec = spec(26.0, 300, -0.04, Some(1.0));
/// `.batt-num small`: design/mock/index.html:231.
pub const BATT_NUM_UNIT: TextSpec = spec(17.0, 500, 0.0, None);
/// `.batt-label`: design/mock/index.html:239.
pub const BATT_LABEL: TextSpec = spec(12.0, 400, 0.0, None);
/// `.mode span`: design/mock/index.html:265 (`line-height: 1.15`).
pub const MODE_LABEL: TextSpec = spec(13.0, 600, 0.0, Some(1.15));
/// `.mode-status`: design/mock/index.html:271.
pub const MODE_STATUS: TextSpec = spec(12.0, 400, 0.0, None);
/// `.slider-row .lbl`: design/mock/index.html:274.
pub const SLIDER_LABEL: TextSpec = spec(12.5, 400, 0.0, None);
/// `.eq-band span`, a band's frequency: design/mock/index.html:313.
pub const EQ_FREQ: TextSpec = spec(11.0, 400, 0.0, None);
/// `.eq-band b`, a band's value: design/mock/index.html:314.
pub const EQ_VALUE: TextSpec = spec(12.0, 600, 0.0, None);
/// `.home-head h1`: design/mock/index.html:279.
pub const HOME_TITLE: TextSpec = spec(34.0, 700, -0.03, None);
/// `.home-head p`: design/mock/index.html:280.
pub const HOME_SUB: TextSpec = spec(14.0, 400, 0.0, None);
/// `.card-name`: design/mock/index.html:295.
pub const CARD_NAME: TextSpec = spec(16.0, 650, -0.01, None);
/// `.card-mode`: design/mock/index.html:296.
pub const CARD_MODE: TextSpec = spec(12.5, 400, 0.0, None);
/// `.mb`: design/mock/index.html:299.
pub const MINIBATT: TextSpec = spec(12.0, 400, 0.0, None);
/// `.metric b`: design/mock/index.html:319.
pub const METRIC_VALUE: TextSpec = spec(30.0, 300, -0.03, None);
/// `.dialog h2 (bold by default)`: design/mock/index.html:333.
pub const DIALOG_TITLE: TextSpec = spec(18.0, 700, -0.01, None);
/// `.facts div`: design/mock/index.html:336.
pub const FACTS_ROW: TextSpec = spec(12.5, 400, 0.0, None);
/// `.tray-foot button`: design/mock/index.html:362.
pub const TRAY_FOOT_BUTTON: TextSpec = spec(12.0, 600, 0.0, None);
/// `.tray-name`: the body size, weight 600 (design/mock/index.html:396).
pub const TRAY_NAME: TextSpec = spec(13.0, 600, 0.0, None);
/// `.tray-off`: 12 px (design/mock/index.html:406).
pub const TRAY_OFF: TextSpec = spec(12.0, 400, 0.0, None);

/// `.nav-name` of a dimmed item: design/mock/index.html:123.
pub const NAV_NAME_DIM: TextSpec = spec(13.5, 500, 0.0, None);
/// `.nav-sub b`: design/mock/index.html:120.
pub const NAV_SUB_BOLD: TextSpec = spec(11.5, 600, 0.0, None);
/// `.nav-sub b` of a dimmed item: design/mock/index.html:124.
pub const NAV_SUB_BOLD_DIM: TextSpec = spec(11.5, 500, 0.0, None);
/// `.mb strong`: design/mock/index.html:305.
pub const MINIBATT_BOLD: TextSpec = spec(12.0, 600, 0.0, None);
/// `.minibatt.stale .mb strong`: design/mock/index.html:307.
pub const MINIBATT_BOLD_STALE: TextSpec = spec(12.0, 500, 0.0, None);
/// `.mode span` in the tray: design/mock/index.html:359.
pub const TRAY_MODE_LABEL: TextSpec = spec(11.0, 600, 0.0, Some(1.15));
/// `.dialog p`: design/mock/index.html:334 (the body size, `line-height: 1.5`).
pub const DIALOG_BODY: TextSpec = spec(13.0, 400, 0.0, Some(1.5));
/// `.dialog p b`: design/mock/index.html:334 (a `b` is bold, 700).
pub const DIALOG_BODY_BOLD: TextSpec = spec(13.0, 700, 0.0, Some(1.5));
/// `.facts b`: design/mock/index.html:336 (a `b` is bold, 700; the size is the row's).
pub const FACTS_VALUE: TextSpec = spec(12.5, 700, 0.0, None);

/// `.row-value`: design/mock/index.html:175 (the body size; only its colour is set).
pub const ROW_VALUE: TextSpec = spec(13.0, 400, 0.0, None);
/// `.btn`: design/mock/index.html:187 (weight 600; the size is the body's).
pub const BTN: TextSpec = spec(13.0, 600, 0.0, None);
/// `.btn.small`: design/mock/index.html:191.
pub const BTN_SMALL: TextSpec = spec(12.0, 600, 0.0, None);
/// `.seg button`: design/mock/index.html:316.
pub const SEG_BUTTON: TextSpec = spec(12.0, 500, 0.0, None);
/// `.seg button.on`: design/mock/index.html:317 (weight 600; the size is `.seg button`'s).
pub const SEG_BUTTON_ON: TextSpec = spec(12.0, 600, 0.0, None);
/// `.banner`: design/mock/index.html:244 (the body size, `line-height: 1.45`).
pub const BANNER: TextSpec = spec(13.0, 400, 0.0, Some(1.45));
/// `.banner b`: design/mock/index.html:252.
pub const BANNER_BOLD: TextSpec = spec(13.0, 600, 0.0, Some(1.45));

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

/// `.nav-label small`: design/mock/index.html:98.
pub const NAV_LABEL_COUNT: TextSpec = spec(11.5, 500, 0.0, None);
/// `.back`: design/mock/index.html:152 (weight 500; the size is the body's).
pub const BACK: TextSpec = spec(13.0, 500, 0.0, None);

/// `.chk-text`, the report of "Check my device": design/mock/index.html.
pub const CHECK_TEXT: TextSpec = spec(12.5, 400, 0.0, Some(1.55));
/// `.chk-note`: design/mock/index.html.
pub const CHECK_NOTE: TextSpec = spec(12.5, 400, 0.0, None);

/// `.chip`: design/mock/index.html:376 (12.5 px, weight 600).
pub const CHIP: TextSpec = spec(12.5, 600, 0.0, None);
/// `.chip[aria-pressed="true"]::before`, the "✓": design/mock/index.html:378 (11 px).
pub const CHIP_CHECK: TextSpec = spec(11.0, 600, 0.0, None);
/// `.status-line`: design/mock/index.html:385 (12 px).
pub const STATUS_LINE: TextSpec = spec(12.0, 400, 0.0, None);
