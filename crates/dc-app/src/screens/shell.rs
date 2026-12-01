//! The shell: the rounded window, the sidebar, the main bar and the scrolling content that the
//! screens are drawn into (design/mock/index.html:76-157, :390-405, :828-858).
//!
//! Geometry is explicit rectangles, as the mock's absolute positions are: the window, the sidebar
//! (a panel inset by its margin), the main area, and the main bar over the content's top edge.
//! Nothing here knows what a screen draws; the screens get a column and the page's route.

use dc_api::DeviceSnapshot;
use dc_core::DeviceId;
use egui::{
    Align, Color32, CursorIcon, Layout, Margin, Pos2, Rect, Response, ScrollArea, Sense, Stroke,
    StrokeKind, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, scroll_area, vec2,
};

use super::{
    Intent, add, add_dialogs, chrome, confirm, galaxy, galaxy_sub, headphones, home, rail,
    settings, sub,
};
use crate::core::AppCore;
use crate::paint::glass::{GlassSpec, glass};
use crate::paint::shadow::css_shadow_shapes;
use crate::paint::svg::{Icon, Svgs};
use crate::route::{Route, SubPage};
use crate::theme::color::{Mix, mix};
use crate::theme::effect::{
    FLOAT_SHADOW_DARK, FLOAT_SHADOW_LIGHT, FOOT_ACTIVE_BG_PERCENT, FOOT_ACTIVE_BORDER_PERCENT,
    RgbaShadow,
};
use crate::theme::frame::{RAIL_ADD_SIZE, RAIL_COL, RAIL_CONTENT_PAD_X};
use crate::theme::size::{
    ADD_BTN_GAP, ADD_BTN_HEIGHT, ADD_BTN_ICON, BACK_GAP, BACK_HEIGHT, BACK_ICON, BACK_PAD_LEFT,
    CAPSULE_BORDER_WIDTH, CAPSULE_PAD_X, CONTENT_MAX, CONTENT_PAD_BOTTOM, CONTENT_PAD_TOP,
    CONTENT_PAD_TOP_WITH_BAR, CONTENT_PAD_X, FOOT_BTN_BORDER, FOOT_GAP, FOOT_PAD, GEAR_BTN_SIZE,
    GEAR_ICON, HOME_CONTENT_MAX, MAIN_BAR_GAP, MAIN_BAR_HEIGHT, MAIN_BAR_SIDE, MAIN_BAR_TOP,
    NAV_BADGE_HEIGHT, NAV_CHIP_GLYPH, NAV_HOME_CHIP_SIZE, NAV_HOME_MIN_HEIGHT, NAV_HOME_PAD_LEFT,
    NAV_ITEM_BORDER_RADIUS, NAV_ITEM_GAP, NAV_ITEM_PAD_RIGHT, NAV_ITEM_PAD_Y, NAV_LABEL_PAD_BOTTOM,
    NAV_LABEL_PAD_TOP, NAV_LABEL_PAD_X, NAV_PAD_BOTTOM, NAV_PAD_X, SCROLLBAR_INSET_X,
    SCROLLED_AFTER, SEARCH_GAP, SEARCH_HEIGHT, SEARCH_ICON, SEARCH_MARGIN_BOTTOM,
    SEARCH_MARGIN_TOP, SEARCH_MARGIN_X, SEARCH_PAD_X, SIDEBAR_BORDER_RADIUS, SIDEBAR_BORDER_WIDTH,
    SIDEBAR_COL, SIDEBAR_MARGIN_BOTTOM, SIDEBAR_MARGIN_LEFT, SIDEBAR_MARGIN_TOP, TITLEBAR_HEIGHT,
    WINDOW_BORDER_RADIUS,
};
use crate::theme::text::{
    BACK, BODY, BTN, MAIN_TITLE, NAV_LABEL, NAV_LABEL_COUNT, NAV_NAME, TextSpec,
};
use crate::theme::tokens::Palette;
use crate::view::device::display_name;
use crate::view::galaxy::is_galaxy;
use crate::view::labels::sub_title;
use crate::view::nav::{self, Nav};
use crate::view::time::Now;
use crate::widgets;
use crate::widgets::badge::badge;
use crate::widgets::nav_item::{nav_item, paint_background};
use crate::widgets::{
    baseline, focus, galley, galley_ellipsized, paint_icon, radius, square, to_u8,
};
use crate::window::{Chrome, is_rail};

