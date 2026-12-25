//! "Check my device" (design/mock/check.js, approved 2026-12-23 by the coordinator, under the owner's
//! delegation): the row on every device page and in Settings, and its page.

use dc_api::works::Confirmed;
use dc_core::DeviceId;
use egui::{Label, Margin, Ui, text::LayoutJob, vec2};

use super::Intent;
use super::headphones::footnote_of;
use super::home::{HEAD_PAD_TOP, head_line};
use super::report::ReportIntent;
use crate::checks::{Note, Stage, Target};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::theme::size::{
    CHECK_ACTIONS_GAP, CHECK_ACTIONS_TOP, CHECK_HEAD_BOTTOM, CHECK_LEAD_BOTTOM, CHECK_LEAD_TOP,
    CHECK_LEAD_X, CHECK_NOTE_TOP, CHECK_TEXT_X, CHECK_TEXT_Y, GROUP_TITLE_MARGIN_TOP,
};
use crate::theme::text::{BODY, CHECK_NOTE, CHECK_TEXT, HOME_TITLE, TextSpec, format};
use crate::theme::tokens::Palette;
use crate::view::device::{display_name, model_label};
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};

/// The row's title, and the page's head.
pub const TITLE: &str = "Check my device";
/// The line under the row's title.
pub const SUB: &str = "When something does not work: finds the step that fails and writes a report";
/// Above the devices to choose from.
pub const WHICH: &str = "Which device does not work?";
/// In their place when there are none.
pub const NONE: &str =
    "No device is paired with this computer, or the system does not show them to Device Center.";
/// The row that checks the computer alone.
pub const COMPUTER: &str = "Check this computer's Bluetooth";
/// Its line.
pub const COMPUTER_SUB: &str = "When the device is not listed";
/// The buttons.
pub const SAVE: &str = "Save report";
/// Copies the report.
pub const COPY: &str = "Copy report";
/// Runs the check again.
pub const AGAIN: &str = "Check again";
/// Under the buttons once it was copied.
pub const COPIED: &str = "Copied. Paste it into a message.";
/// Under the buttons when it could not be saved.
pub const NOT_SAVED: &str =
    "The report could not be saved in your Downloads folder. Copy it instead.";
/// The title over the report.
pub const REPORT: &str = "Report";
/// Under the report.
pub const FOOTNOTE: &str = "The report has no names, addresses or serial numbers in it. Device Center sends \
                            it to nobody: save or copy it, then send it to the person who helps you.";
/// When there is no report.
pub const STOPPED: &str = "The check was stopped because Device Center is closing.";

/// What the row and the page ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckIntent {
    /// Open the page of a device and check it.
    Open(DeviceId),
    /// Open the page from Settings, to choose a device.
    Choose,
    /// Check this one, chosen there.
    Start(Target),
    /// Check the same thing again.
    Again,
    /// Copy the report.
    Copy,
    /// Save the report in the Downloads folder.
    Save,
}

/// The line while `name` is checked.
#[must_use]
pub fn running(name: &str) -> String {
    format!("Checking {name}\u{2026} This takes up to 30 seconds. Nothing on it is changed.")
}

/// The line once the report is in the Downloads folder.
#[must_use]
pub fn saved(file: &str) -> String {
    format!("Saved in your Downloads folder as {file}.")
}

pub(super) fn link(ui: &mut Ui, svgs: &mut Svgs, title: &str, sub: &str, pal: &Palette) -> bool {
    let spec = RowSpec {
        icon: None,
        title,
        sub: Some(sub),
        value: None,
        chevron: true,
        danger: false,
    };
    row(ui, svgs, &spec, pal).clicked()
}

/// The row, in a group that is open.
pub(crate) fn check_row(
    ui: &mut Ui,
    intent: CheckIntent,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    link(ui, svgs, TITLE, SUB, pal).then_some(Intent::Check(intent))
}

/// The row in a group of its own, for a page that has no last group.
pub(crate) fn check_group(
    ui: &mut Ui,
    id: DeviceId,
    confirmed: Option<Confirmed>,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let mut intent = None;
    ui.add_space(GROUP_TITLE_MARGIN_TOP);
    group(ui, pal, |ui| {
        let told = super::report::row(ui, id, confirmed, svgs, pal);
        intent = check_row(ui, CheckIntent::Open(id), svgs, pal).or(told);
    });
    intent
}

