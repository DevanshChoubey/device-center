//! The Home screen: the head and the device cards
//! (design/mock/index.html:277-301, :583-602).
//!
//! The screen reads the devices through [`AppCore`], builds the [`HomeView`] (every word and
//! every decision of what is current lives in `view::home`) and draws it. A click on a card
//! returns `Intent::Go(Route::Device(id))`.

use std::collections::BTreeMap;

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
use crate::paint::svg::{Art, ArtStyle, Svgs, shadow_margin};
use crate::route::Route;
use crate::theme::color::{Mix, mix};
use crate::theme::size::{CARD_ART_SIZE, CARD_BORDER_RADIUS, GROUP_BORDER_WIDTH, HOME_CONTENT_MAX};
use crate::theme::text::{BTN, CARD_MODE, CARD_NAME, HOME_SUB, HOME_TITLE, TextSpec};
use crate::theme::tokens::Palette;
use crate::view::device::{art_for, art_of};
use crate::view::home::{Card, CardAction, Group, HomeView, Via, home};
use crate::view::microphone::Control;
use crate::view::music::Call;
use crate::view::skeleton::MODE_NOT_READ_YET;
use crate::view::time::Now;
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::battery::{mini_batteries_loading, mini_batteries_of};
use crate::widgets::button::{BtnKind, btn, btn_sized};
use crate::widgets::empty_state::centred;
use crate::widgets::fresh::fresh;
use crate::widgets::group::{group_of, group_title};
use crate::widgets::row::{RowSpec, row_with};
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
    let now = Now { at, tz };
    let view = home(core.devices(), &now)
        .with_headsets(core.headsets.list(), &now)
        .with_inputs(
            core.input_devices.each(),
            |id| core.input_devices.read_ended(id),
            &now,
        )
        .with_boot_error(core.boot_error().map(str::to_owned))
        .with_link_requests(|id| core.link_request(id))
        .with_find_notes(|id| core.find_note(id))
        .with_calls(
            core.devices()
                .iter()
                .filter_map(|d| Some((d.id, core.call_now(d)?))),
        );
    // No manager means nothing was listed: while it starts and after it failed, "0 connected" would
    // be a guess (docs/m2-mock-gaps.md G8).
    let counted = !core.booting() && core.boot_error().is_none();
    let settings = SettingsButton {
        available: core.bluetooth_settings_available(),
        error: core.bluetooth_settings_error(),
    };
    let update = core
        .updates
        .status()
        .and_then(crate::view::updates::home_line);
    let scenes = (!core.scenes.library().scenes.is_empty()).then_some(core);
    let game = super::games::on_home(core).then_some(core);
    let put_right = super::input::trial::banner(ui, core, None, svgs, pal)
        .or(super::buds_trial::banner(ui, core, None, svgs, pal))
        .or(super::headset::trial::banner(ui, core, None, svgs, pal));
    let asked = draw(
        ui,
        &view,
        core.devices(),
        counted,
        (&settings, update, (game, scenes), core.has_lights()),
        svgs,
        pal,
    );
    put_right.or(asked)
}

/// What Home needs to know about "Open Bluetooth settings" (P0-3): whether this system has a panel
/// to open (a button that cannot act is never drawn, G56), and why the last attempt failed.
struct SettingsButton {
    available: bool,
    error: Option<String>,
}

/// What stands around the cards: that button, the line for a newer version, the game that is on, the scenes when there are any, and whether
/// there are lights for the row of one colour.
type Around<'a> = (
    &'a SettingsButton,
    Option<UpdateLine>,
    (Option<&'a AppCore>, Option<&'a AppCore>),
    bool,
);

