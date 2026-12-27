//! Draws "Send" and "Keep in the mouse" (design/mock/try-it.js, approved 2026-12-26 by the coordinator, under the owner's delegation).

use dc_api::input_devices::{Colour, LiveLights, LiveZone, Sending, live_lights_line};
use egui::{Align, Color32, Id, Layout, Rect, Ui, UiBuilder, vec2};

use super::super::sony_touch::pick_specs;
use super::light::{Picked, Picker};
use super::{Intent, Page, notice, plain};
use crate::paint::svg::Svgs;
use crate::theme::size::CHECK_ACTIONS_GAP;
use crate::theme::tokens::Palette;
use crate::view::input::Shown;
use crate::view::input::unread::{
    KEEP, KEEP_TITLE, SEND, UnreadIntent, UnreadLine, UnreadPage, UnreadRow, UnreadState, keep_row,
    keep_sub,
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

fn status(ui: &mut Ui, line: &UnreadLine, pal: &Palette) {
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
    status_line_in_card(ui, &line, pal);
}

/// Draws the rows of a device that never says how it is set: a mouse, or a headset.
pub(crate) struct Sends<'a> {
    /// What the ids of its rows are made of.
    pub(crate) id: Id,
    /// The tone of the device.
    pub(crate) tone: Color32,
    /// The colours.
    pub(crate) pal: &'a Palette,
}

impl Sends<'_> {
    /// The rows. Returns what is to be sent.
    pub(crate) fn rows<T: Copy + PartialEq + Send + Sync + 'static>(
        &self,
        ui: &mut Ui,
        page: &UnreadPage<T>,
        svgs: &mut Svgs,
    ) -> Option<T> {
        notice(ui, &page.banner, svgs, self.pal);
        let mut asked = None;
        for r in &page.rows {
            group_title(ui, r.group, self.pal);
            group(ui, self.pal, |ui| {
                asked = self.row(ui, r, svgs).or(asked);
            });
        }
        asked
    }

    /// One of them: the values, and a button that sends the chosen one. Nothing is sent by choosing.
    fn row<T: Copy + PartialEq + Send + Sync + 'static>(
        &self,
        ui: &mut Ui,
        r: &UnreadRow<T>,
        svgs: &mut Svgs,
    ) -> Option<T> {
        let id: Id = self.id.with(("send", r.title));
        let chosen: Option<T> = ui.data(|d| d.get_temp(id)).filter(|_| r.waits.is_none());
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
        let name = |v: &(String, T)| format!("{}: {}", r.title, v.0);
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
        let asked = ready.filter(|_| send.inner.clicked());
        if asked.is_some() {
            // It is not the value of the device: nothing stays marked.
            ui.data_mut(|d| d.remove::<T>(id));
        }
        status(ui, &r.line, self.pal);
        asked
    }

    /// The target is a choice for the next Send. No zone reports its colour.
    fn zone(&self, ui: &mut Ui, zone: LiveZone, enabled: bool) -> Option<LiveZone> {
        let zones = [
            (LiveZone::All, "All zones"),
            (LiveZone::Top, "Top"),
            (LiveZone::Middle, "Middle"),
            (LiveZone::Bottom, "Bottom"),
        ];
        let specs = zones.map(|(target, label)| ChipSpec {
            label,
            on: zone == target,
            enabled,
            pending: false,
            dot: None,
        });
        let names = zones.map(|(_, label)| format!("Zone: {label}"));
        let at = pick_specs(ui, &specs, &names, self.tone, self.pal)?;
        zones.get(at).map(|(target, _)| *target)
    }

    /// The swatches and RGB editor only fill in a draft. Even "Use it" still needs Send.
    fn lighting(&self, ui: &mut Ui, enabled: bool, svgs: &mut Svgs) -> Option<LiveLights> {
        const OFF: Colour = Colour { r: 0, g: 0, b: 0 };
        let id = self.id.with("lighting");
        let editor = id.with("custom");
        let (mut zone, mut choice): (LiveZone, Option<LiveLights>) =
            ui.data(|d| d.get_temp(id)).unwrap_or((LiveZone::All, None));
        let sub = "Changes are temporary. The mouse does not report its colours.";
        row(ui, svgs, &plain("RGB lighting", Some(sub), None), self.pal);
        let now = match choice {
            Some(LiveLights::Colour { colour, .. }) => Some(colour),
            Some(LiveLights::Rainbow) | None => None,
        };
        if let Some(target) = self.zone(ui, zone, enabled) {
            zone = target;
            choice = now.map(|colour| LiveLights::Colour { zone, colour });
        }
        let picker = Picker {
            tone: self.tone,
            pal: self.pal,
            now,
            waits: None,
            off: Some(now == Some(OFF)),
            enabled,
        };
        if let Some(picked) = picker.show(ui, editor) {
            let colour = match picked {
                Picked::Colour(c) => c,
                Picked::Off => OFF,
            };
            choice = Some(LiveLights::Colour { zone, colour });
            ui.data_mut(|d| d.remove::<Colour>(editor));
        }
        let editing = ui.data(|d| d.get_temp::<Colour>(editor)).is_some();
        let ready = choice.filter(|_| enabled && !editing);
        let sub = ready.map(live_lights_line);
        let title = if ready.is_some() {
            "Ready to send"
        } else {
            "Choose a colour or Rainbow"
        };
        let mut asked = None;
        row_with(
            ui,
            svgs,
            &plain(title, sub.as_deref(), None),
            self.pal,
            |ui| {
                let send = btn(ui, SEND, BtnKind::Primary, true, ready.is_some(), self.pal);
                ui.ctx()
                    .accesskit_node_builder(send.id, |node| node.set_label("Send lighting"));
                if send.clicked() {
                    asked = ready;
                    choice = None;
                }
                if btn(ui, "Rainbow", BtnKind::Plain, true, enabled, self.pal).clicked() {
                    zone = LiveZone::All;
                    choice = Some(LiveLights::Rainbow);
                    ui.data_mut(|d| d.remove::<Colour>(editor));
                }
            },
        );
        ui.data_mut(|d| d.insert_temp(id, (zone, choice)));
        asked
    }

    /// The group with the button that keeps in the device what it has. Returns whether it was clicked; it opens a dialog.
    pub(crate) fn keep(
        &self,
        ui: &mut Ui,
        title: &str,
        sub: &str,
        (can, line): (bool, &UnreadLine),
        svgs: &mut Svgs,
    ) -> bool {
        let mut asked = false;
        group_title(ui, title, self.pal);
        group(ui, self.pal, |ui| {
            let spec = plain("Keep these changes", Some(sub), None);
            row_with(ui, svgs, &spec, self.pal, |ui| {
                asked = btn(ui, KEEP, BtnKind::Plain, true, can, self.pal).clicked();
            });
            status(ui, line, self.pal);
        });
        asked
    }
}

