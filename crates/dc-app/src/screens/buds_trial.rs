//! Draws "Try it" on earbuds and headphones (design/mock/try-it.js, approved 2026-12-26 by the coordinator, under the owner's
//! delegation): the group on the page of the device, the page of the trial, and the banner of one that was cut off.

use std::time::Instant;

use dc_api::DeviceSnapshot;
use dc_api::buds_trials::buds_trial_words;
use egui::Ui;

use super::Intent;
use super::input::trial::{notice_of, page_of};
use super::kit::draw_row;
use super::sony_touch::note_line;
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::route::{Route, SubPage};
use crate::theme::tokens::Palette;
use crate::view::buds_trial::{self as view, CLOSE, MARKED, OPEN};
use crate::view::device::display_name;
use crate::view::headphones::hero_tone;
use crate::view::input::trial::{Around, CLOSED, OPENED, Open, TrialIntent, UNCERTAIN, left_open};
use crate::view::kit::Row;
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row_with};

/// The page of the trial.
pub(super) fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let hub = &core.buds_trials;
    let around = Around {
        way: None,
        waits: hub.waits(),
        failed: hub.failed(),
        note: core.checks.note(),
    };
    let trials = hub.trials(device.id);
    let page = view::page(
        device,
        &trials,
        hub.view_of(device.id),
        around,
        Instant::now(),
    )?;
    page_of(ui, &page, svgs, pal).map(Intent::BudsTrial)
}

/// The group on the page of the device: what can be tried, or what a trial opened.
pub(super) fn on_page(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let trials = core.buds_trials.trials(device.id);
    if trials.opened.is_some() {
        return opened(ui, core, device, svgs, pal);
    }
    let (title, sub) = view::row(device, trials.can?);
    let mut asked = false;
    group_title(ui, UNCERTAIN, pal);
    group(ui, pal, |ui| {
        if core.buds_trials.closed_again(device.id) {
            note_line(ui, CLOSED, pal);
        }
        asked = button_row(ui, (title, &sub), OPEN, svgs, pal);
    });
    asked.then_some(Intent::Go(Route::Sub(device.id, SubPage::TryIt)))
}

pub(super) fn button_row(
    ui: &mut Ui,
    (title, sub): (&str, &str),
    label: &str,
    svgs: &mut Svgs,
    pal: &Palette,
) -> bool {
    let spec = RowSpec {
        icon: None,
        title,
        sub: Some(sub),
        value: None,
        chevron: false,
        danger: false,
    };
    let mut clicked = false;
    row_with(ui, svgs, &spec, pal, |ui| {
        clicked = btn(ui, label, BtnKind::Plain, true, true, pal).clicked();
    });
    clicked
}

fn opened(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let trials = core.buds_trials.trials(device.id);
    let what = trials.opened?;
    let change = core.buds_trials.change(device.id);
    let choice = Row::Choice(view::opened(device, &what, &trials.values, change.as_ref()));
    let who = (display_name(device), hero_tone(core.devices(), device));
    let (mut set, mut close) = (None, false);
    group_title(ui, OPENED, pal);
    group(ui, pal, |ui| {
        set = draw_row(ui, (&who.0, who.1), &choice, svgs, pal);
        close = button_row(ui, ("", MARKED), CLOSE, svgs, pal);
    });
    if close {
        let close = TrialIntent::Close(device.id, Open::Buds(what));
        return Some(Intent::BudsTrial(close));
    }
    set.map(|value| Intent::SetOpened(device.id, value))
}

/// The banner of a trial whose old value is not back, on Home and on the page of its device (`on`).
pub(super) fn banner(
    ui: &mut Ui,
    core: &AppCore,
    on: Option<&DeviceSnapshot>,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let view = core.buds_trials.view()?;
    if on.is_some_and(|s| s.id != view.device) {
        return None;
    }
    let name = core.name_of(view.device);
    let name = name.as_deref().unwrap_or(&view.model);
    let title = buds_trial_words(view.trial).title;
    let (note, does) = left_open(name, title, view.stage)?;
    notice_of(ui, &note, does, svgs, pal).map(Intent::BudsTrial)
}
