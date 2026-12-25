//! The Shortcuts group of Settings (feature 8; design/mock/index.html `fSettings`, scenes `keys`…
//! `keys-forget`, gap G122): each action's keys as the system reports them, the desktop's
//! "Choose keys…" on Linux, and recording keys on Windows and macOS.

use dc_api::desktop::shortcuts::{Action, Key, Keys, Mods};
use egui::Ui;

use super::headphones::footnote_of;
use super::{Intent, KeysIntent};
use crate::desktop::shortcuts::{KeysView, OwnRow, Refusal};
use crate::paint::svg::Svgs;
use crate::theme::tokens::Palette;
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::group::{group, group_title};
use crate::widgets::kbd::kbd;
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};

// derived-doc: design/mock/index.html `fSettings` (approved 2026-12-05); `keys-taken`, `keys-ownset`, `keys-setfail`, `keys-words`,
// `keys-twice`, `keys-forget`, "Change…" on Windows and macOS and the desktop's own words
// proposed in G122; `keys-os` naming the `dcx shortcut` commands approved by the coordinator
// 2026-12-06.
/// The group's title.
pub const SHORTCUTS: &str = "Shortcuts";
/// The line under the group.
pub const FOOT: &str = "Shortcuts act on the headphones this computer plays to. Connect uses the \
                        ones you used last. If there are none, nothing changes and a \
                        notification says so.";
/// `keys-os`.
pub const NOT_OFFERED: &str = "This desktop does not offer global shortcuts to apps. In its \
                               keyboard settings, you can bind these commands instead: dcx \
                               shortcut next-mode, dcx shortcut mute and dcx shortcut connect.";
/// What a row with no keys shows.
pub const NOT_SET: &str = "Not set";
/// The Keys row (Linux).
pub const KEYS: &str = "Keys";
/// Its line.
pub const KEYS_SUB: &str = "Your desktop asks you for the keys and may change them.";
/// Its line when the desktop may forget them (`keys-forget`).
pub const KEYS_FORGET: &str = "Your desktop asks you for the keys and may change them. It may \
                               forget them when Device Center quits; then choose them again.";
/// `keys-wait`.
pub const WAIT: &str = "Waiting for your desktop. Choose the keys in its window.";
/// `keys-refused`.
pub const REFUSED: &str = "Your desktop did not set any keys.";
/// A shortcut the desktop set without saying to what keys.
pub const BY_DESKTOP: &str = "Set by your desktop";
/// `keys-record`.
pub const PRESS: &str = "Press the keys\u{2026}";
const DASH: &str = "\u{2014}";

/// The line under a row whose keys were refused.
pub fn refused_line(keys: Keys, why: Refusal) -> String {
    let keys = keys.labels().join(" ");
    match why {
        Refusal::Used => format!("{keys} is already used by another app. Nothing was set."),
        Refusal::NotAccepted => format!("The system did not accept {keys}. Nothing was set."),
        Refusal::Twice => format!("{keys} is already set for another shortcut. Nothing was set."),
        Refusal::Failed => format!("{keys} could not be set. Nothing was set."),
    }
}

/// Draws the group. While a row records, the keys pressed in the window are read here.
pub fn show(ui: &mut Ui, view: &KeysView, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let mut intent = None;
    group_title(ui, SHORTCUTS, pal);
    // Each kind of view under its own id: a row keeps its measured height by id, so a row of
    // one kind never opens at the height of another kind's row.
    let scope = match view {
        KeysView::NotOffered => "dc-keys-os",
        KeysView::Desktop { .. } => "dc-keys-desktop",
        KeysView::Own { .. } => "dc-keys-own",
    };
    ui.push_id(scope, |ui| {
        group(ui, pal, |ui| {
            intent = match view {
                KeysView::NotOffered => {
                    plain(ui, svgs, SHORTCUTS, Some(NOT_OFFERED), Some(DASH), pal);
                    None
                }
                KeysView::Desktop {
                    triggers,
                    waiting,
                    refused,
                    may_forget,
                    ready,
                } => desktop(
                    ui,
                    svgs,
                    triggers,
                    (*waiting, *refused, *may_forget, *ready),
                    pal,
                ),
                KeysView::Own { rows, ready } => {
                    let mine = rows.iter().filter(|(a, _)| a.scene().is_none());
                    let mine: Vec<_> = mine.cloned().collect();
                    own(ui, svgs, &mine, None, *ready, pal)
                }
            };
        });
    });
    if *view != KeysView::NotOffered {
        footnote_of(ui, FOOT, pal);
    }
    intent
}

fn plain(
    ui: &mut Ui,
    svgs: &mut Svgs,
    title: &str,
    sub: Option<&str>,
    value: Option<&str>,
    pal: &Palette,
) {
    row(
        ui,
        svgs,
        &RowSpec {
            icon: None,
            title,
            sub,
            value,
            chevron: false,
            danger: false,
        },
        pal,
    );
}

