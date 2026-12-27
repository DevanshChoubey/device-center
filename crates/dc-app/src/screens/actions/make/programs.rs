//! Choosing the program (mock `ac-new`, `-none`, `-nolist`, `-other`, `-bad`): the installed ones by name with a search, or
//! any other by its name or path, with what it is started with.

use dc_api::actions::{Installed, NoList};
use egui::{ScrollArea, Sense, Ui, WidgetInfo, WidgetType, vec2};

use super::{FIELD, LINE, change, dropped, field, spec, wrong};
use crate::actions::{Draft, DraftChange, Kind, Programs};
use crate::core::AppCore;
use crate::paint::svg::{Icon, Svgs};
use crate::screens::Intent;
use crate::screens::actions::waits;
use crate::theme::text::{ROW_SUB, ROW_TITLE};
use crate::theme::tokens::Palette;
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::{galley_ellipsized, paint_icon, radius, square};

/// The field that searches.
pub(super) const SEARCH: &str = "Search the installed programs";
/// Leads to the fields.
pub(super) const ANOTHER: &str = "Another program\u{2026}";
/// The field of the program.
pub(super) const PROGRAM: &str = "Program";
/// The fields of what it is started with.
pub(super) const WITH: &str = "Started with";
/// Under the fields.
pub(super) const NOTE: &str = "Each line is handed over as it is, also with spaces in it. No command line reads it, so \
                               signs like ; | and $ do nothing special.";
/// The height of the list, which scrolls inside it: "Another program…" and "Save" stay in reach.
const LIST: f32 = 300.0;
const ROW: f32 = 34.0;
/// The most letters of the search.
pub(in crate::screens) const SEARCH_LETTERS: usize = 100;

/// The rows under "What to open".
pub(super) fn show(
    ui: &mut Ui,
    core: &AppCore,
    draft: &Draft,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    match core.actions.programs() {
        Programs::None(why) => {
            let why = match why {
                NoList::Sandbox => {
                    "Installed as a Flatpak, Device Center cannot see or start the programs of this computer."
                }
                NoList::Nothing => {
                    "This system did not give Device Center a list of the installed programs. Write the program here \
                     instead."
                }
            };
            let line = RowSpec {
                value: Some("\u{2014}"),
                ..spec("Installed programs", Some(why))
            };
            row(ui, svgs, &line, pal);
            by_hand(ui, draft, svgs, pal)
        }
        Programs::Unknown | Programs::Reading | Programs::There(_)
            if draft.kind == Kind::Program =>
        {
            let mut intent = None;
            let line = spec("Installed programs", Some("Choose one from the list"));
            row_with(ui, svgs, &line, pal, |ui| {
                if btn(ui, "Show the list", BtnKind::Plain, true, true, pal).clicked() {
                    intent = Some(change(DraftChange::Kind(Kind::Installed)));
                }
            });
            by_hand(ui, draft, svgs, pal).or(intent)
        }
        Programs::Unknown | Programs::Reading => {
            waits(ui, "Looking for the installed programs\u{2026}", pal);
            None
        }
        Programs::There(all) => list(ui, all, draft, svgs, pal),
    }
}

/// The installed programs with the search in their name.
fn list(
    ui: &mut Ui,
    all: &[Installed],
    draft: &Draft,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let mut intent = None;
    let pad = egui::Margin::symmetric(16, 12);
    egui::Frame::NONE.inner_margin(pad).show(ui, |ui| {
        let size = vec2(ui.available_width(), FIELD.y);
        if let Some(text) = field(ui, SEARCH, &draft.search, size, SEARCH_LETTERS, pal) {
            intent = Some(change(DraftChange::Search(text)));
        }
    });
    let wanted = draft.search.trim().to_lowercase();
    let found: Vec<&Installed> = all
        .iter()
        .filter(|p| p.name.to_lowercase().contains(&wanted))
        .collect();
    if found.is_empty() {
        let title = format!(
            "No program has \u{201c}{}\u{201d} in its name",
            draft.search.trim()
        );
        let sub = "It may have another name here, or no entry among the installed programs.";
        row(ui, svgs, &spec(&title, Some(sub)), pal);
    } else if let Some(program) = rows(ui, all, &found, draft, svgs, pal) {
        intent = Some(change(DraftChange::Installed(program)));
    }
    let more = RowSpec {
        chevron: true,
        ..spec(
            ANOTHER,
            Some("By its name or path, with what it is started with"),
        )
    };
    if row(ui, svgs, &more, pal).clicked() {
        intent = Some(change(DraftChange::Kind(Kind::Program)));
    }
    intent
}

