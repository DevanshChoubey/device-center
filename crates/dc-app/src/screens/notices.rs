//! The bell button beside Search and its popover with what needs attention (design/mock/index.html
//! `bellHtml`, `noticesHtml`; NOTES.md "Notifications button").
//!
//! The rows and the rules of clearing are [`crate::view::notices`]'s. While the popover is open nothing
//! under it takes a click or the keyboard, as under a menu: a click beside it only closes it.

use egui::{
    Color32, Context, CursorIcon, Frame, Id, Key as KeyCode, Margin, Modifiers, Order, Rect,
    Response, ScrollArea, Sense, Stroke, Ui, WidgetInfo, WidgetType, pos2, vec2,
};

use super::shell::shadow_color;
use crate::core::AppCore;
use crate::paint::shadow::css_shadow;
use crate::paint::svg::{Icon, Svgs};
use crate::route::Route;
use crate::theme::color::{Mix, mix};
use crate::theme::effect::{
    FLOAT_SHADOW_DARK, FLOAT_SHADOW_LIGHT, FOOT_ACTIVE_BG_PERCENT, FOOT_ACTIVE_BORDER_PERCENT,
};
use crate::theme::notices::{
    BADGE_OUT, BADGE_PAD_X, BADGE_SIDE, BELL_ICON, BELL_SIZE, CLEAR_GLYPH, CLEAR_SIZE, EMPTY_PAD_Y,
    HEAD_PAD_X, HEAD_PAD_Y, POPOVER_GAP, POPOVER_PAD, POPOVER_WIDTH, ROW_GAP, ROW_PAD, ROW_RADIUS,
    WINDOW_MARGIN,
};
use crate::theme::size::{
    GROUP_BORDER_WIDTH, ROW_ICON_SIZE, ROW_SUB_MARGIN_TOP, TRAY_BORDER_RADIUS,
};
use crate::theme::text::{CARD_NAME, NAV_BADGE_RAIL, ROW_SUB, ROW_TITLE, TRAY_FOOT_BUTTON};
use crate::theme::tokens::Palette;
use crate::view::notices::{Alert, AlertKind, Key};
use crate::widgets::row::icon_chip;
use crate::widgets::{focus, galley, paint_icon, radius, square};

/// The bell's name and hover text.
const NAME: &str = "Notifications";
/// The popover's title.
const TITLE: &str = "Needs attention";
/// The button that clears every notice.
const CLEAR_ALL: &str = "Clear all";
/// What the popover says with no notice.
const EMPTY: &str = "Nothing needs attention";

/// Where the bell was drawn, and whether it was clicked.
#[derive(Clone, Copy)]
pub(super) struct Bell {
    rect: Rect,
    clicked: bool,
}

/// What was done in the popover.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Go(Route),
    Clear(Key),
    ClearAll,
    /// It was closed, with Escape or a click beside it.
    Close,
}

/// The bell's name for assistive tools, with its count.
fn name(count: usize) -> String {
    match count {
        0 => NAME.to_owned(),
        1 => format!("{NAME}: 1 needs attention"),
        n => format!("{NAME}: {n} need attention"),
    }
}

/// Set for the one frame in which the bell takes the keyboard focus back.
fn focus_bell_key() -> Id {
    Id::new("dc-bell-focus")
}

/// Set for the first frame of a popover opened with the keyboard: its first control takes the focus.
fn focus_first_key() -> Id {
    Id::new("dc-notices-focus-first")
}

fn take(ctx: &Context, key: Id) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(key))
        .unwrap_or(false)
}

