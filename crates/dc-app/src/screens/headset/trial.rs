//! Draws "Try it" on a gaming headset (design/mock/try-it.js, approved 2026-12-29 by the coordinator, under the owner's delegation): the
//! group on the page of the headset, the page of the trial, and the banner of one that was cut off.

use std::time::Instant;

use dc_api::headsets::{HEADSET_TRIAL, HeadsetSnapshot, HeadsetTrial};
use egui::Ui;

use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::route::{Route, SubPage};
use crate::screens::Intent;
use crate::screens::buds_trial::button_row;
use crate::screens::input::trial::{notice_of, page_of};
use crate::screens::sony_touch::note_line;
use crate::theme::tokens::Palette;
use crate::view::buds_trial::{CLOSE, OPEN};
use crate::view::headset_trial as view;
use crate::view::input::trial::{Around, CLOSED, OPENED, Open, TrialIntent, UNCERTAIN, left_open};
use crate::widgets::group::{group, group_title};

/// The page of the trial.
pub(in crate::screens) fn show(
    ui: &mut Ui,
    core: &AppCore,
    headset: &HeadsetSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let hub = &core.headsets.trials;
    let around = Around {
        way: None,
        waits: hub.waits(),
        failed: hub.failed(),
        note: core.checks.note(),
    };
    let ran = hub.view_of(headset.peripheral.id);
    let page = view::page(headset, ran, around, Instant::now())?;
    page_of(ui, &page, svgs, pal).map(Intent::HeadsetTrial)
}

/// The group on the page of the headset: what can be tried, or what a trial opened.
pub(super) fn on_page(
    ui: &mut Ui,
    core: &AppCore,
    headset: &HeadsetSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let id = headset.peripheral.id;
    let (title, row, label, does) = match &headset.trial {
        HeadsetTrial::No => return None,
        HeadsetTrial::Can => (
            UNCERTAIN,
            (view::ROW.0, view::ROW.1.to_owned()),
            OPEN,
            Intent::Go(Route::Sub(id, SubPage::TryIt)),
        ),
        HeadsetTrial::Opened(is) => (
            OPENED,
            (HEADSET_TRIAL, view::opened(is)),
            CLOSE,
            Intent::HeadsetTrial(TrialIntent::Close(id, Open::Headset(is.clone()))),
        ),
    };
    let mut clicked = false;
    group_title(ui, title, pal);
    group(ui, pal, |ui| {
        if headset.trial == HeadsetTrial::Can && core.headsets.trials.closed_again(id) {
            note_line(ui, CLOSED, pal);
        }
        clicked = button_row(ui, (row.0, &row.1), label, svgs, pal);
    });
    clicked.then_some(does)
}

/// The banner of a trial whose old value is not back, on Home and on the page of its headset (`on`).
pub(in crate::screens) fn banner(
    ui: &mut Ui,
    core: &AppCore,
    on: Option<&HeadsetSnapshot>,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let trial = core.headsets.trials.view()?;
    if on.is_some_and(|s| s.peripheral.id != trial.device) {
        return None;
    }
    let (note, does) = left_open(&trial.model, HEADSET_TRIAL, trial.stage)?;
    notice_of(ui, &note, does, svgs, pal).map(Intent::HeadsetTrial)
}
