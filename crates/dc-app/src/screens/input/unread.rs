//! Draws "Send" and "Keep in the mouse" (design/mock/try-it.js, approved 2026-12-26 by the coordinator, under the owner's delegation).

use dc_api::input_devices::Sending;
use egui::{Align, Id, Layout, Rect, Ui, UiBuilder, vec2};

use super::super::sony_touch::pick_specs;
use super::{Intent, Page, notice, plain};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::theme::size::CHECK_ACTIONS_GAP;
use crate::view::input::Shown;
use crate::view::input::unread::{
    KEEP, KEEP_TITLE, SEND, UnreadIntent, UnreadLine, UnreadPage, UnreadRow, keep_row, keep_sub,
};
use crate::view::time::Now;
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::chips::ChipSpec;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{row, row_with};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};

/// The padding of a row in a card.
const PAD_X: f32 = 16.0;
/// The space below the values, as the page kit leaves it.
const PICK_BOTTOM: f32 = 14.0;
/// What the button takes of the line of the values: its width, and the gap before it.
const SEND_ROOM: f32 = 54.0 + CHECK_ACTIONS_GAP;

fn status(ui: &mut Ui, line: &UnreadLine, page: &Page<'_>) {
    let (text, error, spinning) = match line {
        UnreadLine::None => return,
        UnreadLine::Waits(text) => (text, false, true),
        UnreadLine::Sent(text) => (text, false, false),
        UnreadLine::Failed(text, _) => (text, true, false),
    };
    let line = StatusLine {
        text,
        error,
        spinning,
        retry: Retry::None,
    };
    status_line_in_card(ui, &line, page.pal);
}

impl Page<'_> {
    /// The rows of a device that never says how it is set.
    pub(super) fn unread(
        &self,
        ui: &mut Ui,
        page: &UnreadPage,
        svgs: &mut Svgs,
    ) -> Option<UnreadIntent> {
        notice(ui, &page.banner, svgs, self.pal);
        let mut asked = None;
        for r in &page.rows {
            group_title(ui, r.group, self.pal);
            group(ui, self.pal, |ui| {
                asked = self.unread_row(ui, r, svgs).or(asked);
            });
        }
        asked
    }

    /// One of them: the values, and a button that sends the chosen one. Nothing is sent by choosing.
    fn unread_row(&self, ui: &mut Ui, r: &UnreadRow, svgs: &mut Svgs) -> Option<UnreadIntent> {
        let id: Id = self.id.with(("send", r.title));
        let chosen: Option<Sending> = ui.data(|d| d.get_temp(id)).filter(|_| r.waits.is_none());
        row(ui, svgs, &plain(r.title, Some(r.sub), None), self.pal);
        let specs: Vec<ChipSpec<'_>> = (r.values.iter().enumerate())
            .map(|(at, (label, value))| ChipSpec {
                label,
                on: Some(*value) == chosen,
                pending: r.waits == Some(at),
                enabled: r.enabled,
                dot: None,
            })
            .collect();
        let name = |v: &(String, Sending)| format!("{}: {}", r.title, v.0);
        let names: Vec<String> = r.values.iter().map(name).collect();
        let (top, width) = (ui.cursor().min, ui.available_width());
        let room = Rect::from_min_size(top, vec2(width - SEND_ROOM, f32::INFINITY));
        let chips = ui.scope_builder(UiBuilder::new().max_rect(room), |ui| {
            pick_specs(ui, &specs, &names, self.tone, self.pal)
        });
        if let Some((_, value)) = chips.inner.and_then(|at| r.values.get(at)) {
            ui.data_mut(|d| d.insert_temp(id, *value));
            ui.ctx().request_repaint();
        }
        // At the end of the line of the values, in the middle of its height.
        let line = Rect::from_min_max(
            top,
            top + vec2(width - PAD_X, chips.response.rect.height() - PICK_BOTTOM),
        );
        let ready = chosen.filter(|_| r.enabled);
        let layout = Layout::right_to_left(Align::Center);
        let send = ui.scope_builder(UiBuilder::new().max_rect(line).layout(layout), |ui| {
            btn(ui, SEND, BtnKind::Primary, true, ready.is_some(), self.pal)
        });
        ui.ctx().accesskit_node_builder(send.inner.id, |node| {
            node.set_label(format!("{SEND} {}", r.title));
        });
        let asked = ready
            .filter(|_| send.inner.clicked())
            .map(UnreadIntent::Send);
        if asked.is_some() {
            // It is not the value of the device: nothing stays marked.
            ui.data_mut(|d| d.remove::<Sending>(id));
        }
        status(ui, &r.line, self);
        asked
    }

    /// The row that keeps in the mouse what it has, where there is something to keep.
    pub(super) fn keep(
        &self,
        ui: &mut Ui,
        core: &AppCore,
        device: &Shown,
        now: &Now,
        svgs: &mut Svgs,
    ) -> Option<Intent> {
        let state = core.input_devices.unread_state(self.device);
        let (can, line) = keep_row(device, state, now)?;
        let mut asked = false;
        group_title(ui, KEEP_TITLE, self.pal);
        group(ui, self.pal, |ui| {
            let sub = keep_sub(device);
            let spec = plain("Keep these changes", Some(&sub), None);
            row_with(ui, svgs, &spec, self.pal, |ui| {
                asked = btn(ui, KEEP, BtnKind::Plain, true, can, self.pal).clicked();
            });
            status(ui, &line, self);
        });
        asked.then_some(Intent::Unread(self.device, UnreadIntent::AskKeep))
    }
}
