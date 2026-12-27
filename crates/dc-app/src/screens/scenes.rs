//! Scenes (design/mock/profiles.js, approved 2026-12-24 by the coordinator, under the owner's delegation): the list,
//! one scene, the row in Settings and the line on Home. Making one is `make`, taking a file `import`.

use std::path::PathBuf;

use dc_api::scenes::{Group, Item, Meant, Memory, Place, Run, Scene, meant};
use dc_core::DeviceId;
use egui::{Label, Margin, Ui, text::LayoutJob, vec2};

use super::Intent;
use super::headphones::footnote_of;
use super::home::{HEAD_PAD_TOP, head_line};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::route::Route;
use crate::scenes::{Ended, Kept, Note, ScenesPage};
use crate::theme::size::{
    CHECK_ACTIONS_GAP, CHECK_ACTIONS_TOP, CHECK_HEAD_BOTTOM, CHECK_LEAD_BOTTOM, CHECK_LEAD_TOP,
    CHECK_LEAD_X, CHECK_NOTE_TOP,
};
use crate::theme::text::{BODY, CHECK_NOTE, HOME_TITLE, format};
use crate::theme::tokens::Palette;
use crate::view::time::{Now, at_phrase};
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::chips::{ChipSpec, chips};
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};

pub mod import;
pub mod make;
pub mod programs;
pub mod shortcut;

/// The page's head, the row's title in Settings and the line on Home.
pub const HEAD: &str = "Scenes";
/// The row's line in Settings.
pub const ROW_SUB: &str = "Set several things at once, on one or more devices";
/// Under the head.
pub const LEAD: &str = "A scene sets several things at once, on one or more devices.";
/// In its place while there is none.
pub const EMPTY: &str = "A scene sets several things at once, on one or more devices: \"Office\" can turn noise \
                         cancelling on, make the light white and set the DPI to 1000.";
/// Makes one.
pub const NEW: &str = "New scene";
/// Puts one on.
pub const PUT_ON: &str = "Put on";
/// The other sets.
pub const KEYS_AND_EQUALIZERS: &str = "Keys and equalizers";
/// Under them.
pub const BY_HAND_NOTE: &str =
    "A device stores what its keys do, so these are only put on by hand.";
/// The group of the file.
pub const FILE: &str = "File";
/// Its rows.
pub const EXPORT: &str = "Export";
/// The line of Export.
pub const EXPORT_SUB: &str = "Scenes, keys and equalizers in one text file. No addresses, serial numbers or names of \
                              your devices, of you or of this computer.";
/// Taking one.
pub const IMPORT: &str = "Import";
/// The line of Import.
pub const IMPORT_SUB: &str = "Shows what is in a file first. Nothing is sent to a device.";
/// The button of Import.
pub const CHOOSE_FILE: &str = "Choose file\u{2026}";
/// Makes a scene again from what the devices say.
pub const AGAIN: &str = "Set again from the devices";
/// Asks whether to delete.
pub const DELETE_ASK: &str = "Delete\u{2026}";
/// Deletes.
pub const DELETE: &str = "Delete";
/// Does not.
pub const KEEP: &str = "Keep";
/// What deleting leaves alone.
pub const DELETE_SUB: &str = "Your devices stay as they are.";
/// The line of a setting that a switch by program leaves out.
pub const BY_HAND: &str = "By hand only: the device may store this";
/// Under the keys of a mouse or keyboard.
pub const KEYS_NOTE: &str = "The device stores this. Before the first change Device Center keeps a copy of what its \
                             keys do, and you can put that back on the page of the device.";

/// What a page of the scenes, or their line on Home, asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SceneIntent {
    /// Put this one on.
    PutOn(Group, String),
    /// Open its page.
    Open(Group, String),
    /// Ask whether to delete the open one, or stop asking.
    AskDelete(bool),
    /// Delete the open one.
    Delete,
    /// Make a new one.
    New,
    /// Make the open one again.
    Again,
    /// What kind the new one is.
    Kind(Group),
    /// Its name.
    Name(String),
    /// Take this setting of this device into it, or leave it out.
    Choose(DeviceId, String),
    /// Keep it.
    Save,
    /// Write the file.
    Export,
    /// Open the page that takes one.
    Import,
    /// Read this one from the Downloads folder.
    Take(String),
    /// Read this one, which was dropped on the page.
    TakePath(PathBuf),
    /// Leave out this set of the file, or take it.
    Leave(Group, String),
    /// Take the others.
    TakeShown,
    /// Give the open one a shortcut, or take it away.
    Shortcut(bool),
    /// Something about switching by program.
    Programs(programs::ProgramIntent),
    /// Something about the games.
    Game(super::games::GameIntent),
}

