//! The Home screen: the head, Needs attention and the device cards
//! (design/mock/index.html:277-301, :583-602).
//!
//! The screen reads the devices through [`AppCore`], builds the [`HomeView`] (every word and
//! every decision of what is current lives in `view::home`) and draws it. A click on a card or on
//! an alert that names a device returns `Intent::Go(Route::Device(id))`.

use dc_api::DeviceSnapshot;
use dc_core::DeviceId;
use egui::epaint::RectShape;
use egui::{
    Align, Color32, CursorIcon, Layout, Rect, Response, Sense, Stroke, StrokeKind, Ui, UiBuilder,
    WidgetInfo, WidgetType, pos2, vec2,
};

use super::Intent;
use crate::core::AppCore;
use crate::paint::gradient::Radial;
use crate::paint::skeleton::paint_block;
use crate::paint::svg::{Art, ArtStyle, Icon, Svgs, shadow_margin};
use crate::route::Route;
use crate::theme::color::{Mix, mix};
use crate::theme::size::{CARD_ART_SIZE, CARD_BORDER_RADIUS, GROUP_BORDER_WIDTH};
use crate::theme::text::{CARD_MODE, CARD_NAME, HOME_SUB, HOME_TITLE};
use crate::theme::tokens::Palette;
use crate::view::device::art_for;
use crate::view::home::{Alert, AlertKind, Card, Group, HomeView, home};
use crate::view::skeleton::MODE_NOT_READ_YET;
use crate::view::time::Now;
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::battery::{mini_batteries, mini_batteries_loading};
use crate::widgets::fresh::fresh;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row};
use crate::widgets::{count, galley, radius};

/// `.home-head padding`, top (design/mock/index.html:278).
pub(super) const HEAD_PAD_TOP: f32 = 26.0;
/// `.home-head padding`, left and right (design/mock/index.html:278).
const HEAD_PAD_X: f32 = 4.0;
/// `.home-head p margin`, top (design/mock/index.html:280).
pub(super) const HEAD_SUB_MARGIN_TOP: f32 = 4.0;
/// `.cards gap` (design/mock/index.html:281).
const CARDS_GAP: f32 = 12.0;
/// `.card padding` (design/mock/index.html:283).
const CARD_PAD: f32 = 18.0;
/// `.card gap` (design/mock/index.html:283).
const CARD_GAP: f32 = 16.0;
/// `.card-mode margin-top` (design/mock/index.html:296).
const CARD_MODE_MARGIN_TOP: f32 = 2.0;
/// `.card .fresh margin-top` (design/mock/index.html:297).
const CARD_FRESH_MARGIN_TOP: f32 = 8.0;
/// `.card.off .card-art` opacity (design/mock/index.html:293).
const OFF_ART_OPACITY: f32 = 0.5;

/// `.card` border: `color-mix(in srgb, var(--tone) 30%, var(--line))` (:284).
const BORDER_TONE_PERCENT: u8 = 30;
/// `.card:hover` border: `color-mix(in srgb, var(--tone) 60%, transparent)` (:288).
const BORDER_HOVER_PERCENT: u8 = 60;
/// `.card` background base: `color-mix(in srgb, var(--tone) 8%, var(--card))` (:285).
const BASE_TONE_PERCENT: u8 = 8;
/// The gradient's first stop: `color-mix(in srgb, var(--tone) 38%, transparent)` (:285).
const GLOW_TONE_PERCENT: u8 = 38;
/// The gradient's end, as a fraction of its radius: `transparent 65%` (:285).
const GLOW_END: f32 = 0.65;
/// `.card-art --card` in dark: `color-mix(in srgb, var(--tone) 55%, #0c0e16)` (:290).
const ART_CARD_PERCENT: u8 = 55;
/// The colour that mix goes into (:290).
const ART_CARD_BASE: Color32 = Color32::from_rgb(0x0c, 0x0e, 0x16);
/// `[data-theme="light"] .card-art` stroke: `color-mix(in srgb, var(--tone) 30%, #10121a)` (:291).
const ART_LIGHT_PERCENT: u8 = 30;
/// The colour that mix goes into (:291).
const ART_LIGHT_BASE: Color32 = Color32::from_rgb(0x10, 0x12, 0x1a);

