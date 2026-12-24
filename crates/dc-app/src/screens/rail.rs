//! The rail: the sidebar below 900 pt (design/mock/index.html:450-460, `body[data-rail]`).
//!
//! The bell where the wide sidebar has its search field, Home, Batteries with its Low badge, one battery ring with the device's drawing per device
//! (name and status in the hover text and the accessible name, which are the wide row's), a thin
//! rule between Connected and Not connected, and Add (+) and Settings at the bottom. It draws the
//! same [`Nav`] as the sidebar, so a device is in the same place in both.

use egui::{
    CursorIcon, Margin, Rect, Response, ScrollArea, Sense, Stroke, Ui, WidgetInfo, WidgetType,
    pos2, vec2,
};

use super::sidebar::{PageRow, add_button, gear_button, page_rows};
use crate::paint::svg::Svgs;
use crate::route::Route;
use crate::theme::frame::{
    RAIL_ADD_SIZE, RAIL_BADGE_RIGHT, RAIL_BADGE_TOP, RAIL_NAV_PAD_X, RAIL_RULE_MARGIN_X,
    RAIL_RULE_MARGIN_Y,
};
use crate::theme::size::{
    FOOT_GAP, FOOT_PAD, GEAR_BTN_SIZE, NAV_BADGE_HEIGHT, NAV_CHIP_GLYPH, NAV_HOME_CHIP_SIZE,
    NAV_HOME_MIN_HEIGHT, NAV_ITEM_PAD_Y, NAV_PAD_BOTTOM,
};
use crate::theme::text::NAV_BADGE_RAIL;
use crate::theme::tokens::Palette;
use crate::view::nav::Nav;
use crate::widgets::nav_item::{paint_background, rail_item};
use crate::widgets::{focus, galley, paint_icon, radius, square};

/// The rail badge's height and least width (`body[data-rail] .nav-badge`, :457).
const BADGE_SIDE: f32 = 18.0;
/// The rail badge's side padding (:457, `padding: 0 4px`).
const BADGE_PAD_X: f32 = 4.0;

/// The rail's list: Home, Batteries, the connected devices, a rule, the rest. Returns the page a click asks
/// for.
pub(super) fn nav_list(
    ui: &mut Ui,
    nav: &Nav,
    route: Route,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Route> {
    let mut went = None;
    ScrollArea::vertical()
        .id_salt("dc-nav")
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
            egui::Frame::NONE
                .inner_margin(Margin {
                    left: super::shell::margin(RAIL_NAV_PAD_X),
                    right: super::shell::margin(RAIL_NAV_PAD_X),
                    top: 0,
                    bottom: super::shell::margin(NAV_PAD_BOTTOM),
                })
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    for row in page_rows(nav) {
                        if page_row(ui, row, route == row.route, svgs, pal).clicked() {
                            went = Some(row.route);
                        }
                    }
                    let groups = [
                        ("Connected", &nav.connected),
                        ("Not connected", &nav.not_connected),
                    ];
                    for (i, (title, items)) in groups.into_iter().enumerate() {
                        // `.nav-label.g1` is hidden; the second label is the rule.
                        if i > 0 {
                            rule(ui, title, items.len(), pal);
                        }
                        for item in items {
                            let active = matches!(
                                route,
                                Route::Device(id) | Route::Sub(id, _) if id == item.id
                            );
                            if rail_item(ui, svgs, item, active, pal).clicked() {
                                went = Some(Route::Device(item.id));
                            }
                        }
                    }
                });
        });
    went
}

/// The thin rule that stands for the second group's label; it carries the label for assistive
/// tools.
fn rule(ui: &mut Ui, title: &str, n: usize, pal: &Palette) {
    let height = 2.0 * RAIL_RULE_MARGIN_Y + 1.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let response = ui.interact(rect, ui.id().with(("dc-nav-label", title)), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, format!("{title} {n}")));
    let y = rect.top() + RAIL_RULE_MARGIN_Y + 0.5;
    ui.painter().line_segment(
        [
            pos2(rect.left() + RAIL_RULE_MARGIN_X, y),
            pos2(rect.right() - RAIL_RULE_MARGIN_X, y),
        ],
        Stroke::new(1.0, pal.sep),
    );
}

