//! "Report that it works" (design/mock/report.js, approved 2026-12-24 by the coordinator, under the owner's
//! delegation): the row on a device page that says how many owners confirmed the model, and the page on which
//! one more tells of it.
//!
//! The page is in the place of the check's (`check.rs`), whose device it speaks of. What it says is
//! `dc_api::works`'s. The app sends nothing: the browser opens a form, and the person sends that.

use dc_api::works::{Answer, Confirmed, Group, Told};
use dc_core::DeviceId;
use egui::{Ui, vec2};

use super::Intent;
use super::check::{line, link, text_of};
use super::headphones::footnote_of;
use crate::checks::{FormNote, Reporting};
use crate::paint::svg::Svgs;
use crate::theme::size::{
    CHECK_ACTIONS_GAP, CHECK_ACTIONS_TOP, CHECK_LEAD_BOTTOM, CHECK_LEAD_TOP, CHECK_NOTE_TOP,
};
use crate::theme::text::{BODY, CHECK_NOTE};
use crate::theme::tokens::Palette;
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row_with};
use crate::widgets::seg::seg_of;

/// The button after a check, and the page's head.
pub const TITLE: &str = "Report that it works";
/// Over the lines to answer.
pub const LEAD: &str = "What did you try on this device? Choose only what you saw yourself.";
/// While nothing is answered.
pub const HINT: &str = "Choose Works or Does not work for at least one line.";
/// The buttons.
pub const OPEN: &str = "Open the form in the browser";
/// Copies the text.
pub const COPY: &str = "Copy";
/// Shows the check again.
pub const BACK: &str = "Back to the check";
/// Over the text.
pub const TEXT: &str = "What goes into the form";
/// While the system is asked for a browser.
pub const OPENING: &str = "Opening your browser\u{2026}";
/// Once it took the address.
pub const OPENED: &str = "Your browser should show the form now. Nothing is sent until you send it there. If it did \
                          not open, copy the text.";
/// When it could not.
pub const NO_BROWSER: &str = "No browser opened. Copy the text and paste it into a new issue at \
                              github.com/DevanshChoubey/device-center/issues.";
/// Once the text was copied.
pub const COPIED: &str =
    "Copied. Paste it into a new issue at github.com/DevanshChoubey/device-center/issues.";
/// In the place of all of it when the app plays a recording.
pub const RECORDING: &str =
    "This is a recording, not a real device, so there is nothing to report.";
/// Under the text: who sends it, that it is public, what is not in it.
pub const FOOTNOTE: [&str; 2] = [
    "Device Center sends nothing. Your browser opens a form on GitHub with this text in it; you read it there and \
     send it yourself, with your GitHub account. What you send there is public. ",
    "There is no name, address or serial number in it. If something does not work, save the report of the check \
     and attach it there.",
];

/// What the row, the button and the page ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportIntent {
    /// Check a device, then open the page for it.
    Open(DeviceId),
    /// Open the page from the check's.
    Form,
    /// Back to the check.
    Check,
    /// The person says this of a group.
    Say(Group, Answer),
    /// Open the browser.
    Browser,
    /// Copy the text.
    Copy,
}

/// The row, in a group that is open. Nothing is drawn while the model is not known.
pub(crate) fn row(
    ui: &mut Ui,
    id: DeviceId,
    confirmed: Option<Confirmed>,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let confirmed = confirmed?;
    link(ui, svgs, &confirmed.title(), &confirmed.invitation(), pal)
        .then_some(Intent::Report(ReportIntent::Open(id)))
}

/// Draws the page under its head.
pub(super) fn show(
    ui: &mut Ui,
    reporting: Reporting<'_>,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (told, note) = match reporting {
        Reporting::Form(told, note) => (told, note),
        Reporting::Recording => {
            banner(ui, BannerKind::Info, RECORDING, "", svgs, pal);
            let back = [(BACK, BtnKind::Plain, true, ReportIntent::Check)];
            return actions(ui, &back, pal).map(Intent::Report);
        }
    };
    ui.add_space(CHECK_LEAD_TOP);
    line(ui, LEAD, BODY, pal.text_2a);
    ui.add_space(CHECK_LEAD_BOTTOM);
    let said = answers(ui, told, svgs, pal);
    let tells = told.says_something();
    let free = tells && note != Some(FormNote::Opening);
    let buttons = [
        (OPEN, BtnKind::Primary, free, ReportIntent::Browser),
        (COPY, BtnKind::Plain, tells, ReportIntent::Copy),
        (BACK, BtnKind::Plain, true, ReportIntent::Check),
    ];
    let asked = actions(ui, &buttons, pal);
    let shown = match note {
        Some(FormNote::Opening) => Some((OPENING, pal.text_2a)),
        Some(FormNote::Opened) => Some((OPENED, pal.text_2a)),
        Some(FormNote::NoBrowser) => Some((NO_BROWSER, pal.red_text)),
        Some(FormNote::Copied) => Some((COPIED, pal.text_2a)),
        None => (!tells).then_some((HINT, pal.text_2a)),
    };
    if let Some((text, ink)) = shown {
        ui.add_space(CHECK_NOTE_TOP);
        line(ui, text, CHECK_NOTE, ink);
    }
    group_title(ui, TEXT, pal);
    group(ui, pal, |ui| text_of(ui, told.text().trim_end(), pal));
    footnote_of(ui, &FOOTNOTE.concat(), pal);
    said.or(asked).map(Intent::Report)
}

/// A line for each group the device has, with its three answers.
fn answers(ui: &mut Ui, told: &Told, svgs: &mut Svgs, pal: &Palette) -> Option<ReportIntent> {
    let labels = Answer::ALL.map(Answer::label);
    let mut said = None;
    group(ui, pal, |ui| {
        for asked in told.subject().groups() {
            let spec = RowSpec {
                icon: None,
                title: asked.label(),
                sub: None,
                value: None,
                chevron: false,
                danger: false,
            };
            let now = told.answer(*asked);
            let on = Answer::ALL.iter().position(|a| *a == now);
            row_with(ui, svgs, &spec, pal, |ui| {
                let clicked = seg_of(ui, asked.label(), &labels, on, pal);
                if let Some(answer) = clicked.and_then(|i| Answer::ALL.get(i)) {
                    said = Some(ReportIntent::Say(*asked, *answer));
                }
            });
        }
    });
    said
}

fn actions(
    ui: &mut Ui,
    buttons: &[(&str, BtnKind, bool, ReportIntent)],
    pal: &Palette,
) -> Option<ReportIntent> {
    let mut asked = None;
    ui.add_space(CHECK_ACTIONS_TOP);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(CHECK_ACTIONS_GAP, CHECK_ACTIONS_GAP);
        for (label, kind, enabled, asks) in buttons {
            if btn(ui, label, *kind, false, *enabled, pal).clicked() {
                asked = Some(*asks);
            }
        }
    });
    asked
}
