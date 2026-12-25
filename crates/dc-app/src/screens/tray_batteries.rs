//! The batteries popover of the tray (design/mock/tray-batteries.js, approved 2026-12-24 by the
//! coordinator, under the owner's delegation). `crate::tray_window` shows it beside the icon on
//! Windows and macOS; Linux shows the same list in the native menu (`docs/tray.md`).
//!
//! The painter only reports what was clicked ([`Pick`]).

use std::sync::Arc;

use dc_core::DeviceId;
use egui::{
    Align2, CursorIcon, Frame, Galley, Margin, Rect, Sense, Stroke, Ui, WidgetInfo, WidgetType,
    pos2, vec2,
};

use super::tray::{PopClick, foot};
use crate::paint::svg::{Icon, Svgs};
use crate::theme::size::{GROUP_BORDER_WIDTH, TRAY_BORDER_RADIUS, TRAY_WIDTH};
use crate::theme::text::{TRAY_FOOT_BUTTON, TRAY_NAME, TextSpec};
use crate::theme::tokens::Palette;
use crate::view::batteries::{ChargeView, Tone};
use crate::view::tray_batteries::{TrayBattery, TrayList};
use crate::widgets::ring::ring;
use crate::widgets::{count, focus, galley, galley_ellipsized, paint_icon, radius, square};

/// `.tray padding`.
const PAD: i8 = 8;
/// `.tb-head`: padding 8px 10px 6px around a 15 px title.
const HEAD_HEIGHT: f32 = 32.0;
/// `.tb-row` and `.tb-head`, left and right.
const SIDE: f32 = 10.0;
/// `.tb-row height`.
const ROW_HEIGHT: f32 = 54.0;
/// `.tb-row border-radius`.
const ROW_RADIUS: f32 = 18.0;
/// `.tb-ring width`.
const RING: f32 = 40.0;
/// `.tb-ring > svg width`.
const ICON: f32 = 18.0;
/// `.tb-row gap`.
const GAP: f32 = 11.0;
/// `.tb-sub margin-top`.
const SUB_TOP: f32 = 1.0;
/// `.tb-vals gap`, and the least width of one of several.
const BETWEEN: f32 = 10.0;
const COLUMN: f32 = 32.0;
/// `.tb-val svg width`, beside a level and beside a part's name.
const BOLT: f32 = 12.0;
const BOLT_SMALL: f32 = 10.0;
/// Between a bolt and what it stands beside.
const BOLT_GAP: f32 = 3.0;
const BOLT_SMALL_GAP: f32 = 1.0;
/// `.tb-more`: 6px above and 4px under a 12 px line.
const MORE_HEIGHT: f32 = 25.0;
/// `.tb-none`: 18px above and 16px under an icon of 26 and two lines.
const NONE_HEIGHT: f32 = 99.0;
/// `.tb-none svg width`.
const NONE_ICON: f32 = 26.0;
/// `.tray-foot`: the line and the buttons, with 6px above.
const FOOT_HEIGHT: f32 = 36.0;

const HEAD: TextSpec = spec(15.0, 600, 0.0);
const SMALL: TextSpec = spec(12.0, 400, 0.0);
const LEVEL: TextSpec = spec(18.0, 500, -0.02);
/// One of several levels, and a word.
const LEVEL_SMALL: TextSpec = spec(14.0, 600, 0.0);
const PART: TextSpec = spec(11.0, 400, 0.0);

/// The popover's title.
const TITLE: &str = "Batteries";
/// With no device to list.
const NONE: &str = "No batteries to show";
const NONE_SUB: &str = "Connected devices appear here.";

const fn spec(size: f32, weight: u16, letter_spacing_em: f32) -> TextSpec {
    TextSpec {
        size,
        weight,
        letter_spacing_em,
        line_height: None,
    }
}

/// What a click asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// The device's page.
    Device(DeviceId),
    /// The Batteries page.
    Batteries,
    /// Open Device Center.
    Open,
    /// Settings…
    Settings,
    /// Quit.
    Quit,
}

/// The size of the popover of `list`, which its window takes.
pub fn size(list: &TrayList) -> egui::Vec2 {
    let rows = list.shown().len();
    let body = if rows == 0 {
        NONE_HEIGHT
    } else {
        let more = if list.more().is_some() {
            MORE_HEIGHT
        } else {
            0.0
        };
        HEAD_HEIGHT + count(rows) * ROW_HEIGHT + more
    };
    let edge = 2.0 * (f32::from(PAD) + GROUP_BORDER_WIDTH);
    vec2(TRAY_WIDTH, body + FOOT_HEIGHT + edge)
}

