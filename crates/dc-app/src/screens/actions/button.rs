//! The kind "Actions" on the page of what each button does (mock `ac-button*`): which action a button has, giving it one,
//! and why there may be none. Macros that a device stores are another kind beside it.

use dc_api::actions::{Action, ActionKey};
use dc_api::input_devices::{KeyChange, KeyRequest};
use dc_core::DeviceId;
use egui::Ui;

use super::{Intent, RUNS, ask, key_words, spec, why};
use crate::actions::{ActionIntent, GiveStage, Kept};
use crate::core::AppCore;
use crate::core::actions::{Was, key_of};
use crate::paint::svg::Svgs;
use crate::screens::input::both::instead_of_macro;
use crate::screens::sony_touch::{note_line, pick_specs, write_line};
use crate::theme::tokens::Palette;
use crate::view::galaxy::WriteLine;
use crate::view::input::{ActionKind, ChosenKey, KeysView};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::chips::ChipSpec;
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::status_line::caution_in_card;

/// Over the chips: what sets an action apart from a macro the device stores.
pub const BY: &str = "Done by Device Center, while it runs";
/// The last chip.
pub const NEW: &str = "New action\u{2026}";
/// While the desktop asks.
pub const WAIT: &str =
    "Waiting for your desktop. Click Add in its window; the key there is for this action.";
/// While the devices are read.
pub const LOOKS: &str = "Looking which keys are in use\u{2026}";
/// While the action is written to the disk.
pub const SAVES: &str = "Saving the action\u{2026}";
/// While the device takes another change.
pub const NEXT: &str = "Waiting until the device has taken the change before\u{2026}";
/// When the actions could not be written.
pub const NOT_SAVED: &str =
    "Your actions could not be saved on this computer, so nothing was changed on the device.";
/// Beside each of them.
pub const CANCEL: &str = "Cancel";
/// When it gave none.
pub const REFUSED: &str =
    "Your desktop did not give Device Center the key, so nothing was changed on the device.";
/// When none is left.
pub const NONE_LEFT: &str =
    "All keys for actions are in use. Delete an action that no button needs.";

/// The footnote's part about actions.
pub(crate) fn foot() -> String {
    format!(
        "The device stores a key that no usual keyboard has, and Device Center does the action when that key comes. It \
         hears no other key. {RUNS} On another computer the button does nothing."
    )
}

/// Has the page call the keys of actions by the names of the actions.
pub(crate) fn name(view: &mut KeysView, core: &AppCore, device: DeviceId) {
    let library = core.actions.library();
    let mut named: Vec<(ActionKey, &Action)> = library
        .actions
        .iter()
        .filter_map(|a| Some((a.key?, a)))
        .collect();
    // "Shift F16" before "F16", which is a part of it.
    named.sort_by_key(|(key, _)| std::cmp::Reverse(key_words(*key).len()));
    for cell in &mut view.keys {
        let action = cell.now.and_then(key_of).and_then(|k| library.with_key(k));
        if let Some(action) = action {
            cell.does.clone_from(&action.name);
            cell.instead = Some(format!("the action {}", action.name));
        }
    }
    let line = match &mut view.line {
        WriteLine::None => None,
        WriteLine::Waiting(text)
        | WriteLine::NotConfirmed { text }
        | WriteLine::Refused(text)
        | WriteLine::NotOffered(text) => Some(text),
    };
    if let Some(text) = line {
        for (key, action) in &named {
            let key = key_words(*key);
            let as_action = format!(" as the action {}", action.name);
            *text = text.replace(&format!(" as {key}"), &as_action);
        }
    }
    let Some(chosen) = &mut view.chosen else {
        return;
    };
    // Where the one that waits can be cancelled.
    let giving = core.actions.giving().filter(|g| {
        let here = (g.device, g.position) == (device, chosen.position);
        here && waiting(&g.stage).is_some()
    });
    if giving.is_some() {
        chosen.kind = ActionKind::Actions;
    }
    let Some(now) = chosen.now else { return };
    if let Some(action) = key_of(now).and_then(|k| library.with_key(k)) {
        let off = if action.on { "" } else { ", which is off" };
        chosen.does = format!("Does now: the action {}{off}", action.name);
        chosen.kind = ActionKind::Actions;
    } else if let Some((was, key)) = core.was_of(now).zip(key_of(now)) {
        let key = key_words(key);
        chosen.does = match was {
            Was::Deleted => format!("Does now: {key}, an action that was deleted"),
            Was::Replaced(name) => format!("Does now: {key}, the old key of {name}"),
        };
        chosen.kind = ActionKind::Actions;
    }
}

