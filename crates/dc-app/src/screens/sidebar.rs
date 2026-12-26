//! The sidebar: the search field and the bell ([`super::notices`]), Home, Batteries and the device groups, and the Add device and Settings
//! buttons at its foot (design/mock/index.html:76-138, :390-405). Below 900 pt its list and foot
//! are the rail's ([`rail`]).

use egui::{
    Align, CursorIcon, Layout, Margin, Rect, Response, ScrollArea, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, WidgetInfo, WidgetType, pos2, vec2,
};

use super::notices::{Bell, bell};
use super::rail;
use super::shell::{float_panel, margin};
use crate::paint::glass::GlassSpec;
use crate::paint::svg::{Icon, Svgs};
use crate::route::Route;
use crate::theme::color::{Mix, mix};
use crate::theme::effect::{FOOT_ACTIVE_BG_PERCENT, FOOT_ACTIVE_BORDER_PERCENT};
use crate::theme::frame::RAIL_ADD_SIZE;
use crate::theme::notices::{BELL_GAP, BELL_SIZE};
use crate::theme::size::{
    ADD_BTN_GAP, ADD_BTN_HEIGHT, ADD_BTN_ICON, FOOT_BTN_BORDER, FOOT_GAP, FOOT_PAD, GEAR_BTN_SIZE,
    GEAR_ICON, NAV_BADGE_HEIGHT, NAV_CHIP_GLYPH, NAV_HOME_CHIP_SIZE, NAV_HOME_MIN_HEIGHT,
    NAV_HOME_PAD_LEFT, NAV_ITEM_BORDER_RADIUS, NAV_ITEM_GAP, NAV_ITEM_PAD_RIGHT, NAV_ITEM_PAD_Y,
    NAV_LABEL_PAD_BOTTOM, NAV_LABEL_PAD_TOP, NAV_LABEL_PAD_X, NAV_PAD_BOTTOM, NAV_PAD_X,
    SEARCH_GAP, SEARCH_HEIGHT, SEARCH_ICON, SEARCH_MARGIN_BOTTOM, SEARCH_MARGIN_TOP,
    SEARCH_MARGIN_X, SEARCH_PAD_X, SIDEBAR_BORDER_RADIUS, SIDEBAR_BORDER_WIDTH, TITLEBAR_HEIGHT,
};
use crate::theme::text::{BODY, BTN, NAV_LABEL, NAV_LABEL_COUNT, NAV_NAME, TextSpec};
use crate::theme::tokens::Palette;
use crate::view::nav::Nav;
use crate::widgets::badge::badge_named;
use crate::widgets::nav_item::{nav_item, paint_background};
use crate::widgets::{baseline, focus, galley, paint_icon, radius, square};

/// The search field's text (design/mock/index.html:394).
const SEARCH_TEXT: &str = "Search";
/// The Add device button's text (design/mock/index.html:397).
const ADD_TEXT: &str = "Add device";
/// The Settings button's name (design/mock/index.html:398, `aria-label`).
const SETTINGS_NAME: &str = "Settings";

/// Draws the sidebar and returns the page a click on it asks for, and the bell. `notices` is how many there
/// are, and whether their popover is open.
pub(super) fn sidebar(
    ui: &mut Ui,
    rect: Rect,
    (nav, notices): (&Nav, (usize, bool)),
    route: Route,
    svgs: &mut Svgs,
    pal: &Palette,
    rail: bool,
) -> (Option<Route>, Bell) {
    float_panel(
        ui,
        rect,
        pal.window,
        &GlassSpec::flat(SIDEBAR_BORDER_RADIUS, pal),
        pal,
    );
    let inner = rect.shrink(SIDEBAR_BORDER_WIDTH);
    let mut panel = ui.new_child(
        UiBuilder::new()
            .id_salt("dc-sidebar")
            .max_rect(inner)
            .layout(Layout::top_down(Align::Min)),
    );
    panel.spacing_mut().item_spacing = vec2(0.0, 0.0);
    panel.set_clip_rect(inner.intersect(ui.clip_rect()));
    titlebar(&mut panel);
    let bell = search_row(&mut panel, notices, rail, svgs, pal);
    let foot_height = if rail {
        rail::FOOT_HEIGHT
    } else {
        2.0 * FOOT_PAD + ADD_BTN_HEIGHT
    };
    let nav_height = (panel.available_height() - foot_height).max(0.0);
    let width = panel.available_width();
    let mut went = None;
    panel.allocate_ui(vec2(width, nav_height), |ui| {
        went = if rail {
            rail::nav_list(ui, nav, route, svgs, pal)
        } else {
            nav_list(ui, nav, route, svgs, pal)
        };
    });
    let settings = if rail {
        rail::footer(&mut panel, route, svgs, pal)
    } else {
        footer(&mut panel, route, svgs, pal)
    };
    (went.or(settings), bell)
}

