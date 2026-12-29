//! The page of what else a magnetic key can do (design/mock/magnetic.js, scenes `in-more*`). What is chosen and not sent is only the page's
//! own, in egui's memory.

use dc_api::input_devices::KeyRequest;
use egui::{Align, Layout, Rect, Sense, Ui, UiBuilder, vec2};

use super::keys::{Cell, back_icon};
use super::{Page, notice, plain, skeleton};
use crate::paint::svg::Svgs;
use crate::screens::Intent;
use crate::screens::headphones::footnote_of;
use crate::screens::sony_touch::write_line;
use crate::theme::size::ROW_PAD_X;
use crate::theme::text::ROW_SUB;
use crate::view::headset::Banner;
use crate::view::input::{
    ChosenJob, Drawing, JOBS_TITLE, JobClick, JobDraft, JobsView, KeysPage, PairWay, SecondKey,
    TapTime,
};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::galley;
use crate::widgets::group::{group, group_title, not_a_row};
use crate::widgets::row::row_with;
use crate::widgets::slider::{RangeOutcome, range_in_words, slider_under_row};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};

/// Where the page keeps what is chosen.
pub(super) const DRAFT: &str = "job-draft";
/// `.in-foot`: its height with a button in it.
const FOOT: f32 = 44.0;
const TAKE_OFF: &str = "Take it off";

