//! Sizes of the bell button and its popover in logical px (design/mock/index.html, "Notifications
//! button"), named after the mock's selector and property as in [`super::size`]; `tests/tokens.rs`
//! checks them against the mock's CSS.

/// `.bell-btn width and height`: the height of the search field beside it.
pub const BELL_SIZE: f32 = 32.0;
/// `.bell-btn svg width and height`.
pub const BELL_ICON: f32 = 16.0;
/// `.search-row gap`, between the search field and the bell.
pub const BELL_GAP: f32 = 8.0;
/// `.bell-badge min-width and height`.
pub const BADGE_SIDE: f32 = 18.0;
/// `.bell-badge padding`, left and right.
pub const BADGE_PAD_X: f32 = 4.0;
/// `.bell-badge top and right`: how far it stands out of the bell's corner.
pub const BADGE_OUT: f32 = 5.0;
/// `.notices width`.
pub const POPOVER_WIDTH: f32 = 360.0;
/// `.notices padding`.
pub const POPOVER_PAD: i8 = 8;
/// The space between the bell and its popover (`placeNotices`).
pub const POPOVER_GAP: f32 = 8.0;
/// The space the popover keeps to the window's edges (`placeNotices`).
pub const WINDOW_MARGIN: f32 = 12.0;
/// `.notices-head padding`, top and bottom.
pub const HEAD_PAD_Y: f32 = 8.0;
/// `.notices-head padding`, left and right.
pub const HEAD_PAD_X: f32 = 10.0;
/// `.notices-empty padding`, top and bottom.
pub const EMPTY_PAD_Y: f32 = 18.0;
/// `.notice padding`.
pub const ROW_PAD: f32 = 10.0;
/// `.notice gap`.
pub const ROW_GAP: f32 = 12.0;
/// `.notice border-radius`.
pub const ROW_RADIUS: f32 = 16.0;
/// `.notice-x width and height`.
pub const CLEAR_SIZE: f32 = 24.0;
/// `.notice-x svg width and height`.
pub const CLEAR_GLYPH: f32 = 12.0;
