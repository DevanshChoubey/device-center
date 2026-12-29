//! Several keys at once on one key (design/mock/layer-keys.js, `several`). What is chosen and not sent is only the page's own, in egui's memory.

use dc_api::input_devices::KeyRequest;
use egui::{Align, Layout, Ui};

use super::jobs::foot;
use super::{Page, plain};
use crate::paint::svg::Svgs;
use crate::screens::sony_touch::pick_specs;
use crate::theme::text::ROW_SUB;
use crate::view::input::{ChosenKey, KeysView, TogetherDraft};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::chips::ChipSpec;
use crate::widgets::galley;
use crate::widgets::row::row_with;

/// Where the page keeps what is chosen.
const DRAFT: &str = "together";

impl Page<'_> {
    pub(super) fn together(
        &self,
        ui: &mut Ui,
        view: &KeysView,
        chosen: &ChosenKey,
        svgs: &mut Svgs,
    ) -> Option<KeyRequest> {
        let pal = self.pal;
        let draft = ui.data(|d| d.get_temp::<TogetherDraft>(self.id.with(DRAFT)));
        let parts = view.together(draft)?;
        let mut next = None;
        row_with(ui, svgs, &plain("Held", Some(parts.sub), None), pal, |_| {});
        next = self.parts(ui, chosen, &parts.held).or(next);
        row_with(ui, svgs, &plain("Together with", None, None), pal, |_| {});
        let lists: Vec<&str> = parts.lists.iter().map(|(l, ..)| l.as_str()).collect();
        let open = parts.lists.iter().position(|(_, on, _)| *on);
        let list = self.strip(ui, &lists, open);
        next = list.and_then(|i| parts.lists.get(i)?.2).or(next);
        next = self.parts(ui, chosen, &parts.keys).or(next);
        if let Some(draft) = next {
            ui.data_mut(|d| d.insert_temp(self.id.with(DRAFT), draft));
            ui.ctx().request_repaint();
        }
        let mut clicked = false;
        foot(ui, |ui| {
            let can = parts.use_it.is_some();
            clicked = btn(ui, "Use it", BtnKind::Primary, true, can, pal).clicked();
            let room = (ui.available_width() - 8.0).max(0.0);
            let text = galley(ui, &parts.line, ROW_SUB, pal.text_2a, room);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.label(text);
            });
        });
        parts.use_it.filter(|_| clicked)
    }

    /// Choices as chips: what a click makes of the draft.
    fn parts(
        &self,
        ui: &mut Ui,
        chosen: &ChosenKey,
        parts: &[(String, bool, Option<TogetherDraft>)],
    ) -> Option<TogetherDraft> {
        let names: Vec<String> = parts
            .iter()
            .map(|(label, ..)| format!("{}, together: {label}", chosen.name))
            .collect();
        let specs: Vec<ChipSpec<'_>> = parts
            .iter()
            .map(|(label, on, to)| ChipSpec {
                label,
                on: *on,
                pending: false,
                enabled: to.is_some(),
                dot: None,
            })
            .collect();
        let picked = pick_specs(ui, &specs, &names, self.tone, self.pal)?;
        parts.get(picked)?.2
    }
}
