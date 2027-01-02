//! Draws the page of the colour of each key (design/mock/key-colours.js, approved 2026-12-29 by the coordinator, under the owner's delegation).

use egui::{Align, Layout, Sense, Ui, UiBuilder, vec2};

use super::super::headphones::footnote_of;
use super::super::sony_touch::{note_line, write_line};
use super::keys::{Cell, back_icon};
use super::light::{Picked as Swatch, Picker, ink};
use super::{Intent, Page, notice, opened, page_of, plain};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::route::{InputSub, Route};
use crate::theme::size::ROW_PAD_X;
use crate::theme::text::ROW_SUB;
use crate::theme::tokens::Palette;
use crate::view::headset::Banner;
use crate::view::input::key_colours::{
    BRIGHTNESS, BrightnessView, CANCEL, COLOUR_OF_EACH_KEY, COLOURS_HEAD, ColourStep, ColoursView,
    LEVELS, NotSent, ON_THE_KEYBOARD, PUT_KEYS_IN, SAVE, ZONES, ZonesView, colours_line,
    colours_page,
};
use crate::view::input::{self, Drawing, Picked, Shown};
use crate::view::time::Now;
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::galley;
use crate::widgets::group::{group, group_title, not_a_row};
use crate::widgets::row::{RowSpec, row, row_with};

/// `.in-foot`.
const FOOT: f32 = 54.0;
/// What its two buttons take.
const BUTTONS: f32 = 170.0;