/// Draws `view`; `devices` gives each card its drawing, and `counted` says whether the count line
/// is drawn (it is not while no manager has listed anything).
fn draw(
    ui: &mut Ui,
    view: &HomeView,
    devices: &[DeviceSnapshot],
    counted: bool,
    (settings, update, (game, scenes), lights): Around<'_>,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    if let Some(error) = &view.boot_error {
        // G8: the `ApiError` text is the banner's; the mock draws no error banner.
        banner(ui, BannerKind::Err, error, "", svgs, pal);
    }
    // P0-6: with no devices and a manager that has listed them (never while it starts or after it
    // failed: zero would be a guess), the first-run state replaces everything under the title.
    let first_run = counted && view.is_first_run();
    head(ui, &view.head, counted && !first_run, pal);
    let mut intent = update.and_then(|line| update_line(ui, line, svgs, pal));
    if let Some(core) = game {
        ui.add_space(UPDATE_LINE_TOP);
        let width = two_cards(ui.available_width());
        group_of(ui, width, pal, |ui| {
            intent = super::games::home_row(ui, core, svgs, pal).or(intent.take());
        });
    }
    if let Some(core) = scenes {
        ui.add_space(UPDATE_LINE_TOP);
        let width = two_cards(ui.available_width());
        group_of(ui, width, pal, |ui| {
            intent = super::scenes::home_row(ui, core, svgs, pal).or(intent.take());
        });
    }
    if first_run {
        return intent.or_else(|| first_run_state(ui, svgs, pal));
    }
    if let Some(line) = &settings.error {
        banner(ui, BannerKind::Err, line, "", svgs, pal);
    }
    for group_kind in view.visible_groups() {
        group_title(ui, group_kind.title(), pal);
        let go = match group_kind {
            Group::Connected => cards(
                ui,
                &view.connected,
                devices,
                (settings, &view.calls),
                svgs,
                pal,
            ),
            Group::NotConnected => cards(
                ui,
                &view.not_connected,
                devices,
                (settings, &view.calls),
                svgs,
                pal,
            ),
        };
        intent = intent.or(go);
        if group_kind == Group::Connected && lights {
            ui.add_space(UPDATE_LINE_TOP);
            let width = two_cards(ui.available_width());
            group_of(ui, width, pal, |ui| {
                intent = super::one_colour::home_row(ui, svgs, pal).or(intent.take());
            });
        }
    }
    intent
}

/// What Home's update line says, and its button.
type UpdateLine = (String, Option<crate::view::updates::Button>);

/// The one quiet line for a newer version (mock `updHome`): a group of one row.
fn update_line(
    ui: &mut Ui,
    (text, button): UpdateLine,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let mut intent = None;
    let spec = RowSpec {
        icon: None,
        title: &text,
        sub: None,
        value: None,
        chevron: false,
        danger: false,
    };
    ui.add_space(UPDATE_LINE_TOP);
    let width = two_cards(ui.available_width());
    group_of(ui, width, pal, |ui| {
        row_with(ui, svgs, &spec, pal, |ui| {
            if let Some(button) = button
                && btn(ui, button.label, BtnKind::Plain, true, true, pal).clicked()
            {
                intent = Some(Intent::Update(button.command));
            }
        });
    });
    intent
}

/// The gap above the update line (`.home-head` to the group).
const UPDATE_LINE_TOP: f32 = 14.0;

/// `.first-run` margin-top as a share of the window's height (`12vh`, design/mock/index.html:470).
const FIRST_RUN_TOP_SHARE: f32 = 0.12;
/// `.first-run` padding-top (:470).
const FIRST_RUN_PAD_TOP: f32 = 6.0;
/// `.first-run` max-width (:470).
const FIRST_RUN_MAX_WIDTH: f32 = 440.0;
/// `.fr-art svg` size and the gap between the two drawings (:471-472).
const FIRST_RUN_ART: f32 = 120.0;
const FIRST_RUN_ART_GAP: f32 = 18.0;
/// `.first-run h2`: 22 px, 650, `letter-spacing -0.01em`; margin 18 0 8 (:473).
const FIRST_RUN_TITLE: TextSpec = TextSpec {
    size: 22.0,
    weight: 650,
    letter_spacing_em: -0.01,
    line_height: None,
};
const FIRST_RUN_TITLE_MARGIN: (f32, f32) = (18.0, 8.0);
/// `.first-run p`: 13.5 px, line height 1.5, at most 420 px wide (:474).
const FIRST_RUN_LINE: TextSpec = TextSpec {
    size: 13.5,
    weight: 400,
    letter_spacing_em: 0.0,
    line_height: Some(1.5),
};
const FIRST_RUN_LINE_MAX_WIDTH: f32 = 420.0;
/// `.first-run .btn.primary`: 38 px tall, 26 px of padding, 22 px under the line (:475).
const FIRST_RUN_BTN_HEIGHT: f32 = 38.0;
const FIRST_RUN_BTN_PAD_X: f32 = 26.0;
const FIRST_RUN_BTN_MARGIN_TOP: f32 = 22.0;
/// `.first-run small`: 12 px, 14 px under the button (:476).
const FIRST_RUN_SMALL: TextSpec = TextSpec {
    size: 12.0,
    weight: 400,
    letter_spacing_em: 0.0,
    line_height: None,
};
const FIRST_RUN_SMALL_MARGIN_TOP: f32 = 14.0;