/// Draws the screen into the page's column (see [`super`]).
pub fn show(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let (at, tz) = core.now();
    let view =
        home(core.devices(), &Now { at, tz }).with_boot_error(core.boot_error().map(str::to_owned));
    // No manager means nothing was listed: while it starts and after it failed, "0 connected" would
    // be a guess (docs/m2-mock-gaps.md G8).
    let counted = !core.booting() && core.boot_error().is_none();
    draw(ui, &view, core.devices(), counted, svgs, pal)
}

/// Draws `view`; `devices` gives each card its drawing, and `counted` says whether the count line
/// is drawn (it is not while no manager has listed anything).
fn draw(
    ui: &mut Ui,
    view: &HomeView,
    devices: &[DeviceSnapshot],
    counted: bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    if let Some(error) = &view.boot_error {
        // G8: the `ApiError` text is the banner's; the mock draws no error banner.
        banner(ui, BannerKind::Err, error, "", svgs, pal);
    }
    head(ui, &view.head, counted, pal);
    let mut intent = None;
    for group_kind in view.visible_groups() {
        group_title(ui, group_kind.title(), pal);
        let go = match group_kind {
            Group::NeedsAttention => alerts(ui, &view.alerts, svgs, pal),
            Group::Connected => cards(ui, &view.connected, devices, svgs, pal),
            Group::NotConnected => cards(ui, &view.not_connected, devices, svgs, pal),
        };
        intent = intent.or(go);
    }
    intent
}

/// A line of text of the head at its side padding, named for assistive tools. The title is the
/// mock's `<h1>` (design/mock/index.html:598, commit 2428585), so it is a level 1 heading.
pub(super) fn head_line(
    ui: &mut Ui,
    text: &str,
    spec: crate::theme::text::TextSpec,
    ink: Color32,
    title: bool,
) {
    let width = ui.available_width();
    let galley = galley(ui, text, spec, ink, width - 2.0 * HEAD_PAD_X);
    let (area, response) = ui.allocate_exact_size(vec2(width, galley.size().y), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
    if title {
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_role(egui::accesskit::Role::Heading);
            node.set_level(1);
            node.set_label(text);
        });
    }
    ui.painter()
        .galley(area.min + vec2(HEAD_PAD_X, 0.0), galley, ink);
}

/// `.home-head`: the title and the count line.
fn head(ui: &mut Ui, counts: &str, counted: bool, pal: &Palette) {
    ui.add_space(HEAD_PAD_TOP);
    head_line(ui, "Your devices", HOME_TITLE, pal.text, true);
    if counted {
        ui.add_space(HEAD_SUB_MARGIN_TOP);
        head_line(ui, counts, HOME_SUB, pal.text_2a, false);
    }
}

/// The icon and its colour of an alert row (design/mock/index.html:593-596).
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

/// The Needs attention group's rows. An alert with a target is a link row.
fn alerts(ui: &mut Ui, alerts: &[Alert], svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let mut intent = None;
    group(ui, pal, |ui| {
        for (index, alert) in alerts.iter().enumerate() {
            let spec = RowSpec {
                icon: Some(alert_icon(alert.kind, pal)),
                title: &alert.title,
                // G18: a setting with no wording has no sub line.
                sub: alert.sub.text(),
                value: None,
                chevron: alert.target.is_some(),
                danger: false,
            };
            let response = ui.push_id(index, |ui| row(ui, svgs, &spec, pal)).inner;
            if response.clicked()
                && let Some(target) = alert.target
            {
                intent = Some(Intent::Go(target));
            }
        }
    });
    intent
}