impl Page<'_> {
    /// The row on the page of the keyboard, once it said its colours.
    pub(super) fn colours_row(
        &self,
        ui: &mut Ui,
        core: &AppCore,
        svgs: &mut Svgs,
    ) -> Option<Intent> {
        let now = core.input_devices.key_colours(self.device)?;
        let line = colours_line(&now);
        let mut clicked = false;
        group_title(ui, COLOURS_HEAD, self.pal);
        group(ui, self.pal, |ui| {
            let spec = RowSpec {
                chevron: true,
                ..plain(COLOUR_OF_EACH_KEY, Some(&line), None)
            };
            clicked = row(ui, svgs, &spec, self.pal).clicked();
        });
        clicked.then_some(Intent::Go(Route::Input(self.device, InputSub::Colours)))
    }

    fn coloured_board(&self, ui: &mut Ui, view: &ColoursView) {
        let opens = self.choose(ui, &view.choice);
        let cells: Vec<Cell<'_>> = (view.keys.iter())
            .map(|k| Cell {
                position: k.position,
                label: k.label.clone(),
                cap: &k.cap,
                below: None,
                under: k.colour.map(ink),
                changed: false,
                pending: k.pending,
                // The mock marks no key while all are chosen.
                on: k.on && view.choice.now != Picked::All,
            })
            .collect();
        let picked = match &view.drawing {
            Drawing::Board(board) => self.board(ui, board, &cells),
            // Only a mouse has a list.
            Drawing::List(_) => None,
        };
        let clicks = picked.and_then(|key| view.choice.click(key));
        if let Some(picks) = opens.or(clicks) {
            ui.data_mut(|d| d.insert_temp(self.id.with("picks"), picks));
            ui.ctx().request_repaint();
        }
        self.remember(ui, picked.filter(|_| view.choice.now == Picked::One));
        self.legend(ui, Some(&view.count), &view.hint);
    }

    /// What the chosen keys have, and the colours for them.
    fn chosen_colour(
        &self,
        ui: &mut Ui,
        view: &ColoursView,
        svgs: &mut Svgs,
    ) -> Option<ColourStep> {
        let (words, back) = &view.back;
        let icon = back_icon(ui, svgs, self.pal, back.is_some());
        let mut clicked = false;
        let spec = plain(&view.now, view.sub.as_deref(), None);
        row_with(ui, svgs, &spec, self.pal, |ui| {
            clicked = self.back_button(ui, words, back.is_some(), &icon);
        });
        let swatches = Picker {
            tone: self.tone,
            pal: self.pal,
            title: "Colour",
            now: view.colour,
            waits: None,
            off: None,
            enabled: view.enabled,
        };
        let picked = match swatches.show(ui, self.id.with("key colour")) {
            Some(Swatch::Colour(colour)) => Some(view.pick(colour)),
            Some(Swatch::Off) | None => None,
        };
        back.clone().filter(|_| clicked).or(picked)
    }

    fn brightness(
        &self,
        ui: &mut Ui,
        view: &BrightnessView,
        svgs: &mut Svgs,
    ) -> Option<ColourStep> {
        let mut step = None;
        let spec = plain(&view.now, None, None);
        row_with(ui, svgs, &spec, self.pal, |ui| {
            if let Some(old) = view.back
                && btn(
                    ui,
                    "Put it back",
                    BtnKind::Plain,
                    true,
                    view.enabled,
                    self.pal,
                )
                .clicked()
            {
                step = Some(ColourStep::Brightness(old));
            }
        });
        note_line(ui, &view.note, self.pal);
        let labels: Vec<&str> = LEVELS.iter().map(|(words, _)| *words).collect();
        if let Some(clicked) = self.chips_from(ui, (0.0, 0.0), &labels, view.on, view.enabled)
            && let Some((_, level)) = LEVELS.get(clicked)
        {
            step = Some(ColourStep::Brightness(*level));
        }
        let again = write_line(ui, &view.line, None, self.pal);
        step.or(again)
    }

    /// "Zones": the keys of each, what each shows, and whether the keyboard shows them.
    fn key_zones(&self, ui: &mut Ui, view: &ZonesView, svgs: &mut Svgs) -> Option<ColourStep> {
        let mut step = None;
        let pal = self.pal;
        let spec = plain(PUT_KEYS_IN, None, None);
        row_with(ui, svgs, &spec, pal, |ui| {
            for row in view.rows.iter().rev() {
                let label = format!("Zone {}", u16::from(row.zone) + 1);
                let can = view.enabled && !view.keys.is_empty();
                if btn(ui, &label, BtnKind::Plain, true, can, pal).clicked() {
                    step = Some(ColourStep::Zone(view.keys.clone(), row.zone));
                }
            }
        });
        for row in &view.rows {
            let spec = plain(&row.title, Some(&row.sub), None);
            row_with(ui, svgs, &spec, pal, |_| {});
            let labels: Vec<&str> = row.effects.iter().map(|(_, words, _)| *words).collect();
            let on = row.effects.iter().position(|(.., on)| *on);
            if let Some(clicked) = self.chips_from(ui, (0.0, 0.0), &labels, on, view.enabled)
                && let Some((effect, ..)) = row.effects.get(clicked)
            {
                step = Some(row.with_effect(*effect));
            }
            let title = if row.zone == 0 {
                "Colour of zone 1"
            } else {
                "Colour of zone 2"
            };
            let swatches = Picker {
                tone: self.tone,
                pal,
                title,
                now: Some(row.colour),
                waits: None,
                off: None,
                enabled: view.enabled,
            };
            if let Some(Swatch::Colour(colour)) =
                swatches.show(ui, self.id.with(("zone colour", row.zone)))
            {
                step = Some(row.with_colour(colour));
            }
        }
        let (title, can_show) = view.shown;
        let spec = plain(title, None, None);
        row_with(ui, svgs, &spec, pal, |ui| {
            if can_show && btn(ui, "Show them", BtnKind::Plain, true, view.enabled, pal).clicked() {
                step = Some(ColourStep::ShowZones);
            }
            if view.back
                && btn(
                    ui,
                    "Put the zones back",
                    BtnKind::Plain,
                    true,
                    view.enabled,
                    pal,
                )
                .clicked()
            {
                step = Some(ColourStep::ZonesBack);
            }
        });
        let again = write_line(ui, &view.line, None, pal);
        step.or(again)
    }

    /// `.in-foot`: what is chosen and not sent, with "Cancel" and "Save".
    fn not_sent(&self, ui: &mut Ui, r: &NotSent) -> Option<ColourStep> {
        let room = ui.available_width() - 2.0 * ROW_PAD_X - BUTTONS;
        let text = galley(ui, &r.text, ROW_SUB, self.pal.text_2a, room);
        let height = FOOT.max(text.size().y + 20.0);
        let (area, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        not_a_row(ui);
        let words = r.text.clone();
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Label, true, words.clone())
        });
        let inner = area.shrink2(vec2(ROW_PAD_X, 0.0));
        let at = egui::pos2(inner.left(), inner.center().y - text.size().y / 2.0);
        ui.painter().galley(at, text, self.pal.text_2a);
        let mut right = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::right_to_left(Align::Center)),
        );
        right.spacing_mut().item_spacing.x = 8.0;
        let pal = self.pal;
        let save = btn(&mut right, SAVE, BtnKind::Primary, true, r.enabled, pal).clicked();
        let cancel = btn(&mut right, CANCEL, BtnKind::Plain, true, r.enabled, pal).clicked();
        if save {
            return Some(ColourStep::Save);
        }
        cancel.then_some(ColourStep::Cancel)
    }
}