impl Page<'_> {
    fn sends(&self) -> Sends<'_> {
        Sends {
            id: self.id,
            tone: self.tone,
            pal: self.pal,
        }
    }

    /// The rows of a device that never says how it is set.
    pub(super) fn unread(
        &self,
        ui: &mut Ui,
        page: &UnreadPage,
        svgs: &mut Svgs,
    ) -> Option<UnreadIntent> {
        self.sends().rows(ui, page, svgs).map(UnreadIntent::Send)
    }

    /// Lights that cannot be read back go alongside the settings that can.
    pub(super) fn live_lights(
        &self,
        ui: &mut Ui,
        lights: Option<(bool, UnreadLine)>,
        svgs: &mut Svgs,
    ) -> Option<Intent> {
        let (enabled, line) = lights?;
        let mut asked = None;
        group_title(ui, "Lighting", self.pal);
        group(ui, self.pal, |ui| {
            asked = self.sends().lighting(ui, enabled, svgs);
            status(ui, &line, self.pal);
        });
        let send = UnreadIntent::Send(Sending::Lights(asked?));
        Some(Intent::Unread(self.device, send))
    }

    /// The row that keeps in the mouse what it has, where there is something to keep.
    pub(super) fn keep(
        &self,
        ui: &mut Ui,
        state: UnreadState<'_>,
        device: &Shown,
        now: &Now,
        svgs: &mut Svgs,
    ) -> Option<Intent> {
        let (can, line) = keep_row(device, state, now)?;
        let asked = (self.sends()).keep(ui, KEEP_TITLE, &keep_sub(device), (can, &line), svgs);
        asked.then_some(Intent::Unread(self.device, UnreadIntent::AskKeep))
    }
}
