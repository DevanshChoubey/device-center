//! Taking scenes from a file (mock `sc-import*`): which file, what is in it, and which of it to take.

use dc_api::scenes::{Effect, Group, Library};
use egui::{Label, Margin, Ui, WidgetInfo, WidgetType, text::LayoutJob};

use super::{KEYS_AND_EQUALIZERS, SceneIntent, ask, buttons, head, lead, spec};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::route::Route;
use crate::scenes::{Import, ScenesPage};
use crate::screens::Intent;
use crate::theme::size::{CHECK_TEXT_X, CHECK_TEXT_Y};
use crate::theme::text::{CHECK_TEXT, format};
use crate::theme::tokens::Palette;
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::button::BtnKind;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};
use crate::widgets::switch::{SwitchState, switch};

/// Over the files that were found.
pub const WHICH: &str =
    "These files are in your Downloads folder. You can also drop another one on this page.";
/// In its place when there are none.
pub const NO_FILES: &str = "Put the file into your Downloads folder, or drop it on this page. Its name starts with \
                            device-center-scenes.";
/// Over what a file has.
pub const LEAD: &str =
    "This is what the file has. Nothing is sent to a device: you put a scene on yourself.";
/// Under what has programs.
pub const NAMES: &str = "Programs have other names on other systems, so you may have to add them again on the page of the \
                         scene. No scene that is taken is put on by its programs until you turn that on there.";
/// Over everything in it.
pub const DETAIL: &str = "In detail";
/// When a file is refused.
pub const REFUSED: &str = "This file was not imported.";
/// Under it.
pub const REFUSED_LEAD: &str = "Nothing was changed. A file is taken whole or not at all.";
const BACK: &str = "Back to Scenes";
const ANOTHER: &str = "Choose another file\u{2026}";
const CANCEL: &str = "Cancel";

/// Draws the page.
pub(super) fn show(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    head(ui, super::IMPORT, pal);
    let dropped = ui.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
    if let Some(path) = dropped {
        return Some(ask(SceneIntent::TakePath(path)));
    }
    match core.scenes.importing()? {
        Import::Looking | Import::Reading => {
            group(ui, pal, |ui| {
                let line = StatusLine {
                    text: "Reading\u{2026}",
                    error: false,
                    spinning: true,
                    retry: Retry::None,
                };
                status_line_in_card(ui, &line, pal);
            });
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
                0 => Some(ask(SceneIntent::Import)),
                _ => Some(to_list()),
            }
        }
        Import::Shown(incoming, left) => {
            let out = |group, name: &str| left.contains(&(group, name.to_owned()));
            shown(ui, core, incoming, &out, svgs, pal)
        }
    }
}

fn to_list() -> Intent {
    Intent::Go(Route::Scenes(ScenesPage::List))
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
                    intent = Some(ask(SceneIntent::Take(name.clone())));
                }
            }
        });
    }
    let all = [
        (LOOK_AGAIN, BtnKind::Plain, true),
        (CANCEL, BtnKind::Plain, true),
    ];
    match buttons(ui, &all, pal) {
        Some(0) => Some(ask(SceneIntent::Import)),
        Some(_) => Some(to_list()),
        None => intent,
    }
}

/// Looks into the folder again.
const LOOK_AGAIN: &str = "Look again";

fn shown(
    ui: &mut Ui,
    core: &AppCore,
    incoming: &Library,
    out: &dyn Fn(Group, &str) -> bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    lead(ui, LEAD, pal);
    let mut intent = None;
    let places = core.scene_places();
    let all = core.scenes.library().compare(incoming);
    for (title, groups) in [
        (super::HEAD, &[Group::Scenes][..]),
        (KEYS_AND_EQUALIZERS, &[Group::Keys, Group::Equalizers][..]),
        (crate::screens::games::HEAD, &[Group::Games][..]),
    ] {
        let sets: Vec<_> = all.iter().filter(|i| groups.contains(&i.group)).collect();
        if sets.is_empty() {
            continue;
        }
        group_title(ui, title, pal);
        group(ui, pal, |ui| {
            for set in sets {
                let scene = incoming.get(set.group, &set.name);
                let holds = scene.map_or_else(String::new, |s| {
                    super::holds(set.group, s, &core.scene_devices(s, &places))
                });
                let effect = match set.effect {
                    Effect::New => "New",
                    Effect::Replaces => "Replaces yours",
                    Effect::Same => "The same as yours",
                };
                let sub = format!("{effect} \u{b7} {holds}");
                let on = !out(set.group, &set.name);
                ui.push_id((set.group, &set.name), |ui| {
                    row_with(ui, svgs, &spec(&set.name, Some(&sub)), pal, |ui| {
                        let state = if on {
                            SwitchState::On
                        } else {
                            SwitchState::Off
                        };
                        let drawn = switch(ui, state, false, true, pal);
                        drawn.widget_info(|| {
                            WidgetInfo::selected(WidgetType::Checkbox, true, on, &set.name)
                        });
                        if drawn.clicked() {
                            intent = Some(ask(SceneIntent::Leave(set.group, set.name.clone())));
                        }
                    });
                });
            }
        });
    }
    if incoming.scenes.iter().any(|s| !s.programs.is_empty()) {
        crate::screens::headphones::footnote_of(ui, NAMES, pal);
    }
    detail(ui, &all, pal);
    let taken = all.iter().filter(|i| !out(i.group, &i.name)).count();
    let take = format!("Import {taken}");
    let all = [
        (take.as_str(), BtnKind::Primary, taken > 0),
        (CANCEL, BtnKind::Plain, true),
    ];
    match buttons(ui, &all, pal) {
        Some(0) => Some(ask(SceneIntent::TakeShown)),
        Some(_) => Some(to_list()),
        None => intent,
    }
}

/// Everything in the file, whole: a person sees all of what they take.
fn detail(ui: &mut Ui, all: &[dc_api::scenes::Incoming], pal: &Palette) {
    let lines = all.iter().flat_map(|set| {
        std::iter::once(set.name.clone()).chain(set.lines.iter().map(|l| format!("  {l}")))
    });
    let text = lines.collect::<Vec<_>>().join("\n");
    group_title(ui, DETAIL, pal);
    group(ui, pal, |ui| {
        egui::Frame::NONE
            .inner_margin(Margin::symmetric(CHECK_TEXT_X, CHECK_TEXT_Y))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let ink = format(CHECK_TEXT, pal.text);
                ui.add(
                    Label::new(LayoutJob::single_section(text, ink))
                        .wrap()
                        .selectable(true),
                );
            });
    });
}