/// Draws the round bell button in `rect` with the number of notices.
pub(super) fn bell(
    ui: &mut Ui,
    rect: Rect,
    (count, open): (usize, bool),
    svgs: &mut Svgs,
    pal: &Palette,
) -> Bell {
    let response = ui
        .interact(rect, Id::new("dc-bell"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(NAME);
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, open, name(count)));
    focus::register(&response, BELL_SIZE / 2.0);
    if take(ui.ctx(), focus_bell_key()) {
        response.request_focus();
    }
    let ink = if count > 0 || open {
        pal.text
    } else {
        pal.text_2a
    };
    let (center, outer) = (rect.center(), BELL_SIZE / 2.0);
    if open {
        let of = |percent| mix(pal.accent, percent, Mix::Transparent);
        ui.painter()
            .circle_filled(center, outer, of(FOOT_ACTIVE_BG_PERCENT));
        ui.painter().circle_stroke(
            center,
            outer - GROUP_BORDER_WIDTH / 2.0,
            Stroke::new(GROUP_BORDER_WIDTH, of(FOOT_ACTIVE_BORDER_PERCENT)),
        );
    } else {
        let fill = if response.hovered() {
            pal.fill_2
        } else {
            pal.fill
        };
        ui.painter().circle_filled(center, outer, fill);
    }
    let icon = Rect::from_center_size(center, square(BELL_ICON));
    paint_icon(ui, svgs, Icon::Bell, ink, icon);
    if count > 0 {
        badge(ui, rect, count, pal);
    }
    let clicked = response.clicked();
    if clicked && response.has_focus() && focus::keyboard_focus(ui.ctx()) {
        ui.data_mut(|d| d.insert_temp(focus_first_key(), true));
    }
    Bell { rect, clicked }
}

/// The count on the bell's top right corner. The bell's own name says it.
fn badge(ui: &Ui, bell: Rect, count: usize, pal: &Palette) {
    let label = galley(
        ui,
        &count.to_string(),
        NAV_BADGE_RAIL,
        pal.on_orange,
        f32::INFINITY,
    );
    let width = (label.size().x + 2.0 * BADGE_PAD_X).max(BADGE_SIDE);
    let rect = Rect::from_min_size(
        pos2(bell.right() + BADGE_OUT - width, bell.top() - BADGE_OUT),
        vec2(width, BADGE_SIDE),
    );
    ui.painter()
        .rect_filled(rect, radius(BADGE_SIDE), pal.orange);
    ui.painter()
        .galley(rect.center() - label.size() / 2.0, label, pal.on_orange);
}

/// Shows the popover while it is open, and applies what was done with it and with the bell. Returns the
/// page a row asks for.
pub(super) fn show(
    ctx: &Context,
    core: &mut AppCore,
    bell: Bell,
    rows: &[Alert],
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Route> {
    if !core.notices_open() {
        if bell.clicked {
            core.show_notices(true);
            ctx.request_repaint();
        }
        return None;
    }
    let step = popover(ctx, bell.rect, rows, svgs, pal)?;
    ctx.request_repaint();
    match step {
        Step::Go(route) => {
            core.show_notices(false);
            return Some(route);
        }
        Step::Clear(key) => core.clear_notice(&key),
        Step::ClearAll => core.clear_notices(),
        Step::Close => {
            core.show_notices(false);
            ctx.data_mut(|d| d.insert_temp(focus_bell_key(), true));
        }
    }
    None
}

/// The popover under the bell, and a clear sheet beneath it that takes every other click.
fn popover(
    ctx: &Context,
    bell: Rect,
    rows: &[Alert],
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Step> {
    let window = ctx.content_rect();
    let sheet = egui::Area::new(Id::new("dc-notices-sheet"))
        .order(Order::Foreground)
        .fixed_pos(window.min)
        .show(ctx, |ui| {
            let (_, response) = ui.allocate_exact_size(window.size(), Sense::CLICK | Sense::DRAG);
            response.clicked()
        });
    let room = window.shrink(WINDOW_MARGIN);
    let left = bell
        .left()
        .min(room.right() - POPOVER_WIDTH)
        .max(room.left());
    let top = bell.bottom() + POPOVER_GAP;
    let float = if pal.is_dark() {
        FLOAT_SHADOW_DARK
    } else {
        FLOAT_SHADOW_LIGHT
    };
    let mut step = None;
    let card = egui::Area::new(Id::new("dc-notices"))
        .order(Order::Tooltip)
        .fixed_pos(pos2(left, top))
        .show(ctx, |ui| {
            Frame::new()
                .fill(pal.window)
                .stroke(Stroke::new(GROUP_BORDER_WIDTH, pal.line))
                .corner_radius(radius(TRAY_BORDER_RADIUS))
                .inner_margin(Margin::same(POPOVER_PAD))
                .shadow(css_shadow(
                    float.x,
                    float.y,
                    float.blur,
                    shadow_color(float),
                ))
                .show(ui, |ui| {
                    let around = 2.0 * (f32::from(POPOVER_PAD) + GROUP_BORDER_WIDTH);
                    ui.set_width(POPOVER_WIDTH.min(room.width()) - around);
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    step = contents(ui, rows, room.bottom() - top - around, svgs, pal);
                });
        });
    ctx.memory_mut(|m| m.set_modal_layer(card.response.layer_id));
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, KeyCode::Escape)) || sheet.inner {
        return Some(Step::Close);
    }
    step
}