/// The titlebar's room: the window's buttons are drawn over it (`chrome::window_buttons`) and
/// the window drag is the region `chrome::drag_region` makes (design/mock/index.html:87).
fn titlebar(ui: &mut Ui) {
    ui.allocate_space(vec2(ui.available_width(), TITLEBAR_HEIGHT));
}

/// `.search-row`: the search field and the bell at its right; in the rail the bell alone, centred.
fn search_row(
    ui: &mut Ui,
    notices: (usize, bool),
    rail: bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Bell {
    ui.add_space(SEARCH_MARGIN_TOP);
    let (outer, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), SEARCH_HEIGHT), Sense::hover());
    ui.add_space(SEARCH_MARGIN_BOTTOM);
    if rail {
        let at = Rect::from_center_size(outer.center(), square(BELL_SIZE));
        return bell(ui, at, notices, svgs, pal);
    }
    let row = outer.shrink2(vec2(SEARCH_MARGIN_X, 0.0));
    let at = Rect::from_min_max(pos2(row.right() - BELL_SIZE, row.top()), row.max);
    search(ui, row.with_max_x(at.left() - BELL_GAP), svgs, pal);
    bell(ui, at, notices, svgs, pal)
}

/// The search field, drawn and inactive (design/mock/index.html:394; gap G12).
fn search(ui: &mut Ui, rect: Rect, svgs: &mut Svgs, pal: &Palette) {
    let response = ui.interact(rect, ui.id().with("dc-search"), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, false, SEARCH_TEXT));
    ui.painter()
        .rect_filled(rect, radius(SEARCH_HEIGHT), pal.fill);
    let icon = Rect::from_center_size(
        pos2(
            rect.left() + SEARCH_PAD_X + SEARCH_ICON / 2.0,
            rect.center().y,
        ),
        square(SEARCH_ICON),
    );
    paint_icon(ui, svgs, Icon::Search, pal.text_2a, icon);
    let label = galley(ui, SEARCH_TEXT, BODY, pal.text_2a, f32::INFINITY);
    let at = pos2(
        icon.right() + SEARCH_GAP,
        rect.center().y - label.size().y / 2.0,
    );
    ui.painter().galley(at, label, pal.text_2a);
}

/// `.nav`: Home and Batteries, then the two groups of devices, scrolling (design/mock/index.html:96, :796-798).
fn nav_list(ui: &mut Ui, nav: &Nav, route: Route, svgs: &mut Svgs, pal: &Palette) -> Option<Route> {
    let mut went = None;
    ScrollArea::vertical()
        .id_salt("dc-nav")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::NONE
                .inner_margin(Margin {
                    left: margin(NAV_PAD_X),
                    right: margin(NAV_PAD_X),
                    top: 0,
                    bottom: margin(NAV_PAD_BOTTOM),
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
                    // P0-2, P0-6: a group with no devices draws no heading, and with no devices at
                    // all one line says so (design/mock/index.html:1055).
                    if nav.connected.is_empty() && nav.not_connected.is_empty() {
                        no_devices_yet(ui, pal);
                    }
                    for (title, items) in groups {
                        if items.is_empty() {
                            continue;
                        }
                        group_label(ui, title, items.len(), pal);
                        for item in items {
                            let active = matches!(
                                route,
                                Route::Device(id) | Route::Sub(id, _) | Route::Check(Some(id)) if id == item.id
                            );
                            if nav_item(ui, svgs, item, active, pal).clicked() {
                                went = Some(Route::Device(item.id));
                            }
                        }
                    }
                });
        });
    went
}