/// The search field's text (design/mock/index.html:394).
const SEARCH_TEXT: &str = "Search";
/// The Add device button's text (design/mock/index.html:397).
const ADD_TEXT: &str = "Add device";
/// The Settings button's name (design/mock/index.html:398, `aria-label`).
const SETTINGS_NAME: &str = "Settings";
/// Home's name in the sidebar (design/mock/index.html:795).
const HOME_NAME: &str = "Home";

/// Draws the whole window into `ui`'s rectangle and the screen of the current route.
///
/// Takes the `Ui` eframe gives the app rather than a `Context`: the window is one rectangle of
/// it, drawn with explicit geometry.
pub fn shell(ui: &mut Ui, core: &mut AppCore, svgs: &mut Svgs, pal: &Palette, chrome: Chrome) {
    leave_a_device_that_is_gone(core);
    redirect_a_mismatched_route(core);
    focus::track_input(ui.ctx());
    let window = ui.max_rect();
    ui.painter()
        .rect_filled(window, radius(WINDOW_BORDER_RADIUS), pal.window);
    // Below 900 pt the sidebar is the rail (design/mock/NOTES.md, "P0-1 Window").
    let rail = is_rail(window.width());
    let column = if rail { RAIL_COL } else { SIDEBAR_COL };
    let (at, tz) = core.now();
    let sidebar_rect = Rect::from_min_max(
        window.min + vec2(SIDEBAR_MARGIN_LEFT, SIDEBAR_MARGIN_TOP),
        pos2(window.min.x + column, window.max.y - SIDEBAR_MARGIN_BOTTOM),
    );
    let main_rect = Rect::from_min_max(pos2(window.min.x + column, window.min.y), window.max);
    let nav = nav::nav(core.devices(), &Now { at, tz });
    let route = *core.route();
    // Under every control, so a control wins where they overlap.
    chrome::drag_region(ui, window, chrome);
    let frame = Frame { chrome, rail };
    // What was clicked is applied once both halves are drawn, so one frame shows one page.
    let went = sidebar(ui, sidebar_rect, &nav, route, svgs, pal, rail);
    let (back, intent) = main_area(ui, main_rect, core, svgs, pal, frame);
    // An open dialog is over everything, so only it can be clicked this frame.
    let intent = confirm::show(ui.ctx(), core, svgs, pal).or(intent);
    // The Add flow's dialogs are over the Add page the same way.
    let intent = if route == Route::AddDevice {
        add_dialogs::show(ui.ctx(), core, svgs, pal).or(intent)
    } else {
        intent
    };
    let screen = match intent {
        Some(Intent::Go(route)) => Some(route),
        Some(Intent::Back) => Some(back_of(route)),
        Some(Intent::Write(id, setting)) => {
            // The device's answer comes through the snapshot; a refusal is not woken by one, so
            // draw again to show it.
            core.request_write(id, setting);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::OpenForget(id)) => {
            core.open_forget(id);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::ConfirmDialog) => {
            core.confirm_forget();
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::CancelDialog) => {
            core.cancel_dialog();
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::SetAppearance(appearance)) => {
            core.set_appearance(appearance);
            crate::prefs::apply(ui.ctx(), appearance);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::OpenBluetoothSettings) => {
            // A worker starts the panel; its answer is read by `tick`.
            core.open_bluetooth_settings();
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::Add(add_intent)) => {
            // The flow's state changes on a worker's schedule, so draw again.
            ui.ctx().request_repaint();
            core.apply_add(add_intent)
        }
        None => None,
    };
    if let Some(route) = went.or(back).or(screen) {
        core.go(route);
        ui.ctx().request_repaint();
    }
    // Last, so the window's buttons are the last tab stops and sit over everything, and the
    // resize zones win at the edges.
    chrome::window_buttons(ui, window, chrome, pal);
    chrome::resize_zones_of(ui, window, chrome);
    focus::paint(ui.ctx(), pal);
}

