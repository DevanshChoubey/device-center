//! Sizes of the window's own frame in logical px: the window buttons of each OS, the rail, and
//! the space the right-hand buttons take from the page (design/mock/index.html, "Window chrome"
//! and "Window size states", P0-1). Named after the mock's selector and property, as in
//! [`super::size`]; `tests/tokens.rs` checks the ones it can against the mock's CSS.

/// `.winctl.right right` (design/mock/index.html:115).
pub const WINCTL_RIGHT: f32 = 14.0;
/// `.winctl.right top` (design/mock/index.html:115).
pub const WINCTL_TOP: f32 = 10.0;
/// `.winctl.right gap` (design/mock/index.html:115).
pub const WINCTL_GAP: f32 = 2.0;
/// `.winctl.right padding` (design/mock/index.html:115).
pub const WINCTL_PAD: f32 = 2.0;
/// `.winctl.right` border, the glass's 1 px line (design/mock/index.html:116, `border: 1px`).
pub const WINCTL_BORDER: f32 = 1.0;
/// `.winctl.right button width` (design/mock/index.html:123).
pub const WINBTN_WIDTH: f32 = 40.0;
/// `.winctl.right button height` (design/mock/index.html:123).
pub const WINBTN_HEIGHT: f32 = 28.0;
/// `.winctl.right svg width and height` (design/mock/index.html:126).
pub const WINBTN_GLYPH: f32 = 12.0;
/// The glyph's stroke, `stroke-width="1.3"` of its 12 unit box (design/mock/index.html:560-562).
pub const WINBTN_STROKE: f32 = 1.3;
/// `body[data-chrome="right"] .content padding-top` (design/mock/index.html:127).
pub const CONTENT_PAD_TOP_RIGHT_CHROME: f32 = 54.0;
/// `body[data-chrome="right"] .main-bar right` (design/mock/index.html:129).
pub const MAIN_BAR_RIGHT_CHROME: f32 = 170.0;

/// `body[data-rail] .window grid-template-columns` (design/mock/index.html:452).
pub const RAIL_COL: f32 = 82.0;
/// `body[data-rail] .nav padding`, left and right (design/mock/index.html:454).
pub const RAIL_NAV_PAD_X: f32 = 8.0;
/// `body[data-rail] .nav-item padding`, top and bottom (design/mock/index.html:455).
pub const RAIL_ITEM_PAD_Y: f32 = 6.0;
/// `body[data-rail] .nav-badge top` (design/mock/index.html:457).
pub const RAIL_BADGE_TOP: f32 = 2.0;
/// `body[data-rail] .nav-badge right` (design/mock/index.html:457).
pub const RAIL_BADGE_RIGHT: f32 = 6.0;
/// `body[data-rail] .nav-label margin`, top and bottom (design/mock/index.html:458).
pub const RAIL_RULE_MARGIN_Y: f32 = 8.0;
/// `body[data-rail] .nav-label margin`, left and right (design/mock/index.html:458).
pub const RAIL_RULE_MARGIN_X: f32 = 14.0;
/// `body[data-rail] .add-btn width and height` (design/mock/index.html:460).
pub const RAIL_ADD_SIZE: f32 = 44.0;
/// `body[data-rail] .content padding`, left and right (design/mock/index.html:461).
pub const RAIL_CONTENT_PAD_X: f32 = 20.0;

/// The focus ring's width: `outline: 2px solid var(--focus)` (design/mock/index.html:92).
pub const FOCUS_RING_WIDTH: f32 = 2.0;
/// The ring's distance from the control: `outline-offset: 2px` (design/mock/index.html:92).
pub const FOCUS_RING_OFFSET: f32 = 2.0;