/// `.nav-empty`: "No devices yet" in `--text-2` (design/mock/index.html:477).
fn no_devices_yet(ui: &mut Ui, pal: &Palette) {
    const TEXT: &str = "No devices yet";
    let width = ui.available_width() - 2.0 * NAV_EMPTY_MARGIN_X;
    let line = galley(ui, TEXT, NAV_EMPTY, pal.text_2, width);
    let (rect, response) = ui.allocate_exact_size(
        vec2(
            ui.available_width(),
            line.size().y + 2.0 * NAV_EMPTY_MARGIN_Y,
        ),
        Sense::hover(),
    );
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, TEXT));
    ui.painter().galley(
        pos2(
            rect.left() + NAV_EMPTY_MARGIN_X,
            rect.top() + NAV_EMPTY_MARGIN_Y,
        ),
        line,
        pal.text_2,
    );
}

/// `.nav-empty margin` (design/mock/index.html:477).
const NAV_EMPTY_MARGIN_X: f32 = 12.0;
const NAV_EMPTY_MARGIN_Y: f32 = 8.0;
/// `.nav-empty font-size` (design/mock/index.html:477).
const NAV_EMPTY: TextSpec = TextSpec {
    size: 12.0,
    weight: 400,
    letter_spacing_em: 0.0,
    line_height: None,
};

/// `.nav-label`: the group's title and its count, on one baseline (design/mock/index.html:97-98).
fn group_label(ui: &mut Ui, title: &str, n: usize, pal: &Palette) {
    let width = ui.available_width() - 2.0 * NAV_LABEL_PAD_X;
    let name = galley(ui, title, NAV_LABEL, pal.text_2a, width);
    let number = galley(ui, &n.to_string(), NAV_LABEL_COUNT, pal.text_2a, width);
    let (name_base, number_base) = (baseline(&name), baseline(&number));
    let above = name_base.max(number_base);
    let below = (name.size().y - name_base).max(number.size().y - number_base);
    let height = NAV_LABEL_PAD_TOP + above + below + NAV_LABEL_PAD_BOTTOM;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let response = ui.interact(rect, ui.id().with(("dc-nav-label", title)), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, format!("{title} {n}")));
    let top = rect.top() + NAV_LABEL_PAD_TOP;
    let painter = ui.painter();
    let right = rect.right() - NAV_LABEL_PAD_X;
    let number_at = pos2(right - number.size().x, top + above - number_base);
    painter.galley(
        pos2(rect.left() + NAV_LABEL_PAD_X, top + above - name_base),
        name,
        pal.text_2a,
    );
    painter.galley(number_at, number, pal.text_2a);
}