/// The title with "Clear all", then the rows, which scroll when the window is too short for them.
fn contents(
    ui: &mut Ui,
    rows: &[Alert],
    height: f32,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Step> {
    let wants_focus = take(ui.ctx(), focus_first_key());
    if rows.is_empty() {
        empty(ui, pal);
        return None;
    }
    let mut step = None;
    let (head, clear_all) = head(ui, pal);
    if wants_focus {
        clear_all.request_focus();
    }
    if clear_all.clicked() {
        step = Some(Step::ClearAll);
    }
    ScrollArea::vertical()
        .id_salt("dc-notices-rows")
        .max_height((height - head).max(ROW_ICON_SIZE))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for alert in rows {
                step = notice(ui, alert, svgs, pal).or(step.take());
            }
        });
    if let Some(Step::Clear(cleared)) = &step
        && focus::keyboard_focus(ui.ctx())
    {
        focus_beside(ui, rows, cleared);
    }
    step
}

/// The x that was pressed goes with its row: the keyboard goes on at the next one, or at the one before
/// the last. Only after every row was drawn, or the same key press would clear the next one too.
fn focus_beside(ui: &Ui, rows: &[Alert], cleared: &Key) {
    let Some(at) = rows.iter().position(|a| a.notice.key == *cleared) else {
        return;
    };
    let after = rows.get(at.saturating_add(1));
    if let Some(beside) = after.or_else(|| rows.get(at.checked_sub(1)?)) {
        ui.memory_mut(|m| m.request_focus(clear_id(&beside.notice.key)));
    }
}

/// "Nothing needs attention", alone.
fn empty(ui: &mut Ui, pal: &Palette) {
    let width = ui.available_width();
    let line = galley(ui, EMPTY, ROW_TITLE, pal.text_2a, width);
    let (rect, response) = ui.allocate_exact_size(
        vec2(width, line.size().y + 2.0 * EMPTY_PAD_Y),
        Sense::hover(),
    );
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, EMPTY));
    ui.painter()
        .galley(rect.center() - line.size() / 2.0, line, pal.text_2a);
}

/// The title and "Clear all"; the height they take and the button.
fn head(ui: &mut Ui, pal: &Palette) -> (f32, Response) {
    let width = ui.available_width();
    let title = galley(ui, TITLE, CARD_NAME, pal.text, width);
    let height = title.size().y + 2.0 * HEAD_PAD_Y;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, TITLE));
    let at = pos2(
        rect.left() + HEAD_PAD_X,
        rect.center().y - title.size().y / 2.0,
    );
    ui.painter().galley(at, title, pal.text);
    let label = galley(ui, CLEAR_ALL, TRAY_FOOT_BUTTON, pal.accent, f32::INFINITY);
    let button = Rect::from_min_size(
        pos2(
            rect.right() - HEAD_PAD_X - label.size().x,
            rect.center().y - label.size().y / 2.0,
        ),
        label.size(),
    );
    let response = ui
        .interact(button, ui.id().with("dc-clear-all"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, CLEAR_ALL));
    focus::register(&response, ROW_SUB_MARGIN_TOP);
    ui.painter().galley(button.min, label, pal.accent);
    (height, response)
}