/// How the window is framed this frame: the OS's buttons and whether the sidebar is the rail.
#[derive(Clone, Copy)]
struct Frame {
    chrome: Chrome,
    rail: bool,
}

/// Where Back leads: a sub page to its device, anything else Home (the mock's `.back` is only on
/// sub pages, design/mock/index.html:881; the rule keeps every route answerable).
fn back_of(route: Route) -> Route {
    match route {
        Route::Sub(id, _) => Route::Device(id),
        Route::Home | Route::Device(_) | Route::Settings | Route::AddDevice => Route::Home,
    }
}

/// A page of a device that is not listed any more (it was forgotten or the manager shut down)
/// has nothing to show: go Home rather than draw a device by a guessed name (gap G30).
fn leave_a_device_that_is_gone(core: &mut AppCore) {
    let id = match *core.route() {
        Route::Device(id) | Route::Sub(id, _) => id,
        Route::Home | Route::Settings | Route::AddDevice => return,
    };
    if device(core, id).is_none() {
        core.go(Route::Home);
    }
}

/// A page that does not belong to its device goes to the device's own page. A relist can change
/// a device's family under an open page (`manager::upsert`): a Galaxy page of a device that is
/// not Galaxy, or a Sony page (Sound, Controls, Battery) of a device `is_galaxy`.
fn redirect_a_mismatched_route(core: &mut AppCore) {
    let (id, page) = match *core.route() {
        Route::Sub(id, page) => (id, page),
        Route::Home | Route::Device(_) | Route::Settings | Route::AddDevice => return,
    };
    let Some(device) = device(core, id) else {
        return;
    };
    let mismatched = match page {
        SubPage::GalaxyNoise
        | SubPage::GalaxySound
        | SubPage::GalaxyAmbient
        | SubPage::GalaxyControls => !is_galaxy(device),
        SubPage::Sound | SubPage::Controls | SubPage::Battery => is_galaxy(device),
        // Shared: the screen is chosen by family when it is drawn.
        SubPage::About => false,
    };
    if mismatched {
        core.go(Route::Device(id));
    }
}

fn device(core: &AppCore, id: DeviceId) -> Option<&DeviceSnapshot> {
    core.devices().iter().find(|d| d.id == id)
}

/// The colour of a `--float` shadow.
fn shadow_color(spec: RgbaShadow) -> Color32 {
    let [r, g, b] = spec.rgb;
    Color32::from_rgba_unmultiplied(r, g, b, to_u8(spec.alpha * 255.0))
}

/// `box-shadow: var(--float)` under `rect`: the drop shadow, then `base` over it so the shadow
/// shows only outside the panel (CSS clips an outer shadow to outside the border box).
pub(super) fn float_panel(
    ui: &Ui,
    rect: Rect,
    base: Color32,
    glass_spec: &GlassSpec,
    pal: &Palette,
) {
    let corner = radius(glass_spec.radius);
    let spec = if pal.is_dark() {
        FLOAT_SHADOW_DARK
    } else {
        FLOAT_SHADOW_LIGHT
    };
    let painter = ui.painter();
    for shape in css_shadow_shapes(rect, corner, spec.x, spec.y, spec.blur, shadow_color(spec)) {
        painter.add(shape);
    }
    painter.rect_filled(rect, corner, base);
    glass(ui, rect, glass_spec);
    // `inset 0 1px 0 var(--glass-hi)`: the lit top edge, inside the corners (gap G27).
    let inset = f32::from(corner.nw.max(corner.ne)).min(rect.height() / 2.0);
    let y = rect.top() + SIDEBAR_BORDER_WIDTH + 0.5;
    painter.line_segment(
        [pos2(rect.left() + inset, y), pos2(rect.right() - inset, y)],
        Stroke::new(1.0, pal.glass_hi),
    );
}

// ---- The sidebar ----

/// Draws the sidebar and returns the page a click on it asks for.
fn sidebar(
    ui: &mut Ui,
    rect: Rect,
    nav: &Nav,
    route: Route,
    svgs: &mut Svgs,
    pal: &Palette,
    rail: bool,
) -> Option<Route> {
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
    if !rail {
        search(&mut panel, svgs, pal);
    }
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
    went.or(settings)
}