/// Draws the page into the page's column.
pub fn show(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    ui.add_space(HEAD_PAD_TOP);
    let title = if core.checks.reporting().is_some() {
        super::report::TITLE
    } else {
        TITLE
    };
    head_line(ui, title, HOME_TITLE, pal.text, true);
    ui.add_space(CHECK_HEAD_BOTTOM);
    match core.checks.stage() {
        Stage::Choose => choose(ui, core, svgs, pal),
        Stage::Running => {
            let text = running(core.checks.name().unwrap_or("the device"));
            group(ui, pal, |ui| {
                let line = StatusLine {
                    text: &text,
                    error: false,
                    spinning: true,
                    retry: Retry::None,
                };
                status_line_in_card(ui, &line, pal);
            });
            None
        }
        Stage::Stopped => {
            banner(ui, BannerKind::Warn, STOPPED, "", svgs, pal);
            None
        }
        Stage::Done(report) => {
            if let Some(reporting) = core.checks.reporting() {
                return super::report::show(ui, reporting, svgs, pal);
            }
            let kind = if report.well {
                BannerKind::Info
            } else {
                BannerKind::Warn
            };
            banner(ui, kind, &report.first_line, "", svgs, pal);
            let intent = actions(ui, core.checks.can_report().then_some(report.well), pal);
            if let Some(note) = core.checks.note() {
                let (text, ink) = match note {
                    Note::Copied => (COPIED.to_owned(), pal.text_2a),
                    Note::Saved(file) => (saved(file), pal.text_2a),
                    Note::NotSaved => (NOT_SAVED.to_owned(), pal.red_text),
                };
                ui.add_space(CHECK_NOTE_TOP);
                line(ui, &text, CHECK_NOTE, ink);
            }
            group_title(ui, REPORT, pal);
            group(ui, pal, |ui| {
                text_of(ui, report.text.trim_end(), pal);
            });
            footnote_of(ui, FOOTNOTE, pal);
            intent
        }
    }
}

/// A text to read whole and to select from (`.chk-text`), in a group that is open.
pub(super) fn text_of(ui: &mut Ui, text: &str, pal: &Palette) {
    egui::Frame::NONE
        .inner_margin(Margin::symmetric(CHECK_TEXT_X, CHECK_TEXT_Y))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let ink = format(CHECK_TEXT, pal.text);
            ui.add(
                Label::new(LayoutJob::single_section(text.to_owned(), ink))
                    .wrap()
                    .selectable(true),
            );
        });
}

/// A line of text at the page's side padding.
pub(super) fn line(ui: &mut Ui, text: &str, spec: TextSpec, ink: egui::Color32) {
    egui::Frame::NONE
        .inner_margin(Margin::symmetric(CHECK_LEAD_X, 0))
        .show(ui, |ui| {
            let job = LayoutJob::single_section(text.to_owned(), format(spec, ink));
            ui.add(Label::new(job).wrap().selectable(false));
        });
}

/// The buttons. `reports` is whether all is well when the person can speak for the device: "Report that it works"
/// is then the first one, as there is nothing to send to a helper (design/mock/report.js), and else the last.
fn actions(ui: &mut Ui, reports: Option<bool>, pal: &Palette) -> Option<Intent> {
    let mut intent = None;
    let report = |kind| {
        (
            super::report::TITLE,
            kind,
            Intent::Report(ReportIntent::Form),
        )
    };
    let first = reports == Some(true);
    let save = if first {
        BtnKind::Plain
    } else {
        BtnKind::Primary
    };
    let buttons = first
        .then(|| report(BtnKind::Primary))
        .into_iter()
        .chain([
            (SAVE, save, Intent::Check(CheckIntent::Save)),
            (COPY, BtnKind::Plain, Intent::Check(CheckIntent::Copy)),
            (AGAIN, BtnKind::Plain, Intent::Check(CheckIntent::Again)),
        ])
        .chain((reports == Some(false)).then(|| report(BtnKind::Plain)));
    ui.add_space(CHECK_ACTIONS_TOP);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(CHECK_ACTIONS_GAP, CHECK_ACTIONS_GAP);
        for (label, kind, asks) in buttons {
            if btn(ui, label, kind, false, true, pal).clicked() {
                intent = Some(asks);
            }
        }
    });
    intent
}

/// From Settings: every device there is, also one this app cannot name, and the computer alone.
fn choose(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let bluetooth = core
        .devices()
        .iter()
        .map(|d| (d.id, display_name(d), model_label(d)));
    let inputs = core.input_devices.each().iter().map(|s| {
        (
            s.peripheral.id,
            crate::view::input::name(s),
            crate::view::input::model_line(s),
        )
    });
    let all: Vec<_> = bluetooth.chain(inputs).collect();
    let mut start = None;
    ui.add_space(CHECK_LEAD_TOP);
    line(
        ui,
        if all.is_empty() { NONE } else { WHICH },
        BODY,
        pal.text_2a,
    );
    ui.add_space(CHECK_LEAD_BOTTOM);
    if !all.is_empty() {
        group(ui, pal, |ui| {
            for (id, name, model) in &all {
                if ui.push_id(id, |ui| link(ui, svgs, name, model, pal)).inner {
                    start = Some(Target::Device(*id));
                }
            }
        });
    }
    ui.add_space(GROUP_TITLE_MARGIN_TOP);
    group(ui, pal, |ui| {
        if link(ui, svgs, COMPUTER, COMPUTER_SUB, pal) {
            start = Some(Target::Computer);
        }
    });
    start.map(|target| Intent::Check(CheckIntent::Start(target)))
}
