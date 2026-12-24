//! The Batteries page: every wireless device and its charge (design/mock/batteries.js `page`, gap
//! G151; approved by the owner 2026-12-22). Every word is `view::batteries`'s. A row of the app's own
//! device, or of a headset with a USB dongle, opens its page; the others have none.

use egui::{Sense, Ui, vec2};

use super::Intent;
use super::home::{HEAD_PAD_TOP, HEAD_SUB_MARGIN_TOP, head_line};
use crate::core::AppCore;
use crate::paint::svg::{Icon, Svgs};
use crate::route::Route;
use crate::screens::columns;
use crate::theme::size::{CHEV_SIZE, ROW_GAP};
use crate::theme::text::{HOME_SUB, HOME_TITLE};
use crate::theme::tokens::Palette;
use crate::view::batteries::{ADD, BatteriesPage, BatteryGroup, BatteryRow, LOOKING, NO_DEVICES};
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::charge::{ChargePlace, Charges, ROW_NARROW};
use crate::widgets::empty_state::empty_state_action;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowLoading, RowSpec, row_loading, row_with};

/// The empty state's `margin-top` (design/mock/batteries.js `page`).
const EMPTY_MARGIN_TOP: f32 = 22.0;
/// The skeleton of the "Looking for other devices…" row (`sk(150, 10, 5)`).
const LOOKING_SKELETON: f32 = 150.0;

/// Draws the screen into the page's column (see [`super`]).
pub fn show(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    if let Some(error) = core.boot_error() {
        // As on Home (G8): the app's own devices could not be listed at all.
        banner(ui, BannerKind::Err, error, "", svgs, pal);
    }
    let page = core.batteries_page();
    if page.empty.is_none() {
        // Always two, so that nothing moves sideways when a device comes or goes.
        columns::begin(ui, columns::Sheet::Groups(2));
        // Headphones that are not connected leave their column free for when they are.
        let first = page.groups.first().map(|group| group.title);
        if !core.devices().is_empty() && first == Some(crate::view::batteries::OTHERS) {
            columns::skip_first(ui);
        }
    }
    draw(ui, &page, svgs, pal)
}

/// Draws `page`; the tests give one of the mock's states.
pub fn draw(ui: &mut Ui, page: &BatteriesPage, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let mut above = columns::top(ui);
    above.add_space(HEAD_PAD_TOP);
    head_line(&mut above, "Batteries", HOME_TITLE, pal.text, true);
    if !page.head.is_empty() {
        above.add_space(HEAD_SUB_MARGIN_TOP);
        head_line(&mut above, &page.head, HOME_SUB, pal.text_2a, false);
    }
    if let Some(note) = page.note {
        let kind = if note.warn {
            BannerKind::Warn
        } else {
            BannerKind::Info
        };
        banner(&mut above, kind, note.bold, note.rest, svgs, pal);
    }
    drop(above);
    if let Some(text) = page.empty {
        ui.add_space(EMPTY_MARGIN_TOP);
        return empty_state_action(ui, svgs, (Icon::Battery, NO_DEVICES, text), ADD, pal)
            .then_some(Intent::Go(Route::AddDevice));
    }
    let mut intent = None;
    for section in &page.groups {
        let ui = &mut *columns::at(ui, section.title);
        group_title(ui, section.title, pal);
        group(ui, pal, |ui| {
            intent = intent.take().or(rows(ui, section, svgs, pal));
        });
    }
    intent
}

fn rows(ui: &mut Ui, section: &BatteryGroup, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let place = ChargePlace::Row {
        bars: ui.available_width() > ROW_NARROW,
    };
    let mut intent = None;
    for row in &section.rows {
        if device(ui, row, place, svgs, pal) {
            intent = row.page.map(|id| Intent::Go(Route::Device(id)));
        }
    }
    if section.looking {
        let spec = RowSpec {
            icon: Some((Icon::Battery, pal.accent)),
            title: LOOKING,
            sub: None,
            value: None,
            chevron: false,
            danger: false,
        };
        row_loading(ui, svgs, &spec, RowLoading::Sub(LOOKING_SKELETON), pal);
    }
    intent
}

/// One device; true when it was clicked, which only one with a page can be.
fn device(
    ui: &mut Ui,
    row: &BatteryRow,
    place: ChargePlace,
    svgs: &mut Svgs,
    pal: &Palette,
) -> bool {
    let chip = if !row.is_up() {
        pal.text_2a
    } else if row.is_low() {
        pal.red
    } else {
        pal.accent
    };
    // `.bt-gone .row-title`.
    let mut ink = *pal;
    if !row.is_up() {
        ink.text = pal.text_2a;
    }
    let pal = &ink;
    let spec = RowSpec {
        icon: Some((row.icon, chip)),
        title: &row.name,
        sub: Some(&row.sub),
        value: None,
        chevron: row.page.is_some(),
        danger: false,
    };
    let charges = Charges::new(ui, &row.charges, place, svgs, pal);
    // `.bt-nochev`: the values of a row without a chevron end where the others' do.
    let spare = if row.page.is_some() {
        0.0
    } else {
        ROW_GAP + CHEV_SIZE
    };
    let response = row_with(ui, svgs, &spec, pal, |ui| {
        let size = vec2(charges.width() + spare, charges.height());
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        charges.paint(ui, rect, pal);
    });
    row.page.is_some() && response.clicked()
}
