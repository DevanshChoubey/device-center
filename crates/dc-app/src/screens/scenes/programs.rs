//! Switching by the program in front (mock `sc-program*`, `sc-one-gnome`): the group on the list and the one of a scene.

use dc_api::desktop::front::{FrontState, NotPossible};
use dc_api::scenes::{MAX_PROGRAMS, Memory, Scene};
use egui::{Margin, Ui};

use super::{SceneIntent, ask, spec};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::screens::Intent;
use crate::screens::headphones::footnote_of;
use crate::theme::tokens::Palette;
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::chips::{ChipSpec, chips_left};
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::switch::{SwitchState, switch};

/// The group on the list.
pub const TITLE: &str = "By program";
/// Its switch.
pub const SWITCH: &str = "Switch by the program in front";
/// Under it while it is off.
pub const OFF: &str = "Off. Device Center does not look at which program is in front.";
/// While it is on.
pub const ON: &str = "Puts a scene on when one of its programs has been in front for some seconds.";
/// While it is on and no scene has a program.
pub const NO_LISTS: &str = "On, but no scene has a program yet. Add one on the page of a scene.";
/// While it is on and the desktop does not answer.
pub const FAILED: &str =
    "The desktop did not say which program is in front. Turn it off and on to try again.";
/// Over what is put on when no listed program is in front.
pub const OTHERWISE: &str = "When none of them is in front";
/// The choice that puts nothing on.
pub const NOTHING: &str = "Change nothing";
/// What the app looks at.
pub const NOTE: &str = "While this is on, Device Center looks at the name of the program in front and compares it with your \
                        lists. The name stays on this computer and is never sent or logged.";
/// On GNOME with Wayland.
pub const GNOME: &str = "Not possible on this desktop: GNOME on Wayland does not tell other programs which one is in \
                         front. In a GNOME session on X11, where there is one, it works.";
/// On a desktop with no way that is known here.
pub const DESKTOP: &str =
    "Not possible on this desktop: it does not tell other programs which one is in front.";
/// In a Flatpak on Plasma.
pub const SANDBOX: &str = "Not possible in this Flatpak: it would need one more permission to ask Plasma which program \
                           is in front.";
/// The group of a scene.
pub const PROGRAMS: &str = "Programs";
/// It has none.
pub const NONE: &str = "No programs";
/// Under it.
pub const NONE_SUB: &str = "The scene is put on by hand, from the tray or by a shortcut.";
/// Adds one.
pub const ADD: &str = "Add a program";
/// Under it.
pub const ADD_SUB: &str = "Then bring it to the front once";
/// While one is waited for.
pub const PICK: &str = "Bring the program to the front now";
/// Under it.
pub const PICK_SUB: &str = "The next one in front is added";
/// Under the programs of a scene while the switch is off.
pub const IS_OFF: &str = "Switching by program is off. Turn it on under Scenes.";
/// Under the programs of a scene that has noise control.
pub const NOISE: &str = "Noise control changes at most once in 30 seconds this way, and what you change yourself stays.";
/// Under the programs of a scene in which nothing may be switched that way.
pub const NOTHING_TO_SWITCH: &str = "A program changes nothing in this scene: its devices may store all of it. Put it on \
                                     by hand, from the tray or by a shortcut.";

/// What the two groups ask for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgramIntent {
    /// Switch by the program in front, or stop.
    Switch(bool),
    /// The scene for when no listed program is in front; `None` changes nothing.
    Otherwise(Option<String>),
    /// Add the next program in front to the open scene, or stop waiting for it.
    Add(bool),
    /// Take this program from the open scene.
    Remove(String),
}

const PICK_PAD: Margin = Margin {
    left: 16,
    right: 16,
    top: 0,
    bottom: 14,
};

const fn why(not: NotPossible) -> &'static str {
    match not {
        NotPossible::Gnome => GNOME,
        NotPossible::Desktop => DESKTOP,
        NotPossible::Sandbox => SANDBOX,
    }
}

/// The group on the list of the scenes.
pub(super) fn switch_group(
    ui: &mut Ui,
    core: &AppCore,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let library = core.scenes.library();
    let on = library.by_program;
    let possible = core.no_programs().is_none();
    let sub = match core.front_state() {
        Some(FrontState::NotPossible(not)) => why(not),
        Some(FrontState::Failed) if on => FAILED,
        Some(FrontState::Starting | FrontState::Watching | FrontState::Failed) | None => {
            match (on, library.follows_programs()) {
                (false, _) => OFF,
                (true, false) => NO_LISTS,
                (true, true) => ON,
            }
        }
    };
    group_title(ui, TITLE, pal);
    let mut intent = None;
    group(ui, pal, |ui| {
        // One that is on can always be turned off.
        if !possible && !on {
            let line = RowSpec {
                value: Some("\u{2014}"),
                ..spec(SWITCH, Some(sub))
            };
            row(ui, svgs, &line, pal);
            return;
        }
        intent = by_program(ui, on, sub, svgs, pal);
        if on && possible {
            intent = otherwise(ui, core, svgs, pal).or(intent.take());
        }
    });
    if possible {
        footnote_of(ui, NOTE, pal);
    }
    intent
}

