//! The Sound presets page (design/mock/sound-presets.js). The view model is
//! `view::sound_presets::page`; this draws it and turns a click into an intent.

use dc_api::DeviceSnapshot;
use dc_api::sound_preset::SoundPreset;
use egui::Ui;

use crate::core::{AppCore, PresetIntent};
use crate::paint::svg::Svgs;
use crate::route::{Route, SubPage};
use crate::screens::Intent;
use crate::screens::headphones::footnote_of;
use crate::theme::tokens::Palette;
use crate::view::sound_presets::{
    ASK, CANCEL, IN_MANUAL, NEUTRAL, NEUTRAL_SUB, NOTE, OTHER_SLOTS, OTHER_SLOTS_SUB, PRESETS,
    PUT_BACK, PUT_BACK_TITLE, Page, REPLACE, ROW_GROUP, ROW_SUB, STORE, SWITCH, TITLE, UNDO, WHERE,
    has_page,
};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};

const DASH: &str = "\u{2014}";

fn spec<'a>(title: &'a str, sub: &'a str, value: Option<&'a str>) -> RowSpec<'a> {
    RowSpec {
        icon: None,
        title,
        sub: Some(sub),
        value,
        chevron: false,
        danger: false,
    }
}

/// The row on the Sound page of a model that has presets.
pub(crate) fn sound_row(
    ui: &mut Ui,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    if !has_page(device) {
        return None;
    }
    group_title(ui, ROW_GROUP, pal);
    let mut go = None;
    group(ui, pal, |ui| {
        let link = RowSpec {
            chevron: true,
            ..spec(TITLE, ROW_SUB, None)
        };
        go = row(ui, svgs, &link, pal)
            .clicked()
            .then_some(Intent::Go(Route::Sub(device.id, SubPage::SoundPresets)));
    });
    go
}

/// Draws the page into the page's column.
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let page = core.sound_presets_page(device)?;
    let mut ask = None;
    group_title(ui, WHERE, pal);
    group(ui, pal, |ui| {
        let away = page.over.is_none() && page.switch.is_none() && page.line.is_none();
        let value = (away && page.ask_sub.is_empty()).then_some(DASH);
        row_with(
            ui,
            svgs,
            &spec(&page.slot, &page.slot_sub, value),
            pal,
            |ui| {
                if let Some(free) = page.switch
                    && btn(ui, SWITCH, BtnKind::Plain, true, free, pal).clicked()
                {
                    ask = Some(PresetIntent::Open);
                }
            },
        );
        if let Some(line) = &page.line {
            let shown = StatusLine {
                text: &line.text,
                error: line.error,
                spinning: line.spinning,
                retry: Retry::None,
            };
            status_line_in_card(ui, &shown, pal);
        }
        row(
            ui,
            svgs,
            &spec(OTHER_SLOTS, OTHER_SLOTS_SUB, Some(DASH)),
            pal,
        );
    });
    ask = presets(ui, device, &page, svgs, pal).or(ask);
    if let Some(undo) = &page.undo {
        group_title(ui, UNDO, pal);
        group(ui, pal, |ui| {
            row_with(ui, svgs, &spec(PUT_BACK_TITLE, undo, None), pal, |ui| {
                let free = page.over.is_some();
                if btn(ui, PUT_BACK, BtnKind::Plain, true, free, pal).clicked() {
                    ask = page.over.map(PresetIntent::PutBack);
                }
            });
        });
    }
    ask.map(|ask| Intent::SoundPreset(device.id, ask))
}

/// The presets, and under the one that was pressed the question what it replaces.
fn presets(
    ui: &mut Ui,
    device: &DeviceSnapshot,
    page: &Page,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<PresetIntent> {
    let asked_id = egui::Id::new(("sound-preset-asked", device.id));
    // The question is about the values it was opened over: with others it is closed.
    let mut asked = ui
        .data(|d| d.get_temp::<(SoundPreset, [i8; 6])>(asked_id))
        .filter(|(_, over)| page.over == Some(*over));
    let mut ask = None;
    group_title(ui, PRESETS, pal);
    // A row keeps the height it had, by its place: with the question open the places are others.
    let places = asked.map(|(p, _)| p.name());
    ui.push_id(places, |ui| {
        group(ui, pal, |ui| {
            for r in &page.presets {
                let name = r.preset.name();
                let asking = asked.filter(|(p, _)| *p == r.preset);
                if r.stored {
                    row(ui, svgs, &spec(name, &r.sub, Some(IN_MANUAL)), pal);
                } else {
                    row_with(ui, svgs, &spec(name, &r.sub, None), pal, |ui| {
                        let free = page.over.is_some() && asking.is_none();
                        let button = btn(ui, STORE, BtnKind::Plain, true, free, pal);
                        // The three buttons say the same; their names say which they are.
                        button.widget_info(|| {
                            let of = format!("Store {name}");
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, free, of)
                        });
                        if button.clicked() {
                            asked = page.over.map(|over| (r.preset, over));
                        }
                    });
                }
                let Some((preset, over)) = asking else {
                    continue;
                };
                row_with(ui, svgs, &spec(ASK, &page.ask_sub, None), pal, |ui| {
                    // Laid out from the right.
                    if btn(ui, REPLACE, BtnKind::Primary, true, true, pal).clicked() {
                        ask = Some(PresetIntent::Store(preset, over));
                        asked = None;
                    }
                    if btn(ui, CANCEL, BtnKind::Plain, true, true, pal).clicked() {
                        asked = None;
                    }
                });
            }
            row(ui, svgs, &spec(NEUTRAL, NEUTRAL_SUB, Some(DASH)), pal);
        });
    });
    ui.data_mut(|d| match asked {
        Some(asked) => {
            d.insert_temp(asked_id, asked);
        }
        None => d.remove::<(SoundPreset, [i8; 6])>(asked_id),
    });
    footnote_of(ui, NOTE, pal);
    ask
}
