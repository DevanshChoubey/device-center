//! Actions (design/mock/actions.js, approved 2026-12-25 by the coordinator, under the owner's delegation): the list, one
//! action, and the row in Settings. Making one is `make`, taking a file `import`, the kind on the page of a button `button`.

use std::time::Instant;

use dc_api::actions::{self, Action, Does, Leave, Open, PointerWork, Sequence, Use, seconds};
use egui::{Label, Margin, Ui, text::LayoutJob};

use super::Intent;
use super::headphones::footnote_of;
use super::home::HEAD_PAD_TOP;
use super::scenes::{buttons, head, lead, spec};
use crate::actions::{ActionIntent, ActionsPage, Deleting, FileIntent, Kept, Note};
use crate::core::AppCore;
use crate::core::actions::{KeyState, Place};
use crate::desktop::shortcuts::NoActionKeys;
use crate::paint::svg::Svgs;
use crate::route::Route;
use crate::theme::size::{CHECK_TEXT_X, CHECK_TEXT_Y};
use crate::theme::text::{CHECK_TEXT, format};
use crate::theme::tokens::Palette;
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::group::{group, group_title};
use crate::widgets::kbd::kbd;
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::status_line::{Retry, StatusLine, caution_in_card, status_line_in_card};
use crate::widgets::switch::{SwitchState, switch};

pub mod button;
pub mod import;
pub mod make;
mod play;
mod pointer;
pub(crate) mod record;

/// The page's head, and the row's title in Settings.
pub const HEAD: &str = "Actions";
/// The row's line in Settings.
pub const ROW_SUB: &str = "What a mouse button or a key can do: open something, type a text, press keys, put a scene on, use the mouse";
/// Under the head.
pub const LEAD: &str = "An action opens something, types a text, presses keys, puts a scene on or uses the mouse. You give it \
                        to a button of a mouse or a key of a keyboard.";
/// Under the head where no button can have one.
pub const LEAD_NO_KEYS: &str =
    "You can still make actions and start them yourself, with Try it or with dcx action run.";
/// Makes one.
pub const NEW: &str = "New action";
/// When an action works.
pub const RUNS: &str =
    "An action works only while Device Center is running. When it is not, the button does nothing.";
/// Where text and keys go.
pub const FRONT: &str =
    "Text and keys go to the window that is in front when you press the button.";
/// How a text is kept.
pub const PLAIN: &str = "What you write in an action is kept as plain text on this computer. Anyone who can open your \
                         files can read it, so do not put a password in it.";
/// Over a desktop on which no button can have one.
pub const NO_KEYS: &str = "A button can't have an action here.";
/// Why, where apps get no keys.
pub const NO_SHORTCUTS: &str =
    "Not possible on this desktop: it does not let apps have keys of their own.";
/// Why, in a copy that is not installed.
pub const NOT_INSTALLED: &str = "Not possible with this copy of Device Center: the desktop gives keys only to apps that \
                                 are installed. Install the package for your system.";
/// The group of the leave to type.
pub const TYPING: &str = "Typing";
/// Its row.
pub const ALLOW: &str = "Allow typing";
const ALLOW_ASK: &str = "Your desktop opens a window called Remote Desktop. It does not say that Device Center asks. Turn \
                         on Allow Remote Interaction, leave Remember This Selection on, and click Share. Device Center \
                         uses it only to type while an action plays, and never sees your screen.";
const ALLOW_WAIT: &str = "The window called Remote Desktop comes from Device Center, although it does not say so. Turn on \
                          Allow Remote Interaction, leave Remember This Selection on, and click Share.";
const ALLOW_NO: &str = "Your desktop did not allow it, so no action can type or press keys.";
const ALLOWED: &str = "Device Center types only while an action plays. Your desktop shows its sharing sign then. Take back stops an action that \
     types and deletes the permission file of Device Center; it changes nothing else on your computer.";
const ALLOW_MAC: &str = "macOS lets an app type only when you allow it: System Settings, Privacy & Security, \
                         Accessibility, Device Center. Actions that open something work without it.";