/// The intent of the shell for `intent`.
pub(super) fn ask(intent: SceneIntent) -> Intent {
    Intent::Scene(intent)
}

/// Draws a page of the scenes.
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    page: ScenesPage,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    ui.add_space(HEAD_PAD_TOP);
    match page {
        ScenesPage::List => list(ui, core, svgs, pal),
        ScenesPage::One => one(ui, core, svgs, pal),
        ScenesPage::New if super::games::is_new(core) => {
            super::games::make::show(ui, core, svgs, pal)
        }
        ScenesPage::New => make::show(ui, core, svgs, pal),
        ScenesPage::Import => import::show(ui, core, svgs, pal),
        ScenesPage::Games | ScenesPage::PickGame | ScenesPage::StartGame | ScenesPage::Game => {
            super::games::show(ui, core, page, svgs, pal)
        }
    }
}

pub(super) fn head(ui: &mut Ui, text: &str, pal: &Palette) {
    head_line(ui, text, HOME_TITLE, pal.text, true);
    ui.add_space(CHECK_HEAD_BOTTOM);
}

/// A line of text at the page's side padding.
fn line(ui: &mut Ui, text: &str, note: bool, ink: egui::Color32) {
    let spec = if note { CHECK_NOTE } else { BODY };
    egui::Frame::NONE
        .inner_margin(Margin::symmetric(CHECK_LEAD_X, 0))
        .show(ui, |ui| {
            let job = LayoutJob::single_section(text.to_owned(), format(spec, ink));
            ui.add(Label::new(job).wrap().selectable(false));
        });
}

pub(super) fn lead(ui: &mut Ui, text: &str, pal: &Palette) {
    ui.add_space(CHECK_LEAD_TOP);
    line(ui, text, false, pal.text_2a);
    ui.add_space(CHECK_LEAD_BOTTOM);
}

pub(super) fn note(ui: &mut Ui, text: &str, pal: &Palette) {
    note_in(ui, text, pal.red_text);
}

/// A note under the buttons.
pub(super) fn note_in(ui: &mut Ui, text: &str, ink: egui::Color32) {
    ui.add_space(CHECK_NOTE_TOP);
    line(ui, text, true, ink);
}

/// The buttons under a head; the one that was clicked.
pub(super) fn buttons(ui: &mut Ui, all: &[(&str, BtnKind, bool)], pal: &Palette) -> Option<usize> {
    let mut clicked = None;
    ui.add_space(CHECK_ACTIONS_TOP);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(CHECK_ACTIONS_GAP, CHECK_ACTIONS_GAP);
        for (index, (label, kind, enabled)) in all.iter().enumerate() {
            if btn(ui, label, *kind, false, *enabled, pal).clicked() {
                clicked = Some(index);
            }
        }
    });
    clicked
}

pub(super) fn spec<'a>(title: &'a str, sub: Option<&'a str>) -> RowSpec<'a> {
    RowSpec {
        icon: None,
        title,
        sub,
        value: None,
        chevron: false,
        danger: false,
    }
}

/// "3 settings on Studio Cans and Basilisk V3 Pro".
#[must_use]
pub fn holds(group: Group, scene: &Scene, devices: &[String]) -> String {
    let n = scene.len();
    let what = match (group, n) {
        (Group::Scenes | Group::Games, 1) => "1 setting".to_owned(),
        (Group::Scenes | Group::Games, _) => format!("{n} settings"),
        (Group::Keys, 1) => "1 key".to_owned(),
        (Group::Keys, _) => format!("{n} keys"),
        (Group::Equalizers, _) => "Equalizer".to_owned(),
    };
    let on = match devices {
        [] => return what,
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    };
    format!("{what} on {on}")
}

/// The row in Settings, in a group of its own.
pub(super) fn settings_group(ui: &mut Ui, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let mut intent = None;
    group_title(ui, HEAD, pal);
    group(ui, pal, |ui| {
        let link = RowSpec {
            chevron: true,
            ..spec(HEAD, Some(ROW_SUB))
        };
        if row(ui, svgs, &link, pal).clicked() {
            intent = Some(Intent::Go(Route::Scenes(ScenesPage::List)));
        }
    });
    intent
}

