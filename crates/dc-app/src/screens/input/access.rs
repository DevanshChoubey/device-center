//! Draws the page of the Linux rule for one keyboard (design/mock/access.js).

use egui::Ui;

use super::trial::step;
use super::{Intent, notice, page_id, plain};
use crate::paint::svg::Svgs;
use crate::screens::check::{line, text_of};
use crate::screens::headphones::footnote_of;
use crate::screens::home::{HEAD_PAD_TOP, head_line};
use crate::theme::size::{CHECK_ACTIONS_TOP, CHECK_HEAD_BOTTOM, CHECK_NOTE_TOP};
use crate::theme::text::{CHECK_NOTE, HOME_TITLE};
use crate::theme::tokens::Palette;
use crate::view::input::Shown;
use crate::view::input::access::{ALLOW, COPIED, COPY, HOW, access_page};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::group::{group, group_title};

/// Draws it. It asks for nothing: copying is all it does.
pub fn show(ui: &mut Ui, device: &Shown, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let page = access_page(device)?;
    ui.add_space(HEAD_PAD_TOP);
    head_line(ui, ALLOW, HOME_TITLE, pal.text, true);
    ui.add_space(CHECK_HEAD_BOTTOM);
    notice(ui, &page.price, svgs, pal);
    group_title(ui, &page.title, pal);
    group(ui, pal, |ui| text_of(ui, page.rule.trim_end(), pal));
    ui.add_space(CHECK_ACTIONS_TOP);
    // It is gone when the rule is another one.
    let copied = page_id(device.peripheral.id).with(("rule-copied", &page.rule));
    if btn(ui, COPY, BtnKind::Primary, false, true, pal).clicked() {
        ui.ctx().copy_text(page.rule.clone());
        ui.data_mut(|d| d.insert_temp(copied, true));
    }
    if ui.data(|d| d.get_temp(copied).unwrap_or(false)) {
        ui.add_space(CHECK_NOTE_TOP);
        line(ui, COPIED, CHECK_NOTE, pal.text_2a);
    }
    group_title(ui, HOW, pal);
    group(ui, pal, |ui| {
        for (number, (title, sub)) in (1..).zip(&page.steps) {
            step(ui, number, &plain(title, Some(sub), None), svgs, pal);
        }
    });
    footnote_of(ui, &page.footnote, pal);
    None
}