fn clear_id(key: &Key) -> Id {
    Id::new(("dc-notice-clear", key))
}

/// The icon and its colour of a notice (design/mock/index.html:593-596).
fn alert_icon(kind: AlertKind, pal: &Palette) -> (Icon, Color32) {
    match kind {
        AlertKind::BatteryLow => (Icon::Battery, pal.red),
        AlertKind::LinkLost => (Icon::Link, pal.orange),
        // The mock draws a busy channel (`galaxyAlerts`) and a change not confirmed (the
        // failed `S.pending` row) with the same `I.warn` in `var(--red)`.
        AlertKind::ChannelBusy | AlertKind::NotConfirmed => (Icon::Warn, pal.red),
        AlertKind::PartNotReported => (Icon::Battery, pal.orange),
    }
}

/// One notice: its icon, title and second line, and the x that clears it. One with a target is a button
/// that goes there.
fn notice(ui: &mut Ui, alert: &Alert, svgs: &mut Svgs, pal: &Palette) -> Option<Step> {
    let width = ui.available_width();
    let text_left = ROW_PAD + ROW_ICON_SIZE + ROW_GAP;
    let text_width = width - text_left - ROW_GAP - CLEAR_SIZE - ROW_PAD;
    let title = galley(ui, &alert.title, ROW_TITLE, pal.text, text_width);
    // G18: a setting with no wording has no second line.
    let sub = alert
        .sub
        .text()
        .map(|s| galley(ui, s, ROW_SUB, pal.text_2a, text_width));
    let text_height = title.size().y
        + sub
            .as_ref()
            .map_or(0.0, |g| ROW_SUB_MARGIN_TOP + g.size().y);
    let height = text_height.max(ROW_ICON_SIZE) + 2.0 * ROW_PAD;
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let (sense, kind) = if alert.target.is_some() {
        (Sense::click(), WidgetType::Button)
    } else {
        (Sense::hover(), WidgetType::Label)
    };
    let key = &alert.notice.key;
    let mut row = ui.interact(rect, Id::new(("dc-notice", key)), sense);
    row.widget_info(|| WidgetInfo::labeled(kind, true, &alert.title));
    if let Some(sub) = alert.sub.text() {
        // The second line is read aloud with the title.
        ui.ctx()
            .accesskit_node_builder(row.id, |node| node.set_description(sub));
    }
    if alert.target.is_some() {
        focus::register(&row, ROW_RADIUS);
        row = row.on_hover_cursor(CursorIcon::PointingHand);
        if row.hovered() {
            ui.painter()
                .rect_filled(rect, radius(ROW_RADIUS), pal.surface_2);
        }
    }
    let (icon, color) = alert_icon(alert.kind, pal);
    let middle = rect.center().y;
    icon_chip(ui, svgs, icon, color, pos2(rect.left() + ROW_PAD, middle));
    let at = pos2(rect.left() + text_left, middle - text_height / 2.0);
    let sub_at = at + vec2(0.0, title.size().y + ROW_SUB_MARGIN_TOP);
    ui.painter().galley(at, title, pal.text);
    if let Some(sub) = sub {
        ui.painter().galley(sub_at, sub, pal.text_2a);
    }
    let button = Rect::from_center_size(
        pos2(rect.right() - ROW_PAD - CLEAR_SIZE / 2.0, middle),
        square(CLEAR_SIZE),
    );
    if clear_button(ui, button, alert, svgs, pal) {
        return Some(Step::Clear(key.clone()));
    }
    alert.target.filter(|_| row.clicked()).map(Step::Go)
}

