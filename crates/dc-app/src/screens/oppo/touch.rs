//! An OPPO-family device's Touch Controls page (gap G142; design/mock/index.html
//! `pageOppoTouch`), drawn from [`crate::view::oppo::touch`]. A click never moves a chip (rule
//! A5). The sub page's banners are drawn by `screens::sub` before this.

use dc_api::{DeviceSnapshot, Setting};
use egui::{Color32, Ui};

use super::{DASH, spec};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::screens::headphones::footnote_of;
use crate::screens::sony_touch::{note_line, pick, write_line};
use crate::screens::{Intent, columns};
use crate::theme::tokens::Palette;
use crate::view::headphones::hero_tone;
use crate::view::oppo::touch::{Body, GestureRow, SKELETON, page};
use crate::view::time::Now;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowLoading, row, row_loading};

/// Draws the page into the page's column (see [`crate::screens`]).
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (at, tz) = core.now();
    let model = page(device, &core.writes, &Now { at, tz })?;
    let tone = hero_tone(core.devices(), device);
    let mut write = None;
    for side in &model.sides {
        let ui = &mut *columns::next(ui);
        group_title(ui, side.title, pal);
        group(ui, pal, |ui| {
            for r in &side.rows {
                if let Some(w) = gesture_row(ui, svgs, r, tone, pal) {
                    write = Some(w);
                }
            }
        });
    }
    if let Some(note) = &model.note {
        footnote_of(&mut columns::stay(ui), note, pal);
    }
    write.map(|w| Intent::Write(device.id, w))
}

fn gesture_row(
    ui: &mut Ui,
    svgs: &mut Svgs,
    r: &GestureRow,
    tone: Color32,
    pal: &Palette,
) -> Option<Setting> {
    let chips = match &r.body {
        Body::Reading => {
            let spec = spec(r.title, None, None);
            row_loading(ui, svgs, &spec, RowLoading::Value(SKELETON), pal);
            return None;
        }
        Body::Dash(line) => {
            row(ui, svgs, &spec(r.title, Some(line), Some(DASH)), pal);
            return None;
        }
        Body::Value { value, line } => {
            row(ui, svgs, &spec(r.title, line.as_deref(), Some(value)), pal);
            return None;
        }
        Body::Chips(chips) => chips,
    };
    row(ui, svgs, &spec(r.title, None, None), pal);
    let mut write =
        pick(ui, &chips.chips, &chips.names, chips.enabled, tone, pal).and_then(|i| chips.write(i));
    if let Some(note) = &chips.notice {
        note_line(ui, note, pal);
    }
    if let Some(retry) = write_line(ui, &chips.line, chips.retry.as_ref(), pal) {
        write = Some(retry);
    }
    write
}
