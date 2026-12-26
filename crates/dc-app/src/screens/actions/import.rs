//! Taking actions from a file (mock `ac-import*`): which file, everything that is in it, and which of it to take.

use dc_api::actions::Action;
use egui::Ui;

use super::{
    Intent, about_a_program, about_enter, as_text, ask, buttons, head, lead, spec, tick, waits,
};
use crate::actions::{ActionIntent, ActionsPage, FileIntent, Import};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::route::Route;
use crate::screens::headphones::footnote_of;
use crate::theme::tokens::Palette;
use crate::view::input::stroke_words;
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::button::BtnKind;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row, row_with};

/// Over the files that were found.
pub const WHICH: &str =
    "These files are in your Downloads folder. You can also drop another one on this page.";
/// In its place when there are none.
pub const NO_FILES: &str = "Put the file into your Downloads folder, or drop it on this page. Its name starts with \
                            device-center-actions.";
/// Over what a file has.
pub const READ_ALL: &str = "Read all of it first.";
const READ_ALL_WHY: &str = "An action can start any program and type anything, as if you did it. Import only what you \
                            understand, from someone you trust.";
/// The row with the switch of each.
pub const THIS_ONE: &str = "Import this one";
/// Under all of them.
pub const OFF: &str =
    "Imported actions are off. Turn each one on yourself. No button gets one by itself.";
/// When a file is refused.
pub const REFUSED: &str = "This file was not imported.";
const REFUSED_LEAD: &str = "Nothing was changed. A file is taken whole or not at all.";
const LOOK_AGAIN: &str = "Look again";
const ANOTHER: &str = "Choose another file\u{2026}";
const BACK: &str = "Back to Actions";
const CANCEL: &str = "Cancel";

fn to_list() -> Intent {
    Intent::Go(Route::Actions(ActionsPage::List))
}

/// Draws the page.
pub(super) fn show(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    head(ui, super::IMPORT, pal);
    let dropped = ui.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
    if let Some(path) = dropped {
        return Some(ask(ActionIntent::File(FileIntent::TakePath(path))));
    }
    match core.actions.importing()? {
        Import::Looking | Import::Reading => {
            group(ui, pal, |ui| waits(ui, "Reading\u{2026}", pal));
            None
        }
        Import::Choose(files) => choose(ui, files, svgs, pal),
        Import::Refused(why) => {
            banner(ui, BannerKind::Warn, REFUSED, &why.to_string(), svgs, pal);
            lead(ui, REFUSED_LEAD, pal);
            let all = [
                (ANOTHER, BtnKind::Primary, true),
                (BACK, BtnKind::Plain, true),
            ];
            match buttons(ui, &all, pal)? {
                0 => Some(ask(ActionIntent::File(FileIntent::Import))),
                _ => Some(to_list()),
            }
        }
        Import::Shown(incoming, wanted) => {
            banner(ui, BannerKind::Warn, READ_ALL, READ_ALL_WHY, svgs, pal);
            let mut intent = None;
            for (at, action) in incoming.actions.iter().enumerate() {
                let on = wanted.contains(&at);
                let clicked = ui.push_id(at, |ui| one(ui, core, action, on, svgs, pal));
                if clicked.inner {
                    intent = Some(ask(ActionIntent::File(FileIntent::Toggle(at))));
                }
            }
            footnote_of(ui, OFF, pal);
            let take = format!("Import {}", wanted.len());
            let all = [
                (take.as_str(), BtnKind::Primary, !wanted.is_empty()),
                (CANCEL, BtnKind::Plain, true),
            ];
            match buttons(ui, &all, pal) {
                Some(0) => Some(ask(ActionIntent::File(FileIntent::TakeShown))),
                Some(_) => Some(to_list()),
                None => intent,
            }
        }
    }
}

/// One action of the file, all of it; whether its switch was clicked.
fn one(
    ui: &mut Ui,
    core: &AppCore,
    action: &Action,
    on: bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> bool {
    let name = core.actions.library().free_name(&action.name);
    let sub = if name == action.name {
        "New".to_owned()
    } else {
        format!("There is one of this name. This one will be called {name}.")
    };
    let mut clicked = false;
    group_title(ui, &action.name, pal);
    group(ui, pal, |ui| {
        row_with(ui, svgs, &spec(THIS_ONE, Some(&sub)), pal, |ui| {
            clicked = tick(ui, &format!("Import {}", action.name), on, pal);
        });
        let mut all = action.does.in_full_with(&stroke_words);
        // It has the colour of a warning below.
        all.retain(|line| line != dc_api::actions::RUNS);
        as_text(ui, &all.join("\n"), pal);
        about_enter(ui, &action.does, pal);
        about_a_program(ui, core, &action.does, pal);
    });
    clicked
}

fn choose(ui: &mut Ui, files: &[String], svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    lead(ui, if files.is_empty() { NO_FILES } else { WHICH }, pal);
    let mut intent = None;
    if !files.is_empty() {
        group(ui, pal, |ui| {
            for name in files {
                let link = RowSpec {
                    chevron: true,
                    ..spec(name, None)
                };
                let clicked = ui.push_id(name, |ui| row(ui, svgs, &link, pal).clicked());
                if clicked.inner {
                    intent = Some(ask(ActionIntent::File(FileIntent::Take(name.clone()))));
                }
            }
        });
    }
    let all = [
        (LOOK_AGAIN, BtnKind::Plain, true),
        (CANCEL, BtnKind::Plain, true),
    ];
    match buttons(ui, &all, pal) {
        Some(0) => Some(ask(ActionIntent::File(FileIntent::Import))),
        Some(_) => Some(to_list()),
        None => intent,
    }
}