/// The line on Home (mock `SCN.home`), in a group that is open: a chip for each scene, and how the last one ended
/// unless all of it was set.
pub(super) fn home_row(
    ui: &mut Ui,
    core: &AppCore,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let hub = &core.scenes;
    let running = hub.running();
    let sub = running.map(progress).or_else(|| {
        let ended = hub.ended().filter(|e| !e.run.all_set())?;
        let failures = ended.run.failures().join(" ");
        Some(format!(
            "{}: {}. {failures}",
            ended.run.name(),
            ended.run.line()
        ))
    });
    let mut intent = None;
    let line = spec(HEAD, sub.as_deref());
    row_with(ui, svgs, &line, pal, |ui| {
        let on = |name: &str| running.is_some_and(|r| r.name() == name);
        let all: Vec<ChipSpec<'_>> = hub
            .library()
            .scenes
            .iter()
            .map(|s| ChipSpec {
                label: &s.name,
                on: false,
                pending: on(&s.name),
                enabled: !hub.put_on_by_hand(),
                dot: None,
            })
            .collect();
        let clicked = chips(ui, &all, pal.accent, pal);
        if let Some(scene) = clicked.and_then(|i| hub.library().scenes.get(i)) {
            intent = Some(ask(SceneIntent::PutOn(Group::Scenes, scene.name.clone())));
        }
    });
    intent
}

/// "Putting on Office: 1 of 3 set…".
#[must_use]
pub fn progress(run: &Run) -> String {
    format!("Putting on {}: {}\u{2026}", run.name(), run.line())
}

/// How the last scene went, or how far this one is.
fn result(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) {
    if let Some(run) = core.scenes.running() {
        let text = progress(run);
        group(ui, pal, |ui| {
            let line = StatusLine {
                text: &text,
                error: false,
                spinning: true,
                retry: Retry::None,
            };
            status_line_in_card(ui, &line, pal);
        });
    } else if let Some(ended) = core.scenes.ended() {
        let (at, tz) = core.now();
        let (kind, bold, rest) = ended_words(ended, &Now { at, tz });
        banner(ui, kind, &bold, &rest, svgs, pal);
    }
}

fn ended_words(ended: &Ended, now: &Now) -> (BannerKind, String, String) {
    let run = &ended.run;
    let bold = format!("{}: {}.", run.name(), run.line());
    let failures = run.failures();
    if failures.is_empty() {
        let rest = format!("Each device confirmed it, {}.", at_phrase(ended.at, now));
        (BannerKind::Info, bold, rest)
    } else if run.all_set() {
        // Only what was left out on purpose.
        (BannerKind::Info, bold, failures.join(" "))
    } else {
        let rest = format!("{} Nothing is tried again by itself.", failures.join(" "));
        (BannerKind::Warn, bold, rest)
    }
}

fn file_note(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) {
    let (kind, bold, rest) = match core.scenes.note() {
        None => return,
        Some(Note::Exported(name, left)) => {
            let rest = if *left > 0 {
                format!("as {name}. Left out: {left} whose model Device Center does not know.")
            } else {
                format!("as {name}.")
            };
            (
                BannerKind::Info,
                "Saved in your Downloads folder".to_owned(),
                rest,
            )
        }
        Some(Note::NotExported) => (
            BannerKind::Warn,
            "The file could not be saved".to_owned(),
            "in your Downloads folder.".to_owned(),
        ),
        Some(Note::Imported(taken)) => (
            BannerKind::Info,
            format!("{taken} imported."),
            "Nothing was sent to a device. Put a scene on when you want it.".to_owned(),
        ),
        Some(Note::NotSaved) => (
            BannerKind::Warn,
            "Your scenes could not be saved on this computer.".to_owned(),
            "They are gone when Device Center is closed.".to_owned(),
        ),
    };
    banner(ui, kind, &bold, &rest, svgs, pal);
}

