//! Mouse buttons (design/mock/mouse-buttons.js, proposed 2027-01-01): the Logitech mice, one mouse with its buttons
//! and its programs, one button. What is chosen is kept on this computer (`core::mouse_buttons`); nothing is written to
//! a mouse.

use dc_api::desktop::front::NotPossible;
use dc_api::input_devices::buttons::{ButtonInfo, ButtonsState};
use dc_core::DeviceId;
use dc_core::buttons::ButtonMove;
use egui::Ui;

use super::Intent;
use super::headphones::footnote_of;
use super::home::HEAD_PAD_TOP;
use super::scenes::{buttons, head, lead, spec};
use super::sony_touch::pick_specs;
use crate::actions::ActionIntent;
use crate::core::{AppCore, Mouse};
use crate::paint::svg::Svgs;
use crate::route::InputSub;
use crate::theme::tokens::Palette;
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::chips::ChipSpec;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};

/// The page's head.
pub const HEAD: &str = "Buttons in this app";
const LEAD: &str = "A button of a Logitech mouse can do an action: open something, type a text, press keys, put a scene on \
     or use the mouse. It works only while Device Center is running. Closed, or when the mouse is switched off and on, \
     the button does what it always does.";
const FOOT: &str = "The left and right button are never given to an action, and keyboards are never touched. Nothing is \
     kept in the mouse. Nobody is known to have tried this on your model.";
const SEVERAL: &str = "Choose several and they are done one after the other, in the order you choose them. If one fails, the \
     rest is not done.";
const MOVES: &str = "While you hold a button that has a movement, Device Center is told how far the mouse moved. It reads \
     nothing else of what you do with the mouse. Pressing it without moving does only what is chosen for Press.";
const NOT_MOVABLE: &str = "This button cannot be held and moved.";
const NONE: &str = "No Logitech mouse whose buttons can be told apart is on";
const NONE_SUB: &str = "Switch it on, or connect its receiver.";
const OWN: &str = "Does what it always does";
const NOTHING: &str = "Nothing";
const NEW: &str = "New action\u{2026}";
const ASKING: &str = "Asking the mouse which buttons it has\u{2026}";
const ADDING: &str =
    "Switch to the program now. Device Center takes the next one that comes to the front.";
const NO_FRONT: &str = "This desktop does not say which program is in front.";

/// What these pages ask for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ButtonsIntent {
    /// Open a page of this mouse.
    Open(DeviceId, InputSub),
    /// Give one way of a button an action, or none.
    Choose {
        /// The mouse.
        mouse: DeviceId,
        /// The button.
        button: u16,
        /// How it is used.
        way: ButtonMove,
        /// The action; `None` is nothing.
        action: Option<String>,
    },
    /// Show the buttons of this program; `None` is "Always".
    Program(Option<String>),
    /// Take the next program in front for this mouse; `None` stops waiting.
    AddProgram(Option<DeviceId>),
    /// Take a program's buttons away.
    RemoveProgram(DeviceId, String),
}

fn ask(intent: ButtonsIntent) -> Intent {
    Intent::Buttons(intent)
}

fn the_mouse(core: &AppCore, id: DeviceId) -> Option<Mouse> {
    core.button_mice().into_iter().find(|m| m.id == id)
}

fn state_of(core: &AppCore, id: DeviceId) -> ButtonsState {
    core.input_devices
        .button_states()
        .remove(&id)
        .unwrap_or_default()
}

/// The page of one mouse: its buttons and its programs.
pub(super) fn mouse(
    ui: &mut Ui,
    core: &AppCore,
    id: DeviceId,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    ui.add_space(HEAD_PAD_TOP);
    let Some(found) = the_mouse(core, id) else {
        head(ui, HEAD, pal);
        group(ui, pal, |ui| {
            row(ui, svgs, &spec(NONE, Some(NONE_SUB)), pal);
        });
        return None;
    };
    head(ui, &found.name, pal);
    lead(ui, LEAD, pal);
    let state = state_of(core, id);
    if core.buttons.failed {
        banner(
            ui,
            BannerKind::Warn,
            "What you chose could not be read.",
            "The file is left as it is, and nothing is written over it.",
            svgs,
            pal,
        );
    }
    if let Some(problem) = &state.problem {
        banner(ui, BannerKind::Warn, &capital(problem), "", svgs, pal);
    }
    let front = core.no_programs();
    if matches!(
        front,
        Some(NotPossible::Gnome | NotPossible::Desktop | NotPossible::Sandbox)
    ) {
        banner(
            ui,
            BannerKind::Info,
            NO_FRONT,
            "Buttons do the same in every program.",
            svgs,
            pal,
        );
    }
    if state.buttons.is_empty() {
        group(ui, pal, |ui| {
            let line = StatusLine {
                text: ASKING,
                error: false,
                spinning: state.problem.is_none(),
                retry: Retry::None,
            };
            status_line_in_card(ui, &line, pal);
        });
        return None;
    }
    let mut intent = None;
    if front.is_none() {
        intent = programs(ui, core, id, pal);
    }
    group_title(ui, "Buttons", pal);
    group(ui, pal, |ui| {
        for button in &state.buttons {
            let sub = summary(core, id, button);
            let link = RowSpec {
                chevron: true,
                ..spec(&button.name, Some(&sub))
            };
            ui.push_id(button.button, |ui| {
                if row(ui, svgs, &link, pal).clicked() {
                    let page = InputSub::AppButton(button.button);
                    intent = Some(ask(ButtonsIntent::Open(id, page)));
                }
            });
        }
    });
    footnote_of(ui, FOOT, pal);
    intent
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    format!("{}{}.", first.to_uppercase(), chars.as_str())
}