/// A page of the app in the sidebar and the rail: Home or Batteries.
#[derive(Clone, Copy)]
pub(super) struct PageRow {
    pub(super) route: Route,
    pub(super) icon: Icon,
    /// Its name; in the rail, its tooltip.
    pub(super) name: &'static str,
    /// The badge's count and what it counts, for assistive tools; `None` for a page without one.
    pub(super) badge: Option<(usize, &'static str)>,
}

/// The two pages over the devices (design/mock/index.html:795; design/mock/batteries.js `nav`).
pub(super) fn page_rows(nav: &Nav) -> [PageRow; 2] {
    [
        PageRow {
            route: Route::Home,
            icon: Icon::Home,
            name: "Home",
            badge: None,
        },
        PageRow {
            route: Route::Batteries,
            icon: Icon::Battery,
            name: "Batteries",
            badge: Some((nav.low, "Low")),
        },
    ]
}

/// `.nav-item.nav-home`: the chip with the page's icon, the name, and the badge
/// (design/mock/index.html:125-128, :795).
fn page_row(ui: &mut Ui, row: PageRow, active: bool, svgs: &mut Svgs, pal: &Palette) -> Response {
    let name = galley(ui, row.name, NAV_NAME, pal.text, f32::INFINITY);
    let width = ui.available_width();
    let height = NAV_HOME_MIN_HEIGHT.max(2.0 * NAV_ITEM_PAD_Y + NAV_HOME_CHIP_SIZE);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, active, row.name));
    // `.nav-home.active { --tone: var(--accent) }`.
    paint_background(ui, rect, pal.accent, active, response.hovered(), pal);
    let chip = pos2(
        rect.left() + NAV_HOME_PAD_LEFT + NAV_HOME_CHIP_SIZE / 2.0,
        rect.center().y,
    );
    ui.painter()
        .circle_filled(chip, NAV_HOME_CHIP_SIZE / 2.0, pal.fill);
    paint_icon(
        ui,
        svgs,
        row.icon,
        pal.text,
        Rect::from_center_size(chip, square(NAV_CHIP_GLYPH)),
    );
    let text_at = pos2(
        chip.x + NAV_HOME_CHIP_SIZE / 2.0 + NAV_ITEM_GAP,
        rect.center().y - name.size().y / 2.0,
    );
    ui.painter().galley(text_at, name, pal.text);
    if let Some(badge) = row.badge {
        page_badge(ui, rect, badge, pal);
    }
    focus::register(&response, NAV_ITEM_BORDER_RADIUS);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// The badge at the right of a page's row.
fn page_badge(ui: &mut Ui, rect: Rect, (count, what): (usize, &str), pal: &Palette) {
    let slot = Rect::from_min_max(
        pos2(rect.left(), rect.center().y - NAV_BADGE_HEIGHT / 2.0),
        pos2(
            rect.right() - NAV_ITEM_PAD_RIGHT,
            rect.center().y + NAV_BADGE_HEIGHT / 2.0,
        ),
    );
    // A child `Ui`, not `scope_builder`: that would move the parent's cursor back up to the
    // badge slot's bottom, and the group label below would start 10 px early.
    let mut badge_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(slot)
            .layout(Layout::right_to_left(Align::Center)),
    );
    badge_named(&mut badge_ui, count, what, pal);
}

/// Whether the gear is lit: Settings, and what is opened there.
pub(super) fn in_settings(route: Route) -> bool {
    matches!(
        route,
        Route::Settings | Route::Check(None) | Route::Scenes(_) | Route::Actions(_)
    )
}

/// `.sidebar-foot`: the Add device and Settings buttons.
fn footer(ui: &mut Ui, route: Route, svgs: &mut Svgs, pal: &Palette) -> Option<Route> {
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), 2.0 * FOOT_PAD + ADD_BTN_HEIGHT),
        Sense::hover(),
    );
    let row = rect.shrink(FOOT_PAD);
    let gear = Rect::from_min_size(
        pos2(row.right() - GEAR_BTN_SIZE, row.top()),
        square(GEAR_BTN_SIZE),
    );
    let add = Rect::from_min_max(row.min, pos2(gear.left() - FOOT_GAP, row.bottom()));
    let added = add_button(ui, add, route == Route::AddDevice, false, svgs, pal);
    let settings = gear_button(ui, gear, in_settings(route), svgs, pal);
    added
        .then_some(Route::AddDevice)
        .or_else(|| settings.then_some(Route::Settings))
}