/// Draws what stands under the kinds while "Actions" is open.
pub(crate) fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: DeviceId,
    (view, chosen): (&KeysView, &ChosenKey),
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let nothing = |ui: &mut Ui, svgs: &mut Svgs, why: &str| {
        let line = RowSpec {
            value: Some("\u{2014}"),
            ..spec("No action can be chosen", Some(why))
        };
        row(ui, svgs, &line, pal);
    };
    if let Some(no) = core.no_action_keys() {
        nothing(ui, svgs, why(no));
        return None;
    }
    if *core.actions.kept() == Kept::Failed {
        nothing(
            ui,
            svgs,
            "Your actions could not be read. They are off until the file can be read.",
        );
        return None;
    }
    who_does_it(ui, view, pal);
    let library = core.actions.library();
    let position = chosen.position;
    let offered = core.actions.offered(device, position);
    if let Some(name) = offered.filter(|n| library.get(n).is_some()) {
        let title = format!("{name} is ready");
        let sub = "Click it below to give it to this button.";
        row(ui, svgs, &spec(&title, Some(sub)), pal);
        ui.add_space(8.0);
    }
    let giving = core.actions.giving();
    let here = giving.filter(|g| (g.device, g.position) == (device, position));
    let asking = giving.is_some_and(|g| waiting(&g.stage).is_some());
    let enabled = view.enabled && !asking;
    let has = chosen.now.and_then(key_of);
    let waits = |action: &Action| {
        let asked = here.is_some_and(|g| g.name == action.name && asking);
        let stroke = action.key.and_then(ActionKey::stroke);
        let sent = stroke.map(|s| KeyRequest::One(position, KeyChange::Key(s)));
        asked || (sent.is_some() && view.waits_for() == sent)
    };
    // The one that was just made is the first.
    let mut all: Vec<&Action> = library.actions.iter().collect();
    all.sort_by_key(|a| offered != Some(a.name.as_str()));
    let mut specs: Vec<ChipSpec<'_>> = all
        .iter()
        .map(|a| ChipSpec {
            label: &a.name,
            on: a.key.is_some() && a.key == has,
            pending: waits(a),
            enabled,
            dot: None,
        })
        .collect();
    specs.push(ChipSpec {
        label: NEW,
        on: false,
        pending: false,
        enabled,
        dot: None,
    });
    let mut names: Vec<String> = all
        .iter()
        .map(|a| format!("{}: the action {}", chosen.name, a.name))
        .collect();
    names.push(NEW.to_owned());
    let mut intent = pick_specs(ui, &specs, &names, pal.accent, pal).and_then(|i| {
        let Some(action) = all.get(i) else {
            return Some(ActionIntent::NewFor(device, position));
        };
        // One it has already is not given again.
        let new = action.key.is_none() || action.key != has;
        new.then(|| ActionIntent::Give(device, position, action.name.clone()))
    });
    if let Some(giving) = here {
        intent = given(ui, giving, pal).or(intent);
    }
    intent
        .map(ask)
        .or_else(|| state(ui, core, chosen, svgs, pal))
}

/// Who does an action, and which macro goes from the button when it gets one.
fn who_does_it(ui: &mut Ui, view: &KeysView, pal: &Palette) {
    note_line(ui, BY, pal);
    if let Some((_, name, _)) = view.macros.as_ref().and_then(|m| m.has.as_ref()) {
        note_line(ui, &instead_of_macro(name), pal);
    }
}