/// The titlebar's room: the window's buttons are drawn over it (`chrome::window_buttons`) and
/// the window drag is the region `chrome::drag_region` makes (design/mock/index.html:87).
fn titlebar(ui: &mut Ui) {
    ui.allocate_space(vec2(ui.available_width(), TITLEBAR_HEIGHT));
}

/// The search field, drawn and inactive (design/mock/index.html:394; gap G12).
fn search(ui: &mut Ui, svgs: &mut Svgs, pal: &Palette) {
    ui.add_space(SEARCH_MARGIN_TOP);
    let (outer, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), SEARCH_HEIGHT), Sense::hover());
    let rect = outer.shrink2(vec2(SEARCH_MARGIN_X, 0.0));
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
    ui.add_space(SEARCH_MARGIN_BOTTOM);
}

/// `.nav`: Home, then the two groups of devices, scrolling (design/mock/index.html:96, :796-798).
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
                    if home_row(ui, route == Route::Home, nav.badge, svgs, pal).clicked() {
                        went = Some(Route::Home);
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
                                Route::Device(id) | Route::Sub(id, _) if id == item.id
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

/// A whole number of points as a margin (egui's margins are `i8`).
pub(super) fn margin(px: f32) -> i8 {
    px.round().clamp(0.0, 127.0) as i8
}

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

/// `.nav-item.nav-home`: the chip with the home icon, the name, and the Needs attention badge
/// (design/mock/index.html:125-128, :795).
fn home_row(
    ui: &mut Ui,
    active: bool,
    attention: usize,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Response {
    let name = galley(ui, HOME_NAME, NAV_NAME, pal.text, f32::INFINITY);
    let width = ui.available_width();
    let height = NAV_HOME_MIN_HEIGHT.max(2.0 * NAV_ITEM_PAD_Y + NAV_HOME_CHIP_SIZE);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, active, HOME_NAME));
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
        Icon::Home,
        pal.text,
        Rect::from_center_size(chip, square(NAV_CHIP_GLYPH)),
    );
    let text_at = pos2(
        chip.x + NAV_HOME_CHIP_SIZE / 2.0 + NAV_ITEM_GAP,
        rect.center().y - name.size().y / 2.0,
    );
    ui.painter().galley(text_at, name, pal.text);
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
    badge(&mut badge_ui, attention, pal);
    focus::register(&response, NAV_ITEM_BORDER_RADIUS);
    response.on_hover_cursor(CursorIcon::PointingHand)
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
    let settings = gear_button(ui, gear, route == Route::Settings, svgs, pal);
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

// ---- The main area ----

/// What the main bar shows (design/mock/index.html:845-853).
enum Bar {
    /// Nothing: the bar is empty and the content starts at its normal padding.
    Empty,
    /// A device page scrolled past 150 px: the device's name.
    Title(String),
    /// A sub page: the back capsule to the device, and the page's title.
    Back {
        device: DeviceId,
        name: String,
        title: &'static str,
    },
}

fn bar_of(core: &AppCore) -> Bar {
    match *core.route() {
        Route::Home | Route::Settings | Route::AddDevice => Bar::Empty,
        Route::Device(id) => match device(core, id) {
            Some(d) if core.scrolled() => Bar::Title(display_name(d)),
            Some(_) | None => Bar::Empty,
        },
        Route::Sub(id, page) => device(core, id).map_or(Bar::Empty, |d| Bar::Back {
            device: id,
            name: display_name(d),
            title: sub_title(page),
        }),
    }
}

/// Draws the content and then the bar over it; returns the page the bar asks for.
fn main_area(
    ui: &mut Ui,
    rect: Rect,
    core: &mut AppCore,
    svgs: &mut Svgs,
    pal: &Palette,
    frame: Frame,
) -> (Option<Route>, Option<Intent>) {
    let bar = bar_of(core);
    let with_bar = !matches!(bar, Bar::Empty);
    let base = if with_bar {
        CONTENT_PAD_TOP_WITH_BAR
    } else {
        CONTENT_PAD_TOP
    };
    let top = chrome::content_pad_top(frame.chrome, base, with_bar);
    let intent = content(ui, rect, top, frame.rail, core, svgs, pal);
    let right = chrome::bar_inset_right(frame.chrome, MAIN_BAR_SIDE);
    let bar_rect = Rect::from_min_size(
        rect.min + vec2(MAIN_BAR_SIDE, MAIN_BAR_TOP),
        vec2(
            (rect.width() - MAIN_BAR_SIDE - right).max(0.0),
            MAIN_BAR_HEIGHT,
        ),
    );
    (main_bar(ui, bar_rect, &bar, svgs, pal), intent)
}