const NO_TYPING: &str = "Not possible on this desktop: it does not let apps type. Actions that open something or put a \
                         scene on work.";
/// The row for the mouse.
pub const ALLOW_MOUSE: &str = "Allow using the mouse";
const ALLOW_ASK_MOUSE: &str = "Your desktop asks for this by itself, in the same window called Remote Desktop. Turn on Allow Remote Interaction, leave \
     Remember This Selection on, and click Share. Device Center uses it only while an action plays, and never sees your screen.";
const ALLOW_NO_MOUSE: &str = "Your desktop did not allow it, so no action can use the mouse.";
const ALLOWED_MOUSE: &str =
    "Device Center uses the mouse only while an action plays. Take back, above, is for this, too.";
const NO_MOUSE: &str = "Not possible on this desktop: it does not let apps use the mouse.";
/// Takes the leaves to type and to use the mouse back.
pub const TAKE_BACK: &str = "Take back";
/// The group of the file.
pub const FILE: &str = "File";
/// Its rows.
pub const EXPORT: &str = "Export";
/// The line of Export.
pub const EXPORT_SUB: &str = "All actions in one text file. It holds your texts, and the programs with what they are \
                              started with. Read it before you give it to someone.";
/// Taking one.
pub const IMPORT: &str = "Import";
const IMPORT_SUB: &str =
    "Shows all of a file first. Imported actions are off until you turn them on.";
/// The button of Import.
pub const CHOOSE_FILE: &str = "Choose file\u{2026}";
/// Does it now.
pub const TRY: &str = "Try it";
/// Changes it.
pub const EDIT: &str = "Edit";
/// Asks whether to delete.
pub const DELETE_ASK: &str = "Delete\u{2026}";
/// Does not.
pub const KEEP: &str = "Keep";
/// Deletes an action that no button has.
pub const DELETE: &str = "Delete";
/// Deletes, and leaves its buttons as they are.
pub const DELETE_ONLY: &str = "Delete only";
/// Puts the originals of its buttons back first.
pub const BACK_AND_DELETE: &str = "Put the original back and delete";
/// Asks the desktop again for its key.
pub const ASK_AGAIN: &str = "Ask for it again\u{2026}";
/// The row of an action that no button has.
pub const NO_BUTTON: &str = "No button has it yet";

/// The intent of the shell for `intent`.
fn ask(intent: ActionIntent) -> Intent {
    Intent::Action(intent)
}

/// Draws a page of the actions.
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    page: ActionsPage,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    ui.add_space(HEAD_PAD_TOP);
    match page {
        ActionsPage::List => list(ui, core, svgs, pal),
        ActionsPage::One => one(ui, core, svgs, pal),
        ActionsPage::Edit => make::show(ui, core, svgs, pal),
        ActionsPage::Import => import::show(ui, core, svgs, pal),
    }
}

/// A line with a spinner.
fn waits(ui: &mut Ui, text: &str, pal: &Palette) {
    let line = StatusLine {
        text,
        error: false,
        spinning: true,
        retry: Retry::None,
    };
    status_line_in_card(ui, &line, pal);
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
            intent = Some(Intent::Go(Route::Actions(ActionsPage::List)));
        }
    });
    intent
}

fn why(no: NoActionKeys) -> &'static str {
    match no {
        NoActionKeys::NotOffered => NO_SHORTCUTS,
        NoActionKeys::NotInstalled => NOT_INSTALLED,
    }
}

/// "Thumb button of Basilisk V3 Pro", and "as last read" when the device is away.
fn place_words(place: &Place) -> String {
    let old = match (place.as_of.is_some(), place.another) {
        (true, true) => " (another one of this model, as last read)",
        (true, false) => " (as last read)",
        (false, _) => "",
    };
    format!("{} of {}{old}", place.button, place.device_name)
}

