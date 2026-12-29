//! The pages "Ready sets for games" (design/mock/ready.js `rdy-*`, approved 2026-12-29 by the coordinator, under the owner's delegation).

use dc_api::input_devices::{KeyRequest, ReadySet};
use egui::{Ui, vec2};

use super::keys::Cell;
use super::{Page, input, notice, page_of, plain, skeleton};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::route::{InputSub, Route};
use crate::screens::Intent;
use crate::screens::headphones::footnote_of;
use crate::screens::home::{HEAD_PAD_TOP, head_line};
use crate::screens::scenes::lead;
use crate::screens::sony_touch::write_line;
use crate::theme::size::{CHECK_ACTIONS_TOP, CHECK_HEAD_BOTTOM};
use crate::theme::text::HOME_TITLE;
use crate::theme::tokens::Palette;
use crate::view::galaxy::WriteLine;
use crate::view::input::{
    Count, Drawing, KeysPage, PUT_BACK, READY, READY_LEAD, READY_SUB, ReadyList, ReadyView, Shown,
    ready_name, ready_sub,
};
use crate::view::time::Now;
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row};

/// Between two buttons.
const GAP: f32 = 8.0;

/// Draws the list, or the page of `set`. Returns what a click asks for.
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &Shown,
    set: Option<ReadySet>,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (at, tz) = core.now();
    let now = Now { at, tz };
    let name = input::name(device);
    let draw = page_of(core, device, &name, pal);
    let (id, hub) = (device.peripheral.id, &core.input_devices);
    let (read, asks) = (hub.keys_read_ended(id), hub.ask_keys(id));
    ui.add_space(HEAD_PAD_TOP);
    let (title, about) = match set {
        None => (READY, READY_LEAD.to_owned()),
        Some(set) => (ready_name(set), format!("{}.", ready_sub(set))),
    };
    head_line(ui, title, HOME_TITLE, pal.text, true);
    ui.add_space(CHECK_HEAD_BOTTOM);
    lead(ui, &about, pal);
    if let Some(note) = input::keys_banner(device, &now) {
        notice(ui, &note, svgs, pal);
    }
    match set {
        None => {
            let page = input::ready_list(device, read, asks, &now);
            let view = shown(ui, &page, svgs, pal)?;
            draw.sets(ui, view, svgs)
        }
        Some(set) => {
            let page = input::ready_page(device, set, read, asks, &now);
            let view = shown(ui, &page, svgs, pal)?;
            draw.set(ui, view, svgs)
        }
    }
}

fn link<'a>(title: &'a str, sub: &'a str, says: Option<&'a str>) -> RowSpec<'a> {
    RowSpec {
        chevron: true,
        ..plain(title, Some(sub), says)
    }
}

fn shown<'p, T>(
    ui: &mut Ui,
    page: &'p KeysPage<T>,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<&'p T> {
    match page {
        KeysPage::Nothing => None,
        KeysPage::Notice(note) => {
            notice(ui, note, svgs, pal);
            None
        }
        KeysPage::Loading { title, note } => {
            skeleton(ui, title, note, svgs, pal);
            None
        }
        KeysPage::Shown(view) => Some(view),
    }
}

impl Page<'_> {
    /// The row on the page of the depths that leads here.
    pub(super) fn ready_row(&self, ui: &mut Ui, svgs: &mut Svgs) -> Option<Intent> {
        let pal = self.pal;
        ui.add_space(CHECK_ACTIONS_TOP);
        let mut clicked = false;
        group(ui, pal, |ui| {
            clicked = row(ui, svgs, &link(READY, READY_SUB, None), pal).clicked();
        });
        let to = Route::Input(self.device, InputSub::Ready(None));
        clicked.then_some(Intent::Go(to))
    }

    /// How the last change ended, in a card of its own.
    fn how_it_went(
        &self,
        ui: &mut Ui,
        line: &WriteLine,
        retry: Option<&KeyRequest>,
    ) -> Option<Intent> {
        if *line == WriteLine::None {
            return None;
        }
        ui.add_space(CHECK_ACTIONS_TOP);
        let mut again = None;
        group(ui, self.pal, |ui| {
            again = write_line(ui, line, retry, self.pal);
        });
        again.map(|requested| Intent::ChangeKeys(self.device, requested))
    }

    fn sets(&self, ui: &mut Ui, view: &ReadyList, svgs: &mut Svgs) -> Option<Intent> {
        let pal = self.pal;
        let mut asked = self.older(ui, view.older.as_ref(), svgs);
        if let Some(note) = &view.banner {
            notice(ui, note, svgs, pal);
        }
        ui.add_space(CHECK_ACTIONS_TOP);
        group(ui, pal, |ui| {
            for (set, says) in &view.rows {
                let spec = link(ready_name(*set), ready_sub(*set), *says);
                if row(ui, svgs, &spec, pal).clicked() {
                    let to = Route::Input(self.device, InputSub::Ready(Some(*set)));
                    asked = Some(Intent::Go(to));
                }
            }
        });
        asked = (self.how_it_went(ui, &view.line, view.retry.as_ref())).or(asked);
        if let Some(can) = view.back {
            ui.add_space(CHECK_ACTIONS_TOP);
            if btn(ui, PUT_BACK, BtnKind::Plain, false, can, pal).clicked() {
                asked = Some(Intent::ChangeKeys(self.device, KeyRequest::Unready));
            }
        }
        footnote_of(ui, &view.footnote, pal);
        asked
    }

    fn set(&self, ui: &mut Ui, view: &ReadyView, svgs: &mut Svgs) -> Option<Intent> {
        let pal = self.pal;
        let mut asked = self.older(ui, view.older.as_ref(), svgs);
        if let Some(note) = &view.banner {
            notice(ui, note, svgs, pal);
        }
        group_title(ui, view.title, pal);
        group(ui, pal, |ui| {
            let cells: Vec<Cell<'_>> = view.keys.iter().map(super::depth::cell).collect();
            match &view.drawing {
                Drawing::Board(board) => {
                    self.board(ui, board, &cells);
                }
                // Only a mouse has a list, and no mouse has depths.
                Drawing::List(_) => {}
            }
            let count = Count {
                some: true,
                text: view.legend.clone(),
            };
            self.legend(ui, Some(&count), "The number is the depth in millimetres.");
        });
        group_title(ui, "What it changes", pal);
        group(ui, pal, |ui| {
            for change in &view.changes {
                let spec = plain(&change.title, Some(&change.sub), change.was.as_deref());
                row(ui, svgs, &spec, pal);
            }
        });
        asked = (self.how_it_went(ui, &view.line, view.retry.as_ref())).or(asked);
        ui.add_space(CHECK_ACTIONS_TOP);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(GAP, 0.0);
            let (label, requested, can) = &view.action;
            if btn(ui, label, BtnKind::Primary, false, *can, pal).clicked() {
                asked = Some(Intent::ChangeKeys(self.device, *requested));
            }
            if view.not_now && btn(ui, "Not now", BtnKind::Plain, false, true, pal).clicked() {
                asked = Some(Intent::Go(Route::Input(self.device, InputSub::Ready(None))));
            }
        });
        footnote_of(ui, &view.footnote, pal);
        asked
    }
}