impl Page<'_> {
    pub(super) fn jobs(
        &self,
        ui: &mut Ui,
        page: &KeysPage<JobsView>,
        svgs: &mut Svgs,
    ) -> Option<Intent> {
        let pal = self.pal;
        let view = match page {
            KeysPage::Nothing => return None,
            KeysPage::Notice(note) => {
                notice(ui, note, svgs, pal);
                return None;
            }
            KeysPage::Loading { title, note } => {
                skeleton(ui, title, note, svgs, pal);
                return None;
            }
            KeysPage::Shown(view) => view,
        };
        let asked = self.older(ui, view.older.as_ref(), svgs);
        group_title(ui, JOBS_TITLE, pal);
        group(ui, pal, |ui| {
            match self.job_board(ui, view) {
                Some(JobClick::Open(key)) => {
                    ui.data_mut(|d| d.remove::<JobDraft>(self.id.with(DRAFT)));
                    self.remember(ui, Some(key));
                }
                Some(JobClick::Draft(draft)) => self.keep_draft(ui, draft),
                None => {}
            }
            self.legend(ui, Some(&view.count), view.hint);
        });
        let mut write = None;
        if let Some(chosen) = &view.chosen {
            group_title(ui, &chosen.name, pal);
            group(ui, pal, |ui| {
                self.chosen_job(ui, chosen, svgs);
                write = write_line(ui, &view.line, view.retry.as_ref(), pal);
                write = self.send(ui, chosen, svgs).or(write.take());
            });
        }
        footnote_of(ui, &view.footnote, pal);
        write
            .map(|requested| Intent::ChangeKeys(self.device, requested))
            .or(asked)
    }

    fn keep_draft(&self, ui: &Ui, draft: JobDraft) {
        ui.data_mut(|d| {
            d.insert_temp(self.id.with(DRAFT), draft);
            d.insert_temp(self.id.with("key"), draft.key);
        });
        ui.ctx().request_repaint();
    }

    fn job_board(&self, ui: &mut Ui, view: &JobsView) -> Option<JobClick> {
        let cells: Vec<Cell<'_>> = view
            .keys
            .iter()
            .map(|k| Cell {
                position: k.position,
                label: k.label.clone(),
                cap: &k.cap,
                below: Some(k.tag),
                under: None,
                changed: k.has,
                pending: k.pending,
                on: k.on,
            })
            .collect();
        match &view.drawing {
            Drawing::Board(board) => view.click(self.board(ui, board, &cells)?),
            // Only a mouse has a list, and none has second jobs.
            Drawing::List(_) => None,
        }
    }

    fn chosen_job(&self, ui: &mut Ui, chosen: &ChosenJob, svgs: &mut Svgs) {
        let pal = self.pal;
        if let Some(why) = &chosen.fixed {
            row_with(
                ui,
                svgs,
                &plain("Nothing more", Some(why), None),
                pal,
                |_| {},
            );
            return;
        }
        let labels: Vec<&str> = chosen.kinds.iter().map(|(kind, _)| kind.label()).collect();
        let now = chosen
            .kinds
            .iter()
            .position(|(kind, _)| *kind == chosen.kind);
        if let Some(clicked) = self.chips_if(ui, &labels, now, chosen.is_free)
            && let Some((_, draft)) = chosen.kinds.get(clicked)
            && Some(clicked) != now
        {
            self.keep_draft(ui, *draft);
        }
        if let Some((title, sub)) = &chosen.what {
            row_with(ui, svgs, &plain(title, Some(sub), None), pal, |_| {});
        }
        if let Some(second) = &chosen.second {
            self.second_key(ui, second, svgs);
        }
        if let Some(way) = &chosen.way {
            self.which_counts(ui, way, svgs);
        }
        if let Some(letters) = &chosen.letters {
            let row = plain("It counts by letter", Some(letters), None);
            row_with(ui, svgs, &row, pal, |_| {});
        }
        if let Some(text) = &chosen.full {
            let line = StatusLine {
                text,
                error: true,
                spinning: false,
                retry: Retry::None,
            };
            status_line_in_card(ui, &line, pal);
        }
        if let Some(deep) = &chosen.deep
            && let Some(draft) = self.by_depth(ui, &chosen.name, deep, svgs)
        {
            self.keep_draft(ui, draft);
        }
        if let Some(time) = chosen.time {
            self.tap_time(ui, &chosen.name, time, svgs);
        }
        if chosen.warns {
            let note = Banner {
                warn: true,
                title: "Some games forbid this.".to_owned(),
                text: "It is also called Snap Tap or SOCD. Check the rules of your game before you use it there."
                    .to_owned(),
            };
            inside(ui, |ui| notice(ui, &note, svgs, pal));
        }
    }

    /// "Use it" or "Take it off", and what a click asks for.
    fn send(&self, ui: &mut Ui, chosen: &ChosenJob, svgs: &mut Svgs) -> Option<KeyRequest> {
        let pal = self.pal;
        if let Some((request, why)) = &chosen.use_it {
            let mut clicked = false;
            foot(ui, |ui| {
                let button = btn(ui, "Use it", BtnKind::Primary, true, request.is_some(), pal);
                clicked = button.clicked();
                let room = ui.available_width() - 8.0;
                let text = galley(ui, why, ROW_SUB, pal.text_2a, room.max(0.0));
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.label(text);
                });
            });
            return request.filter(|_| clicked);
        }
        let (can, request) = chosen.off?;
        let icon = back_icon(ui, svgs, pal, can);
        let mut clicked = false;
        foot(ui, |ui| {
            clicked = self.back_button(ui, TAKE_OFF, can, &icon);
        });
        clicked.then_some(request)
    }

    fn second_key(&self, ui: &mut Ui, second: &SecondKey, svgs: &mut Svgs) {
        let pal = self.pal;
        let spec = plain(second.title, Some(&second.sub), second.name.as_deref());
        let mut next = None;
        row_with(ui, svgs, &spec, pal, |ui| {
            if let Some((label, draft)) = &second.button
                && btn(ui, label, BtnKind::Plain, true, true, pal).clicked()
            {
                next = Some(*draft);
            }
        });
        if let Some(draft) = next {
            self.keep_draft(ui, draft);
        }
    }

    fn which_counts(&self, ui: &mut Ui, way: &PairWay, svgs: &mut Svgs) {
        let spec = plain(PairWay::TITLE, Some(&way.sub), None);
        row_with(ui, svgs, &spec, self.pal, |_| {});
        let labels: Vec<&str> = way.chips.iter().map(|(label, _)| label.as_str()).collect();
        if let Some(clicked) = self.chips_below(ui, &labels, way.at, way.enabled)
            && let Some((_, draft)) = way.chips.get(clicked)
        {
            self.keep_draft(ui, *draft);
        }
    }

    fn tap_time(&self, ui: &mut Ui, name: &str, time: TapTime, svgs: &mut Svgs) {
        let pal = self.pal;
        let (title, words) = ("Counts as held after", time.words());
        let spec = plain(title, Some("A shorter press is a tap"), Some(&words));
        row_with(ui, svgs, &spec, pal, |_| {});
        let said = format!("{name}, {title}, {words}");
        let (first, last) = TapTime::ENDS;
        let moved = slider_under_row(ui, |ui| {
            range_in_words(ui, (time.at, first, last), &said, time.draft.is_some(), pal)
        });
        if let RangeOutcome::Released(at) = moved
            && let Some(draft) = time.to(at)
        {
            self.keep_draft(ui, draft);
        }
    }
}

/// Something that keeps the margin of a row and 12 points below it.
fn inside(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    let at = ui.cursor().min + vec2(ROW_PAD_X, 0.0);
    let room = vec2(width - 2.0 * ROW_PAD_X, f32::INFINITY);
    let mut inner = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(at, room)));
    add(&mut inner);
    let used = inner.min_rect().height();
    ui.allocate_exact_size(vec2(width, used + 12.0), Sense::hover());
    not_a_row(ui);
}

/// `.in-foot`: buttons from the right.
pub(super) fn foot(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), FOOT), Sense::hover());
    not_a_row(ui);
    let row = area.shrink2(vec2(ROW_PAD_X, 0.0));
    let mut inner = ui.new_child(
        UiBuilder::new()
            .max_rect(row)
            .layout(Layout::right_to_left(Align::Center)),
    );
    add(&mut inner);
}