/// The words of the first-run state (design/mock/index.html:835-839, NOTES.md "P0-6 First run").
pub(crate) const FIRST_RUN_HEADING: &str = "Add your headphones or earbuds";
/// The one line under the heading.
pub(crate) const FIRST_RUN_TEXT: &str =
    "Device Center shows battery and changes settings on supported models. No account, no cloud.";
/// The honest line under the button: what works today.
pub(crate) const FIRST_RUN_WORKS_WITH: &str = "Works with Galaxy Buds and Sony WH-1000XM4 today";
/// The button's label.
pub(crate) const FIRST_RUN_BUTTON: &str = "Add device";

/// The first-run state (P0-6): the headphones and earbuds line art, a heading, one line, a primary
/// "Add device" button that goes to the Add page, and the "Works with ..." line, centred under the
/// title. No count line, no group headings.
fn first_run_state(ui: &mut Ui, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let top = ui.ctx().content_rect().height() * FIRST_RUN_TOP_SHARE + FIRST_RUN_PAD_TOP;
    ui.add_space(top);
    let width = ui.available_width().min(FIRST_RUN_MAX_WIDTH);
    let (strip, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), FIRST_RUN_ART), Sense::hover());
    let art_width = 2.0 * FIRST_RUN_ART + FIRST_RUN_ART_GAP;
    for (slot, art) in [Art::Headphones, Art::Earbuds].into_iter().enumerate() {
        let x =
            strip.center().x - art_width / 2.0 + count(slot) * (FIRST_RUN_ART + FIRST_RUN_ART_GAP);
        let rect = Rect::from_min_size(pos2(x, strip.top()), vec2(FIRST_RUN_ART, FIRST_RUN_ART));
        // `--card: transparent` and `color: var(--text-3)`: line art with no fill or shadow.
        let style = ArtStyle::Card {
            drop_shadow: (0.0, 0.0, 0.0),
        };
        let texture = svgs.art(
            ui.ctx(),
            art,
            style,
            pal.text_3,
            Color32::TRANSPARENT,
            rect.width(),
        );
        ui.painter().image(
            texture.id(),
            rect.expand(shadow_margin(style)),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    ui.add_space(FIRST_RUN_TITLE_MARGIN.0);
    centred(
        ui,
        FIRST_RUN_HEADING,
        FIRST_RUN_TITLE,
        pal.text,
        width,
        FIRST_RUN_TITLE_MARGIN.1,
    );
    centred(
        ui,
        FIRST_RUN_TEXT,
        FIRST_RUN_LINE,
        pal.text_2,
        width.min(FIRST_RUN_LINE_MAX_WIDTH),
        0.0,
    );
    ui.add_space(FIRST_RUN_BTN_MARGIN_TOP);
    let label = galley(ui, FIRST_RUN_BUTTON, BTN, pal.text, f32::INFINITY);
    let size = vec2(
        label.size().x + 2.0 * FIRST_RUN_BTN_PAD_X,
        FIRST_RUN_BTN_HEIGHT,
    );
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.y), Sense::hover());
    let button = ui
        .scope_builder(
            UiBuilder::new().max_rect(Rect::from_center_size(row.center(), size)),
            |ui| btn_sized(ui, FIRST_RUN_BUTTON, BtnKind::Primary, size, true, pal),
        )
        .inner;
    ui.add_space(FIRST_RUN_SMALL_MARGIN_TOP);
    centred(
        ui,
        FIRST_RUN_WORKS_WITH,
        FIRST_RUN_SMALL,
        pal.text_2,
        width,
        0.0,
    );
    button.clicked().then_some(Intent::Go(Route::AddDevice))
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

