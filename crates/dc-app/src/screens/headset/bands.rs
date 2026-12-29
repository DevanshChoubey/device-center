//! Draws the ten bands of a headset that never tells them, with one button for all of them (design/mock/try-it.js, `send-bands*`, approved
//! 2026-12-29 by the coordinator, under the owner's delegation).

use dc_api::headsets::{HEADSET_BAND_LIMIT, HeadsetUnread, headset_gain};
use egui::Ui;

use super::super::input::plain;
use super::super::input::unread::{Sends, status};
use crate::paint::svg::Svgs;
use crate::view::headset::{BANDS_GROUP, BANDS_SUB, BANDS_TITLE, SentBands};
use crate::view::input::unread::SEND;
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{row, row_with};
use crate::widgets::slider::{RangeOutcome, range_in_words, slider_under_row};

impl Sends<'_> {
    /// The group. Moving a slider only moves it; the button returns all ten to be sent.
    pub(super) fn bands(
        &self,
        ui: &mut Ui,
        bands: &SentBands,
        svgs: &mut Svgs,
    ) -> Option<HeadsetUnread> {
        let id = self.id.with("ten bands");
        let mut gains: [i8; 10] = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        let mut asked = false;
        group_title(ui, BANDS_GROUP, self.pal);
        group(ui, self.pal, |ui| {
            let spec = plain(BANDS_TITLE, Some(BANDS_SUB), None);
            row_with(ui, svgs, &spec, self.pal, |ui| {
                let send = btn(ui, SEND, BtnKind::Primary, true, bands.enabled, self.pal);
                ui.ctx().accesskit_node_builder(send.id, |node| {
                    node.set_label("Send the ten bands");
                });
                asked = send.clicked();
            });
            status(ui, &bands.line, self.pal);
            for (title, gain) in bands.titles.iter().zip(&mut gains) {
                let words = format!("{} dB", headset_gain(*gain));
                row(ui, svgs, &plain(title, None, Some(&words)), self.pal);
                let range = (*gain, -HEADSET_BAND_LIMIT, HEADSET_BAND_LIMIT);
                let moved = slider_under_row(ui, |ui| {
                    range_in_words(ui, range, &words, bands.enabled, self.pal)
                });
                match moved {
                    RangeOutcome::Dragging(to) | RangeOutcome::Released(to) => *gain = to,
                    RangeOutcome::Idle => {}
                }
            }
        });
        ui.data_mut(|d| d.insert_temp(id, gains));
        asked.then_some(HeadsetUnread::Bands(gains))
    }
}