/// Where a card remembers the height its text column wanted last frame.
fn height_key(ui: &Ui, id: DeviceId) -> egui::Id {
    ui.id().with(("dc-card-main-height", id))
}

/// The cards of one group: two columns of equal width, a row as tall as its tallest card
/// (design/mock/index.html:281, a grid whose items stretch).
fn cards(
    ui: &mut Ui,
    cards: &[Card],
    devices: &[DeviceSnapshot],
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let width = ui.available_width();
    let column = ((width - CARDS_GAP) / 2.0).max(0.0);
    let mut intent = None;
    for (index, pair) in cards.chunks(2).enumerate() {
        if index > 0 {
            ui.add_space(CARDS_GAP);
        }
        let mains: Vec<f32> = pair
            .iter()
            .map(|c| {
                let key = height_key(ui, c.id);
                ui.data(|d| d.get_temp(key)).unwrap_or(0.0)
            })
            .collect();
        let tallest = mains.iter().copied().fold(CARD_ART_SIZE, f32::max);
        let height = tallest + 2.0 * (CARD_PAD + GROUP_BORDER_WIDTH);
        let (strip, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        for (slot, (card, main)) in pair.iter().zip(mains).enumerate() {
            let left = strip.left() + (column + CARDS_GAP) * count(slot);
            let rect = Rect::from_min_size(pos2(left, strip.top()), vec2(column, height));
            let art = devices
                .iter()
                .find(|d| d.id == card.id)
                .map_or_else(|| art_for(None), |d| art_for(d.class));
            let (response, wanted) = draw_card(ui, rect, card, art, main, svgs, pal);
            if (wanted - main).abs() > 0.5 {
                let key = height_key(ui, card.id);
                ui.data_mut(|d| d.insert_temp(key, wanted));
                ui.ctx().request_discard("a card changed height");
            }
            if response.clicked() {
                intent = intent.or(Some(Intent::Go(Route::Device(card.id))));
            }
        }
    }
    intent
}

/// One card in `rect`. `main` is the height its text column took last frame (0 on the first),
/// used to centre it; returns the card's response and the height the text column takes now.
fn draw_card(
    ui: &mut Ui,
    rect: Rect,
    card: &Card,
    art: Art,
    main: f32,
    svgs: &mut Svgs,
    pal: &Palette,
) -> (Response, f32) {
    let id = ui.id().with(("dc-card", card.id));
    let response = ui.interact(rect, id, Sense::click());
    crate::widgets::focus::register(&response, CARD_BORDER_RADIUS);
    let name = if card.mode_line.is_empty() {
        format!("{} card", card.name)
    } else {
        // Not "<name>, ": the sidebar's row for the device is named that way.
        format!("{} card, {}", card.name, card.mode_line)
    };
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name.clone()));
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    paint_card(ui, rect, card, response.hovered(), pal);

    let inner = rect.shrink(CARD_PAD + GROUP_BORDER_WIDTH);
    let art_rect = Rect::from_min_size(
        pos2(inner.left(), inner.center().y - CARD_ART_SIZE / 2.0),
        vec2(CARD_ART_SIZE, CARD_ART_SIZE),
    );
    paint_art(ui, art_rect, art, card, svgs, pal);

    let left = art_rect.right() + CARD_GAP;
    let top = inner.center().y - main.max(0.0) / 2.0;
    let mut text = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_max(
                pos2(left, top),
                pos2(inner.right().max(left), top + 1000.0),
            ))
            .layout(Layout::top_down(Align::Min)),
    );
    text.spacing_mut().item_spacing = vec2(0.0, 0.0);
    card_text(&mut text, card, pal);
    (response, text.min_rect().height())
}

