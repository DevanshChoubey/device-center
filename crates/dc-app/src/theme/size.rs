//! Sizes in logical px, each named after its CSS class and property in the mock. Checked
//! against the mock's CSS by `tests/tokens.rs`.

/// `.window width` (design/mock/index.html:77).
pub const WINDOW_WIDTH: f32 = 1140.0;
/// `.window height` (design/mock/index.html:77).
pub const WINDOW_HEIGHT: f32 = 780.0;
/// `.window border-radius` (design/mock/index.html:77).
pub const WINDOW_BORDER_RADIUS: f32 = 26.0;
/// `.window grid-template-columns, first column` (design/mock/index.html:79).
pub const SIDEBAR_COL: f32 = 272.0;
/// `.sidebar border-radius` (design/mock/index.html:83).
pub const SIDEBAR_BORDER_RADIUS: f32 = 20.0;
/// `.titlebar height` (design/mock/index.html:87).
pub const TITLEBAR_HEIGHT: f32 = 46.0;
/// `.search height` (design/mock/index.html:92).
pub const SEARCH_HEIGHT: f32 = 32.0;
/// `.nav-item min-height` (design/mock/index.html:100).
pub const NAV_ITEM_MIN_HEIGHT: f32 = 52.0;
/// `.nav-item border-radius` (design/mock/index.html:100).
pub const NAV_ITEM_BORDER_RADIUS: f32 = 16.0;
/// `.nav-avatar width and height` (design/mock/index.html:108).
pub const NAV_AVATAR_SIZE: f32 = 40.0;
/// `.nav-chip width and height` (design/mock/index.html:111).
pub const NAV_CHIP_SIZE: f32 = 30.0;
/// `.nav-home min-height` (design/mock/index.html:125).
pub const NAV_HOME_MIN_HEIGHT: f32 = 40.0;
/// `.nav-badge height` (design/mock/index.html:128).
pub const NAV_BADGE_HEIGHT: f32 = 20.0;
/// `.add-btn height` (design/mock/index.html:131).
pub const ADD_BTN_HEIGHT: f32 = 38.0;
/// `.gear-btn width and height` (design/mock/index.html:136).
pub const GEAR_BTN_SIZE: f32 = 38.0;
/// `.back and .main-title height` (design/mock/index.html:147).
pub const BACK_HEIGHT: f32 = 36.0;
/// `.content-inner max-width` (design/mock/index.html:156).
pub const CONTENT_MAX: f32 = 700.0;
/// In a wide window the column has this share of the room, and at most this width (design/mock/wide.js).
pub const COLUMN_SHARE: f32 = 0.8;
/// See [`COLUMN_SHARE`].
pub const CONTENT_WIDEST: f32 = 1800.0;
/// `.content-inner.home max-width` (design/mock/index.html:157): Home's column, wide enough for
/// three battery pills in a card's text column.
pub const HOME_CONTENT_MAX: f32 = 760.0;
/// `.group border-radius` (design/mock/index.html:161).
pub const GROUP_BORDER_RADIUS: f32 = 22.0;
/// `.row min-height` (design/mock/index.html:162).
pub const ROW_MIN_HEIGHT: f32 = 54.0;
/// `.row-icon width and height` (design/mock/index.html:168).
pub const ROW_ICON_SIZE: f32 = 30.0;
/// `.switch width` (design/mock/index.html:180).
pub const SWITCH_WIDTH: f32 = 44.0;
/// `.switch height` (design/mock/index.html:180).
pub const SWITCH_HEIGHT: f32 = 26.0;
/// `.switch::after width and height` (design/mock/index.html:181).
pub const SWITCH_KNOB: f32 = 20.0;
/// `.btn height` (design/mock/index.html:187).
pub const BTN_HEIGHT: f32 = 32.0;
/// `.btn.small height` (design/mock/index.html:191).
pub const BTN_SMALL_HEIGHT: f32 = 26.0;
/// `.hero border-radius` (design/mock/index.html:208).
pub const HERO_BORDER_RADIUS: f32 = 30.0;
/// `.hero-art width and height` (design/mock/index.html:217).
pub const HERO_ART_SIZE: f32 = 170.0;
/// `.batt max-width` (design/mock/index.html:229).
pub const BATT_MAX_WIDTH: f32 = 150.0;
/// `.batt-bar height` (design/mock/index.html:234).
pub const BATT_BAR_HEIGHT: f32 = 5.0;
/// `.banner border-radius` (design/mock/index.html:243).
pub const BANNER_BORDER_RADIUS: f32 = 18.0;
/// `.mode height` (design/mock/index.html:260).
pub const MODE_HEIGHT: f32 = 46.0;
/// `.card border-radius` (design/mock/index.html:283).
pub const CARD_BORDER_RADIUS: f32 = 24.0;
/// `.card-art width and height` (design/mock/index.html:290).
pub const CARD_ART_SIZE: f32 = 68.0;
/// `.mb-bar width` (design/mock/index.html:300).
pub const MB_BAR_WIDTH: f32 = 24.0;
/// `.mb-bar height` (design/mock/index.html:300).
pub const MB_BAR_HEIGHT: f32 = 11.0;
/// `.eq-band input height` (design/mock/index.html:312).
pub const EQ_BAND_SLIDER_HEIGHT: f32 = 150.0;
/// `.eq height` (design/mock/index.html:310).
pub const EQ_HEIGHT: f32 = 230.0;
/// `.eq padding`, top (design/mock/index.html:310).
pub const EQ_PAD_TOP: f32 = 22.0;
/// The height of the `.eq-band b` line box (design/mock/index.html:314), a `normal` line height.
/// Observed: 15 px in the DOM rects of Google Chrome 142 (Linux), 2026-11-30.
pub const EQ_VALUE_LINE_HEIGHT: f32 = 15.0;
/// The height of the `.eq-band span` line box (:313). Observed: 14 px, same capture.
pub const EQ_FREQ_LINE_HEIGHT: f32 = 14.0;
/// `.eq padding`, bottom (design/mock/index.html:310).
pub const EQ_PAD_BOTTOM: f32 = 10.0;
/// The browser's default margin of an `input[type=range]` (2 px on every side; the mock sets none,
/// design/mock/index.html:193). Observed in the Google Chrome 142 (Linux) capture of the Sound page, 2026-11-30: the
/// band's slider starts 2 px below the value and the row's track 2 px after the label's gap.
pub const RANGE_MARGIN: f32 = 2.0;
/// `.eq padding`, left and right (design/mock/index.html:310).
pub const EQ_PAD_X: f32 = 20.0;
/// `.eq gap`, between the bands (design/mock/index.html:310).
pub const EQ_GAP: f32 = 6.0;
/// `.eq-band gap`, between a band's value, slider and frequency (design/mock/index.html:311).
pub const EQ_BAND_GAP: f32 = 8.0;
/// `.dialog width` (design/mock/index.html:330).
pub const DIALOG_WIDTH: f32 = 380.0;
/// `.dialog border-radius` (design/mock/index.html:330).
pub const DIALOG_BORDER_RADIUS: f32 = 28.0;
/// `.dialog-icon width and height` (design/mock/index.html:331).
pub const DIALOG_ICON_SIZE: f32 = 58.0;
/// `.tray width` (design/mock/index.html:347).
pub const TRAY_WIDTH: f32 = 330.0;
/// `.tray border-radius` (design/mock/index.html:347).
pub const TRAY_BORDER_RADIUS: f32 = 26.0;