fn otherwise(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let library = core.scenes.library();
    let now = library.otherwise.as_deref();
    row(ui, svgs, &spec(OTHERWISE, None), pal);
    let names = std::iter::once(None).chain(library.scenes.iter().map(|s| Some(s.name.as_str())));
    let names: Vec<Option<&str>> = names.collect();
    let all: Vec<ChipSpec<'_>> = names
        .iter()
        .map(|name| ChipSpec {
            label: name.unwrap_or(NOTHING),
            on: *name == now,
            pending: false,
            enabled: true,
            dot: None,
        })
        .collect();
    let clicked = egui::Frame::NONE
        .inner_margin(PICK_PAD)
        .show(ui, |ui| chips_left(ui, &all, pal.accent, pal));
    let name = names.get(clicked.inner?)?;
    Some(ask(SceneIntent::Programs(ProgramIntent::Otherwise(
        name.map(str::to_owned),
    ))))
}

/// The programs of `scene`. `switches`: a program may change one of its settings, as far as
/// is known.
pub(super) fn of_scene(
    ui: &mut Ui,
    core: &AppCore,
    scene: &Scene,
    switches: bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    group_title(ui, PROGRAMS, pal);
    if let Some(not) = core.no_programs() {
        group(ui, pal, |ui| {
            let line = RowSpec {
                value: Some("\u{2014}"),
                ..spec(PROGRAMS, Some(why(not)))
            };
            row(ui, svgs, &line, pal);
        });
        return None;
    }
    let mut intent = None;
    group(ui, pal, |ui| {
        intent = names(ui, core, scene, svgs, pal);
    });
    if scene.programs.is_empty() {
        return intent;
    }
    if !core.scenes.library().by_program {
        footnote_of(ui, IS_OFF, pal);
    }
    if !switches {
        footnote_of(ui, NOTHING_TO_SWITCH, pal);
    } else if scene
        .parts
        .iter()
        .flat_map(|p| &p.items)
        .any(|i| i.memory(None) == Memory::Often)
    {
        footnote_of(ui, NOISE, pal);
    }
    intent
}

/// The one switch.
fn by_program(ui: &mut Ui, on: bool, sub: &str, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let mut intent = None;
    row_with(ui, svgs, &spec(SWITCH, Some(sub)), pal, |ui| {
        let shown = if on {
            SwitchState::On
        } else {
            SwitchState::Off
        };
        let drawn = switch(ui, shown, false, true, pal);
        drawn.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, SWITCH)
        });
        if drawn.clicked() {
            intent = Some(ask(SceneIntent::Programs(ProgramIntent::Switch(!on))));
        }
    });
    intent
}

/// A row per program, and the one that adds another.
fn names(
    ui: &mut Ui,
    core: &AppCore,
    scene: &Scene,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let mut intent = None;
    let adding = core.scenes.adds_program();
    if scene.programs.is_empty() && !adding {
        row(ui, svgs, &spec(NONE, Some(NONE_SUB)), pal);
    }
    for program in &scene.programs {
        ui.push_id(program, |ui| {
            row_with(ui, svgs, &spec(program, None), pal, |ui| {
                let button = btn(ui, "Remove", BtnKind::Plain, true, true, pal);
                let said = format!("Remove {program}");
                button.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &said)
                });
                if button.clicked() {
                    let remove = ProgramIntent::Remove(program.clone());
                    intent = Some(ask(SceneIntent::Programs(remove)));
                }
            });
        });
    }
    let (title, sub, label) = if adding {
        (PICK, PICK_SUB, "Cancel")
    } else {
        (ADD, ADD_SUB, "Add\u{2026}")
    };
    let room = scene.programs.len() < MAX_PROGRAMS;
    row_with(ui, svgs, &spec(title, Some(sub)), pal, |ui| {
        if btn(ui, label, BtnKind::Plain, true, room || adding, pal).clicked() {
            intent = Some(ask(SceneIntent::Programs(ProgramIntent::Add(!adding))));
        }
    });
    intent
}