/// A row with the keys in the desktop's words.
pub(super) fn keys_row(ui: &mut Ui, svgs: &mut Svgs, title: &str, words: &str, pal: &Palette) {
    row_with(ui, svgs, &spec(title, None), pal, |ui| {
        kbd(ui, &chips(words), pal);
    });
}

fn desktop(
    ui: &mut Ui,
    svgs: &mut Svgs,
    triggers: &[(Action, Option<String>)],
    (waiting, refused, may_forget, ready): (bool, bool, bool, bool),
    pal: &Palette,
) -> Option<Intent> {
    let mut intent = None;
    // Those of the scenes are on the page of each scene.
    for (action, words) in triggers.iter().filter(|(a, _)| a.scene().is_none()) {
        match words {
            Some(words) => {
                let shown = if words.is_empty() {
                    BY_DESKTOP.to_owned()
                } else {
                    words.clone()
                };
                keys_row(ui, svgs, action.title(), &shown, pal);
            }
            None => plain(ui, svgs, action.title(), None, Some(NOT_SET), pal),
        }
    }
    if waiting {
        let line = StatusLine {
            text: WAIT,
            error: false,
            spinning: true,
            retry: Retry::None,
        };
        status_line_in_card(ui, &line, pal);
    } else if refused {
        let line = StatusLine {
            text: REFUSED,
            error: true,
            spinning: false,
            retry: Retry::On,
        };
        if status_line_in_card(ui, &line, pal) {
            intent = Some(Intent::Keys(KeysIntent::Choose));
        }
    }
    // The mock draws the Keys row only when nothing waits and nothing was refused.
    if waiting || refused {
        return intent;
    }
    let any = triggers
        .iter()
        .any(|(a, w)| a.scene().is_none() && w.is_some());
    let sub = if may_forget { KEYS_FORGET } else { KEYS_SUB };
    let label = if any {
        "Change\u{2026}"
    } else {
        "Choose keys\u{2026}"
    };
    row_with(ui, svgs, &spec(KEYS, Some(sub)), pal, |ui| {
        if btn(ui, label, BtnKind::Plain, true, ready, pal).clicked() {
            intent = Some(Intent::Keys(KeysIntent::Choose));
        }
    });
    intent
}

/// The desktop's words for the keys as one chip a key ("Ctrl+Alt+N": Ctrl, Alt, N), or as one
/// chip when they do not split that way.
fn chips(words: &str) -> Vec<String> {
    let parts: Vec<String> = words.split('+').map(|p| p.trim().to_owned()).collect();
    if parts.len() > 1 && parts.iter().all(|p| !p.is_empty()) {
        parts
    } else {
        vec![words.to_owned()]
    }
}

fn spec<'a>(title: &'a str, sub: Option<&'a str>) -> RowSpec<'a> {
    RowSpec {
        icon: None,
        title,
        sub,
        value: None,
        chevron: false,
        danger: false,
    }
}

/// The rows whose keys the app records. `title`: what a single row is called, in place of its action.
pub(super) fn own(
    ui: &mut Ui,
    svgs: &mut Svgs,
    rows: &[(Action, OwnRow)],
    title: Option<&str>,
    ready: bool,
    pal: &Palette,
) -> Option<Intent> {
    let mut intent = None;
    let busy = rows
        .iter()
        .any(|(_, r)| matches!(r, OwnRow::Waiting | OwnRow::Recording));
    for (action, state) in rows {
        let refused = match state {
            OwnRow::Refused { keys, why, .. } => Some(refused_line(*keys, *why)),
            OwnRow::NotSet | OwnRow::Set(_) | OwnRow::Recording | OwnRow::Waiting => None,
        };
        let had = match state {
            OwnRow::Set(keys) => Some(*keys),
            OwnRow::Refused { had, .. } => *had,
            OwnRow::NotSet | OwnRow::Recording | OwnRow::Waiting => None,
        };
        // The mock's own rows show their button (and keys), never "Not set". The right side is
        // laid out from the right: the button is drawn first.
        let spec = spec(title.unwrap_or(action.title()), refused.as_deref());
        row_with(ui, svgs, &spec, pal, |ui| {
            if *state == OwnRow::Recording {
                if btn(ui, "Cancel", BtnKind::Plain, true, true, pal).clicked() {
                    intent = Some(Intent::Keys(KeysIntent::CancelRecord));
                }
                ui.label(egui::RichText::new(PRESS).color(pal.text_2a).size(12.0));
                match pressed_keys(ui) {
                    Some(Pressed::Keys(keys)) => {
                        intent = Some(Intent::Keys(KeysIntent::Set(*action, keys)));
                    }
                    Some(Pressed::Cancel) => intent = Some(Intent::Keys(KeysIntent::CancelRecord)),
                    None => {}
                }
                return;
            }
            let label = if had.is_some() {
                "Change\u{2026}"
            } else {
                "Set\u{2026}"
            };
            let enabled = ready && !busy;
            if btn(ui, label, BtnKind::Plain, true, enabled, pal).clicked() {
                intent = Some(Intent::Keys(KeysIntent::Record(*action)));
            }
            if let Some(keys) = had {
                kbd(ui, &keys.labels(), pal);
            }
        });
    }
    intent
}

