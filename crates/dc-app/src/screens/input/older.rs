//! The choice between copies of what the keys did that were made under another name, and the layers of a keyboard
//! (design/mock/inputs.js `older` and `layerPick`).

use dc_api::input_devices::KeyCopyChoice;
use egui::{Rect, Sense, Ui, UiBuilder, WidgetInfo, WidgetType, vec2};

use super::{Page, plain};
use crate::paint::svg::Svgs;
use crate::screens::Intent;
use crate::screens::sony_touch::write_line;
use crate::theme::size::ROW_PAD_X;
use crate::theme::text::BANNER;
use crate::view::input::OlderCopies;
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::chips::{ChipSpec, chips_left};
use crate::widgets::galley;
use crate::widgets::group::{group, group_title, not_a_row};
use crate::widgets::row::row_with;
use crate::widgets::seg::{GalaxySeg, seg_galaxy};

/// `.in-older`: the space over its text, and under it.
const OLDER_PAD: (f32, f32) = (14.0, 6.0);

impl Page<'_> {
    /// The card with the copies. No button is the first choice: they look the same.
    pub(super) fn older(
        &self,
        ui: &mut Ui,
        older: Option<&OlderCopies>,
        svgs: &mut Svgs,
    ) -> Option<Intent> {
        let older = older?;
        let pal = self.pal;
        let mut chosen = None;
        group_title(ui, "Which ones are the original?", pal);
        group(ui, pal, |ui| {
            let width = ui.available_width();
            let text = galley(
                ui,
                &older.text,
                BANNER,
                pal.text_2a,
                width - 2.0 * ROW_PAD_X,
            );
            let size = vec2(width, OLDER_PAD.0 + text.size().y + OLDER_PAD.1);
            let (area, response) = ui.allocate_exact_size(size, Sense::hover());
            not_a_row(ui);
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text.text()));
            let at = area.min + vec2(ROW_PAD_X, OLDER_PAD.0);
            ui.painter().galley(at, text, pal.text_2a);
            let mut choice = |ui: &mut Ui, title: &str, sub: &str, label: &str| {
                let mut clicked = false;
                row_with(ui, svgs, &plain(title, Some(sub), None), pal, |ui| {
                    let button = btn(ui, label, BtnKind::Plain, true, older.enabled, pal);
                    let name = format!("{label}: {title}");
                    ui.ctx()
                        .accesskit_node_builder(button.id, |node| node.set_label(name));
                    clicked = button.clicked();
                });
                clicked
            };
            for (id, title, sub) in &older.copies {
                if choice(ui, title, sub, "Use this copy") {
                    chosen = Some(KeyCopyChoice::Older(*id));
                }
            }
            let sub = "A new copy is made of what they do now";
            if choice(ui, "As they are now", sub, "Use these") {
                chosen = Some(KeyCopyChoice::New);
            }
            write_line::<KeyCopyChoice>(ui, &older.line, None, pal);
        });
        chosen.map(|choice| Intent::ChooseKeyCopy(self.device, choice))
    }

    /// `.in-cats`: a strip of parts inside a card, which breaks into lines; the part that was clicked.
    pub(super) fn strip(&self, ui: &mut Ui, labels: &[&str], on: Option<usize>) -> Option<usize> {
        let look = GalaxySeg {
            pending: None,
            tone: self.tone,
            wrap: true,
        };
        in_cats(ui, (0.0, 12.0), |ui| {
            seg_galaxy(ui, labels, on, true, look, self.pal)
        })
    }

    /// `.in-cats .chips`: the same as chips.
    pub(super) fn chips(&self, ui: &mut Ui, labels: &[&str], on: Option<usize>) -> Option<usize> {
        self.chips_if(ui, labels, on, true)
    }

    /// The same, which may not be clicked now.
    pub(super) fn chips_if(
        &self,
        ui: &mut Ui,
        labels: &[&str],
        on: Option<usize>,
        enabled: bool,
    ) -> Option<usize> {
        self.chips_from(ui, (0.0, 12.0), labels, on, enabled)
    }

    /// The same directly below its row (`padding-top:0`).
    pub(super) fn chips_below(
        &self,
        ui: &mut Ui,
        labels: &[&str],
        on: usize,
        enabled: bool,
    ) -> Option<usize> {
        self.chips_from(ui, (0.0, 0.0), labels, Some(on), enabled)
    }

    /// The same with a space of its own at the left and over it.
    pub(super) fn chips_from(
        &self,
        ui: &mut Ui,
        space: (f32, f32),
        labels: &[&str],
        on: Option<usize>,
        enabled: bool,
    ) -> Option<usize> {
        let all: Vec<ChipSpec<'_>> = labels
            .iter()
            .enumerate()
            .map(|(i, label)| ChipSpec {
                label,
                on: on == Some(i),
                pending: false,
                enabled,
                dot: None,
            })
            .collect();
        in_cats(ui, space, |ui| chips_left(ui, &all, self.tone, self.pal))
    }
}

fn in_cats<R>(ui: &mut Ui, (left, top): (f32, f32), add: impl FnOnce(&mut Ui) -> R) -> R {
    let width = ui.available_width();
    let top_left = ui.cursor().min + vec2(ROW_PAD_X + left, top);
    let room = vec2(width - 2.0 * ROW_PAD_X - left, f32::INFINITY);
    let mut inner = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_size(top_left, room))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let drawn = add(&mut inner);
    let used = inner.min_rect().height();
    ui.allocate_exact_size(vec2(width, top + used + 12.0), Sense::hover());
    not_a_row(ui);
    drawn
}
