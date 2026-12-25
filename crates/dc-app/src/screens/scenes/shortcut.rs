//! The shortcut of a scene (mock `sc-one`, `sc-shortcut`): the same keys and rules as the Shortcuts group of Settings.

use dc_api::desktop::shortcuts::Action;
use dc_api::scenes::Scene;
use egui::Ui;

use super::{SceneIntent, ask, spec};
use crate::core::AppCore;
use crate::desktop::shortcuts::KeysView;
use crate::paint::svg::Svgs;
use crate::screens::settings_keys::{BY_DESKTOP, NOT_SET, keys_row, own};
use crate::screens::{Intent, KeysIntent};
use crate::theme::tokens::Palette;
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row, row_with};

/// The group.
pub const TITLE: &str = "Shortcut";
/// Under it.
pub const NOTE: &str = "Up to three scenes can have a shortcut.";
/// Where the desktop has no shortcuts for apps; the command follows.
pub const NOT_OFFERED: &str = "This desktop does not offer global shortcuts to apps. In its keyboard settings, you can \
                               bind this command instead:";
const SET: &str = "Set\u{2026}";
const REMOVE: &str = "Remove";

/// Draws the group.
pub(super) fn show(
    ui: &mut Ui,
    core: &AppCore,
    scene: &Scene,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let mut intent = None;
    let title = format!("Put on {}", scene.name);
    let view = core.keys_view();
    let action = scene.shortcut.and_then(Action::of_scene);
    group_title(ui, TITLE, pal);
    group(ui, pal, |ui| match (&view, action) {
        (KeysView::NotOffered, _) => {
            let sub = format!("{NOT_OFFERED} dcx scene use {}", quoted(&scene.name));
            let line = RowSpec {
                value: Some("\u{2014}"),
                ..spec(&title, Some(&sub))
            };
            row(ui, svgs, &line, pal);
        }
        (KeysView::Own { .. } | KeysView::Desktop { .. }, None) => {
            let free = core.scenes.library().free_shortcut().is_some();
            row_with(ui, svgs, &spec(&title, Some(NOT_SET)), pal, |ui| {
                if btn(ui, SET, BtnKind::Plain, true, free, pal).clicked() {
                    intent = Some(ask(SceneIntent::Shortcut(true)));
                }
            });
        }
        (KeysView::Own { rows, ready }, Some(action)) => {
            let mine: Vec<_> = rows.iter().filter(|(a, _)| *a == action).cloned().collect();
            intent = own(ui, svgs, &mine, Some(&title), *ready, pal);
            row_with(ui, svgs, &spec("No shortcut any more", None), pal, |ui| {
                if btn(ui, REMOVE, BtnKind::Plain, true, *ready, pal).clicked() {
                    intent = Some(ask(SceneIntent::Shortcut(false)));
                }
            });
        }
        (
            KeysView::Desktop {
                triggers,
                ready,
                waiting,
                ..
            },
            Some(action),
        ) => {
            let words = triggers.iter().find(|(a, _)| *a == action);
            let words = words.and_then(|(_, w)| w.as_deref());
            intent = by_desktop(ui, svgs, (&title, action), words, *ready && !*waiting, pal);
        }
    });
    crate::screens::headphones::footnote_of(ui, NOTE, pal);
    intent
}

/// `name` as one word of a command.
fn quoted(name: &str) -> String {
    if name.chars().all(char::is_alphanumeric) {
        name.to_owned()
    } else {
        format!("'{}'", name.replace('\'', "'\\''"))
    }
}

/// The rows where the desktop keeps the keys: what it says they are, or the button that asks it.
fn by_desktop(
    ui: &mut Ui,
    svgs: &mut Svgs,
    (title, action): (&str, Action),
    words: Option<&str>,
    enabled: bool,
    pal: &Palette,
) -> Option<Intent> {
    let mut intent = None;
    match words {
        Some("") => keys_row(ui, svgs, title, BY_DESKTOP, pal),
        Some(words) => keys_row(ui, svgs, title, words, pal),
        None => {
            row_with(ui, svgs, &spec(title, Some(NOT_SET)), pal, |ui| {
                if btn(
                    ui,
                    "Choose keys\u{2026}",
                    BtnKind::Plain,
                    true,
                    enabled,
                    pal,
                )
                .clicked()
                {
                    intent = Some(Intent::Keys(KeysIntent::Choose));
                }
            });
        }
    }
    let sub = format!(
        "Your desktop knows it as \u{201c}{}\u{201d}",
        action.title()
    );
    row_with(
        ui,
        svgs,
        &spec("No shortcut any more", Some(&sub)),
        pal,
        |ui| {
            if btn(ui, REMOVE, BtnKind::Plain, true, true, pal).clicked() {
                intent = Some(ask(SceneIntent::Shortcut(false)));
            }
        },
    );
    intent
}
