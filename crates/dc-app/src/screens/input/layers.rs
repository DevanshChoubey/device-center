//! Keys that lead to another layer, and tap and hold (design/mock/layer-keys.js, `body` and `note`).

use dc_api::input_devices::KeyChange;
use egui::{Frame, Margin, Ui};

use super::{Page, plain};
use crate::paint::svg::Svgs;
use crate::screens::sony_touch::pick_specs;
use crate::view::input::{ActionKind, ChosenKey, KeysView};
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::chips::ChipSpec;
use crate::widgets::row::row_with;
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};

/// `margin: 0 16px`.
const INSET: i8 = 16;

impl Page<'_> {
    /// What to know before the key is changed.
    pub(super) fn layer_notes(&self, ui: &mut Ui, view: &KeysView, svgs: &mut Svgs) {
        // Inside the card.
        let inset = Frame::new().inner_margin(Margin::symmetric(INSET, 0));
        for (title, text) in &view.layer_notes {
            inset.show(ui, |ui| {
                banner(ui, BannerKind::Info, title, text, svgs, self.pal);
            });
        }
    }

    /// The parts of "Layers" or of "Tap and hold": the change that was clicked.
    pub(super) fn layer_parts(
        &self,
        ui: &mut Ui,
        view: &KeysView,
        chosen: &ChosenKey,
        kind: ActionKind,
        svgs: &mut Svgs,
    ) -> Option<KeyChange> {
        let mut picked = None;
        for part in view.layer_parts(kind) {
            if let Some(text) = &part.busy {
                let line = StatusLine {
                    text,
                    error: true,
                    spinning: false,
                    retry: Retry::None,
                };
                status_line_in_card(ui, &line, self.pal);
            }
            if let Some((title, sub, value)) = &part.row {
                let row = plain(title, Some(sub), value.as_deref());
                row_with(ui, svgs, &row, self.pal, |_| {});
            }
            if part.chips.is_empty() {
                continue;
            }
            // Two parts have the same labels: a name says all of it.
            let names: Vec<String> = part
                .chips
                .iter()
                .map(|(chip, _)| format!("{}: {}", chosen.name, chip.whole()))
                .collect();
            let specs: Vec<ChipSpec<'_>> = part
                .chips
                .iter()
                .map(|(chip, can)| ChipSpec {
                    label: &chip.label,
                    on: chip.on,
                    pending: chip.pending,
                    enabled: *can || chip.on && view.enabled,
                    dot: None,
                })
                .collect();
            let clicked = pick_specs(ui, &specs, &names, self.tone, self.pal);
            let clicked = clicked.and_then(|i| part.chips.get(i));
            picked = clicked
                .filter(|(chip, can)| *can && !chip.on)
                .map(|(chip, _)| chip.change)
                .or(picked);
        }
        picked
    }
}