/// What giving it waits for.
fn waiting(stage: &GiveStage) -> Option<&'static str> {
    match stage {
        GiveStage::Looking => Some(LOOKS),
        GiveStage::System(_) => Some(WAIT),
        GiveStage::Saving(_) => Some(SAVES),
        GiveStage::Device(_) => Some(NEXT),
        GiveStage::NotSaved | GiveStage::Refused | GiveStage::NoneLeft => None,
    }
}

/// How giving it stands before the device is asked.
fn given(ui: &mut Ui, giving: &crate::actions::Giving, pal: &Palette) -> Option<ActionIntent> {
    let (device, position) = (giving.device, giving.position);
    let again = ActionIntent::Give(device, position, giving.name.clone());
    let refused = |text: &str| {
        let text = text.to_owned();
        (WriteLine::NotConfirmed { text }, Some(again))
    };
    if let Some(text) = waiting(&giving.stage) {
        let clicked = super::play::strip(ui, &super::play::Lead::Spinner, text, CANCEL, pal);
        return clicked.then_some(ActionIntent::CancelGive);
    }
    let (line, retry) = match giving.stage {
        GiveStage::Looking | GiveStage::System(_) | GiveStage::Saving(_) | GiveStage::Device(_) => {
            let text = waiting(&giving.stage).unwrap_or_default().to_owned();
            (WriteLine::Waiting(text), None)
        }
        GiveStage::Refused => refused(REFUSED),
        GiveStage::NotSaved => refused(NOT_SAVED),
        GiveStage::NoneLeft => (WriteLine::Refused(NONE_LEFT.to_owned()), None),
    };
    write_line(ui, &line, retry.as_ref(), pal)
}

/// The action the button has now, with what can be done about it here.
fn state(
    ui: &mut Ui,
    core: &AppCore,
    chosen: &ChosenKey,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let now = chosen.now?;
    let Some(action) = core.actions.library().with_key(key_of(now)?) else {
        let (title, sub) = match core.was_of(now)? {
            Was::Deleted => (
                "It does nothing now".to_owned(),
                "Choose another action, or put the original back.".to_owned(),
            ),
            Was::Replaced(name) => (
                format!("It does not do {name} any more"),
                format!(
                    "Another program uses this key now. Choose {name} again to give the button its new key."
                ),
            ),
        };
        row(ui, svgs, &spec(&title, Some(&sub)), pal);
        return None;
    };
    let name = || action.name.clone();
    let mut intent = None;
    let mut line = |title: &str, sub: &str, acts: Vec<(&str, bool, ActionIntent)>| {
        row_with(ui, svgs, &spec(title, Some(sub)), pal, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (label, can, asks) in acts.into_iter().rev() {
                if btn(ui, label, BtnKind::Plain, true, can, pal).clicked() {
                    intent = Some(ask(asks));
                }
            }
        });
    };
    let open = ("Open\u{2026}", true, ActionIntent::Open(name()));
    if !action.on {
        let title = format!("{} is off", action.name);
        let on = if action.unread {
            // All of it is shown there first.
            open
        } else {
            ("Turn on", true, ActionIntent::Switch(name(), true))
        };
        line(
            &title,
            "The button does nothing until you turn it on.",
            vec![on],
        );
    } else if core.has_lost_key(action) {
        let sub = if core.asks_in_a_window() {
            "Your desktop took its key away. You can ask for it again on the page of the action."
        } else {
            "Another program has its key now. More is on the page of the action."
        };
        line("It does nothing now", sub, vec![open]);
    } else {
        let can = core.actions.done().is_none();
        let try_it = (super::TRY, can, ActionIntent::TryHere(name()));
        line(&action.name, &action.does.summary(), vec![try_it, open]);
    }
    if let Some(moved) = core.actions.moved(&action.name) {
        let (from, to) = (key_words(moved.from), key_words(moved.to));
        let text = format!(
            "Another program uses the key {from} now, so {} has {to}. A button that still sends {from} does not do it any more.",
            moved.name
        );
        caution_in_card(ui, &text, pal);
    }
    intent
}
