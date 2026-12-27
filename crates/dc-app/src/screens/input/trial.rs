//! Draws "Try it" (design/mock/try-it.js, approved 2026-12-26 by the coordinator, under the owner's delegation).

use std::time::{Duration, Instant};

use dc_api::input_devices::Trial;
use egui::{Align2, Ui, UiBuilder, pos2, vec2};

use super::super::check::{line, text_of};
use super::super::headphones::footnote_of;
use super::super::home::{HEAD_PAD_TOP, head_line};
use super::{Intent, notice};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::theme::size::{
    CHECK_ACTIONS_GAP, CHECK_ACTIONS_TOP, CHECK_HEAD_BOTTOM, CHECK_LEAD_BOTTOM, CHECK_NOTE_TOP,
};
use crate::theme::text::{BODY, CHECK_NOTE, HOME_TITLE, format};
use crate::theme::tokens::Palette;
use crate::view::input::Shown;
use crate::view::input::trial::{
    DID_IT, NOT_CERTAIN, TrialIntent, TrialPage, WILL_HAPPEN, cut_off, trial_page,
};
use crate::widgets::banner::{BannerButton, BannerKind, banner_with_actions};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};

/// `.try-no`: the circle of a step's number, the gap behind it, and the padding of a row before it.
const CIRCLE: f32 = 22.0;
const CIRCLE_GAP: f32 = 12.0;
const PAD_X: f32 = 16.0;
/// How often the seconds that are left are drawn.
const COUNT: Duration = Duration::from_secs(1);

/// Draws the page of a trial into the page's column.
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &Shown,
    trial: Trial,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let id = device.peripheral.id;
    let state = core
        .input_devices
        .trial_state(id, trial, core.checks.note());
    let page = trial_page(device, trial, state, Instant::now());
    page_of(ui, &page, svgs, pal).map(Intent::Trial)
}

/// Draws the page of a trial on any kind of device.
pub(in crate::screens) fn page_of(
    ui: &mut Ui,
    page: &TrialPage,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<TrialIntent> {
    ui.add_space(HEAD_PAD_TOP);
    head_line(ui, &page.head, HOME_TITLE, pal.text, true);
    ui.add_space(CHECK_HEAD_BOTTOM);
    if page.question.is_some() {
        ui.ctx().request_repaint_after(COUNT);
    }
    // An id of its own for each stage: the keyboard's focus never moves from "Try it" to an answer, and the keyboard can be
    // the device that is tried.
    let place = (
        page.steps.len(),
        page.question.is_some(),
        page.wait.is_some(),
    );
    ui.push_id(place, |ui| body(ui, page, svgs, pal)).inner
}

fn status(ui: &mut Ui, text: &str, spinning: bool, pal: &Palette) {
    let line = StatusLine {
        text,
        error: false,
        spinning,
        retry: Retry::None,
    };
    status_line_in_card(ui, &line, pal);
}

fn plain<'a>(title: &'a str, sub: &'a str) -> RowSpec<'a> {
    super::plain(title, Some(sub), None)
}

/// One of the steps: its number in a circle, then the title and the line under it (`.try-no`).
pub(super) fn step(ui: &mut Ui, number: u8, spec: &RowSpec<'_>, svgs: &mut Svgs, pal: &Palette) {
    let mut place = ui.available_rect_before_wrap();
    let left = place.left();
    place.set_left(left + CIRCLE + CIRCLE_GAP);
    let drawn = ui.scope_builder(UiBuilder::new().max_rect(place), |ui| {
        row(ui, svgs, spec, pal);
    });
    let y = drawn.response.rect.center().y;
    let centre = pos2(left + PAD_X + CIRCLE / 2.0, y);
    ui.painter().circle_filled(centre, CIRCLE / 2.0, pal.fill_2);
    let font = format(CHECK_NOTE, pal.text).font_id;
    let text = number.to_string();
    ui.painter()
        .text(centre, Align2::CENTER_CENTER, text, font, pal.text);
}

fn body(ui: &mut Ui, page: &TrialPage, svgs: &mut Svgs, pal: &Palette) -> Option<TrialIntent> {
    if let Some(lead) = &page.lead {
        line(ui, lead, BODY, pal.text_2a);
        ui.add_space(CHECK_LEAD_BOTTOM);
    }
    if let Some(unsure) = page.unsure {
        group_title(ui, NOT_CERTAIN, pal);
        group(ui, pal, |ui| text_of(ui, unsure, pal));
    }
    if !page.steps.is_empty() {
        group_title(ui, WILL_HAPPEN, pal);
        group(ui, pal, |ui| {
            for (number, (title, sub)) in (1..).zip(&page.steps) {
                step(ui, number, &plain(title, sub), svgs, pal);
            }
        });
    }
    if let Some(wait) = page.wait {
        group(ui, pal, |ui| status(ui, wait, true, pal));
    }
    if let Some((question, only_you, left)) = &page.question {
        group_title(ui, DID_IT, pal);
        group(ui, pal, |ui| {
            row(ui, svgs, &plain(question, only_you), pal);
            status(ui, left, false, pal);
        });
    }
    if let Some(note) = &page.notice {
        notice(ui, note, svgs, pal);
    }
    let asked = buttons(ui, page, pal);
    if let Some((text, failed)) = &page.note {
        ui.add_space(CHECK_NOTE_TOP);
        let ink = if *failed { pal.red_text } else { pal.text_2a };
        line(ui, text, CHECK_NOTE, ink);
    }
    if let Some(report) = &page.report {
        group_title(ui, super::super::check::REPORT, pal);
        group(ui, pal, |ui| text_of(ui, report.trim_end(), pal));
    }
    if let Some(footnote) = &page.footnote {
        footnote_of(ui, footnote, pal);
    }
    asked
}

fn buttons(ui: &mut Ui, page: &TrialPage, pal: &Palette) -> Option<TrialIntent> {
    let mut asked = None;
    if page.buttons.is_empty() {
        return None;
    }
    ui.add_space(CHECK_ACTIONS_TOP);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(CHECK_ACTIONS_GAP, CHECK_ACTIONS_GAP);
        for b in &page.buttons {
            let kind = if b.main {
                BtnKind::Primary
            } else {
                BtnKind::Plain
            };
            if btn(ui, b.label, kind, false, b.enabled, pal).clicked() {
                asked = Some(b.does.clone());
            }
        }
    });
    asked
}

/// The banner of a trial whose old value is not back, on Home and on the page of its device (`on`).
pub fn banner(
    ui: &mut Ui,
    core: &AppCore,
    on: Option<&Shown>,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let view = core.input_devices.trial_view()?;
    if on.is_some_and(|s| s.peripheral.id != view.device) {
        return None;
    }
    let (note, does) = cut_off(view)?;
    notice_of(ui, &note, does, svgs, pal).map(Intent::Trial)
}

/// Draws such a banner for any kind of device.
pub(in crate::screens) fn notice_of(
    ui: &mut Ui,
    note: &crate::view::input::Banner,
    does: Vec<(&'static str, TrialIntent)>,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<TrialIntent> {
    let acts: Vec<BannerButton<'_>> = does
        .iter()
        .map(|(label, does)| BannerButton {
            label,
            kind: if *does == TrialIntent::PutBack {
                BtnKind::Primary
            } else {
                BtnKind::Plain
            },
            name: None,
        })
        .collect();
    let (title, text) = (&note.title, &note.text);
    let (_, clicked) = banner_with_actions(ui, BannerKind::Warn, title, text, &acts, svgs, pal);
    let (_, does) = does.into_iter().nth(clicked?)?;
    Some(does)
}
