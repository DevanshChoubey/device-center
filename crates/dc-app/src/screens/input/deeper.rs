//! Draws the second press of a magnetic key and its guard against slips (design/mock/magnetic.js, `in-deeper*`, approved 2026-12-29 by the
//! coordinator, under the owner's delegation).

use dc_api::input_devices::{DeeperChange, KeyRequest};
use egui::{Ui, pos2};

use super::{Page, opened_key, plain};
use crate::paint::svg::Svgs;
use crate::route::{InputSub, Route};
use crate::screens::Intent;
use crate::screens::sony_touch::write_line;
use crate::theme::size::SLIDER_ROW_PAD_X;
use crate::theme::text::ROW_SUB;
use crate::view::input::{DOES_TITLE, DeeperRow, DeeperView, GUARD_TITLE};
use crate::widgets::galley;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::slider::{RangeOutcome, range_in_words, range_of_several, slider_under_row};
use crate::widgets::switch::{SwitchState, switch};

impl Page<'_> {
    /// The two groups. Returns what a click asks for.
    pub(super) fn deeper(&self, ui: &mut Ui, view: &DeeperView, svgs: &mut Svgs) -> Option<Intent> {
        let pal = self.pal;
        let mut asked = None;
        let mut opens = false;
        group_title(ui, &format!("{}, pressed further down", view.name), pal);
        group(ui, pal, |ui| {
            asked = self.deeper_row(ui, view, &view.second, svgs);
            let (line, retry) = &view.second_line;
            asked = write_line(ui, line, retry.as_ref(), pal).or(asked.take());
            let spec = RowSpec {
                chevron: true,
                ..plain(DOES_TITLE, Some(&view.does), None)
            };
            opens = row(ui, svgs, &spec, pal).clicked();
        });
        group_title(ui, GUARD_TITLE, pal);
        group(ui, pal, |ui| {
            let title = format!("Guard {}", view.name);
            let (enabled, pending) = view.switch;
            let state = if view.guarded {
                SwitchState::On
            } else {
                SwitchState::Off
            };
            let spec = plain(&title, Some(&view.guard_sub), None);
            let mut clicked = false;
            row_with(ui, svgs, &spec, pal, |ui| {
                clicked = switch(ui, state, pending, enabled, pal).clicked();
            });
            let to = DeeperChange::Guard(!view.guarded);
            let mut write = clicked.then_some(KeyRequest::Deeper(view.position, to));
            let (line, retry) = &view.guard_line;
            write = write_line(ui, line, retry.as_ref(), pal).or(write.take());
            for slides in view.by.iter().chain([&view.lasts]) {
                write = self.deeper_row(ui, view, slides, svgs).or(write.take());
            }
            asked = write.or(asked.take());
        });
        if opens {
            opened_key(ui.ctx(), self.device, view.does_at);
            return Some(Intent::Go(Route::Input(self.device, InputSub::Keys)));
        }
        asked.map(|requested| Intent::ChangeKeys(self.device, requested))
    }

    /// A row with a slider under it and what stands at its ends. It asks once, where it is let go.
    fn deeper_row(
        &self,
        ui: &mut Ui,
        view: &DeeperView,
        r: &DeeperRow,
        svgs: &mut Svgs,
    ) -> Option<KeyRequest> {
        let pal = self.pal;
        let sub = Some(r.sub.as_str()).filter(|s| !s.is_empty());
        row(ui, svgs, &plain(r.title, sub, Some(&r.words)), pal);
        let (at, first, last) = r.places?;
        let words = format!("{}, {}, {}", view.name, r.title, r.words);
        let moved = slider_under_row(ui, |ui| {
            if r.elsewhere {
                range_of_several(ui, (first, last), &words, r.enabled, pal)
            } else {
                range_in_words(ui, (at, first, last), &words, r.enabled, pal)
            }
        });
        let bottom = ui.cursor().top() - 4.0;
        let (left, right) = (ui.max_rect().left(), ui.max_rect().right());
        let [start, end] = [&r.ends.0, &r.ends.1]
            .map(|text| galley(ui, text, ROW_SUB, pal.text_2a, f32::INFINITY));
        let end_at = right - SLIDER_ROW_PAD_X - end.size().x;
        ui.painter()
            .galley(pos2(left + SLIDER_ROW_PAD_X, bottom), start, pal.text_2a);
        ui.painter().galley(pos2(end_at, bottom), end, pal.text_2a);
        ui.add_space(20.0);
        match moved {
            RangeOutcome::Released(to) if r.elsewhere || to != at => {
                Some(KeyRequest::Deeper(view.position, r.to(to)))
            }
            RangeOutcome::Released(_) | RangeOutcome::Dragging(_) | RangeOutcome::Idle => None,
        }
    }
}
