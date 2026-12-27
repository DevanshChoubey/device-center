//! Draws the knobs, the layout options and the times of a keyboard (design/mock/try-it.js, "Nine settings", approved 2026-12-26 by the
//! coordinator, under the owner's delegation).

use dc_api::input_devices::{Extra, KeyPosition};
use egui::Ui;

use super::super::headphones::footnote_of;
use super::super::kit::draw_row;
use super::super::sony_touch::{pick_specs, write_line};
use super::keys::back_icon;
use super::{Intent, Page, notice, page_of, plain};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::route::{InputSub, Route};
use crate::theme::tokens::Palette;
use crate::view::headset::Banner;
use crate::view::input::extras::{
    ChosenKnob, ExtraAsk, ExtraRow, KEEPS, KEEPS_KEYS, KNOBS, KnobsPage, LeaveStep, OWN_KEYS,
    PUT_BACK, SWITCH, WHAT_KEYS_DO, WHAT_KNOBS_DO, extra_groups, knobs_line, knobs_page,
    own_keys_line,
};
use crate::view::input::{self, KeyCell, Shown};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::chips::ChipSpec;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row, row_with};

impl Page<'_> {
    /// The groups on the page of the device.
    pub(super) fn extras(&self, ui: &mut Ui, core: &AppCore, svgs: &mut Svgs) -> Option<Intent> {
        let hub = &core.input_devices;
        let extras = hub.extras(self.device)?;
        let mut asked = None;
        if let Some(line) = knobs_line(&extras) {
            group_title(ui, KNOBS, self.pal);
            group(ui, self.pal, |ui| {
                let spec = RowSpec {
                    chevron: true,
                    ..plain(WHAT_KNOBS_DO, Some(&line), None)
                };
                if row(ui, svgs, &spec, self.pal).clicked() {
                    asked = Some(Intent::Go(Route::Input(self.device, InputSub::Knobs)));
                }
            });
        }
        if let Some(line) = own_keys_line(&extras) {
            group_title(ui, OWN_KEYS, self.pal);
            group(ui, self.pal, |ui| {
                let spec = RowSpec {
                    chevron: true,
                    ..plain(WHAT_KEYS_DO, Some(&line), None)
                };
                if row(ui, svgs, &spec, self.pal).clicked() {
                    asked = Some(Intent::Go(Route::Input(self.device, InputSub::OwnKeys)));
                }
            });
        }
        for g in extra_groups(&extras, hub.extra_state(self.device)) {
            group_title(ui, g.title, self.pal);
            group(ui, self.pal, |ui| {
                for r in &g.rows {
                    let ask = if let ExtraRow::Place { .. } = r {
                        self.place(ui, r, svgs)
                    } else {
                        let ask = self.extra_row(ui, r, svgs);
                        ask.map(|a| Intent::Extra(self.device, a))
                    };
                    asked = ask.or(asked.take());
                }
            });
        }
        asked
    }

    /// One of its computers, with the button that asks before the device goes there.
    fn place(&self, ui: &mut Ui, r: &ExtraRow, svgs: &mut Svgs) -> Option<Intent> {
        let ExtraRow::Place {
            title,
            sub,
            to,
            here,
            enabled,
            line,
        } = r
        else {
            return None;
        };
        let mut clicked = false;
        let spec = plain(title, Some(sub), here.then_some("In use"));
        if to.is_some() {
            row_with(ui, svgs, &spec, self.pal, |ui| {
                let button = btn(ui, SWITCH, BtnKind::Plain, true, *enabled, self.pal);
                ui.ctx().accesskit_node_builder(button.id, |node| {
                    node.set_label(format!("{SWITCH} {title}"));
                });
                clicked = button.clicked();
            });
        } else {
            row(ui, svgs, &spec, self.pal);
        }
        let _ = write_line::<ExtraAsk>(ui, line, None, self.pal);
        let ask = to.filter(|_| clicked).map(LeaveStep::Ask)?;
        Some(Intent::Leave(self.device, ask))
    }

    fn extra_row(&self, ui: &mut Ui, r: &ExtraRow, svgs: &mut Svgs) -> Option<ExtraAsk> {
        match r {
            // Drawn by itself.
            ExtraRow::Place { .. } => None,
            ExtraRow::Kit(r) => draw_row(ui, (self.name, self.tone), r, svgs, self.pal),
            ExtraRow::Back {
                title,
                sub,
                ask,
                enabled,
            } => {
                let mut clicked = false;
                ui.push_id(sub, |ui| {
                    row_with(ui, svgs, &plain(title, Some(sub), None), self.pal, |ui| {
                        let button = btn(ui, PUT_BACK, BtnKind::Plain, true, *enabled, self.pal);
                        clicked = button.clicked();
                    });
                });
                clicked.then_some(*ask)
            }
        }
    }

    fn knob_list(&self, ui: &mut Ui, page: &KnobsPage) {
        // The place in the list stands for the place on a device.
        let place = |at: usize| KeyPosition(u16::try_from(at).unwrap_or(u16::MAX));
        let cells: Vec<KeyCell> = (page.cells.iter().enumerate())
            .map(|(at, cell)| KeyCell {
                position: place(at),
                name: cell.name.clone(),
                now: None,
                cap: String::new(),
                does: cell.does.clone(),
                instead: Some(cell.does.clone()),
                changed: cell.changed,
                fixed: cell.fixed,
                pending: cell.pending,
            })
            .collect();
        let open = page.chosen.as_ref().map(|c| c.name.as_str());
        let open = page
            .cells
            .iter()
            .position(|c| Some(c.name.as_str()) == open);
        if let Some(KeyPosition(at)) = self.list(ui, &cells, open.map(place))
            && let Some(cell) = page.cells.get(usize::from(at))
        {
            ui.data_mut(|d| d.insert_temp(self.id.with("knob"), cell.which));
            ui.ctx().request_repaint();
        }
    }

    fn knob(&self, ui: &mut Ui, chosen: &ChosenKnob, svgs: &mut Svgs) -> Option<ExtraAsk> {
        let mut back = false;
        let icon = back_icon(ui, svgs, self.pal, chosen.back);
        let spec = plain(&chosen.does, Some(&chosen.sub), None);
        row_with(ui, svgs, &spec, self.pal, |ui| {
            back = self.back_button(ui, super::keys::BACK, chosen.back, &icon);
        });
        let which = chosen.options.first().map(|o| match o.target {
            ExtraAsk::Set(which, _) | ExtraAsk::Back(which) => which,
        });
        let again = write_line(ui, &chosen.line, chosen.retry.as_ref(), self.pal);
        let specs: Vec<ChipSpec<'_>> = (chosen.options.iter())
            .map(|o| ChipSpec {
                label: &o.label,
                on: o.on,
                pending: o.pending,
                enabled: chosen.enabled,
                dot: None,
            })
            .collect();
        let name = |o: &crate::view::kit::Opt<ExtraAsk>| format!("{}: {}", chosen.name, o.label);
        let names: Vec<String> = chosen.options.iter().map(name).collect();
        let picked = pick_specs(ui, &specs, &names, self.tone, self.pal);
        let picked = picked.and_then(|at| chosen.options.get(at));
        let picked = picked.filter(|o| !o.on).map(|o| o.target);
        let back = which.filter(|_| back).map(ExtraAsk::Back);
        picked.or(back).or(again)
    }
}