/// Where a card remembers the height its text column wanted last frame.
fn height_key(ui: &Ui, id: DeviceId) -> egui::Id {
    ui.id().with(("dc-card-main-height", id))
}

/// From this width a row has more than two cards, each this narrow and this wide, and at most this many.
const CARDS_FROM: f32 = 1144.0;
const CARD_WIDTH: (f32, f32) = (380.0, 440.0);
const CARDS_MOST: u8 = 6;

/// How many cards are in a row of `width`.
fn cards_across(width: f32) -> u8 {
    let fits = |n: &u8| f32::from(*n) * (CARD_WIDTH.0 + CARDS_GAP) - CARDS_GAP <= width;
    (3..=CARDS_MOST)
        .rev()
        .find(|n| width >= CARDS_FROM && fits(n))
        .unwrap_or(2)
}

/// The width of Home's column in `available`: that of its cards.
pub(super) fn column_width(available: f32) -> f32 {
    if available < CARDS_FROM {
        return HOME_CONTENT_MAX;
    }
    let n = f32::from(cards_across(available));
    available.min(n * CARD_WIDTH.1 + (n - 1.0) * CARDS_GAP)
}

/// The width of two cards in a row of `width`: all of it, unless the window is wide.
fn two_cards(width: f32) -> f32 {
    let across = cards_across(width);
    if across > 2 {
        2.0 * card_width(width, across) + CARDS_GAP
    } else {
        width
    }
}

/// The width of each of `across` cards in a row of `width`.
fn card_width(width: f32, across: u8) -> f32 {
    let n = f32::from(across);
    ((width - CARDS_GAP * (n - 1.0)) / n).max(0.0)
}

/// The cards of one group: two columns of equal width (more in a wide window), a row as tall as its tallest card
/// (design/mock/index.html:281, a grid whose items stretch).
fn cards(
    ui: &mut Ui,
    cards: &[Card],
    devices: &[DeviceSnapshot],
    (settings, calls): (&SettingsButton, &BTreeMap<DeviceId, Call>),
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let width = ui.available_width();
    let across = cards_across(width);
    let column = card_width(width, across);
    let mut intent = None;
    for (index, pair) in cards.chunks(usize::from(across)).enumerate() {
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
            let art = devices.iter().find(|d| d.id == card.id).map_or_else(
                || match card.via {
                    Via::Usb(art) => art,
                    Via::Bluetooth => art_for(None),
                },
                art_of,
            );
            let (response, wanted, open) = draw_card(
                ui,
                rect,
                (card, calls.get(&card.id)),
                art,
                (main, settings),
                svgs,
                pal,
            );
            if (wanted - main).abs() > 0.5 {
                let key = height_key(ui, card.id);
                ui.data_mut(|d| d.insert_temp(key, wanted));
                ui.ctx().request_discard("a card changed height");
            }
            if let Some(action) = open {
                intent = intent.or(Some(match action {
                    Clicked::Card(CardAction::Connect | CardAction::TryAgain) => {
                        Intent::Connect(card.id)
                    }
                    Clicked::Card(CardAction::OpenBluetoothSettings) => {
                        Intent::OpenBluetoothSettings
                    }
                    Clicked::KeepMusic => Intent::SetMic(card.id, Control::Keep, true),
                }));
            } else if response.clicked() {
                intent = intent.or(Some(Intent::Go(Route::Device(card.id))));
            }
        }
    }
    intent
}

