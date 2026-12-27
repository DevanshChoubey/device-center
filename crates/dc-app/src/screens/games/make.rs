//! What the devices do in a game (mock `gm-new*`): the settings they have now, of which only those can be chosen that the device
//! is known not to store.

use dc_api::scenes::{Item, Memory, Place};
use egui::{Ui, WidgetInfo, WidgetType};

use super::waits;
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::scenes::{Draft, ScenesPage, goes_by_itself, is_profile};
use crate::screens::Intent;
use crate::screens::headphones::footnote_of;
use crate::screens::scenes::{BY_HAND, SceneIntent, ask, buttons, head, lead, make, spec};
use crate::theme::tokens::Palette;
use crate::widgets::button::BtnKind;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::switch::{SwitchState, switch};

/// Under the head.
pub const LEAD: &str = "Set your devices now the way you want them in the game, then choose what to take over. You can set \
                        them back afterwards.";
/// The one row of a device of which nothing can be chosen.
pub const NOTHING: &str = "Nothing to choose";
/// Under it.
pub const NOTHING_SUB: &str =
    "This device may store everything it is told, so nothing can change with a game.";
/// Under a device whose profile was chosen.
pub const PROFILE: &str = "The profile brings its own values for the rest of this device.";
/// Keeps it.
pub const SAVE: &str = "Save";

/// What is said under the settings `items` of a device.
pub(super) fn note(items: &[Item], place: Option<&Place>) -> Option<&'static str> {
    let kept = |item: &Item| {
        let title = dc_api::scenes::title(item);
        let found = place.and_then(|p| p.found.iter().find(|f| f.title == title));
        found.and_then(|f| f.kept(item))
    };
    let has = |memory: Memory| items.iter().any(|i| i.memory(kept(i)) == memory);
    if items.iter().any(is_profile) {
        Some(PROFILE)
    } else if has(Memory::NotStored) {
        Some(super::AGAIN)
    } else if has(Memory::Often) {
        Some(super::NOISE)
    } else {
        None
    }
}

/// Draws the page.
pub(in crate::screens) fn show(
    ui: &mut Ui,
    core: &AppCore,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let draft = core.scenes.draft()?;
    head(ui, &draft.name, pal);
    let places = core.scene_places();
    let here: Vec<&Place> = places.iter().filter(|p| p.away.is_none()).collect();
    lead(ui, if here.is_empty() { make::NOTHING } else { LEAD }, pal);
    let mut intent = None;
    if let Some(why) = &draft.refused {
        crate::screens::scenes::note(ui, &why.to_string(), pal);
    }
    let mut nothing: Vec<&str> = Vec::new();
    for place in &here {
        if core.reads_for_scene(place) {
            group_title(ui, &place.name, pal);
            waits(ui, make::READING, pal);
        } else if draft.offered(place).is_empty() {
            nothing.push(&place.name);
        } else {
            intent = device(ui, draft, place, svgs, pal).or(intent);
        }
    }
    let away = places
        .iter()
        .filter_map(|p| Some(format!("{} {}.", p.name, p.away?)));
    let mut left: Vec<String> = away.collect();
    if !nothing.is_empty() {
        left.push(format!("Nothing to take from {}.", nothing.join(", ")));
    }
    if !left.is_empty() {
        footnote_of(ui, &format!("Left out: {}", left.join(" ")), pal);
    }
    let ready = !draft.scene(&places).is_empty();
    let all = [
        (SAVE, BtnKind::Primary, ready),
        (make::CANCEL, BtnKind::Plain, true),
    ];
    match buttons(ui, &all, pal) {
        Some(0) => Some(ask(SceneIntent::Save)),
        Some(_) => Some(super::to(ScenesPage::Games)),
        None => intent,
    }
}

/// The group of one device; what was clicked in it.
fn device(
    ui: &mut Ui,
    draft: &Draft,
    place: &Place,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let offered = draft.offered(place);
    let mut intent = None;
    group_title(ui, &place.name, pal);
    if !offered.iter().any(|f| goes_by_itself(f)) {
        group(ui, pal, |ui| {
            let line = RowSpec {
                value: Some("\u{2014}"),
                ..spec(NOTHING, Some(NOTHING_SUB))
            };
            row(ui, svgs, &line, pal);
        });
        return None;
    }
    let mut chosen = Vec::new();
    group(ui, pal, |ui| {
        for found in offered {
            ui.push_id((place.id, &found.title), |ui| match &found.now {
                Err(gap) => {
                    let line = RowSpec {
                        value: Some("\u{2014}"),
                        ..spec(&found.title, Some(gap.words()))
                    };
                    row(ui, svgs, &line, pal);
                }
                Ok(item) if !goes_by_itself(found) => {
                    let value = dc_api::scenes::value(item);
                    let line = RowSpec {
                        value: Some(&value),
                        ..spec(&found.title, Some(BY_HAND))
                    };
                    row(ui, svgs, &line, pal);
                }
                Ok(item) => {
                    let value = dc_api::scenes::value(item);
                    let key = (place.id, found.title.clone());
                    let on = draft.chosen.contains(&key);
                    if on {
                        chosen.push(item.clone());
                    }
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
    if crate::screens::scenes::untried(&chosen, Some(place)) {
        footnote_of(ui, crate::screens::scenes::UNTRIED, pal);
    }
    if let Some(note) = note(&chosen, Some(place)) {
        footnote_of(ui, note, pal);
    }
    intent
}