/// Draws the page of the knobs, or of the keys that the keyboard keeps by itself (`own`).
pub fn knobs(
    ui: &mut Ui,
    core: &AppCore,
    device: &Shown,
    own: bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let id = device.peripheral.id;
    let hub = &core.input_devices;
    let name = input::name(device);
    let draw = page_of(core, device, &name, pal);
    let open: (Option<u8>, Option<Extra>) = ui.data(|d| {
        let layer = d.get_temp(draw.id.with("knob layer"));
        (layer, d.get_temp(draw.id.with("knob")))
    });
    let page = (hub.extras(id)).and_then(|e| knobs_page(&e, own, hub.extra_state(id), open));
    let Some(page) = page else {
        let note = Banner {
            warn: false,
            title: format!("The {} are not read.", if own { "keys" } else { "knobs" }),
            text: "Connect the keyboard, then open its page.".to_owned(),
        };
        notice(ui, &note, svgs, pal);
        return None;
    };
    group_title(ui, if own { WHAT_KEYS_DO } else { WHAT_KNOBS_DO }, pal);
    group(ui, pal, |ui| {
        if page.layers > 1 {
            let labels: Vec<String> = (1..=u16::from(page.layers))
                .map(|l| format!("Layer {l}"))
                .collect();
            let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
            let picked = draw.strip(ui, &labels, Some(usize::from(page.layer)));
            if let Some(layer) = picked.and_then(|l| u8::try_from(l).ok()) {
                ui.data_mut(|d| d.insert_temp(draw.id.with("knob layer"), layer));
                ui.ctx().request_repaint();
            }
        }
        draw.knob_list(ui, &page);
    });
    let mut asked = None;
    if let Some(chosen) = &page.chosen {
        group_title(ui, &chosen.name, pal);
        group(ui, pal, |ui| asked = draw.knob(ui, chosen, svgs));
    }
    footnote_of(ui, if own { KEEPS_KEYS } else { KEEPS }, pal);
    asked.map(|ask| Intent::Extra(id, ask))
}