/// The card's text column: name, mode, batteries and freshness.
fn card_text(ui: &mut Ui, card: &Card, pal: &Palette) {
    let width = ui.available_width();
    let name = galley(ui, &card.name, CARD_NAME, pal.text, width);
    let (area, _) = ui.allocate_exact_size(name.size(), Sense::hover());
    ui.painter().galley(area.min, name, pal.text);
    if card.loading {
        // design/mock/index.html:717: the mode line is a block (`sk(120, 11, 5)`).
        ui.add_space(CARD_MODE_MARGIN_TOP);
        let (area, response) = ui.allocate_exact_size(vec2(120.0, 17.0), Sense::hover());
        response.widget_info(|| {
            WidgetInfo::labeled(WidgetType::Label, true, MODE_NOT_READ_YET.to_owned())
        });
        let block = Rect::from_center_size(area.center(), vec2(120.0, 11.0));
        paint_block(ui.painter(), block, 5.0, pal);
    } else if !card.mode_line.is_empty() {
        // G19: a card with no mode to show draws no line.
        ui.add_space(CARD_MODE_MARGIN_TOP);
        let mode = galley(ui, &card.mode_line, CARD_MODE, pal.text_2a, width);
        let (area, _) = ui.allocate_exact_size(mode.size(), Sense::hover());
        ui.painter().galley(area.min, mode, pal.text_2a);
    }
    if card.loading {
        mini_batteries_loading(ui, &card.batteries, pal);
    } else if !card.batteries.is_empty() {
        mini_batteries(ui, &card.batteries, card.off, pal);
    }
    ui.add_space(CARD_FRESH_MARGIN_TOP);
    fresh(ui, &card.fresh, false, pal);
}

/// The card's fill, glow and border (`.card`, `.card.off`, design/mock/index.html:283-289).
fn paint_card(ui: &Ui, rect: Rect, card: &Card, hovered: bool, pal: &Palette) {
    let painter = ui.painter();
    let corner = radius(CARD_BORDER_RADIUS);
    if card.off {
        painter.add(RectShape::new(
            rect,
            corner,
            pal.surface,
            Stroke::new(GROUP_BORDER_WIDTH, pal.line),
            StrokeKind::Inside,
        ));
        return;
    }
    let tone = card.tone;
    painter.add(RectShape::filled(
        rect,
        corner,
        mix(tone, BASE_TONE_PERCENT, Mix::Color(pal.card)),
    ));
    Radial {
        w_pct: 100.0,
        h_pct: 140.0,
        at_x_pct: 0.0,
        at_y_pct: 0.0,
        stops: vec![
            (0.0, mix(tone, GLOW_TONE_PERCENT, Mix::Transparent)),
            (GLOW_END, Color32::TRANSPARENT),
        ],
    }
    .paint(painter, rect, CARD_BORDER_RADIUS);
    let border = if hovered {
        mix(tone, BORDER_HOVER_PERCENT, Mix::Transparent)
    } else {
        mix(tone, BORDER_TONE_PERCENT, Mix::Color(pal.line))
    };
    painter.add(RectShape::stroke(
        rect,
        corner,
        Stroke::new(GROUP_BORDER_WIDTH, border),
        StrokeKind::Inside,
    ));
}