/// The button of a card that was clicked.
#[derive(Debug, Clone, Copy)]
enum Clicked {
    /// The connection's.
    Card(CardAction),
    /// The one that ends call quality.
    KeepMusic,
}

/// One card in `rect`. `main` is the height its text column took last frame (0 on the first),
/// used to centre it; returns the card's response, the height the text column takes now, and
/// the card's button when it was clicked (a click on it never opens the device).
fn draw_card(
    ui: &mut Ui,
    rect: Rect,
    (card, call): (&Card, Option<&Call>),
    art: Art,
    (main, settings): (f32, &SettingsButton),
    svgs: &mut Svgs,
    pal: &Palette,
) -> (Response, f32, Option<Clicked>) {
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
    paint_art(ui, art_rect, (art, true), card, svgs, pal);

    let left = art_rect.right() + CARD_GAP;
    let top = inner.center().y - main.max(0.0) / 2.0;
    let mut text = ui.new_child(
        UiBuilder::new()
            // Of its own, or the small batteries of all cards are one widget to assistive tools.
            .id_salt(("dc-card-text", card.id))
            .max_rect(Rect::from_min_max(
                pos2(left, top),
                pos2(inner.right().max(left), top + 1000.0),
            ))
            .layout(Layout::top_down(Align::Min)),
    );
    text.spacing_mut().item_spacing = vec2(0.0, 0.0);
    let open = card_text(&mut text, card, settings.available, pal)
        .map(Clicked::Card)
        .or(call.and_then(|call| call_line(&mut text, card, call, pal)));
    (response, text.min_rect().height(), open)
}

/// `.card-main .btn.small margin-top` (design/mock/index.html:479).
const CARD_BTN_MARGIN_TOP: f32 = 10.0;
/// The card's text column: name, mode, batteries and freshness, then the card's button
/// (design/mock/index.html:870 `cBtn`) when the link is lost or the device is not connected. "Open
/// Bluetooth settings" is drawn only when this system has a panel to open (G56). Returns the
/// button when it was clicked.
fn card_text(
    ui: &mut Ui,
    card: &Card,
    settings_available: bool,
    pal: &Palette,
) -> Option<CardAction> {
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
        mini_batteries_of(ui, &card.batteries, card.several_parts, card.off, pal);
    }
    ui.add_space(CARD_FRESH_MARGIN_TOP);
    fresh(ui, &card.fresh, false, pal);
    let action = if settings_available {
        card.action()?
    } else {
        card.action_without_settings()?
    };
    ui.add_space(CARD_BTN_MARGIN_TOP);
    card_button(ui, card, action, pal)
}

/// The gap above the card's line on call quality (design/mock/index.html `.mus-line`).
const CALL_MARGIN_TOP: f32 = 8.0;

/// What the card says while its headset is in call quality, and the button that ends it.
fn call_line(ui: &mut Ui, card: &Card, call: &Call, pal: &Palette) -> Option<Clicked> {
    ui.add_space(CALL_MARGIN_TOP);
    let line = galley(
        ui,
        call.card,
        CARD_MODE,
        pal.orange_text,
        ui.available_width(),
    );
    let (area, response) = ui.allocate_exact_size(line.size(), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, call.card));
    ui.painter().galley(area.min, line, pal.orange_text);
    let fix = call.fix?;
    ui.add_space(CARD_BTN_MARGIN_TOP);
    let button = btn(ui, fix.label(), BtnKind::Primary, true, true, pal);
    let name = fix.name_for(&card.name);
    ui.ctx()
        .accesskit_node_builder(button.id, |node| node.set_label(name));
    button.clicked().then_some(Clicked::KeepMusic)
}