/// What was pressed in the window while a row records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pressed {
    /// Keys that make a shortcut.
    Keys(Keys),
    /// Escape: recording stops and nothing is set.
    Cancel,
}

/// The first key pressed in the window this frame that makes a shortcut, or Escape; `None` for
/// nothing yet, or keys that make no shortcut (such as a letter alone), which are left out.
fn pressed_keys(ui: &Ui) -> Option<Pressed> {
    ui.input(|input| input.events.iter().find_map(pressed))
}

fn pressed(event: &egui::Event) -> Option<Pressed> {
    let egui::Event::Key {
        key,
        pressed: true,
        modifiers,
        ..
    } = event
    else {
        return None;
    };
    if *key == egui::Key::Escape {
        return Some(Pressed::Cancel);
    }
    let mods = Mods {
        ctrl: modifiers.ctrl,
        alt: modifiers.alt,
        shift: modifiers.shift,
        logo: modifiers.mac_cmd,
    };
    Keys::new(mods, key_of(*key)?).map(Pressed::Keys)
}

/// The key offered for an egui key: letters, digits, F1 to F12.
fn key_of(key: egui::Key) -> Option<Key> {
    let name = key.name();
    let key = match name.as_bytes() {
        [c] if c.is_ascii_uppercase() => Key::Letter(*c),
        [c] if c.is_ascii_digit() => Key::Digit(*c),
        [b'F', rest @ ..] => Key::Function(std::str::from_utf8(rest).ok()?.parse().ok()?),
        _ => return None,
    };
    key.valid().then_some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn a_shortcut_needs_ctrl_alt_or_the_command_key_and_escape_cancels() {
        let ctrl_alt = egui::Modifiers {
            ctrl: true,
            alt: true,
            ..egui::Modifiers::NONE
        };
        assert_eq!(
            pressed(&key(egui::Key::M, ctrl_alt)),
            Some(Pressed::Keys(Keys::from_text("ctrl+alt+m").unwrap()))
        );
        assert_eq!(pressed(&key(egui::Key::M, egui::Modifiers::SHIFT)), None);
        assert_eq!(pressed(&key(egui::Key::M, egui::Modifiers::NONE)), None);
        assert_eq!(
            pressed(&key(egui::Key::Escape, egui::Modifiers::NONE)),
            Some(Pressed::Cancel)
        );
        let up = egui::Event::Key {
            key: egui::Key::M,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: ctrl_alt,
        };
        assert_eq!(pressed(&up), None);
    }

    #[test]
    fn the_desktops_words_are_one_chip_a_key_when_they_split() {
        assert_eq!(chips("Ctrl+Alt+N"), ["Ctrl", "Alt", "N"]);
        assert_eq!(chips("Ctrl++"), ["Ctrl++"]);
        assert_eq!(chips("Set by your desktop"), ["Set by your desktop"]);
    }

    #[test]
    fn letters_digits_and_function_keys_are_offered_and_nothing_else() {
        assert_eq!(key_of(egui::Key::N), Some(Key::Letter(b'N')));
        assert_eq!(key_of(egui::Key::Num7), Some(Key::Digit(b'7')));
        assert_eq!(key_of(egui::Key::F12), Some(Key::Function(12)));
        assert_eq!(key_of(egui::Key::F13), None);
        assert_eq!(key_of(egui::Key::Space), None);
        assert_eq!(key_of(egui::Key::ArrowUp), None);
    }

    // derived-doc: design/mock/index.html `fSettings` `keys-used` ("Ctrl Alt M is already used by
    // another app. Nothing was set."); `keys-taken` proposed in G122.
    #[test]
    fn a_refusal_names_the_keys_as_the_mock_does() {
        let keys = Keys::from_text("ctrl+alt+m").unwrap();
        let alt = keys.labels().get(1).cloned().unwrap();
        assert_eq!(
            refused_line(keys, Refusal::Used),
            format!("Ctrl {alt} M is already used by another app. Nothing was set.")
        );
        assert_eq!(
            refused_line(keys, Refusal::NotAccepted),
            format!("The system did not accept Ctrl {alt} M. Nothing was set.")
        );
    }
}