/// Draws the popover of `list` from the top left corner of `ui`, exactly as big as [`size`].
pub fn popover(ui: &mut Ui, list: &TrayList, svgs: &mut Svgs, pal: &Palette) -> Option<Pick> {
    let mut pick = None;
    let inner = size(list) - vec2(1.0, 1.0) * 2.0 * (f32::from(PAD) + GROUP_BORDER_WIDTH);
    Frame::new()
        .fill(pal.window)
        .stroke(Stroke::new(GROUP_BORDER_WIDTH, pal.line))
        .corner_radius(radius(TRAY_BORDER_RADIUS))
        .inner_margin(Margin::same(PAD))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(inner.x);
                ui.set_height(inner.y);
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                pick = column(ui, list, svgs, pal);
            });
        });
    pick
}

fn column(ui: &mut Ui, list: &TrayList, svgs: &mut Svgs, pal: &Palette) -> Option<Pick> {
    let mut pick = None;
    if list.shown().is_empty() {
        none(ui, svgs, pal);
    } else {
        head(ui, &list.head(), pal);
        for device in list.shown() {
            if row(ui, device, svgs, pal) {
                pick = Some(Pick::Device(device.id));
            }
        }
    }
    if let Some(more) = list.more()
        && more_button(ui, &more, pal)
    {
        pick = Some(Pick::Batteries);
    }
    let foot = foot(ui, pal).and_then(|click| match click {
        PopClick::Open => Some(Pick::Open),
        PopClick::Settings => Some(Pick::Settings),
        PopClick::Quit => Some(Pick::Quit),
        PopClick::Batteries => Some(Pick::Batteries),
        PopClick::Page(id) => Some(Pick::Device(id)),
        // The foot has none of these.
        PopClick::Mode(..) | PopClick::Disconnect(_) | PopClick::Card(..) | PopClick::AddDevice => {
            None
        }
    });
    pick.or(foot)
}

/// A line of text that says itself to assistive tools.
fn label(ui: &Ui, text: &str, rect: Rect) {
    let id = ui.id().with(("dc-tray-label", text));
    let response = ui.interact(rect, id, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
}

/// `.tb-head`.
fn head(ui: &mut Ui, counts: &str, pal: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEAD_HEIGHT), Sense::hover());
    // `padding: 8px 10px 6px`: the text sits a point under the middle.
    let middle = rect.center().y + 1.0;
    let title = galley(ui, TITLE, HEAD, pal.text, f32::INFINITY);
    let at = Align2::LEFT_CENTER.anchor_size(pos2(rect.left() + SIDE, middle), title.size());
    label(ui, TITLE, at);
    ui.painter().galley(at.min, title, pal.text);
    let counts_laid = galley(ui, counts, SMALL, pal.text_2a, f32::INFINITY);
    let right = pos2(rect.right() - SIDE, middle + 1.0);
    let at = Align2::RIGHT_CENTER.anchor_size(right, counts_laid.size());
    label(ui, counts, at);
    ui.painter().galley(at.min, counts_laid, pal.text_2a);
}

/// One device; true when it was clicked.
fn row(ui: &mut Ui, device: &TrayBattery, svgs: &mut Svgs, pal: &Palette) -> bool {
    let (area, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, device.line()));
    focus::register(&response, ROW_RADIUS);
    if response.hovered() {
        ui.painter()
            .rect_filled(area, radius(ROW_RADIUS), pal.surface_2);
    }
    let inner = area.shrink2(vec2(SIDE, 0.0));
    let middle = area.center().y;
    let center = pos2(inner.left() + RING / 2.0, middle);
    ring(ui.painter(), center, &device.ring, pal);
    let ink = if device.is_old() {
        pal.text_2a
    } else {
        pal.text
    };
    let icon = Rect::from_center_size(center, square(ICON));
    paint_icon(ui, svgs, device.icon, ink, icon);

    let several = device.charges.len() > 1;
    let mut right = inner.right();
    for charge in device.charges.iter().rev() {
        let level = Level::new(ui, charge, several, pal);
        level.paint(ui, right, middle, svgs, pal);
        right -= level.width + BETWEEN;
    }
    let left = inner.left() + RING + GAP;
    let room = (right + BETWEEN - GAP - left).max(0.0);
    let name = galley_ellipsized(ui, &device.name, TRAY_NAME, pal.text, room);
    let sub = galley_ellipsized(ui, &device.sub, SMALL, pal.text_2a, room);
    let top = middle - (name.size().y + SUB_TOP + sub.size().y) / 2.0;
    let under = top + name.size().y + SUB_TOP;
    ui.painter().galley(pos2(left, top), name, pal.text);
    ui.painter().galley(pos2(left, under), sub, pal.text_2a);
    let clicked = response.clicked();
    response.on_hover_cursor(CursorIcon::PointingHand);
    clicked
}