/// The Add device button; true when it was clicked. It opens the Add page and has the `.active`
/// look there (design/mock/index.html:138, :438, commit ad7aa27), as the gear has on Settings.
///
/// `compact` is the rail's: a 44 px circle with the plus alone (`body[data-rail] .add-btn`,
/// design/mock/index.html:453, :460); its name is still "Add device".
pub(super) fn add_button(
    ui: &mut Ui,
    rect: Rect,
    active: bool,
    compact: bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> bool {
    let response = ui
        .interact(rect, ui.id().with("dc-add"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, active, ADD_TEXT));
    let (fill, border) = if active {
        (
            mix(pal.accent, FOOT_ACTIVE_BG_PERCENT, Mix::Transparent),
            mix(pal.accent, FOOT_ACTIVE_BORDER_PERCENT, Mix::Transparent),
        )
    } else if response.hovered() {
        // `.add-btn:hover` (design/mock/index.html:134, commit ad7aa27).
        (pal.fill_2, pal.line)
    } else {
        (pal.fill, pal.line)
    };
    let corner = radius(if compact {
        RAIL_ADD_SIZE
    } else {
        ADD_BTN_HEIGHT
    });
    focus::register(&response, rect.height() / 2.0);
    ui.painter().rect_filled(rect, corner, fill);
    ui.painter().rect_stroke(
        rect,
        corner,
        Stroke::new(FOOT_BTN_BORDER, border),
        StrokeKind::Inside,
    );
    if compact {
        paint_icon(
            ui,
            svgs,
            Icon::Plus,
            pal.text,
            Rect::from_center_size(rect.center(), square(ADD_BTN_ICON)),
        );
        return response.clicked();
    }
    let label = galley(ui, ADD_TEXT, BTN, pal.text, f32::INFINITY);
    let content = ADD_BTN_ICON + ADD_BTN_GAP + label.size().x;
    let left = rect.center().x - content / 2.0;
    paint_icon(
        ui,
        svgs,
        Icon::Plus,
        pal.text,
        Rect::from_center_size(
            pos2(left + ADD_BTN_ICON / 2.0, rect.center().y),
            square(ADD_BTN_ICON),
        ),
    );
    let at = pos2(
        left + ADD_BTN_ICON + ADD_BTN_GAP,
        rect.center().y - label.size().y / 2.0,
    );
    ui.painter().galley(at, label, pal.text);
    response.clicked()
}

/// The round Settings button; true when it was clicked.
pub(super) fn gear_button(
    ui: &mut Ui,
    rect: Rect,
    active: bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> bool {
    let response = ui
        .interact(rect, ui.id().with("dc-gear"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(SETTINGS_NAME);
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, active, SETTINGS_NAME));
    focus::register(&response, GEAR_BTN_SIZE / 2.0);
    let (fill, border, ink) = if active {
        (
            mix(pal.accent, FOOT_ACTIVE_BG_PERCENT, Mix::Transparent),
            mix(pal.accent, FOOT_ACTIVE_BORDER_PERCENT, Mix::Transparent),
            pal.text,
        )
    } else if response.hovered() {
        (pal.fill_2, pal.line, pal.text_2a)
    } else {
        (pal.fill, pal.line, pal.text_2a)
    };
    let border_width = FOOT_BTN_BORDER;
    if ui.pixels_per_point().fract() == 0.0 {
        let corner = radius(gear_radius());
        ui.painter().rect_filled(rect, corner, fill);
        ui.painter().rect_stroke(
            rect,
            corner,
            Stroke::new(border_width, border),
            StrokeKind::Inside,
        );
    } else {
        // At a fractional scale (125%, 150%) the rectangle's stroke leaves a wedge where its
        // four arcs, each half the side, meet; a circle has no corners to meet. The border is
        // inside the box (`border-box`), so its centre line is half its width in.
        let (center, outer) = (rect.center(), gear_radius());
        ui.painter().circle_filled(center, outer, fill);
        ui.painter().circle_stroke(
            center,
            outer - border_width / 2.0,
            Stroke::new(border_width, border),
        );
    }
    paint_icon(
        ui,
        svgs,
        Icon::Gear,
        ink,
        Rect::from_center_size(rect.center(), square(GEAR_ICON)),
    );
    response.clicked()
}

/// The gear button's radius: it is a circle (`border-radius: 50%`), so half of its side.
fn gear_radius() -> f32 {
    GEAR_BTN_SIZE / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gear_button_is_a_circle_of_its_own_size() {
        // derived-doc: design/mock/index.html:136, commit 2428585 (`.gear-btn`: 38 px, `border-radius: 50%`).
        assert!((gear_radius() * 2.0 - GEAR_BTN_SIZE).abs() < f32::EPSILON);
    }
}