fn listed(all: &[String]) -> String {
    match all {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

fn file_note(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) {
    let (kind, bold, rest) = match core.actions.note() {
        None => return,
        Some(Note::Exported(name)) => (
            BannerKind::Info,
            "Saved in your Downloads folder".to_owned(),
            format!(
                "as {name}. It holds your texts, and the programs with what they are started with."
            ),
        ),
        Some(Note::NotExported) => (
            BannerKind::Warn,
            "The file could not be saved".to_owned(),
            "in your Downloads folder.".to_owned(),
        ),
        Some(Note::Imported(taken)) => (
            BannerKind::Info,
            format!("{taken} imported."),
            "They are off. Turn each one on when you want it.".to_owned(),
        ),
        Some(Note::NotSaved) => (
            BannerKind::Warn,
            "Your actions could not be saved on this computer.".to_owned(),
            "The last change is gone when Device Center is closed.".to_owned(),
        ),
    };
    banner(ui, kind, &bold, &rest, svgs, pal);
}

fn list(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    head(ui, HEAD, pal);
    match core.actions.kept() {
        Kept::Reading => {
            group(ui, pal, |ui| waits(ui, "Reading your actions\u{2026}", pal));
            return None;
        }
        Kept::Failed => {
            banner(
                ui,
                BannerKind::Warn,
                "Your actions could not be read.",
                "The file is left as it is, and nothing is written over it. Actions are off until it can be read.",
                svgs,
                pal,
            );
            return None;
        }
        Kept::Ready => {}
    }
    file_note(ui, core, svgs, pal);
    let no_keys = core.no_action_keys();
    if let Some(no) = no_keys {
        banner(ui, BannerKind::Warn, NO_KEYS, why(no), svgs, pal);
    }
    lead(
        ui,
        if no_keys.is_some() {
            LEAD_NO_KEYS
        } else {
            LEAD
        },
        pal,
    );
    let mut intent = None;
    let all = &core.actions.library().actions;
    if !all.is_empty() {
        group(ui, pal, |ui| {
            for action in all {
                intent = list_row(ui, core, action, svgs, pal).or(intent.take());
            }
        });
    }
    if buttons(ui, &[(NEW, BtnKind::Primary, true)], pal).is_some() {
        intent = Some(ask(ActionIntent::New));
    }
    intent = typing(ui, core, svgs, pal).or(intent);
    intent = file(ui, !all.is_empty(), svgs, pal).or(intent);
    footnote_of(ui, &format!("{RUNS} {FRONT} {PLAIN}"), pal);
    intent
}

fn list_row(
    ui: &mut Ui,
    core: &AppCore,
    action: &Action,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let places: Vec<String> = core.places_of(action).iter().map(place_words).collect();
    let place = if places.is_empty() {
        NO_BUTTON.to_owned()
    } else if core.has_lost_key(action) {
        format!("{} does nothing now", listed(&places))
    } else {
        listed(&places)
    };
    let sub = format!("{} \u{b7} {place}", action.does.summary());
    let link = RowSpec {
        chevron: true,
        ..spec(&action.name, Some(&sub))
    };
    let mut switched = false;
    let clicked = row_with(ui, svgs, &link, pal, |ui| {
        switched = tick(ui, &action.name, action.on, pal);
    })
    .clicked();
    if switched {
        return Some(ask(ActionIntent::Switch(action.name.clone(), !action.on)));
    }
    clicked.then(|| ask(ActionIntent::Open(action.name.clone())))
}

/// A switch with this name; whether it was clicked.
fn tick(ui: &mut Ui, name: &str, on: bool, pal: &Palette) -> bool {
    let state = if on {
        SwitchState::On
    } else {
        SwitchState::Off
    };
    let drawn = switch(ui, state, false, true, pal);
    drawn.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, name.to_owned())
    });
    drawn.clicked()
}

