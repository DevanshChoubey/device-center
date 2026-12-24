//! Switching by the program in front (mock `sc-program*`, `sc-one-gnome`): the group on the list and the one of a scene.

use dc_api::desktop::front::{FrontState, NotPossible};
use dc_api::scenes::{MAX_PROGRAMS, Scene};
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
pub const ON: &str = "Puts a scene on when one of its programs comes to the front.";
/// While it is on and the desktop does not answer.
pub const FAILED: &str =
    "The desktop did not say which program is in front. Turn it off and on to try again.";
/// Over what is put on when no listed program is in front.
pub const OTHERWISE: &str = "When none of them is in front";
/// The choice that puts nothing on.
pub const NOTHING: &str = "Change nothing";
/// Under the group while it is on.
pub const NOTE: &str = "The name of the program in front is compared with your lists and forgotten. It is never stored \
                        or logged. What a device stores in its memory is not changed this way, because that memory \
                        wears out.";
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
    let on = library.by_program.on;
    let state = core.front_state();
    group_title(ui, TITLE, pal);
    let mut intent = None;
    let sub = match state {
        Some(FrontState::NotPossible(not)) => why(not),
        Some(FrontState::Failed) if on => FAILED,
        Some(FrontState::Starting | FrontState::Watching | FrontState::Failed) | None => {
            if on {
                ON
            } else {
                OFF
            }
        }
    };
    group(ui, pal, |ui| {
        if core.no_programs().is_some() && !on {
            let line = RowSpec {
                value: Some("\u{2014}"),
                ..spec(SWITCH, Some(sub))
            };
            row(ui, svgs, &line, pal);
            return;
        }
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
        if on {
            intent = otherwise(ui, core, svgs, pal).or(intent.take());
        }
    });
    if on {
        footnote_of(ui, NOTE, pal);
    }
    intent
}

fn otherwise(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let library = core.scenes.library();
    let now = library.by_program.otherwise.as_deref();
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

/// The programs of `scene`. `switches`: a program may change one of its settings, as far as is known.
pub(super) fn of_scene(
    ui: &mut Ui,
    core: &AppCore,
    scene: &Scene,
    switches: bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let mut intent = None;
    let adding = core.scenes.adds_program();
    group_title(ui, PROGRAMS, pal);
    group(ui, pal, |ui| {
        if let Some(not) = core.no_programs() {
            let line = RowSpec {
                value: Some("\u{2014}"),
                ..spec(PROGRAMS, Some(why(not)))
            };
            row(ui, svgs, &line, pal);
        } else if scene.programs.is_empty() && !adding {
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
                        intent = Some(ask(SceneIntent::Programs(ProgramIntent::Remove(
                            program.clone(),
                        ))));
                    }
                });
            });
        }
        if core.no_programs().is_some() {
            return;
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
    });
    if core.no_programs().is_none() && !scene.programs.is_empty() {
        if !switches {
            footnote_of(ui, NOTHING_TO_SWITCH, pal);
        } else if !core.scenes.library().by_program.on {
            footnote_of(ui, IS_OFF, pal);
        }
    }
    intent
}