// ---- Widget kit (Task 12) ----
/// `.group-title margin`, top (design/mock/index.html:160).
pub const GROUP_TITLE_MARGIN_TOP: f32 = 30.0;
/// `.group-title margin`, left and right (design/mock/index.html:160).
pub const GROUP_TITLE_MARGIN_SIDE: f32 = 6.0;
/// `.group-title margin`, bottom (design/mock/index.html:160).
pub const GROUP_TITLE_MARGIN_BOTTOM: f32 = 10.0;
/// `.group border` width (design/mock/index.html:161).
pub const GROUP_BORDER_WIDTH: f32 = 1.0;
/// `.row gap` (design/mock/index.html:162).
pub const ROW_GAP: f32 = 14.0;
/// `.row padding`, left and right (design/mock/index.html:162).
pub const ROW_PAD_X: f32 = 16.0;
/// `.row padding`, top and bottom (design/mock/index.html:162).
pub const ROW_PAD_Y: f32 = 10.0;
/// `.row + .row::before left`, a separator under a row with an icon (design/mock/index.html:163).
pub const ROW_SEP_INSET_ICON: f32 = 60.0;
/// `.row.noicon + .row::before left`, a separator beside a row without an icon
/// (design/mock/index.html:164); also `.row + .row::before right` (:163).
pub const ROW_SEP_INSET: f32 = 16.0;
/// `.row-icon svg width and height` (design/mock/index.html:171).
pub const ROW_ICON_GLYPH: f32 = 16.0;
/// `.row-sub margin-top` (design/mock/index.html:174).
pub const ROW_SUB_MARGIN_TOP: f32 = 2.0;
/// `.chev width and height` (design/mock/index.html:176).
pub const CHEV_SIZE: f32 = 12.0;
/// `.switch::after top and left` (design/mock/index.html:181).
pub const SWITCH_KNOB_INSET: f32 = 3.0;
/// `.switch.on::after left` (design/mock/index.html:183).
pub const SWITCH_KNOB_LEFT_ON: f32 = 21.0;
/// `.btn padding`, left and right (design/mock/index.html:187).
pub const BTN_PAD_X: f32 = 16.0;
/// `.btn.small padding`, left and right (design/mock/index.html:191).
pub const BTN_SMALL_PAD_X: f32 = 12.0;
/// `input[type=range] height` (design/mock/index.html:193).
pub const RANGE_TRACK_HEIGHT: f32 = 6.0;
/// `input[type=range] border-radius` (design/mock/index.html:193).
pub const RANGE_TRACK_RADIUS: f32 = 3.0;
/// `input[type=range]::-webkit-slider-thumb width and height` (design/mock/index.html:194).
pub const RANGE_THUMB: f32 = 24.0;
/// `.fresh gap` (design/mock/index.html:199).
pub const FRESH_GAP: f32 = 7.0;
/// `.fresh i width and height` (design/mock/index.html:200).
pub const FRESH_DOT: f32 = 7.0;
/// `.fresh.live i box-shadow` spread (design/mock/index.html:201).
pub const FRESH_DOT_RING: f32 = 3.0;
/// `.fresh.off i border` width (design/mock/index.html:204).
pub const FRESH_DOT_OFF_BORDER: f32 = 1.5;
/// `.hero .fresh height` (design/mock/index.html:224).
pub const FRESH_CAPSULE_HEIGHT: f32 = 28.0;
/// `.hero .fresh padding`, left and right (design/mock/index.html:224).
pub const FRESH_CAPSULE_PAD_X: f32 = 12.0;
/// The capsule's space above and below its text once the text takes more than one row. The mock's
/// capsule is one row of 28 px (`.hero .fresh`, design/mock/index.html:223); this is the app's own.
pub const FRESH_CAPSULE_WRAP_PAD_Y: f32 = 6.0;
/// `.banner gap` (design/mock/index.html:243).
pub const BANNER_GAP: f32 = 12.0;
/// `.banner padding`, top and bottom (design/mock/index.html:243).
pub const BANNER_PAD_Y: f32 = 14.0;
/// `.banner padding`, left and right (design/mock/index.html:243).
pub const BANNER_PAD_X: f32 = 16.0;
/// `.banner margin-top` (design/mock/index.html:243).
pub const BANNER_MARGIN_TOP: f32 = 14.0;
/// `.banner svg width and height` (design/mock/index.html:246).
pub const BANNER_ICON: f32 = 18.0;
/// `.banner svg margin-top` (design/mock/index.html:246).
pub const BANNER_ICON_TOP: f32 = 1.0;
/// `.banner line-height`, a multiple of the font size (design/mock/index.html:244).
pub const BANNER_LINE_HEIGHT: f32 = 1.45;
/// `.seg padding` (design/mock/index.html:315).
pub const SEG_PAD: f32 = 3.0;
/// `.seg button padding`, top and bottom (design/mock/index.html:316).
pub const SEG_BTN_PAD_Y: f32 = 5.0;
/// `.seg button padding`, left and right (design/mock/index.html:316).
pub const SEG_BTN_PAD_X: f32 = 14.0;