fn list(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    head(ui, HEAD, pal);
    match core.scenes.kept() {
        Kept::Reading => {
            group(ui, pal, |ui| {
                let line = StatusLine {
                    text: "Reading your scenes\u{2026}",
                    error: false,
                    spinning: true,
                    retry: Retry::None,
                };
                status_line_in_card(ui, &line, pal);
            });
            return None;
        }
        Kept::Failed(error) => {
            let rest = format!("{error} It is left as it is, and nothing is changed in it.");
            banner(
                ui,
                BannerKind::Warn,
                "Your scenes could not be read.",
                &rest,
                svgs,
                pal,
            );
            return None;
        }
        Kept::Ready => {}
    }
    result(ui, core, svgs, pal);
    file_note(ui, core, svgs, pal);
    let library = core.scenes.library();
    let places = core.scene_places();
    lead(
        ui,
        if library.scenes.is_empty() {
            EMPTY
        } else {
            LEAD
        },
        pal,
    );
    let mut intent = sets(ui, core, &[Group::Scenes], &places, svgs, pal);
    if buttons(ui, &[(NEW, BtnKind::Primary, true)], pal).is_some() {
        intent = Some(ask(SceneIntent::New));
    }
    if !library.keys.is_empty() || !library.equalizers.is_empty() {
        group_title(ui, KEYS_AND_EQUALIZERS, pal);
        let others = [Group::Keys, Group::Equalizers];
        intent = sets(ui, core, &others, &places, svgs, pal).or(intent);
        footnote_of(ui, BY_HAND_NOTE, pal);
    }
    intent = programs::switch_group(ui, core, svgs, pal).or(intent);
    group_title(ui, FILE, pal);
    group(ui, pal, |ui| {
        let any = Group::ALL.iter().any(|g| !library.group(*g).is_empty());
        for (title, sub, label, enabled, asks) in [
            (EXPORT, EXPORT_SUB, EXPORT, any, SceneIntent::Export),
            (IMPORT, IMPORT_SUB, CHOOSE_FILE, true, SceneIntent::Import),
        ] {
            row_with(ui, svgs, &spec(title, Some(sub)), pal, |ui| {
                if btn(ui, label, BtnKind::Plain, true, enabled, pal).clicked() {
                    intent = Some(ask(asks));
                }
            });
        }
    });
    intent
}

/// The sets of `groups`, a row each with its button.
fn sets(
    ui: &mut Ui,
    core: &AppCore,
    groups: &[Group],
    places: &[Place],
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let library = core.scenes.library();
    let all: Vec<(Group, &Scene)> = groups
        .iter()
        .flat_map(|g| library.group(*g).iter().map(|s| (*g, s)))
        .collect();
    if all.is_empty() {
        return None;
    }
    let mut intent = None;
    group(ui, pal, |ui| {
        for (kind, scene) in all {
            let sub = holds(kind, scene, &core.scene_devices(scene, places));
            let link = RowSpec {
                chevron: true,
                ..spec(&scene.name, Some(&sub))
            };
            ui.push_id((kind, &scene.name), |ui| {
                let mut put_on = false;
                let open = row_with(ui, svgs, &link, pal, |ui| {
                    let enabled = !core.scenes.put_on_by_hand();
                    put_on = put_on_button(ui, &scene.name, enabled, pal);
                });
                if put_on {
                    intent = Some(ask(SceneIntent::PutOn(kind, scene.name.clone())));
                } else if open.clicked() {
                    intent = Some(ask(SceneIntent::Open(kind, scene.name.clone())));
                }
            });
        }
    });
    intent
}

/// "Put on", named for assistive tools with the scene it puts on.
fn put_on_button(ui: &mut Ui, name: &str, enabled: bool, pal: &Palette) -> bool {
    let button = btn(ui, PUT_ON, BtnKind::Plain, true, enabled, pal);
    let said = format!("{PUT_ON} {name}");
    button.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, &said));
    button.clicked()
}