/// `.content`: the scrolling page, its padding, and the centred column of at most 700 px. Returns
/// what the screen asked for.
fn content(
    ui: &mut Ui,
    rect: Rect,
    top: f32,
    rail: bool,
    core: &mut AppCore,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let route = *core.route();
    // The rail narrows the page's side padding (`body[data-rail] .content`, :461).
    let pad_x = if rail {
        RAIL_CONTENT_PAD_X
    } else {
        CONTENT_PAD_X
    };
    let mut area = ui.new_child(
        UiBuilder::new()
            .id_salt("dc-content")
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    area.set_clip_rect(rect.intersect(ui.clip_rect()));
    // One scroll area per kind of page; a new page starts at the top (design/mock/index.html:881).
    let salt = ("dc-content", route_kind(route));
    let entered = core.take_scroll_reset();
    // The first frame of a page: its widgets draw what they hold, with no animation from the
    // state they had when the page was left.
    widgets::set_page_entered(ui.ctx(), entered);
    if entered {
        // The offset and any scroll animation in flight start afresh.
        scroll_area::State::default()
            .store(ui.ctx(), area.make_persistent_id(egui::IdSalt::new(salt)));
    }
    // The bar sits 4 px in from the window's edge and stays clear of its rounded corners.
    let outer_margin = area.spacing().scroll.bar_outer_margin;
    area.spacing_mut().scroll.bar_outer_margin = SCROLLBAR_INSET_X;
    let scroll = ScrollArea::vertical()
        .id_salt(salt)
        .auto_shrink([false, false])
        .scroll_bar_rect(rect.shrink2(vec2(0.0, WINDOW_BORDER_RADIUS)));
    let mut intent = None;
    let output = scroll.show(&mut area, |ui| {
        // The inset is for this page's own bar; a scroll area inside the page keeps the default.
        ui.spacing_mut().scroll.bar_outer_margin = outer_margin;
        egui::Frame::NONE
            .inner_margin(Margin {
                left: margin(pad_x),
                right: margin(pad_x),
                top: margin(top),
                bottom: margin(CONTENT_PAD_BOTTOM),
            })
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                let available = ui.available_width();
                let max = if matches!(route, Route::Home) {
                    HOME_CONTENT_MAX
                } else {
                    CONTENT_MAX
                };
                let column = available.min(max);
                ui.horizontal_top(|ui| {
                    ui.add_space((available - column) / 2.0);
                    ui.vertical(|ui| {
                        ui.set_width(column);
                        #[cfg(feature = "test-seams")]
                        let given = ui.max_rect();
                        // Each page has ids of its own, so no widget animates from another
                        // page's state (a switch would slide from another device's value).
                        ui.push_id(page_id(route), |ui| {
                            #[cfg(feature = "test-seams")]
                            crate::testing::record_screen_id(ui.ctx(), ui.id());
                            intent = screen(ui, route, core, svgs, pal);
                            #[cfg(feature = "test-seams")]
                            {
                                intent = intent.take().or(crate::testing::take_intent(ui.ctx()));
                            }
                        });
                        #[cfg(feature = "test-seams")]
                        crate::testing::record_screen(ui.ctx(), given, ui.min_rect());
                    });
                });
            });
    });
    // The device page names itself in the bar once scrolled past 150 px (design/mock/index.html:
    // 898-901); no other page does.
    let scrolled = matches!(route, Route::Device(_)) && output.state.offset.y > SCROLLED_AFTER;
    if scrolled != core.scrolled() {
        core.set_scrolled(scrolled);
        ui.ctx().request_repaint();
    }
    intent
}