// ---- Widget kit II (Task 13) ----
/// `.batteries gap` (design/mock/index.html:228).
pub const BATT_GAP: f32 = 14.0;
/// `.batteries margin-top` (design/mock/index.html:228).
pub const BATT_MARGIN_TOP: f32 = 10.0;
/// `.batt-num gap` (design/mock/index.html:230).
pub const BATT_NUM_GAP: f32 = 4.0;
/// `.batt-num .bolt width and height` (design/mock/index.html:232).
pub const BATT_BOLT: f32 = 16.0;
/// `.batt-bar margin`, top (design/mock/index.html:234).
pub const BATT_BAR_MARGIN_TOP: f32 = 10.0;
/// `.batt-bar margin`, bottom (design/mock/index.html:234).
pub const BATT_BAR_MARGIN_BOTTOM: f32 = 7.0;
/// `.batt-bar border-radius` (design/mock/index.html:234).
pub const BATT_BAR_RADIUS: f32 = 3.0;
/// `.minibatt gap` (design/mock/index.html:298).
pub const MB_GAP: f32 = 12.0;
/// The space between two rows of small batteries when they do not fit one. The mock's
/// `.minibatt` (design/mock/index.html:298) never wraps (its data fits one row); the gap is the
/// app's own, half the 12 px between two batteries of a row.
pub const MB_ROW_GAP: f32 = 6.0;
/// `.minibatt margin-top` (design/mock/index.html:298).
pub const MB_MARGIN_TOP: f32 = 9.0;
/// `.mb gap` (design/mock/index.html:299).
pub const MB_ITEM_GAP: f32 = 5.0;
/// `.mb-bar border-radius` (design/mock/index.html:300).
pub const MB_BAR_RADIUS: f32 = 4.0;
/// `.mb-bar border` width (design/mock/index.html:300).
pub const MB_BAR_BORDER: f32 = 1.5;
/// `.mb-bar padding` (design/mock/index.html:300).
pub const MB_BAR_PAD: f32 = 1.0;
/// `.mb-bar b border-radius` (design/mock/index.html:302).
pub const MB_FILL_RADIUS: f32 = 2.0;
/// `.mb-bar::after right`, the cap's overhang past the padding box (design/mock/index.html:301).
pub const MB_CAP_OVERHANG: f32 = 4.0;
/// `.mb-bar::after top` (design/mock/index.html:301).
pub const MB_CAP_TOP: f32 = 2.5;
/// `.mb-bar::after width` (design/mock/index.html:301).
pub const MB_CAP_WIDTH: f32 = 2.0;
/// `.mb-bar::after height` (design/mock/index.html:301).
pub const MB_CAP_HEIGHT: f32 = 3.0;
/// `.mb-bar::after border-radius`, the right corners (design/mock/index.html:301).
pub const MB_CAP_RADIUS: f32 = 1.0;
/// `.modes gap` (design/mock/index.html:256).
pub const MODES_GAP: f32 = 4.0;
/// `.modes padding` (design/mock/index.html:256).
pub const MODES_PAD: f32 = 5.0;
/// `.modes margin` (design/mock/index.html:256).
pub const MODES_MARGIN: f32 = 14.0;
/// `.mode gap` (design/mock/index.html:261).
pub const MODE_GAP: f32 = 8.0;
/// `.mode padding`, left and right (design/mock/index.html:301, P0-7).
pub const MODE_PAD_X: f32 = 10.0;
/// The group's content width at or under which the full strip drops its icons
/// (`@container grp (max-width: 640px)`, design/mock/index.html:307, P0-7).
pub const MODE_ICONS_MIN_GROUP: f32 = 640.0;
/// `.mode svg width and height` (design/mock/index.html:264).
pub const MODE_ICON: f32 = 20.0;
/// `.mode.pending outline` width (design/mock/index.html:267).
pub const MODE_OUTLINE: f32 = 2.0;
/// `.mode.pending outline-offset`, inwards (design/mock/index.html:267).
pub const MODE_OUTLINE_INSET: f32 = 3.0;
/// How long one dash of the pending outline is, in px: Chromium draws a dashed border or outline
/// with dashes 3 stroke widths long (observed, Chromium 2026; gap G26 in docs/m2-mock-gaps.md).
pub const MODE_OUTLINE_DASH: f32 = 3.0 * MODE_OUTLINE;
/// How long the gap between two dashes is: 2 stroke widths (same note as [`MODE_OUTLINE_DASH`]).
pub const MODE_OUTLINE_DASH_GAP: f32 = 2.0 * MODE_OUTLINE;
/// `.mode .spin width and height` (design/mock/index.html:268).
pub const MODE_SPIN: f32 = 14.0;
/// `.tray .modes margin`, top (design/mock/index.html:356).
pub const TRAY_MODES_MARGIN_TOP: f32 = 8.0;
/// `.tray .modes margin`, bottom (design/mock/index.html:356).
pub const TRAY_MODES_MARGIN_BOTTOM: f32 = 6.0;
/// `.tray .modes margin`, left (design/mock/index.html:356).
pub const TRAY_MODES_MARGIN_LEFT: f32 = 44.0;
/// `.tray .modes padding` (design/mock/index.html:356).
pub const TRAY_MODES_PAD: f32 = 3.0;
/// `.tray .modes gap` (design/mock/index.html:356).
pub const TRAY_MODES_GAP: f32 = 2.0;
/// `.tray .mode height` (design/mock/index.html:357).
pub const TRAY_MODE_HEIGHT: f32 = 30.0;
/// `.tray .mode gap` (design/mock/index.html:357).
pub const TRAY_MODE_GAP: f32 = 3.0;
/// `.tray .mode padding`, left and right (design/mock/index.html:357).
pub const TRAY_MODE_PAD_X: f32 = 4.0;
/// `.tray .mode svg width and height` (design/mock/index.html:358).
pub const TRAY_MODE_ICON: f32 = 15.0;
/// `.mode-status padding`, left and right (design/mock/index.html:271).
pub const MODE_STATUS_PAD_X: f32 = 20.0;
/// `.mode-status padding`, bottom (design/mock/index.html:271).
pub const MODE_STATUS_PAD_BOTTOM: f32 = 14.0;
/// `.mode-status gap` (design/mock/index.html:271).
pub const MODE_STATUS_GAP: f32 = 8.0;
/// `.mode-status min-height` (design/mock/index.html:271).
pub const MODE_STATUS_MIN_HEIGHT: f32 = 18.0;
/// `.slider-row gap` (design/mock/index.html:273).
pub const SLIDER_ROW_GAP: f32 = 14.0;
/// `.slider-row padding`, top (design/mock/index.html:273).
pub const SLIDER_ROW_PAD_TOP: f32 = 6.0;
/// `.slider-row padding`, left and right (design/mock/index.html:273).
pub const SLIDER_ROW_PAD_X: f32 = 16.0;
/// `.slider-row padding`, bottom (design/mock/index.html:273).
pub const SLIDER_ROW_PAD_BOTTOM: f32 = 16.0;
/// `.slider-row .lbl width` (design/mock/index.html:274).
pub const SLIDER_LABEL_WIDTH: f32 = 100.0;
/// `.slider-row .val width` (design/mock/index.html:275).
pub const SLIDER_VALUE_WIDTH: f32 = 28.0;
/// `.nav-item gap` (design/mock/index.html:100).
pub const NAV_ITEM_GAP: f32 = 11.0;
/// `.nav-item padding`, top and bottom (design/mock/index.html:100).
pub const NAV_ITEM_PAD_Y: f32 = 6.0;
/// `.nav-item padding`, right (design/mock/index.html:100).
pub const NAV_ITEM_PAD_RIGHT: f32 = 10.0;
/// `.nav-item padding`, left (design/mock/index.html:100).
pub const NAV_ITEM_PAD_LEFT: f32 = 7.0;
/// `.nav-text line-height`, a multiple of the font size (design/mock/index.html:117).
pub const NAV_TEXT_LINE_HEIGHT: f32 = 1.25;
/// `.nav-item.active` inset ring width (design/mock/index.html:106).
pub const NAV_ACTIVE_RING: f32 = 1.0;
/// `.nav-avatar .bolt width and height` (design/mock/index.html:115).
pub const NAV_BOLT: f32 = 15.0;
/// `.nav-avatar .bolt right and bottom` (design/mock/index.html:115).
pub const NAV_BOLT_OFFSET: f32 = -1.0;
/// `.nav-avatar .bolt svg width and height` (design/mock/index.html:116).
pub const NAV_BOLT_GLYPH: f32 = 10.0;
/// `.nav-chip svg width and height` (design/mock/index.html:114).
pub const NAV_CHIP_GLYPH: f32 = 17.0;
/// The ring's radius: `r` of the `navRing` circle in a 40 px box (design/mock/index.html:771, commit 2428585).
pub const RING_RADIUS: f32 = 18.5;
/// The ring's `stroke-width` (design/mock/index.html:772, commit 2428585).
pub const RING_STROKE: f32 = 2.5;
/// The dashed track's dash, from `stroke-dasharray="2.5 3.5"` (design/mock/index.html:772, commit 2428585).
pub const RING_DASH: f32 = 2.5;
/// The dashed track's gap, from `stroke-dasharray="2.5 3.5"` (design/mock/index.html:772, commit 2428585).
pub const RING_GAP: f32 = 3.5;
/// `.nav-badge min-width` (design/mock/index.html:128).
pub const NAV_BADGE_MIN_WIDTH: f32 = 20.0;
/// `.nav-badge padding`, left and right (design/mock/index.html:128).
pub const NAV_BADGE_PAD_X: f32 = 6.0;
/// `.dialog padding`, top (design/mock/index.html:330).
pub const DIALOG_PAD_TOP: f32 = 26.0;
/// `.dialog padding`, left and right (design/mock/index.html:330).
pub const DIALOG_PAD_X: f32 = 24.0;
/// `.dialog padding`, bottom (design/mock/index.html:330).
pub const DIALOG_PAD_BOTTOM: f32 = 20.0;
/// `.dialog-icon margin`, bottom (design/mock/index.html:331).
pub const DIALOG_ICON_MARGIN_BOTTOM: f32 = 12.0;
/// `.dialog h2 margin`, bottom (design/mock/index.html:333).
pub const DIALOG_TITLE_MARGIN_BOTTOM: f32 = 6.0;
/// `.dialog p margin`, bottom (design/mock/index.html:334).
pub const DIALOG_BODY_MARGIN_BOTTOM: f32 = 10.0;
/// `.facts border-radius` (design/mock/index.html:335).
pub const FACTS_BORDER_RADIUS: f32 = 16.0;
/// `.facts margin`, top (design/mock/index.html:335).
pub const FACTS_MARGIN_TOP: f32 = 14.0;
/// `.facts margin`, bottom (design/mock/index.html:335).
pub const FACTS_MARGIN_BOTTOM: f32 = 16.0;
/// `.facts div gap` (design/mock/index.html:336).
pub const FACTS_GAP: f32 = 10.0;
/// `.facts div padding`, top and bottom (design/mock/index.html:336).
pub const FACTS_PAD_Y: f32 = 9.0;
/// `.facts div padding`, left and right (design/mock/index.html:336).
pub const FACTS_PAD_X: f32 = 14.0;
/// `.dialog-actions gap` (design/mock/index.html:339).
pub const DIALOG_ACTIONS_GAP: f32 = 8.0;
/// `.dialog-actions .btn height` (design/mock/index.html:340).
pub const DIALOG_BTN_HEIGHT: f32 = 38.0;
/// `.sidebar margin`, top (design/mock/index.html:83).
pub const SIDEBAR_MARGIN_TOP: f32 = 10.0;
/// `.sidebar margin`, right (design/mock/index.html:83).
pub const SIDEBAR_MARGIN_RIGHT: f32 = 0.0;
/// `.sidebar margin`, bottom (design/mock/index.html:83).
pub const SIDEBAR_MARGIN_BOTTOM: f32 = 10.0;
/// `.sidebar margin`, left (design/mock/index.html:83).
pub const SIDEBAR_MARGIN_LEFT: f32 = 10.0;
/// `.sidebar border` width (design/mock/index.html:83).
pub const SIDEBAR_BORDER_WIDTH: f32 = 1.0;
/// `.titlebar padding`, left and right (design/mock/index.html:87).
pub const TITLEBAR_PAD_X: f32 = 16.0;
/// `.dots gap` (design/mock/index.html:88).
pub const DOTS_GAP: f32 = 8.0;
/// `.dots i width and height` (design/mock/index.html:89).
pub const DOT_SIZE: f32 = 12.0;
/// `.search margin`, top (design/mock/index.html:92).
pub const SEARCH_MARGIN_TOP: f32 = 2.0;
/// `.search margin`, left and right (design/mock/index.html:92).
pub const SEARCH_MARGIN_X: f32 = 12.0;
/// `.search margin`, bottom (design/mock/index.html:92).
pub const SEARCH_MARGIN_BOTTOM: f32 = 8.0;
/// `.search gap` (design/mock/index.html:93).
pub const SEARCH_GAP: f32 = 7.0;
/// `.search padding`, left and right (design/mock/index.html:93).
pub const SEARCH_PAD_X: f32 = 12.0;
/// `.search svg width and height` (design/mock/index.html:95).
pub const SEARCH_ICON: f32 = 14.0;
/// `.nav padding`, left and right (design/mock/index.html:96).
pub const NAV_PAD_X: f32 = 8.0;
/// `.nav padding`, bottom (design/mock/index.html:96).
pub const NAV_PAD_BOTTOM: f32 = 12.0;
/// `.nav-label padding`, top (design/mock/index.html:97).
pub const NAV_LABEL_PAD_TOP: f32 = 18.0;
/// `.nav-label padding`, left and right (design/mock/index.html:97).
pub const NAV_LABEL_PAD_X: f32 = 10.0;
/// `.nav-label padding`, bottom (design/mock/index.html:97).
pub const NAV_LABEL_PAD_BOTTOM: f32 = 6.0;
/// `.nav-home padding-left` (design/mock/index.html:125).
pub const NAV_HOME_PAD_LEFT: f32 = 12.0;
/// `.nav-home .nav-chip width and height` (design/mock/index.html:126).
pub const NAV_HOME_CHIP_SIZE: f32 = 28.0;
/// `.sidebar-foot padding` (design/mock/index.html:129).
pub const FOOT_PAD: f32 = 10.0;
/// `.sidebar-foot gap` (design/mock/index.html:129).
pub const FOOT_GAP: f32 = 8.0;
/// `.add-btn gap` (design/mock/index.html:132).
pub const ADD_BTN_GAP: f32 = 7.0;
/// `.add-btn svg width and height` (design/mock/index.html:135).
pub const ADD_BTN_ICON: f32 = 16.0;
/// `.gear-btn svg width and height` (design/mock/index.html:137).
pub const GEAR_ICON: f32 = 18.0;
/// `.add-btn` and `.gear-btn` border width (design/mock/index.html:131, :136).
pub const FOOT_BTN_BORDER: f32 = 1.0;
/// `.main-bar top` (design/mock/index.html:142).
pub const MAIN_BAR_TOP: f32 = 12.0;
/// `.main-bar left and right` (design/mock/index.html:142).
pub const MAIN_BAR_SIDE: f32 = 20.0;
/// `.main-bar height` (design/mock/index.html:142).
pub const MAIN_BAR_HEIGHT: f32 = 40.0;
/// `.main-bar gap` (design/mock/index.html:143).
pub const MAIN_BAR_GAP: f32 = 10.0;
/// `.back, .main-title border` width (design/mock/index.html:148).
pub const CAPSULE_BORDER_WIDTH: f32 = 1.0;
/// `.back, .main-title padding`, left and right (design/mock/index.html:147).
pub const CAPSULE_PAD_X: f32 = 14.0;
/// `.back padding-left` (design/mock/index.html:152).
pub const BACK_PAD_LEFT: f32 = 10.0;
/// `.back gap` (design/mock/index.html:152).
pub const BACK_GAP: f32 = 4.0;
/// `.back svg width and height` (design/mock/index.html:153).
pub const BACK_ICON: f32 = 16.0;
/// `.content padding`, top (design/mock/index.html:155).
pub const CONTENT_PAD_TOP: f32 = 22.0;
/// `.content padding`, left and right (design/mock/index.html:155).
pub const CONTENT_PAD_X: f32 = 28.0;
/// `.content padding`, bottom (design/mock/index.html:155).
pub const CONTENT_PAD_BOTTOM: f32 = 48.0;
/// `.main-bar:not(:empty) + .content padding-top` (design/mock/index.html:157).
pub const CONTENT_PAD_TOP_WITH_BAR: f32 = 64.0;
/// The content has scrolled when `scrollTop` is above this many px (design/mock/index.html:900,
/// `e.target.scrollTop > 150`), and a device page then shows its name in the main bar.
pub const SCROLLED_AFTER: f32 = 150.0;

