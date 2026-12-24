//! The Connection page (features 5 and 6; design/mock/index.html `pageFConn`, approved
//! 2026-12-05, G121 and G123): "Connected devices" (the `devices` module), "Sound codec" and "Address",
//! in that order. The codec's view model is `view::connection::codec_page`; this draws it and
//! turns a click on a chip or on "Try again" into an [`Intent::SwitchCodec`]. The sound system
//! confirms: a chip turns on only once its answer reads it back.

use dc_api::DeviceSnapshot;
use dc_api::desktop::codec::Offer;
use egui::Ui;

use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::screens::Intent;
use crate::screens::columns;
use crate::screens::headphones::footnote_of;
use crate::theme::size::ROW_GAP;
use crate::theme::text::ROW_TITLE;
use crate::theme::tokens::Palette;
use crate::view::connection::{CHOOSE, CODEC, CodecLine, CodecRow, GROUP};
use crate::widgets::chips::{ChipSpec, chips};
use crate::widgets::galley;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};

mod devices;

/// The share of the row the chips may take.
const CHIPS_SHARE: f32 = 0.5;

/// Draws the page into the page's column.
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let hosts = core.devices_page(device);
    devices::devices(ui, &hosts.devices, device.class, svgs, pal);
    let page = core.codec_page(device);
    // `--tone`: the device's colour, as on its page.
    let tone = crate::view::headphones::hero_tone(core.devices(), device);
    let mut click: Option<Offer> = None;
    let mut part = columns::next(ui);
    group_title(&mut part, GROUP, pal);
    group(&mut part, pal, |ui| match &page.row {
        CodecRow::Dash(sub) => value_row(ui, svgs, sub, "\u{2014}", pal),
        CodecRow::Value { sub, value } => value_row(ui, svgs, sub, value, pal),
        CodecRow::Chips {
            chips: items,
            waiting,
            line,
        } => {
            let specs: Vec<ChipSpec<'_>> = items
                .iter()
                .map(|c| ChipSpec {
                    label: &c.label,
                    on: c.on,
                    pending: c.pending,
                    // None takes a click while a switch waits (`disabled`); a click on the codec
                    // in use asks for nothing (the mock gives it no action).
                    enabled: !*waiting,
                    dot: None,
                })
                .collect();
            let spec = RowSpec {
                icon: None,
                title: CODEC,
                sub: Some(CHOOSE),
                value: None,
                chevron: false,
                danger: false,
            };
            let title_width = galley(ui, CODEC, ROW_TITLE, pal.text, f32::INFINITY)
                .size()
                .x;
            row_with(ui, svgs, &spec, pal, |ui| {
                // The chips leave the row's title and line their room (at most half the row), so
                // a long line of them wraps rather than squeezing the line.
                let room = (ui.available_width() - title_width - ROW_GAP).max(0.0);
                ui.set_max_width(room.min(ui.available_width() * CHIPS_SHARE));
                let clicked = chips(ui, &specs, tone, pal);
                click = clicked
                    .and_then(|i| items.get(i))
                    .filter(|c| !c.on)
                    .map(|c| c.offer.clone());
            });
            if let Some(again) = line.as_ref().and_then(|l| status(ui, l, pal)) {
                click.get_or_insert(again);
            }
        }
    });
    if let Some(note) = page.note {
        footnote_of(&mut part, note, pal);
    }
    drop(part);
    let address = devices::address(ui, device.id, hosts.address, svgs, pal);
    click
        .map(|to| Intent::SwitchCodec(device.id, to))
        .or(address)
}

/// The Codec row with a value or a dash: nothing can be changed.
fn value_row(ui: &mut Ui, svgs: &mut Svgs, sub: &str, value: &str, pal: &Palette) {
    let spec = RowSpec {
        icon: None,
        title: CODEC,
        sub: Some(sub),
        value: Some(value),
        chevron: false,
        danger: false,
    };
    row(ui, svgs, &spec, pal);
}

/// The line under the row: waiting, or not confirmed with "Try again" (which asks for the same
/// codec again).
fn status(ui: &mut Ui, line: &CodecLine, pal: &Palette) -> Option<Offer> {
    let shown = StatusLine {
        text: &line.text,
        error: line.again.is_some(),
        spinning: line.again.is_none(),
        retry: if line.again.is_some() {
            Retry::On
        } else {
            Retry::None
        },
    };
    let again = status_line_in_card(ui, &shown, pal);
    line.again.clone().filter(|_| again)
}