fn one(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let (kind, scene) = core.scenes.opened()?;
    head(ui, &scene.name, pal);
    result(ui, core, svgs, pal);
    file_note(ui, core, svgs, pal);
    let mut intent = None;
    let idle = !core.scenes.put_on_by_hand();
    let asks = core.scenes.asks_to_delete();
    let clicked = buttons(
        ui,
        &[
            (PUT_ON, BtnKind::Primary, idle),
            (AGAIN, BtnKind::Plain, true),
            (DELETE_ASK, BtnKind::Plain, !asks),
        ],
        pal,
    );
    match clicked {
        Some(0) => intent = Some(ask(SceneIntent::PutOn(kind, scene.name.clone()))),
        Some(1) => intent = Some(ask(SceneIntent::Again)),
        Some(_) => intent = Some(ask(SceneIntent::AskDelete(true))),
        None => {}
    }
    if asks {
        ui.add_space(CHECK_ACTIONS_TOP);
        group(ui, pal, |ui| {
            let title = format!("Delete {}?", scene.name);
            row_with(ui, svgs, &spec(&title, Some(DELETE_SUB)), pal, |ui| {
                if btn(ui, DELETE, BtnKind::Plain, true, true, pal).clicked() {
                    intent = Some(ask(SceneIntent::Delete));
                }
                if btn(ui, KEEP, BtnKind::Plain, true, true, pal).clicked() {
                    intent = Some(ask(SceneIntent::AskDelete(false)));
                }
            });
        });
    }
    let places = core.scene_places();
    for part in &scene.parts {
        let place = match meant(part, &places) {
            Meant::One(place) => Some(place),
            Meant::None | Meant::Several => None,
        };
        let model = part.model.as_deref().unwrap_or("A device");
        let title = place.map_or(model, |p| p.name.as_str());
        group_title(ui, title, pal);
        group(ui, pal, |ui| {
            for item in &part.items {
                item_row(ui, kind, item, place, svgs, pal);
            }
        });
        if place.is_none() {
            footnote_of(ui, &not_here(part, &places), pal);
        } else if scene.by_program && untried(&part.items, place) {
            footnote_of(ui, UNTRIED, pal);
        }
    }
    if kind == Group::Keys {
        footnote_of(ui, KEYS_NOTE, pal);
    }
    if kind == Group::Scenes {
        // One that is away, or is being read, has not said what it stores.
        let switches = scene.parts.iter().any(|part| match meant(part, &places) {
            Meant::One(place) => {
                place.away.is_some()
                    || core.reads_for_scene(place)
                    || part
                        .items
                        .iter()
                        .any(|i| memory(i, Some(place)).by_program())
            }
            Meant::None | Meant::Several => true,
        });
        intent = programs::of_scene(ui, core, scene, switches, svgs, pal).or(intent);
        intent = shortcut::show(ui, core, scene, svgs, pal).or(intent);
    }
    intent
}

/// Why a part of a scene cannot be put on here.
pub(super) fn not_here(part: &dc_api::scenes::Part, places: &[Place]) -> String {
    match meant(part, places) {
        Meant::Several => "There are several devices of this model here, so it is not known which one is meant. Set the \
                           scene again from the devices."
            .to_owned(),
        Meant::One(_) | Meant::None => "No device of this model is on this computer.".to_owned(),
    }
}

pub(super) fn item_row(
    ui: &mut Ui,
    kind: Group,
    item: &Item,
    place: Option<&Place>,
    svgs: &mut Svgs,
    pal: &Palette,
) {
    let title = item_title(item, place);
    let value = dc_api::scenes::value(item);
    // Only a scene can go by program; the keys say it once for all of them.
    let sub = (matches!(kind, Group::Scenes | Group::Games)
        && memory(item, place) == Memory::MayBeStored)
        .then_some(BY_HAND);
    let line = RowSpec {
        value: Some(&value),
        ..spec(&title, sub)
    };
    row(ui, svgs, &line, pal);
}

/// Whether setting `item` there wears the device's memory, by what the device says of it.
fn memory(item: &Item, place: Option<&Place>) -> Memory {
    let title = item_title(item, place);
    let found = place.and_then(|p| p.found.iter().find(|f| f.title == title));
    item.memory(found.and_then(|f| f.kept(item)))
}

/// Under what goes by itself, where nobody is known to have tried it.
pub const UNTRIED: &str = "Nobody is known to have tried this kind of change on this model.";

/// Whether [`UNTRIED`] is to be said of one of `items`.
pub(super) fn untried(items: &[Item], place: Option<&Place>) -> bool {
    items.iter().any(|item| {
        let title = item_title(item, place);
        let found = place.and_then(|p| p.found.iter().find(|f| f.title == title));
        memory(item, place) == Memory::NotStored && found.is_some_and(|f| !f.tried_for_now)
    })
}

/// What an item is called on its device.
fn item_title(item: &Item, place: Option<&Place>) -> String {
    let name = match item {
        Item::Key { position, .. } => place.and_then(|p| p.key_names.get(position)),
        Item::Bluetooth(_) | Item::Headset(_) | Item::Input(_) => None,
    };
    name.cloned().unwrap_or_else(|| dc_api::scenes::title(item))
}