/// How far the content's scroll bar is kept in from the window's right edge
/// (`scroll.bar_outer_margin`). Not in the mock (gap G31): the mock's scroll bar is the browser's.
pub const SCROLLBAR_INSET_X: f32 = 4.0;
/// `.back, .main-title backdrop-filter: blur(24px)` (design/mock/index.html:149).
pub const GLASS_BLUR_MAIN_BAR: f32 = 24.0;
/// `.back, .main-title backdrop-filter: saturate(1.8)` (design/mock/index.html:149).
pub const GLASS_SATURATE_MAIN_BAR: f32 = 1.8;
/// `.hero .fresh backdrop-filter: blur(20px)` (design/mock/index.html:225).
pub const GLASS_BLUR_HERO: f32 = 20.0;
/// The glass border, `1px solid var(--line)` (design/mock/index.html:148, :225).
pub const GLASS_BORDER_WIDTH: f32 = 1.0;

/// `.chip height` (design/mock/index.html:376, commit ad7aa27).
pub const CHIP_HEIGHT: f32 = 28.0;
/// `.chip padding`, left and right (design/mock/index.html:376).
pub const CHIP_PAD_X: f32 = 12.0;
/// `.chip gap`, between the "✓" and the label (design/mock/index.html:376).
pub const CHIP_CHECK_GAP: f32 = 6.0;
/// `.chips gap`, between chips and between lines of chips (design/mock/index.html:375).
pub const CHIPS_GAP: f32 = 6.0;
/// `.chip.pending outline-offset`: the dashed outline lies this far outside the border
/// (design/mock/index.html:379).
pub const CHIP_OUTLINE_OFFSET: f32 = 1.0;
/// `.seg button.pending outline-offset`: -2 px, so the outline lies inside the button
/// (design/mock/index.html:371).
pub const SEG_OUTLINE_OFFSET: f32 = -2.0;
/// `.seg.wrap border-radius` (design/mock/index.html:381).
pub const SEG_WRAP_RADIUS: f32 = 18.0;
/// `.status-line padding`, top (design/mock/index.html:385).
pub const STATUS_LINE_PAD_TOP: f32 = 10.0;
/// `.group .status-line padding-bottom`: inside a card the line keeps clear of its edge, as
/// `.mode-status` does.
pub const STATUS_LINE_PAD_BOTTOM: f32 = 14.0;
/// `.status-line padding`, left and right (design/mock/index.html:385).
pub const STATUS_LINE_PAD_X: f32 = 20.0;
/// `.status-line gap` (design/mock/index.html:385).
pub const STATUS_LINE_GAP: f32 = 8.0;
/// `.spin-s width and height` (design/mock/index.html:386).
pub const STATUS_LINE_SPIN: f32 = 14.0;

/// `.chk-head margin-bottom` ("Check my device", design/mock/index.html).
pub const CHECK_HEAD_BOTTOM: f32 = 14.0;
/// `.chk-lead margin`, top.
pub const CHECK_LEAD_TOP: f32 = 6.0;
/// `.chk-lead margin`, left and right; `.chk-note`'s too.
pub const CHECK_LEAD_X: i8 = 6;
/// `.chk-lead margin`, bottom.
pub const CHECK_LEAD_BOTTOM: f32 = 12.0;
/// `.chk-actions margin-top`.
pub const CHECK_ACTIONS_TOP: f32 = 14.0;
/// `.chk-actions gap`.
pub const CHECK_ACTIONS_GAP: f32 = 8.0;
/// `.chk-note margin-top`.
pub const CHECK_NOTE_TOP: f32 = 10.0;
/// `.chk-text padding`, left and right.
pub const CHECK_TEXT_X: i8 = 16;
/// `.chk-text padding`, top and bottom.
pub const CHECK_TEXT_Y: i8 = 14;