/// "Press: Open Files · Hold and move left: Office", and what a program changes.
fn summary(core: &AppCore, mouse: DeviceId, button: &ButtonInfo) -> String {
    let said: Vec<String> = ButtonMove::ALL
        .into_iter()
        .filter_map(|way| {
            let all = core.button_choice(mouse, button.button, way);
            (!all.is_empty()).then(|| format!("{}: {}", way_words(way), all.join(", then ")))
        })
        .collect();
    if said.is_empty() {
        OWN.to_owned()
    } else {
        said.join(" \u{b7} ")
    }
}

fn way_words(way: ButtonMove) -> &'static str {
    match way {
        ButtonMove::Press => "Press",
        ButtonMove::Up => "Hold and move up",
        ButtonMove::Down => "Hold and move down",
        ButtonMove::Left => "Hold and move left",
        ButtonMove::Right => "Hold and move right",
    }
}

/// The group "For": "Always", the programs, and adding one.
fn programs(ui: &mut Ui, core: &AppCore, mouse: DeviceId, pal: &Palette) -> Option<Intent> {
    let mut intent = None;
    group_title(ui, "For", pal);
    let shown = core.buttons.shown.as_deref();
    group(ui, pal, |ui| {
        if core.buttons.adding == Some(mouse) {
            let line = StatusLine {
                text: ADDING,
                error: false,
                spinning: true,
                retry: Retry::None,
            };
            status_line_in_card(ui, &line, pal);
            if btn(ui, "Cancel", BtnKind::Plain, true, true, pal).clicked() {
                intent = Some(ask(ButtonsIntent::AddProgram(None)));
            }
            return;
        }
        let kept = core.buttons.kept().programs(mouse);
        let mut labels = vec!["Always"];
        labels.extend(kept.iter());
        labels.push("Add a program\u{2026}");
        let specs: Vec<ChipSpec<'_>> = labels
            .iter()
            .enumerate()
            .map(|(i, label)| ChipSpec {
                label,
                on: match (i, shown) {
                    (0, None) => true,
                    (_, Some(p)) => *label == p,
                    _ => false,
                },
                pending: false,
                enabled: true,
                dot: None,
            })
            .collect();
        let names: Vec<String> = labels.iter().map(|l| format!("For: {l}")).collect();
        if let Some(i) = pick_specs(ui, &specs, &names, pal.accent, pal) {
            let last = labels.len().saturating_sub(1);
            intent = Some(ask(if i == 0 {
                ButtonsIntent::Program(None)
            } else if i == last {
                ButtonsIntent::AddProgram(Some(mouse))
            } else {
                ButtonsIntent::Program(labels.get(i).map(|l| (*l).to_owned()))
            }));
        }
    });
    if let Some(program) = shown {
        footnote_of(
            ui,
            &format!(
                "For {program}, a button without an action of its own does what it does always."
            ),
            pal,
        );
        let label = format!("Remove {program}");
        if buttons(ui, &[(&label, BtnKind::Plain, true)], pal).is_some() {
            intent = Some(ask(ButtonsIntent::RemoveProgram(mouse, program.to_owned())));
        }
    }
    intent
}

/// The page of one button: what each way of using it does.
pub(super) fn one_button(
    ui: &mut Ui,
    core: &AppCore,
    mouse: DeviceId,
    button: u16,
    pal: &Palette,
) -> Option<Intent> {
    ui.add_space(HEAD_PAD_TOP);
    let state = state_of(core, mouse);
    let info = state.buttons.iter().find(|b| b.button == button);
    let (Some(found), Some(info)) = (the_mouse(core, mouse), info) else {
        head(ui, HEAD, pal);
        return None;
    };
    head(ui, &info.name, pal);
    lead(
        ui,
        &format!("Choose what {} of {} does.", info.name, found.name),
        pal,
    );
    let mut intent = None;
    let ways: &[ButtonMove] = if info.movement {
        &ButtonMove::ALL
    } else {
        &[ButtonMove::Press]
    };
    let library = core.actions.library();
    let names: Vec<&str> = library.actions.iter().map(|a| a.name.as_str()).collect();
    for &way in ways {
        group_title(ui, way_words(way), pal);
        let chosen = core.button_choice(mouse, button, way);
        group(ui, pal, |ui| {
            let mut labels = vec![NOTHING];
            labels.extend(&names);
            labels.push(NEW);
            let specs: Vec<ChipSpec<'_>> = labels
                .iter()
                .enumerate()
                .map(|(i, label)| ChipSpec {
                    label,
                    on: if chosen.is_empty() {
                        i == 0
                    } else {
                        i > 0 && chosen.iter().any(|c| c == label)
                    },
                    pending: false,
                    enabled: true,
                    dot: None,
                })
                .collect();
            let spoken: Vec<String> = labels
                .iter()
                .map(|l| format!("{} {}: {l}", info.name, way_words(way)))
                .collect();
            ui.push_id(way.word(), |ui| {
                if let Some(i) = pick_specs(ui, &specs, &spoken, pal.accent, pal) {
                    intent = Some(if i == labels.len().saturating_sub(1) {
                        Intent::Action(ActionIntent::New)
                    } else {
                        ask(ButtonsIntent::Choose {
                            mouse,
                            button,
                            way,
                            action: (i > 0)
                                .then(|| labels.get(i).copied())
                                .flatten()
                                .map(str::to_owned),
                        })
                    });
                }
            });
        });
    }
    let first = if info.movement { MOVES } else { NOT_MOVABLE };
    footnote_of(ui, &format!("{SEVERAL} {first} {FOOT}"), pal);
    intent
}