/// Draws the page. Returns what a click asks for.
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &Shown,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (at, tz) = core.now();
    let now = Now { at, tz };
    let (id, hub) = (device.peripheral.id, &core.input_devices);
    let name = input::name(device);
    let draw = page_of(core, device, &name, pal);
    if let Some(note) = input::keys_banner(device, &now) {
        notice(ui, &note, svgs, pal);
    }
    let (colours, keys) = (hub.key_colours(id), device.keys.as_ref());
    let Some((colours, keys)) = colours.zip(keys) else {
        let note = Banner {
            warn: false,
            title: "The colours are not read.".to_owned(),
            text: "Connect the keyboard, then open its page.".to_owned(),
        };
        notice(ui, &note, svgs, pal);
        return None;
    };
    let state = hub.colour_state(id);
    let view = colours_page(device, keys, &colours, state, opened(ui, &draw), &now);
    let mut step = None;
    group_title(ui, COLOUR_OF_EACH_KEY, pal);
    group(ui, pal, |ui| draw.coloured_board(ui, &view));
    group_title(ui, &view.title, pal);
    group(ui, pal, |ui| step = draw.chosen_colour(ui, &view, svgs));
    if let Some(r) = &view.not_sent {
        ui.add_space(12.0);
        group(ui, pal, |ui| {
            let asked = draw.not_sent(ui, r);
            let again = write_line(ui, &view.line, view.retry.as_ref(), pal);
            step = asked.or(again).or(step.take());
        });
    }
    if let Some(r) = &view.shown {
        group_title(ui, ON_THE_KEYBOARD, pal);
        group(ui, pal, |ui| {
            let spec = plain(r.title, Some(r.sub), None);
            let mut clicked = false;
            row_with(ui, svgs, &spec, pal, |ui| {
                if let Some((label, _)) = &r.button {
                    clicked = btn(ui, label, BtnKind::Plain, true, r.enabled, pal).clicked();
                }
            });
            let again = write_line(ui, &r.line, r.retry.as_ref(), pal);
            let does = r.button.as_ref().map(|(_, does)| does.clone());
            step = does.filter(|_| clicked).or(again).or(step.take());
        });
    }
    if let Some(light) = &view.brightness {
        group_title(ui, BRIGHTNESS, pal);
        group(ui, pal, |ui| {
            let asked = draw.brightness(ui, light, svgs);
            step = asked.or(step.take());
        });
    }
    if let Some(zones) = &view.zones {
        group_title(ui, ZONES, pal);
        group(ui, pal, |ui| {
            let asked = draw.key_zones(ui, zones, svgs);
            step = asked.or(step.take());
        });
        footnote_of(ui, &zones.footnote, pal);
    }
    footnote_of(ui, &view.footnote, pal);
    step.map(|step| Intent::KeyColours(id, step))
}