/// The card's drawing: white (dark) or tone-dark (light) lines on the tone's card colour, with a
/// drop shadow; an off card has neither shadow nor full opacity (`.card-art`, `.card.off
/// .card-art`, design/mock/index.html:290-293).
fn paint_art(ui: &Ui, rect: Rect, art: Art, card: &Card, svgs: &mut Svgs, pal: &Palette) {
    let (stroke, fill) = if pal.is_dark() {
        (
            Color32::WHITE,
            mix(card.tone, ART_CARD_PERCENT, Mix::Color(ART_CARD_BASE)),
        )
    } else {
        (
            mix(card.tone, ART_LIGHT_PERCENT, Mix::Color(ART_LIGHT_BASE)),
            Color32::WHITE,
        )
    };
    let (style, opacity) = if card.off {
        (
            ArtStyle::Card {
                drop_shadow: (0.0, 0.0, 0.0),
            },
            OFF_ART_OPACITY,
        )
    } else {
        (ArtStyle::card(), 1.0)
    };
    let texture = svgs.art(ui.ctx(), art, style, stroke, fill, rect.width());
    ui.painter().image(
        texture.id(),
        rect.expand(shadow_margin(style)),
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE.gamma_multiply(opacity),
    );
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use dc_api::ListeningMode;
    use dc_core::{Reading, WriteState};
    use egui::accesskit::Role;
    use egui::{Rect, UiBuilder, vec2};
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    use super::*;
    use crate::theme::tokens::{Material, ThemeMode, palette};
    use crate::view::fixtures::{commute_buds, gym_buds, live_at, now, setting, studio_cans};

    /// The page column (design/mock/index.html:156, commit 2428585).
    const COLUMN: f32 = 700.0;

    /// Draws Home for `devices` in a 700 point column and keeps the intent the screen returns.
    fn harness(devices: Vec<DeviceSnapshot>) -> (Harness<'static>, Rc<Cell<Option<Intent>>>) {
        let view = home(&devices, &now());
        let pal = palette(ThemeMode::Dark, Material::Solid);
        let intent = Rc::new(Cell::new(None));
        let out = Rc::clone(&intent);
        let mut svgs = Svgs::default();
        let mut h = Harness::builder()
            .with_size(vec2(900.0, 1000.0))
            .with_pixels_per_point(1.0)
            .build_ui(move |ui| {
                let origin = ui.max_rect().min;
                ui.scope_builder(
                    UiBuilder::new().max_rect(Rect::from_min_size(origin, vec2(COLUMN, 3000.0))),
                    |ui| {
                        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                        if let Some(i) = draw(ui, &view, &devices, true, &mut svgs, &pal) {
                            out.set(Some(i));
                        }
                    },
                );
            });
        crate::theme::fonts::install(&h.ctx);
        h.run();
        (h, intent)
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
        let view = home(std::slice::from_ref(&cans), &now());
        assert_eq!(
            view.alerts[0].sub.text(),
            Some("Still on Noise Cancelling"),
            "the sub line the screen draws"
        );
        let (mut h, intent) = harness(vec![cans]);
        let row = h.get_by_label("Studio Cans did not confirm a change");
        assert_eq!(row.accesskit_node().role(), Role::Button, "a link row");
        row.click();
        h.run();
        assert_eq!(intent.take(), Some(Intent::Go(Route::Device(id))));
    }

    #[test]
    fn the_case_row_is_not_a_link() {
        // derived-doc: design/mock/index.html:596, commit 2428585 (`link: false`).
        let (mut h, intent) = harness(vec![commute_buds()]);
        let row = h.get_by_label("Commute Buds case: battery not reported");
        assert_ne!(row.accesskit_node().role(), Role::Button);
        row.click();
        h.run();
        assert_eq!(intent.take(), None);
    }

    #[test]
    fn two_devices_fill_two_columns_of_one_row() {
        // derived-doc: design/mock/index.html:281-283, commit 2428585 (two equal columns, 12 px
        // gap; a grid row is as tall as its tallest card). Gym Buds is the Not connected group.
        let cans = studio_cans(72);
        let (h, _) = harness(vec![cans, commute_buds(), gym_buds()]);
        let first = h.get_by_label("Studio Cans card, Noise Cancelling").rect();
        let second = h.get_by_label("Commute Buds card, Ambient Sound").rect();
        let column = (COLUMN - 12.0) / 2.0;
        assert_eq!(first.width(), column);
        assert_eq!(second.width(), column);
        assert_eq!(second.left(), first.right() + 12.0);
        assert_eq!(first.top(), second.top());
        assert_eq!(first.height(), second.height());
        let off = h.get_by_label_contains("Gym Buds card").rect();
        assert_eq!(off.left(), first.left(), "the off card starts its own grid");
        assert!(off.top() > first.bottom());
    }
}