fn rows(
    ui: &mut Ui,
    all: &[Installed],
    found: &[&Installed],
    draft: &Draft,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Installed> {
    let mut chosen = None;
    let spacing = std::mem::take(&mut ui.spacing_mut().item_spacing);
    ScrollArea::vertical()
        .id_salt("dc-programs")
        .max_height(LIST)
        .auto_shrink([false, true])
        .show_rows(ui, ROW, found.len(), |ui, shown| {
            for program in found.get(shown).into_iter().flatten() {
                let twice = all.iter().filter(|p| p.name == program.name).count() > 1;
                let on = draft.installed.as_ref() == Some(*program);
                if one(ui, program, twice, on, svgs, pal) {
                    chosen = Some((*program).clone());
                }
            }
        });
    ui.spacing_mut().item_spacing = spacing;
    ui.add_space(6.0);
    chosen
}

/// One program. Of two with the same name, each has its entry beside the name.
fn one(
    ui: &mut Ui,
    program: &Installed,
    twice: bool,
    on: bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> bool {
    let size = vec2(ui.available_width(), ROW);
    let (_, area) = ui.allocate_space(size);
    let rect = area.shrink2(vec2(8.0, 1.0));
    let id = ui.id().with(("dc-program", &program.id));
    let response = ui.interact(rect, id, Sense::click());
    let said = if twice {
        format!("{}, {}", program.name, program.id)
    } else {
        program.name.clone()
    };
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, on, said.clone()));
    crate::widgets::focus::register(&response, 10.0);
    if on || response.hovered() {
        let fill = if on { pal.fill_2 } else { pal.fill };
        ui.painter().rect_filled(rect, radius(10.0), fill);
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let room = rect.width() - 50.0;
    let name = galley_ellipsized(ui, &program.name, ROW_TITLE, pal.text, room);
    let middle = rect.center().y;
    let left = rect.left() + 12.0;
    let after = left + name.size().x + 10.0;
    let place = egui::pos2(left, middle - name.size().y / 2.0);
    ui.painter().galley(place, name, pal.text);
    if twice {
        let room = (rect.right() - 40.0 - after).max(0.0);
        let entry = galley_ellipsized(ui, &program.id, ROW_SUB, pal.text_2a, room);
        let place = egui::pos2(after, middle - entry.size().y / 2.0);
        ui.painter().galley(place, entry, pal.text_2a);
    }
    if on {
        let centre = egui::pos2(rect.right() - 18.0, middle);
        let mark = egui::Rect::from_center_size(centre, square(14.0));
        paint_icon(ui, svgs, Icon::Check, pal.accent, mark);
    }
    response.clicked()
}

/// A program by its name or path, and what it is started with, one thing in each field.
fn by_hand(ui: &mut Ui, draft: &Draft, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let mut intent = dropped(ui).map(|path| change(DraftChange::Program(path)));
    let sub = "Its name or full path. You can also drop it on this page.";
    row_with(ui, svgs, &spec(PROGRAM, Some(sub)), pal, |ui| {
        if let Some(program) = field(ui, PROGRAM, &draft.program, FIELD, LINE, pal) {
            intent = Some(change(DraftChange::Program(program)));
        }
    });
    if draft.is_missing() {
        wrong(ui, "There is no such program on this computer.", pal);
    }
    for (at, arg) in draft.args.iter().enumerate() {
        ui.push_id(("arg", at), |ui| {
            row_with(ui, svgs, &spec(WITH, None), pal, |ui| {
                let remove = btn(ui, "Remove", BtnKind::Plain, true, true, pal);
                let number = at.saturating_add(1);
                remove.widget_info(|| {
                    WidgetInfo::labeled(WidgetType::Button, true, format!("Remove: {number}"))
                });
                if remove.clicked() {
                    intent = Some(change(DraftChange::RemoveArg(at)));
                }
                let name = format!("{WITH} {number}");
                if let Some(text) = field(ui, &name, arg, FIELD, LINE, pal) {
                    intent = Some(change(DraftChange::Arg(at, text)));
                }
            });
        });
    }
    row_with(
        ui,
        svgs,
        &spec("Add something to start it with", None),
        pal,
        |ui| {
            if btn(ui, "Add", BtnKind::Plain, true, true, pal).clicked() {
                intent = Some(change(DraftChange::AddArg));
            }
        },
    );
    intent
}