/// `.tb-val`: a level, and under it its part when there are several.
struct Level {
    text: Arc<Galley>,
    ink: egui::Color32,
    part: Option<Arc<Galley>>,
    charging: bool,
    width: f32,
}

impl Level {
    fn new(ui: &Ui, charge: &ChargeView, several: bool, pal: &Palette) -> Self {
        let ink = match charge.tone {
            Tone::Plain | Tone::Mid => pal.text,
            Tone::Low => pal.red_text,
            Tone::Old => pal.text_2a,
            Tone::Unknown => pal.text_3a,
        };
        // A word has no number to be read from afar; a dash stands where the number would.
        let word = charge.percent.is_none() && charge.why.is_none();
        let size = if several || word { LEVEL_SMALL } else { LEVEL };
        let text = galley(ui, &charge.text, size, ink, f32::INFINITY);
        let part = charge
            .part
            .filter(|_| several)
            .map(|part| galley(ui, part, PART, pal.text_2a, f32::INFINITY));
        let bolt = |size: f32, gap: f32| if charge.charging { size + gap } else { 0.0 };
        let width = match &part {
            Some(part) => text
                .size()
                .x
                .max(part.size().x + bolt(BOLT_SMALL, BOLT_SMALL_GAP))
                .max(COLUMN),
            None => text.size().x + bolt(BOLT, BOLT_GAP),
        };
        Self {
            text,
            ink,
            part,
            charging: charge.charging,
            width,
        }
    }

    /// Draws it with its right edge at `right`, centred on `middle`.
    fn paint(&self, ui: &Ui, right: f32, middle: f32, svgs: &mut Svgs, pal: &Palette) {
        let mut bolt = |x: f32, y: f32, side: f32| {
            let at = Rect::from_center_size(pos2(x + side / 2.0, y), square(side));
            paint_icon(ui, svgs, Icon::Bolt, pal.green, at);
        };
        let text = self.text.size();
        let Some(part) = &self.part else {
            let at = pos2(right - text.x, middle - text.y / 2.0);
            if self.charging {
                bolt(right - self.width, middle, BOLT);
            }
            ui.painter().galley(at, Arc::clone(&self.text), self.ink);
            return;
        };
        let column = right - self.width / 2.0;
        let top = middle - f32::midpoint(text.y, part.size().y);
        let at = pos2(column - text.x / 2.0, top);
        ui.painter().galley(at, Arc::clone(&self.text), self.ink);
        let lead = if self.charging {
            BOLT_SMALL + BOLT_SMALL_GAP
        } else {
            0.0
        };
        let left = column - f32::midpoint(part.size().x, lead);
        let under = top + text.y;
        if self.charging {
            bolt(left, under + part.size().y / 2.0, BOLT_SMALL);
        }
        ui.painter()
            .galley(pos2(left + lead, under), Arc::clone(part), pal.text_2a);
    }
}

/// `.tb-more`; true when it was clicked.
fn more_button(ui: &mut Ui, text: &str, pal: &Palette) -> bool {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), MORE_HEIGHT), Sense::hover());
    let laid = galley(ui, text, TRAY_FOOT_BUTTON, pal.accent, f32::INFINITY);
    let at = pos2(area.left() + SIDE + RING + GAP, area.center().y + 1.0);
    let at = Align2::LEFT_CENTER.anchor_size(at, laid.size());
    let response = ui.interact(at, ui.id().with("dc-tray-more"), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, text));
    ui.painter().galley(at.min, laid, pal.accent);
    response.clicked()
}

/// `.tb-none`.
fn none(ui: &mut Ui, svgs: &mut Svgs, pal: &Palette) {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), NONE_HEIGHT), Sense::hover());
    let middle = area.center().x;
    let icon = Rect::from_min_size(
        pos2(middle - NONE_ICON / 2.0, area.top() + 18.0),
        square(NONE_ICON),
    );
    paint_icon(ui, svgs, Icon::Battery, pal.text_2a, icon);
    let mut y = icon.bottom() + 6.0;
    for (text, style, ink) in [(NONE, TRAY_NAME, pal.text), (NONE_SUB, SMALL, pal.text_2a)] {
        let laid = galley(ui, text, style, ink, area.width());
        let at = Align2::CENTER_TOP.anchor_size(pos2(middle, y), laid.size());
        label(ui, text, at);
        y = at.bottom() + 2.0;
        ui.painter().galley(at.min, laid, ink);
    }
}
