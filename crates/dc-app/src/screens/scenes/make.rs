//! A new scene, from what the devices say now (mock `sc-new*`).

use dc_api::scenes::{Group, MAX_NAME, Place};
use egui::{Align, FontId, TextEdit, Ui, WidgetInfo, WidgetType, vec2};

use super::{SceneIntent, ask, buttons, head, lead, note, spec};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::route::Route;
use crate::scenes::{Draft, ScenesPage};
use crate::screens::Intent;
use crate::screens::headphones::footnote_of;
use crate::theme::text::ROW_TITLE;
use crate::theme::tokens::Palette;
use crate::widgets::button::BtnKind;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::seg::seg;
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};
use crate::widgets::switch::{SwitchState, switch};

/// Under the head.
pub const LEAD: &str =
    "Set your devices the way you like them first. The scene takes what they say now.";
/// In its place when no device says anything.
pub const NOTHING: &str =
    "Nothing can be read now. Connect a device or switch it on, and its settings are listed here.";
/// The row of the name.
pub const NAME: &str = "Name";
/// The field's name for assistive tools.
pub const FIELD_NAME: &str = "Name of the scene";
/// The row of the kind.
pub const KIND: &str = "What it holds";
/// Keeps it.
pub const SAVE: &str = "Save scene";
/// Keeps it in the place of another one.
pub const REPLACE: &str = "Replace";
/// Does not.
pub const CANCEL: &str = "Cancel";
/// While a device is read.
pub const READING: &str = "Reading its settings\u{2026}";

const KINDS: [(Group, &str); 3] = [
    (Group::Scenes, "Settings"),
    (Group::Keys, "Keys"),
    (Group::Equalizers, "Equalizer"),
];
/// `.scn-name`.
const FIELD: egui::Vec2 = vec2(260.0, 30.0);

/// Draws the page.
pub(super) fn show(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let draft = core.scenes.draft()?;
    let title = draft
        .again
        .as_ref()
        .map_or_else(|| super::NEW.to_owned(), |name| format!("Set {name} again"));
    head(ui, &title, pal);
    let places = core.scene_places();
    let any = places.iter().any(|p| p.away.is_none());
    lead(ui, if any { LEAD } else { NOTHING }, pal);
    if !any {
        return None;
    }
    let mut intent = name_and_kind(ui, draft, svgs, pal);
    if let Some(why) = &draft.refused {
        note(ui, &why.to_string(), pal);
    }
    let name = draft.name.trim();
    let taken = core.scenes.library().get(draft.group, name).is_some();
    if taken && draft.again.as_deref() != Some(name) {
        let line = format!("There is one called {name} already. Saving replaces it.");
        note(ui, &line, pal);
    }
    let mut nothing: Vec<&str> = Vec::new();
    for place in places.iter().filter(|p| p.away.is_none()) {
        if core.reads_for_scene(place) || !draft.offered(place).is_empty() {
            intent = device(ui, core, draft, place, svgs, pal).or(intent);
        } else {
            nothing.push(&place.name);
        }
    }
    let away = places
        .iter()
        .filter_map(|p| Some((p.name.as_str(), p.away?)));
    let mut left: Vec<String> = away.map(|(name, why)| format!("{name} {why}.")).collect();
    if !nothing.is_empty() {
        left.push(format!("Nothing to take from {}.", nothing.join(", ")));
    }
    if !left.is_empty() {
        footnote_of(ui, &format!("Left out: {}", left.join(" ")), pal);
    }
    let ready = !draft.scene(&places).is_empty() && !name.is_empty();
    let save = if taken { REPLACE } else { SAVE };
    let all = [
        (save, BtnKind::Primary, ready),
        (CANCEL, BtnKind::Plain, true),
    ];
    match buttons(ui, &all, pal) {
        Some(0) => Some(ask(SceneIntent::Save)),
        Some(_) => Some(Intent::Go(Route::Scenes(ScenesPage::List))),
        None => intent,
    }
}

fn name_and_kind(ui: &mut Ui, draft: &Draft, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let mut intent = None;
    group(ui, pal, |ui| {
        row_with(ui, svgs, &spec(NAME, None), pal, |ui| {
            if let Some(name) = name_field(ui, &draft.name, pal) {
                intent = Some(ask(SceneIntent::Name(name)));
            }
        });
        // One that is set again stays what it is.
        if draft.again.is_none() {
            row_with(ui, svgs, &spec(KIND, None), pal, |ui| {
                let on = KINDS.iter().position(|(g, _)| *g == draft.group);
                let clicked = seg(ui, &KINDS.map(|(_, label)| label), on, true, pal);
                if let Some((kind, _)) = clicked.and_then(|i| KINDS.get(i)) {
                    intent = Some(ask(SceneIntent::Kind(*kind)));
                }
            });
        }
    });
    intent
}

/// The field of the name; what is in it after a key was pressed.
fn name_field(ui: &mut Ui, now: &str, pal: &Palette) -> Option<String> {
    let mut text = now.to_owned();
    let field = TextEdit::singleline(&mut text)
        .id(ui.id().with("dc-scene-name"))
        .font(FontId::new(ROW_TITLE.size, egui::FontFamily::Proportional))
        .text_color(pal.text)
        .background_color(pal.fill)
        .vertical_align(Align::Center)
        .char_limit(MAX_NAME);
    let response = ui.add_sized(FIELD, field);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, FIELD_NAME));
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_value(text.clone()));
    crate::widgets::focus::register(&response, 8.0);
    (text != now).then_some(text)
}

/// The group of one device; what was clicked in it.
fn device(
    ui: &mut Ui,
    core: &AppCore,
    draft: &Draft,
    place: &Place,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let reading = core.reads_for_scene(place);
    let offered = draft.offered(place);
    let mut intent = None;
    group_title(ui, &place.name, pal);
    group(ui, pal, |ui| {
        if reading {
            let line = StatusLine {
                text: READING,
                error: false,
                spinning: true,
                retry: Retry::None,
            };
            status_line_in_card(ui, &line, pal);
            return;
        }
        for found in offered {
            ui.push_id((place.id, &found.title), |ui| match &found.now {
                Err(gap) => {
                    let line = RowSpec {
                        value: Some("\u{2014}"),
                        ..spec(&found.title, Some(gap.words()))
                    };
                    row(ui, svgs, &line, pal);
                }
                Ok(item) => {
                    let value = dc_api::scenes::value(item);
                    let key = (place.id, found.title.clone());
                    let on = draft.chosen.contains(&key);
                    row_with(ui, svgs, &spec(&found.title, Some(&value)), pal, |ui| {
                        let state = if on {
                            SwitchState::On
                        } else {
                            SwitchState::Off
                        };
                        let drawn = switch(ui, state, false, true, pal);
                        let name = format!("{}: {}", place.name, found.title);
                        drawn.widget_info(|| {
                            WidgetInfo::selected(WidgetType::Checkbox, true, on, &name)
                        });
                        if drawn.clicked() {
                            intent = Some(ask(SceneIntent::Choose(place.id, key.1)));
                        }
                    });
                }
            });
        }
    });
    intent
}