/// The id the widgets of a page hang from: one per route, so per device and sub page.
fn page_id(route: Route) -> egui::Id {
    egui::Id::new(("dc-page", route))
}

/// Which scroll area a route uses: one per kind of page.
fn route_kind(route: Route) -> u8 {
    match route {
        Route::Home => 0,
        Route::Device(_) => 1,
        Route::Sub(..) => 2,
        Route::Settings => 3,
        Route::AddDevice => 4,
    }
}

/// The screen of a route, given what it needs of the route (design/mock/index.html:841-856).
fn screen(
    ui: &mut Ui,
    route: Route,
    core: &AppCore,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    match route {
        Route::Home => home::show(ui, core, svgs, pal),
        // A device that is not listed has no page (`leave_a_device_that_is_gone` sends the
        // window Home); nothing is drawn rather than a guess.
        Route::Device(id) => device(core, id).and_then(|d| {
            if is_galaxy(d) {
                galaxy::show(ui, core, d, svgs, pal)
            } else {
                headphones::show(ui, core, d, svgs, pal)
            }
        }),
        Route::Sub(id, page) => {
            device(core, id).and_then(|d| sub_screen(ui, core, d, page, svgs, pal))
        }
        Route::Settings => settings::show(ui, core, svgs, pal),
        Route::AddDevice => add::show(ui, core, svgs, pal),
    }
}

/// The screen of a sub page, by family: a Galaxy device's four own pages and its About are
/// `galaxy_sub`'s; the rest are `sub`'s (a Sony page on a Galaxy device is redirected to the
/// device page before it gets here).
fn sub_screen(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    page: SubPage,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    match page {
        SubPage::GalaxyNoise
        | SubPage::GalaxySound
        | SubPage::GalaxyAmbient
        | SubPage::GalaxyControls => galaxy_sub::show(ui, core, device, page, svgs, pal),
        SubPage::About if is_galaxy(device) => galaxy_sub::show(ui, core, device, page, svgs, pal),
        SubPage::Sound | SubPage::Controls | SubPage::Battery | SubPage::About => {
            sub::show(ui, core, device, page, svgs, pal)
        }
    }
}

/// `.main-bar`: the capsules, left to right, centred on the bar's 40 px. A name or title wider
/// than the bar is cut with an ellipsis (the full text is on hover): the title keeps at most half
/// of the bar, the back pill the rest.
fn main_bar(ui: &mut Ui, rect: Rect, bar: &Bar, svgs: &mut Svgs, pal: &Palette) -> Option<Route> {
    let mut x = rect.left();
    let centre = rect.center().y;
    match bar {
        Bar::Empty => None,
        Bar::Title(name) => {
            title_capsule(ui, pos2(x, centre), name, rect.width(), pal);
            None
        }
        Bar::Back {
            device,
            name,
            title,
        } => {
            let room = (rect.width() - MAIN_BAR_GAP).max(0.0);
            let title_max = title_width(ui, title).min(room / 2.0);
            let back_max = back_width(ui, name).min((room - title_max).max(0.0));
            let width = back_capsule(ui, pos2(x, centre), name, back_max, svgs, pal);
            x += width.0 + MAIN_BAR_GAP;
            title_capsule(ui, pos2(x, centre), title, title_max, pal);
            width.1.then_some(Route::Device(*device))
        }
    }
}

/// What a title capsule takes besides its text.
const TITLE_CHROME: f32 = 2.0 * (CAPSULE_PAD_X + CAPSULE_BORDER_WIDTH);
/// What a back capsule takes besides its text.
const BACK_CHROME: f32 =
    BACK_PAD_LEFT + BACK_ICON + BACK_GAP + CAPSULE_PAD_X + 2.0 * CAPSULE_BORDER_WIDTH;

/// The width a title capsule wants for `text`, all on one line.
fn title_width(ui: &Ui, text: &str) -> f32 {
    let label = galley(ui, text, MAIN_TITLE, Color32::WHITE, f32::INFINITY);
    label.size().x + TITLE_CHROME
}

/// The width a back capsule wants for `name`, all on one line.
fn back_width(ui: &Ui, name: &str) -> f32 {
    galley(ui, name, BACK, Color32::WHITE, f32::INFINITY)
        .size()
        .x
        + BACK_CHROME
}