/// The small x of a notice; true when it was clicked.
fn clear_button(ui: &Ui, rect: Rect, alert: &Alert, svgs: &mut Svgs, pal: &Palette) -> bool {
    let response = ui
        .interact(rect, clear_id(&alert.notice.key), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let name = || format!("Clear: {}", alert.title);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name()));
    focus::register(&response, CLEAR_SIZE / 2.0);
    let ink = if response.hovered() {
        ui.painter()
            .circle_filled(rect.center(), CLEAR_SIZE / 2.0, pal.fill_2);
        pal.text
    } else {
        pal.text_2a
    };
    let glyph = Rect::from_center_size(rect.center(), square(CLEAR_GLYPH));
    paint_icon(ui, svgs, Icon::Cross, ink, glyph);
    response.clicked()
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use dc_api::{DeviceSnapshot, ListeningMode};
    use dc_core::{Reading, WriteState};
    use egui::accesskit::Role;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    use super::*;
    use crate::theme::tokens::{Material, ThemeMode, palette};
    use crate::view::fixtures::{commute_buds, live_at, now, setting, studio_cans};
    use crate::view::notices::attention;

    /// Draws the open popover for `devices` and keeps what was done in it.
    fn harness(devices: &[DeviceSnapshot]) -> (Harness<'static>, Rc<Cell<Option<Step>>>) {
        let rows = attention(devices, &now()).rows();
        let pal = palette(ThemeMode::Dark, Material::Solid);
        let did = Rc::new(Cell::new(None));
        let out = Rc::clone(&did);
        let mut svgs = Svgs::default();
        let bell = Rect::from_min_size(pos2(226.0, 59.0), square(BELL_SIZE));
        let mut h = Harness::builder()
            .with_size(vec2(900.0, 700.0))
            .with_pixels_per_point(1.0)
            .build_ui(move |ui| {
                if let Some(step) = popover(ui.ctx(), bell, &rows, &mut svgs, &pal) {
                    out.set(Some(step));
                }
            });
        crate::theme::fonts::install(&h.ctx);
        h.run();
        (h, did)
    }

    fn unconfirmed_cans() -> DeviceSnapshot {
        let mut s = studio_cans(72);
        s.listening = Reading::Value {
            value: WriteState::NotConfirmed {
                requested: setting(ListeningMode::Off),
                last_confirmed: setting(ListeningMode::NoiseCancelling),
            },
            freshness: live_at("2026-11-25T14:32:00Z"),
        };
        s
    }

    #[test]
    fn an_unconfirmed_change_is_a_link_row_that_opens_the_device() {
        // derived-doc: design/mock/index.html:595, commit 2428585 (`did not confirm a change`,
        // `Still on <mode>`, a link row to the device).
        let cans = unconfirmed_cans();
        let id = cans.id;
        let rows = attention(std::slice::from_ref(&cans), &now()).rows();
        assert_eq!(
            rows[0].sub.text(),
            Some("Still on Noise Cancelling"),
            "the sub line the screen draws"
        );
        let (mut h, did) = harness(&[cans]);
        let row = h.get_by_label("Studio Cans did not confirm a change");
        assert_eq!(row.accesskit_node().role(), Role::Button, "a link row");
        row.click();
        h.run();
        assert_eq!(did.take(), Some(Step::Go(Route::Device(id))));
    }

    #[test]
    fn the_case_row_is_not_a_link() {
        // derived-doc: design/mock/index.html:596, commit 2428585 (`link: false`).
        let (mut h, did) = harness(&[commute_buds()]);
        let row = h.get_by_label("Commute Buds case: battery not reported");
        assert_ne!(row.accesskit_node().role(), Role::Button);
        row.click();
        h.run();
        assert_eq!(did.take(), None);
    }

    #[test]
    fn the_bell_says_how_many_there_are() {
        assert_eq!(name(0), "Notifications");
        assert_eq!(name(1), "Notifications: 1 needs attention");
        assert_eq!(name(3), "Notifications: 3 need attention");
    }
}