/// The group "Typing"; nothing where every app can type. Where the mouse has a leave of its own, and an action uses it, that has a row, too.
fn typing(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let mut all = core.actions.library().actions.iter();
    let mouse = actions::can_forget() && all.any(|a| a.does.uses() == Some(Use::Pointer));
    let mut rows: Vec<Allow> = allow(core, Use::Keys).into_iter().collect();
    rows.extend(mouse.then(|| allow(core, Use::Pointer)).flatten());
    if rows.is_empty() {
        return None;
    }
    let mut asked = None;
    group_title(ui, TYPING, pal);
    group(ui, pal, |ui| {
        for row in rows {
            let line = RowSpec {
                value: row.value,
                ..spec(row.title, Some(row.sub))
            };
            // Each text has a height of its own.
            ui.push_id(row.sub, |ui| {
                row_with(ui, svgs, &line, pal, |ui| {
                    if let Some((label, intent)) = row.button
                        && btn(ui, label, BtnKind::Plain, true, true, pal).clicked()
                    {
                        asked = Some(intent);
                    }
                });
            });
            if row.waits {
                waits(ui, "Waiting for your desktop\u{2026}", pal);
            }
        }
    });
    asked.map(ask)
}

/// One row about a leave.
struct Allow {
    title: &'static str,
    sub: &'static str,
    value: Option<&'static str>,
    button: Option<(&'static str, ActionIntent)>,
    waits: bool,
}

/// `None` before it was looked at, and where every app has it.
fn allow(core: &AppCore, of: Use) -> Option<Allow> {
    let hub = &core.actions;
    let mouse = of == Use::Pointer;
    let two = |keys, pointer| if mouse { pointer } else { keys };
    let title = two(ALLOW, ALLOW_MOUSE);
    let row = |sub, button| Allow {
        title,
        sub,
        value: None,
        button,
        waits: false,
    };
    let asks = |label| Some((label, ActionIntent::Leave(of)));
    Some(match hub.leave_of(of)? {
        _ if hub.asks_for_leave(of) => Allow {
            waits: true,
            ..row(ALLOW_WAIT, None)
        },
        Leave::Given if actions::can_forget() => Allow {
            value: Some("Allowed"),
            ..row(
                two(ALLOWED, ALLOWED_MOUSE),
                // One button takes both back.
                (!mouse).then_some((TAKE_BACK, ActionIntent::TakeLeaveBack)),
            )
        },
        Leave::Given => return None,
        Leave::ToAsk if cfg!(target_os = "macos") => row(ALLOW_MAC, asks("Open settings\u{2026}")),
        Leave::ToAsk if hub.was_denied(of) => {
            row(two(ALLOW_NO, ALLOW_NO_MOUSE), asks("Ask again\u{2026}"))
        }
        Leave::ToAsk => row(two(ALLOW_ASK, ALLOW_ASK_MOUSE), asks("Allow\u{2026}")),
        Leave::NotOffered => Allow {
            title: two("Typing and pressing keys", "Using the mouse"),
            value: Some("\u{2014}"),
            ..row(two(NO_TYPING, NO_MOUSE), None)
        },
    })
}

fn file(ui: &mut Ui, any: bool, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let mut intent = None;
    group_title(ui, FILE, pal);
    group(ui, pal, |ui| {
        for (title, sub, label, enabled, asks) in [
            (
                EXPORT,
                EXPORT_SUB,
                EXPORT,
                any,
                ActionIntent::File(FileIntent::Export),
            ),
            (
                IMPORT,
                IMPORT_SUB,
                CHOOSE_FILE,
                true,
                ActionIntent::File(FileIntent::Import),
            ),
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

// ---- One action

fn one(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let action = core.actions.opened()?;
    let places = core.places_of(action);
    let lost = !places.is_empty() && core.has_lost_key(action);
    head(ui, &action.name, pal);
    let mut intent = play::ended(ui, core, action, lost, svgs, pal);
    let playing = core.actions.done().filter(|d| d.name == action.name);
    let deleting = core.actions.deleting();
    if let Some(done) = playing {
        intent = play::now(ui, done.now(), Instant::now(), done.uses_mouse(), pal).or(intent);
    } else if let Deleting::PutsBack(left) = deleting {
        if let Some(place) = left.first() {
            let text = format!(
                "Waiting for {} to confirm the original of the {}. Then {} is deleted.",
                place.device_name,
                place.button.to_lowercase(),
                action.name
            );
            block(ui, pal, |ui| waits(ui, &text, pal));
        }
    } else if core.actions.asks_key() {
        let text = "Waiting for your desktop. Click Add in its window, or set the key on its page of shortcuts.";
        block(ui, pal, |ui| waits(ui, text, pal));
    } else {
        intent = verbs(ui, core, action, pal).or(intent);
        if *deleting == Deleting::Asked {
            intent = delete(ui, &action.name, &places, svgs, pal).or(intent);
        }
    }
    block(ui, pal, |ui| {
        let sub = on_words(core, action, &places);
        row_with(ui, svgs, &spec("On", Some(sub)), pal, |ui| {
            if tick(ui, "On", action.on, pal) {
                intent = Some(ask(ActionIntent::Switch(action.name.clone(), !action.on)));
            }
        });
    });
    intent = what(ui, core, (&action.does, action.unread), svgs, pal).or(intent);
    intent = where_it_is(ui, core, action, (&places, lost), svgs, pal).or(intent);
    footnote_of(ui, &foot(&action.does), pal);
    intent
}

/// Under "On": what a press of its button does. It is said to work only when the system has given the key.
fn on_words(core: &AppCore, action: &Action, places: &[Place]) -> &'static str {
    if action.unread {
        return "It came from a file and is off. Read all of it below before you turn it on.";
    }
    if !action.on {
        return "It is off: its button does nothing. Turn it on to try it.";
    }
    if places.is_empty() {
        return "No button has it yet.";
    }
    match core.key_state(action) {
        KeyState::Lost => "Its button does nothing now.",
        KeyState::NoKeys => {
            "Its button does nothing: this desktop gives Device Center no key for it."
        }
        KeyState::NotSaid => "Your desktop has not said yet whether its button works.",
        KeyState::Works if play::cannot(core, action) => {
            if action.does.uses() == Some(Use::Pointer) {
                "It can't use the mouse here, so its button does nothing."
            } else {
                "It can't type here, so its button does nothing."
            }
        }
        KeyState::Works if places.iter().all(|p| p.as_of.is_some()) => {
            "Its button works, if the device still does what it did when it was last read."
        }
        KeyState::Works => "Its button works.",
    }
}

/// A group without a title.
fn block(ui: &mut Ui, pal: &Palette, add: impl FnOnce(&mut Ui)) {
    ui.add_space(14.0);
    group(ui, pal, add);
}

fn foot(does: &Does) -> String {
    let mut parts = vec![RUNS];
    if does.types() {
        parts.push(FRONT);
    }
    if matches!(does, Does::Text(_)) {
        parts.push(PLAIN);
    }
    match does.uses() {
        Some(Use::Keys) if cfg!(windows) => {
            parts.push("Windows does not let it type into a program that runs as administrator.");
        }
        Some(Use::Pointer) if cfg!(windows) => {
            parts.push("Windows does not let it click in a program that runs as administrator.");
        }
        Some(Use::Keys | Use::Pointer) | None => {}
    }
    parts.join(" ")
}

fn verbs(ui: &mut Ui, core: &AppCore, action: &Action, pal: &Palette) -> Option<Intent> {
    let free = core.actions.done().is_none();
    let can = action.on && free && !play::cannot(core, action);
    let asks = *core.actions.deleting() == Deleting::Asked;
    let mut all = vec![(TRY, BtnKind::Primary, can), (EDIT, BtnKind::Plain, true)];
    if !asks {
        all.push((DELETE_ASK, BtnKind::Plain, true));
    }
    Some(ask(match buttons(ui, &all, pal)? {
        0 => ActionIntent::Try(action.name.clone()),
        1 => ActionIntent::Edit,
        _ => ActionIntent::AskDelete(true),
    }))
}

fn delete(
    ui: &mut Ui,
    name: &str,
    places: &[Place],
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let buttons: Vec<String> = places
        .iter()
        .map(|p| format!("the {} of {}", p.button.to_lowercase(), p.device_name))
        .collect();
    let sub = match buttons.as_slice() {
        [] => "No connected device has it on a button, as last read. A device that is away can still have it.".to_owned(),
        [one] => format!(
            "One button has it, as last read: {one}. Without the action it sends a key that does nothing, until its \
             original is put back."
        ),
        all => format!(
            "{} buttons have it, as last read: {}. Without the action they send a key that does nothing, until their \
             originals are put back.",
            all.len(),
            listed(all)
        ),
    };
    let more = if places.len() > 1 {
        "Put the originals back and delete"
    } else {
        BACK_AND_DELETE
    };
    let mut intent = None;
    block(ui, pal, |ui| {
        row(ui, svgs, &spec(&format!("Delete {name}?"), Some(&sub)), pal);
        let mut all = vec![(KEEP, ActionIntent::AskDelete(false))];
        if places.is_empty() {
            all.push((DELETE, ActionIntent::Delete));
        } else {
            all.push((DELETE_ONLY, ActionIntent::Delete));
            all.push((more, ActionIntent::PutBackAndDelete));
        }
        row_with(ui, svgs, &spec("", None), pal, |ui| {
            // From the right.
            ui.spacing_mut().item_spacing.x = 8.0;
            for (label, asks) in all.into_iter().rev() {
                if btn(ui, label, BtnKind::Plain, true, true, pal).clicked() {
                    intent = Some(ask(asks));
                }
            }
        });
    });
    intent
}

/// Under what an action types or presses, when Enter is in it.
fn about_enter(ui: &mut Ui, does: &Does, pal: &Palette) {
    if let Some(text) = does.about_enter() {
        caution_in_card(ui, text, pal);
    }
}

/// A text as it is, that can be marked and copied.
fn as_text(ui: &mut Ui, text: &str, pal: &Palette) {
    egui::Frame::NONE
        .inner_margin(Margin::symmetric(CHECK_TEXT_X, CHECK_TEXT_Y))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let job = LayoutJob::single_section(text.to_owned(), format(CHECK_TEXT, pal.text));
            ui.add(Label::new(job).wrap().selectable(true));
        });
}

/// All that it does. A text is shown on a click, and at once while one from a file waits to be turned on.
fn what(
    ui: &mut Ui,
    core: &AppCore,
    (does, unread): (&Does, bool),
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let mut intent = None;
    group_title(ui, "What it does", pal);
    group(ui, pal, |ui| match does {
        Does::Open(open) => {
            opens(ui, open, svgs, pal);
            about_a_program(ui, core, does, pal);
        }
        Does::Text(text) => {
            let shown = unread || core.actions.text_is_shown();
            let sub = does.typed();
            row_with(ui, svgs, &spec("Types a text", sub.as_deref()), pal, |ui| {
                let label = if shown { "Hide" } else { "Show" };
                if !unread && btn(ui, label, BtnKind::Plain, true, true, pal).clicked() {
                    intent = Some(ask(ActionIntent::ShowText(!shown)));
                }
            });
            if shown {
                as_text(ui, &actions::marked(text.reveal()), pal);
                about_enter(ui, does, pal);
            }
        }
        Does::Keys(keys) => {
            presses(ui, keys, svgs, pal);
            about_enter(ui, does, pal);
        }
        Does::Scene(name) => {
            let line = RowSpec {
                value: Some(name),
                ..spec("Puts a scene on", None)
            };
            row(ui, svgs, &line, pal);
        }
        Does::Mouse(_) => {
            row(ui, svgs, &spec(&does.summary(), None), pal);
        }
    });
    let note = match does {
        Does::Open(Open::Program { .. }) => {
            Some("Each line is handed over as it is. No command line reads it.")
        }
        Does::Keys(_) => Some("Keys are the places on a US keyboard."),
        Does::Mouse(PointerWork::Click(..)) => {
            Some("It clicks where the pointer is at that moment.")
        }
        Does::Mouse(PointerWork::Wheel(..)) => Some("What is under the pointer scrolls."),
        Does::Mouse(PointerWork::Move { .. }) => {
            Some("From where the pointer is. Your system can make the way longer or shorter.")
        }
        Does::Open(_) | Does::Text(_) | Does::Scene(_) => None,
    };
    if let Some(note) = note {
        footnote_of(ui, note, pal);
    }
    intent
}

/// Under a file that is a program.
fn about_a_program(ui: &mut Ui, core: &AppCore, does: &Does, pal: &Palette) {
    if let Does::Open(Open::File(path)) = does
        && core.actions.runs(path.reveal())
    {
        caution_in_card(ui, actions::RUNS, pal);
    }
}

fn opens(ui: &mut Ui, open: &Open, svgs: &mut Svgs, pal: &Palette) {
    let mut line = |title: &str, value: Option<&str>, sub: Option<&str>| {
        let shown = RowSpec {
            value,
            ..spec(title, sub)
        };
        row(ui, svgs, &shown, pal);
    };
    match open {
        Open::Installed { id, name } => {
            // The entry as well: a file can give any name to any program.
            let title = format!("Opens {}", name.reveal());
            let sub = format!("One of the installed programs: {}", id.reveal());
            line(&title, None, Some(&sub));
        }
        Open::Program { program, args } => {
            // Under the title, where a long one is shown whole on more than one line.
            line("Opens the program", None, Some(program.reveal()));
            for arg in args {
                line("Started with", None, Some(arg.reveal()));
            }
        }
        Open::File(path) => line("Opens the file", None, Some(path.reveal())),
        Open::Web(address) => line("Opens the web address", None, Some(address.reveal())),
    }
}

/// The parts of a key as they stand on keyboards.
fn caps(key: dc_api::input_devices::KeyStroke) -> Vec<String> {
    let name = crate::view::input::stroke_words(key);
    name.split(" + ").map(str::to_owned).collect()
}

fn presses(ui: &mut Ui, keys: &Sequence, svgs: &mut Svgs, pal: &Palette) {
    for (at, step) in keys.steps.iter().enumerate() {
        let title = at.saturating_add(1).to_string();
        let sub = format!("Then waits {}", seconds(step.wait_ms));
        row_with(ui, svgs, &spec(&title, Some(&sub)), pal, |ui| {
            kbd(ui, &caps(step.key), pal);
        });
    }
    let times = match keys.times {
        1 => "1 time".to_owned(),
        n => format!("{n} times"),
    };
    let line = RowSpec {
        value: Some(&times),
        ..spec("Repeats", None)
    };
    row(ui, svgs, &line, pal);
}

fn where_it_is(
    ui: &mut Ui,
    core: &AppCore,
    action: &Action,
    (places, lost): (&[Place], bool),
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let mut intent = None;
    group_title(ui, "Where it is", pal);
    group(ui, pal, |ui| {
        if places.is_empty() {
            let sub = "To give it one, open the page of a mouse or keyboard, choose a button there, then Actions.";
            row(ui, svgs, &spec(NO_BUTTON, Some(sub)), pal);
        }
        let key = action.key.map_or_else(String::new, key_words);
        for place in places {
            let mut sub = format!("{} sends the key {key} for it", place.device_name);
            if lost {
                sub.push_str(", and your desktop does not give it to Device Center");
            }
            if let Some(as_of) = place.as_of {
                let (at, tz) = core.now();
                let read = crate::view::time::day_time(as_of, &crate::view::time::Now { at, tz });
                sub = format!("{sub}. Last read: {read}");
                if place.another {
                    sub.push_str(
                        ". It is not the one that is connected now, but another one of this model",
                    );
                }
            }
            let link = RowSpec {
                chevron: true,
                ..spec(&place.button, Some(&sub))
            };
            if row(ui, svgs, &link, pal).clicked() {
                let page = Route::Input(place.device, crate::route::InputSub::Keys);
                intent = Some(Intent::Go(page));
            }
        }
    });
    if !places.is_empty() && !lost {
        let more = "To give it to another button, open the page of a mouse or keyboard, choose the button there, then \
                    Actions.";
        footnote_of(ui, more, pal);
    }
    intent
}

/// The key of an action in words: "Shift F16".
pub(crate) fn key_words(key: actions::ActionKey) -> String {
    key.stroke()
        .map_or_else(|| key.to_text(), crate::view::input::stroke_words)
}