/// The glass pill behind a capsule: the float shadow, a base so the page does not read through
/// (the mock blurs it; no blur, gaps G36 and G20), the glass, the border and the lit top edge.
fn capsule_frame(ui: &Ui, rect: Rect, pal: &Palette) {
    float_panel(ui, rect, pal.window, &GlassSpec::main_bar(pal), pal);
}

/// `.main-title`: a pill with the title, `left` its left edge and `centre` its middle.
fn title_capsule(ui: &mut Ui, at: Pos2, text: &str, max_width: f32, pal: &Palette) -> f32 {
    let label = galley_ellipsized(ui, text, MAIN_TITLE, pal.text, max_width - TITLE_CHROME);
    let width = label.size().x + TITLE_CHROME;
    let rect = Rect::from_min_size(
        pos2(at.x, at.y - BACK_HEIGHT / 2.0),
        vec2(width, BACK_HEIGHT),
    );
    let mut response = ui.interact(rect, ui.id().with(("dc-title", text)), Sense::hover());
    if label.elided {
        response = response.on_hover_text(text);
    }
    // Named apart from the page's own headings, so a page that draws the same words is not
    // mistaken for the bar (and assistive tools hear where the words are).
    response.widget_info(|| {
        WidgetInfo::labeled(WidgetType::Label, true, format!("Page title: {text}"))
    });
    capsule_frame(ui, rect, pal);
    let at = pos2(
        rect.left() + CAPSULE_BORDER_WIDTH + CAPSULE_PAD_X,
        rect.center().y - label.size().y / 2.0,
    );
    ui.painter().galley(at, label, pal.text);
    width
}

/// `.back`: the pill with the back chevron and the device's name; its width and whether it was
/// clicked.
fn back_capsule(
    ui: &mut Ui,
    at: Pos2,
    name: &str,
    max_width: f32,
    svgs: &mut Svgs,
    pal: &Palette,
) -> (f32, bool) {
    let label = galley_ellipsized(ui, name, BACK, pal.text, max_width - BACK_CHROME);
    let width = label.size().x + BACK_CHROME;
    let rect = Rect::from_min_size(
        pos2(at.x, at.y - BACK_HEIGHT / 2.0),
        vec2(width, BACK_HEIGHT),
    );
    let mut response = ui
        .interact(rect, ui.id().with(("dc-back", name)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if label.elided {
        response = response.on_hover_text(name);
    }
    response
        .widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("Back to {name}")));
    focus::register(&response, BACK_HEIGHT / 2.0);
    capsule_frame(ui, rect, pal);
    let icon_left = rect.left() + CAPSULE_BORDER_WIDTH + BACK_PAD_LEFT;
    paint_icon(
        ui,
        svgs,
        Icon::Back,
        pal.text,
        Rect::from_center_size(
            pos2(icon_left + BACK_ICON / 2.0, rect.center().y),
            square(BACK_ICON),
        ),
    );
    let text_at = pos2(
        icon_left + BACK_ICON + BACK_GAP,
        rect.center().y - label.size().y / 2.0,
    );
    ui.painter().galley(text_at, label, pal.text);
    (width, response.clicked())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::SubPage;

    #[test]
    fn two_devices_have_pages_with_ids_of_their_own() {
        let (a, b) = (DeviceId::from_bytes([1; 16]), DeviceId::from_bytes([2; 16]));
        assert_ne!(page_id(Route::Device(a)), page_id(Route::Device(b)));
        assert_ne!(
            page_id(Route::Sub(a, SubPage::Sound)),
            page_id(Route::Sub(b, SubPage::Sound))
        );
        assert_ne!(
            page_id(Route::Sub(a, SubPage::Sound)),
            page_id(Route::Sub(a, SubPage::Controls))
        );
    }

    #[test]
    fn the_gear_button_is_a_circle_of_its_own_size() {
        // derived-doc: design/mock/index.html:136, commit 2428585 (`.gear-btn`: 38 px, `border-radius: 50%`).
        assert!((gear_radius() * 2.0 - GEAR_BTN_SIZE).abs() < f32::EPSILON);
    }
}