/// The card's small button for `action` (mock `cBtn`), its accessible name naming the device;
/// `Some(action)` when it was clicked. The tray draws the same button.
pub(crate) fn card_button(
    ui: &mut Ui,
    card: &Card,
    action: CardAction,
    pal: &Palette,
) -> Option<CardAction> {
    let (kind, name, hover) = match action {
        CardAction::Connect => (
            BtnKind::Primary,
            connect_title(&card.name),
            connect_title(&card.name),
        ),
        CardAction::TryAgain => (
            BtnKind::Primary,
            format!("Try again to connect {} to this computer", card.name),
            connect_title(&card.name),
        ),
        CardAction::OpenBluetoothSettings => (
            BtnKind::Plain,
            format!("{} for {}", action.label(), card.name),
            "Opens your system's Bluetooth settings".to_owned(),
        ),
    };
    let button = btn(ui, action.label(), kind, true, true, pal);
    // Each card has one: the accessible name says which device it is for, and keeps the visible
    // words (label in name).
    ui.ctx()
        .accesskit_node_builder(button.id, |node| node.set_label(name));
    let clicked = button.clicked();
    button.on_hover_text(hover);
    clicked.then_some(action)
}

/// The Connect button's title (design/mock/index.html `cBtn`).
fn connect_title(name: &str) -> String {
    format!("Connect {name} to this computer")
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

/// The card's drawing in `rect`: white (dark) or tone-dark (light) lines on the tone's card
/// colour, with a drop shadow when `shadow`; an off card has neither shadow nor full opacity
/// (`.card-art`, `.card.off .card-art`, design/mock/index.html:290-293). The tray leaves the shadow
/// out (`.tray-top .card-art { filter: none }`, :395).
pub(crate) fn paint_art(
    ui: &Ui,
    rect: Rect,
    (art, shadow): (Art, bool),
    card: &Card,
    svgs: &mut Svgs,
    pal: &Palette,
) {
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
    let flat = ArtStyle::Card {
        drop_shadow: (0.0, 0.0, 0.0),
    };
    let (style, opacity) = if card.off {
        (flat, OFF_ART_OPACITY)
    } else if shadow {
        (ArtStyle::card(), 1.0)
    } else {
        (flat, 1.0)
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

    use dc_core::Reading;
    use egui::accesskit::Role;
    use egui::{Rect, UiBuilder, vec2};
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    use super::*;
    use crate::link_requests::LinkRequest;
    use crate::theme::tokens::{Material, ThemeMode, palette};
    use crate::view::fixtures::{commute_buds, gym_buds, now, studio_cans};

    /// The page column (design/mock/index.html:156, commit 2428585).
    const COLUMN: f32 = 700.0;

    /// Draws Home for `devices` in a 700 point column and keeps the intent the screen returns.
    fn harness(devices: Vec<DeviceSnapshot>) -> (Harness<'static>, Rc<Cell<Option<Intent>>>) {
        harness_with(devices, false, true)
    }

    /// As [`harness`], with whether this system has a Bluetooth settings panel (the button is
    /// drawn only then) and whether the manager has listed devices (`counted`).
    fn harness_with(
        devices: Vec<DeviceSnapshot>,
        panel: bool,
        counted: bool,
    ) -> (Harness<'static>, Rc<Cell<Option<Intent>>>) {
        harness_requested(devices, panel, counted, None)
    }

    /// As [`harness_with`], every card with the connect or disconnect `request`.
    fn harness_requested(
        devices: Vec<DeviceSnapshot>,
        panel: bool,
        counted: bool,
        request: Option<LinkRequest>,
    ) -> (Harness<'static>, Rc<Cell<Option<Intent>>>) {
        let view = home(&devices, &now()).with_link_requests(|_| request);
        let panel = SettingsButton {
            available: panel,
            error: None,
        };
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
                        if let Some(i) = draw(
                            ui,
                            &view,
                            &devices,
                            counted,
                            (&panel, None, (None, None), false),
                            &mut svgs,
                            &pal,
                        ) {
                            out.set(Some(i));
                        }
                    },
                );
            });
        crate::theme::fonts::install(&h.ctx);
        h.run();
        (h, intent)
    }

    #[test]
    fn home_has_no_row_of_what_needs_attention() {
        // derived-doc: design/mock/NOTES.md "Notifications button": it is behind the bell.
        let (h, _) = harness(vec![studio_cans(12), commute_buds()]);
        assert_eq!(h.query_all_by_label_contains("battery is low").count(), 0);
        assert_eq!(h.query_all_by_label_contains("not reported").count(), 0);
        assert_eq!(h.query_all_by_label_contains("Needs attention").count(), 0);
    }

    // derived-doc: design/mock/NOTES.md, "Wide windows": cards of 380 to 440, up to six in a row.
    #[test]
    fn a_wide_home_has_as_many_cards_in_a_row_as_fit() {
        assert_eq!(cards_across(760.0), 2);
        assert_eq!(column_width(1143.0), 760.0);
        for (available, cards) in [(1272.0, 3), (2232.0, 5), (3112.0, 6), (9000.0, 6)] {
            let width = column_width(available);
            assert!(width <= available);
            assert_eq!(cards_across(width), cards, "{available}");
            let card = card_width(width, cards);
            assert!((380.0..=440.0).contains(&card), "{available}: {card}");
        }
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

    #[test]
    fn first_run_draws_the_mocks_words_and_the_button_goes_to_add() {
        // derived-doc: design/mock/index.html:835-839 and NOTES.md "P0-6 First run", commit
        // 49b3c2b: the heading, one line, a primary "Add device" button and the "Works with" line;
        // no count line and no group headings.
        let (mut h, intent) = harness_with(Vec::new(), false, true);
        h.get_by_label("Your devices");
        h.get_by_label(FIRST_RUN_HEADING);
        h.get_by_label(FIRST_RUN_TEXT);
        h.get_by_label("Works with Galaxy Buds and Sony WH-1000XM4 today");
        assert!(
            h.query_by_label_contains("connected").is_none(),
            "no count line"
        );
        assert!(h.query_by_label("Connected").is_none());
        assert!(h.query_by_label("Not connected").is_none());
        let add = h.get_by_label("Add device");
        assert_eq!(add.accesskit_node().role(), Role::Button);
        add.click();
        h.run();
        assert_eq!(intent.take(), Some(Intent::Go(Route::AddDevice)));
    }

    #[test]
    fn first_run_is_not_drawn_before_the_manager_has_listed_devices() {
        // docs/m2-mock-gaps.md G8: while it starts, or after it failed, zero devices is a guess.
        let (h, _) = harness_with(Vec::new(), false, false);
        assert!(h.query_by_label("Add device").is_none());
        assert!(h.query_by_label(FIRST_RUN_HEADING).is_none());
        h.get_by_label("Your devices");
    }

    fn lost_cans() -> DeviceSnapshot {
        let mut lost_cans = studio_cans(72);
        lost_cans.link = dc_core::LinkState::Lost {
            at: crate::view::fixtures::at("2026-11-25T14:29:00Z"),
        };
        lost_cans.make_stale(crate::view::fixtures::at("2026-11-25T14:29:00Z"));
        lost_cans
    }

    #[test]
    fn a_not_connected_and_a_lost_card_connect_not_open_the_device() {
        // derived-doc: design/mock/index.html:870 `cBtn` on `off` and `stale` cards (New features,
        // approved 2026-12-05): a primary Connect replaces the Bluetooth settings hand-off of
        // :833 (commit 49b3c2b).
        let (mut h, intent) = harness_with(vec![lost_cans(), gym_buds()], true, true);
        let buttons = h.get_all_by_label_contains("to this computer");
        assert_eq!(buttons.count(), 2);
        h.get_by_label("Connect Gym Buds to this computer").click();
        h.run();
        assert_eq!(
            intent.take(),
            Some(Intent::Connect(gym_buds().id)),
            "the button connects; the card does not open"
        );
        assert!(
            h.query_by_label_contains("Open Bluetooth settings")
                .is_none(),
            "Connect replaces the hand-off"
        );
    }

    #[test]
    fn a_card_whose_connect_failed_or_was_refused_says_so() {
        // derived-doc: design/mock/index.html `cBtn` and `freshness` (New features, approved
        // 2026-12-05): "Try again" and "Could not connect" after a failure; the Bluetooth
        // settings when this system refused it (Bluetooth off, no backend).
        let (mut h, intent) = harness_requested(
            vec![gym_buds()],
            true,
            true,
            Some(LinkRequest::ConnectFailed),
        );
        h.get_by_label("Could not connect");
        h.get_by_label("Try again to connect Gym Buds to this computer")
            .click();
        h.run();
        assert_eq!(intent.take(), Some(Intent::Connect(gym_buds().id)));
        let (mut h, intent) = harness_requested(
            vec![gym_buds()],
            true,
            true,
            Some(LinkRequest::BluetoothOff),
        );
        h.get_by_label("Open Bluetooth settings for Gym Buds")
            .click();
        h.run();
        assert_eq!(intent.take(), Some(Intent::OpenBluetoothSettings));
        // G56: with no panel to open, no button that cannot act.
        let (h, _) = harness_requested(
            vec![gym_buds()],
            false,
            true,
            Some(LinkRequest::NotOnSystem),
        );
        assert!(
            h.query_by_label_contains("Open Bluetooth settings")
                .is_none()
        );
        // G111: after Bluetooth was off, with no panel to open, "Try again" stands in.
        let (mut h, intent) = harness_requested(
            vec![gym_buds()],
            false,
            true,
            Some(LinkRequest::BluetoothOff),
        );
        h.get_by_label("Try again to connect Gym Buds to this computer")
            .click();
        h.run();
        assert_eq!(intent.take(), Some(Intent::Connect(gym_buds().id)));
        // While it waits: "Reconnecting…", no button and no old batteries.
        let (h, _) =
            harness_requested(vec![lost_cans()], true, true, Some(LinkRequest::Connecting));
        h.get_by_label("Reconnecting…");
        assert!(h.query_by_label_contains("to this computer").is_none());
    }

    #[test]
    fn no_panel_no_button_and_a_live_card_never_has_one() {
        // docs/m2-mock-gaps.md G56: a button that cannot act is never drawn.
        let (h, _) = harness_with(vec![gym_buds()], false, true);
        assert!(
            h.query_by_label_contains("Open Bluetooth settings")
                .is_none()
        );
        // derived-doc: design/mock/index.html:870 `cBtn` only on `off` and `stale` cards (New
        // features, approved 2026-12-05): a connected card and a reconnecting one have neither
        // Connect nor the settings button (an attempt is running), and neither has a card whose
        // connect is pending.
        let mut reconnecting = studio_cans(72);
        reconnecting.link = dc_core::LinkState::Reconnecting {
            lost_at: crate::view::fixtures::at("2026-11-25T14:29:00Z"),
        };
        reconnecting.make_stale(crate::view::fixtures::at("2026-11-25T14:29:00Z"));
        let none = |h: &Harness<'static>| {
            assert!(
                h.query_by_label_contains("Open Bluetooth settings")
                    .is_none()
            );
            // A card's Connect and Try again buttons are named "… to this computer".
            assert!(h.query_by_label_contains("to this computer").is_none());
            assert!(h.query_by_label("Connect").is_none());
            assert!(h.query_by_label_contains("Try again").is_none());
        };
        let (h, _) = harness_with(vec![commute_buds(), reconnecting], true, true);
        none(&h);
        let (h, _) =
            harness_requested(vec![lost_cans()], true, true, Some(LinkRequest::Connecting));
        none(&h);
    }

    #[test]
    fn the_pills_are_named_and_an_unknown_case_has_none() {
        // derived-doc: design/mock/index.html `mini()`, commit 49b3c2b, NOTES.md "Names": "Case
        // 82%", "Right battery not reported"; the unknown case is left out.
        let (h, _) = harness(vec![commute_buds()]);
        h.get_by_label("Left 64%");
        h.get_by_label("Right 61%");
        assert!(h.query_by_label_contains("Case").is_none(), "no case pill");
        let mut s = commute_buds();
        s.battery[1].reading = Reading::Error(dc_core::ReadError::NotReported);
        let (h, _) = harness(vec![s]);
        h.get_by_label("Right battery not reported");
    }
}
