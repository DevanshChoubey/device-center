//! The count badge (mock `.nav-badge`, design/mock/index.html:128): an orange pill with the
//! count in white, drawn only when the count is not 0 (:795).

use egui::{Response, Sense, Ui, WidgetInfo, WidgetType, vec2};

use super::{galley, radius};
use crate::theme::size::{NAV_BADGE_HEIGHT, NAV_BADGE_MIN_WIDTH, NAV_BADGE_PAD_X};
use crate::theme::text::NAV_BADGE;
use crate::theme::tokens::Palette;

/// The name of Home's badge for assistive tools: the mock's `title` (design/mock/index.html:795, commit
/// 2428585).
pub(crate) const NEEDS_ATTENTION: &str = "Needs attention";

/// Draws the Needs attention badge for `count`; a count of 0 draws nothing and takes no room.
pub fn badge(ui: &mut Ui, count: usize, pal: &Palette) -> Response {
    badge_named(ui, count, NEEDS_ATTENTION, pal)
}

/// As [`badge`], with another name for assistive tools.
pub fn badge_named(ui: &mut Ui, count: usize, name: &str, pal: &Palette) -> Response {
    if count == 0 {
        return ui.allocate_response(vec2(0.0, 0.0), Sense::hover());
    }
    let text = count.to_string();
    let galley = galley(ui, &text, NAV_BADGE, pal.on_orange, f32::INFINITY);
    let width = (galley.size().x + 2.0 * NAV_BADGE_PAD_X).max(NAV_BADGE_MIN_WIDTH);
    let (rect, response) = ui.allocate_exact_size(vec2(width, NAV_BADGE_HEIGHT), Sense::hover());
    // The node exposes the count as its value (what a tool announces is up to its platform).
    response.widget_info(|| WidgetInfo {
        value: Some(f64::from(u32::try_from(count).unwrap_or(u32::MAX))),
        ..WidgetInfo::labeled(WidgetType::Label, true, name)
    });
    let painter = ui.painter();
    painter.rect_filled(rect, radius(NAV_BADGE_HEIGHT), pal.orange);
    painter.galley(rect.center() - galley.size() / 2.0, galley, pal.on_orange);
    response
}
