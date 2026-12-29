//! The Galaxy Ear Detection sub page (feature 3; design/mock/index.html `pageFEar`, approved
//! 2026-12-05). The view model is `view::galaxy::ear::ear_page`; this draws it and turns a click
//! on a switch into an [`Intent::SetEar`], which applies at once: the switches are the app's own.

use dc_api::DeviceSnapshot;
use egui::Ui;

use super::switch_row_of;
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::prefs::EarPrefs;
use crate::screens::Intent;
use crate::screens::headphones::footnote_of;
use crate::theme::tokens::Palette;
use crate::view::galaxy::ear::{
    EarPage, GROUP, NOT_ON_THIS_SYSTEM, PAUSE_TITLE, RESUME_SUB, RESUME_TITLE,
};
use crate::view::galaxy::more::Place;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};

/// Draws the page into the page's column (see [`super`]).
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    #[cfg(feature = "test-seams")]
    crate::testing::clear_drawn_switches(ui.ctx());
    let dash = |ui: &mut Ui, svgs: &mut Svgs, sub: &str| {
        group_title(ui, GROUP, pal);
        group(ui, pal, |ui| {
            let spec = RowSpec {
                icon: None,
                title: PAUSE_TITLE,
                sub: Some(sub),
                value: Some("\u{2014}"),
                chevron: false,
                danger: false,
            };
            row(ui, svgs, &spec, pal);
        });
    };
    let rows = match core.ear_page(device) {
        EarPage::NotOnThisSystem => {
            dash(ui, svgs, NOT_ON_THIS_SYSTEM);
            return super::more(ui, core, device, Place::Ear, svgs, pal);
        }
        EarPage::NotRead(sub) => {
            dash(ui, svgs, &sub);
            return super::more(ui, core, device, Place::Ear, svgs, pal);
        }
        EarPage::Rows(rows) => rows,
    };
    let prefs = EarPrefs {
        pause: rows.pause,
        resume: core.ear_prefs().resume,
    };
    let mut intent = None;
    group_title(ui, GROUP, pal);
    group(ui, pal, |ui| {
        if switch_row_of(
            ui,
            svgs,
            (PAUSE_TITLE, Some(&rows.now)),
            rows.pause,
            true,
            pal,
        ) {
            intent = Some(Intent::SetEar(EarPrefs {
                pause: !rows.pause,
                ..prefs
            }));
        }
        let resume = (RESUME_TITLE, Some(RESUME_SUB));
        if switch_row_of(ui, svgs, resume, rows.resume, rows.resume_enabled, pal) {
            intent = Some(Intent::SetEar(EarPrefs {
                resume: !prefs.resume,
                ..prefs
            }));
        }
        if let Some(error) = &rows.error {
            let line = StatusLine {
                text: error,
                error: true,
                spinning: false,
                retry: Retry::None,
            };
            status_line_in_card(ui, &line, pal);
        }
    });
    footnote_of(ui, rows.note, pal);
    intent.or(super::more(ui, core, device, Place::Ear, svgs, pal))
}