/// Home or Batteries: its chip alone, with the badge in the corner (`body[data-rail] .nav-home`,
/// `.nav-badge`).
fn page_row(ui: &mut Ui, row: PageRow, active: bool, svgs: &mut Svgs, pal: &Palette) -> Response {
    let height = NAV_HOME_MIN_HEIGHT.max(2.0 * NAV_ITEM_PAD_Y + NAV_HOME_CHIP_SIZE);
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, active, row.name));
    paint_background(ui, rect, pal.accent, active, response.hovered(), pal);
    ui.painter()
        .circle_filled(rect.center(), NAV_HOME_CHIP_SIZE / 2.0, pal.fill);
    paint_icon(
        ui,
        svgs,
        row.icon,
        pal.text,
        Rect::from_center_size(rect.center(), square(NAV_CHIP_GLYPH)),
    );
    if let Some(badge) = row.badge.filter(|(count, _)| *count > 0) {
        rail_badge(ui, rect, badge, pal);
    }
    focus::register(&response, crate::theme::size::NAV_ITEM_BORDER_RADIUS);
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(row.name)
}

/// The badge in the row's top right corner: 18 px, text 10.5 (`position: absolute; top: 2px;
/// right: 6px`, :457). Its name is the wide badge's.
fn rail_badge(ui: &mut Ui, row: Rect, (count, name): (usize, &'static str), pal: &Palette) {
    let text = count.to_string();
    let label = galley(
        ui,
        &text,
        NAV_BADGE_RAIL,
        egui::Color32::WHITE,
        f32::INFINITY,
    );
    let width = (label.size().x + 2.0 * BADGE_PAD_X).max(BADGE_SIDE);
    let rect = Rect::from_min_size(
        pos2(
            row.right() - RAIL_BADGE_RIGHT - width,
            row.top() + RAIL_BADGE_TOP,
        ),
        vec2(width, BADGE_SIDE),
    );
    let response = ui.interact(rect, ui.id().with(("dc-rail-badge", name)), Sense::hover());
    response.widget_info(|| WidgetInfo {
        value: Some(f64::from(u32::try_from(count).unwrap_or(u32::MAX))),
        ..WidgetInfo::labeled(WidgetType::Label, true, name)
    });
    ui.painter()
        .rect_filled(rect, radius(NAV_BADGE_HEIGHT), pal.orange);
    ui.painter().galley(
        rect.center() - label.size() / 2.0,
        label,
        egui::Color32::WHITE,
    );
}

/// The foot: Add (+) over Settings, centred in a column. Returns the page a click asks for.
pub(super) fn footer(ui: &mut Ui, route: Route, svgs: &mut Svgs, pal: &Palette) -> Option<Route> {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), FOOT_HEIGHT), Sense::hover());
    let x = rect.center().x;
    let add = Rect::from_center_size(
        pos2(x, rect.top() + FOOT_PAD + RAIL_ADD_SIZE / 2.0),
        square(RAIL_ADD_SIZE),
    );
    let gear = Rect::from_center_size(
        pos2(
            x,
            rect.top() + FOOT_PAD + RAIL_ADD_SIZE + FOOT_GAP + GEAR_BTN_SIZE / 2.0,
        ),
        square(GEAR_BTN_SIZE),
    );
    let added = add_button(ui, add, route == Route::AddDevice, true, svgs, pal);
    let settings = gear_button(ui, gear, super::sidebar::in_settings(route), svgs, pal);
    added
        .then_some(Route::AddDevice)
        .or_else(|| settings.then_some(Route::Settings))
}

/// The height the foot takes, for the layout above it.
pub(super) const FOOT_HEIGHT: f32 = 2.0 * FOOT_PAD + RAIL_ADD_SIZE + FOOT_GAP + GEAR_BTN_SIZE;
