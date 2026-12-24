//! The Sound correction page (design/mock/index.html `pageSound`). The view model is
//! `view::soundfix::page`; this draws it and turns a click into an intent.

use dc_api::DeviceSnapshot;
use egui::{Color32, Ui};

use crate::core::AppCore;
use crate::paint::svg::{Icon, Svgs};
use crate::route::{Route, SubPage};
use crate::screens::Intent;
use crate::screens::columns;
use crate::screens::headphones::footnote_of;
use crate::theme::tokens::Palette;
use crate::view::soundfix::{
    CHANGE, CHOOSE_FILE, Ctl, Head, IMPORT_SUB, IMPORT_TITLE, LEVEL_SUB, LEVEL_TITLE, NO_PROFILE,
    PROFILE_GROUP, Page, Profiles, SWITCH_TITLE, TITLE, TURN_OFF, WAITING_TITLE, has_row,
};
use crate::widgets::banner::{BannerButton, BannerKind, banner_with_actions};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};
use crate::widgets::switch::{SwitchState, switch};

fn spec<'a>(title: &'a str, sub: Option<&'a str>, value: Option<&'a str>) -> RowSpec<'a> {
    RowSpec {
        icon: None,
        title,
        sub,
        value,
        chevron: false,
        danger: false,
    }
}

/// The row's tile (design/mock/index.html `fRows`, `color: "#e07a2f"`).
const ROW_COLOR: Color32 = Color32::from_rgb(0xe0, 0x7a, 0x2f);

/// The "Sound correction" row of "More", inside a group. Every device page draws it here, on
/// the devices `view::soundfix::has_row` names.
pub(crate) fn more_row(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    if !has_row(device) {
        return None;
    }
    let spec = RowSpec {
        icon: Some((Icon::Sound, ROW_COLOR)),
        title: TITLE,
        sub: Some(core.soundfix_row_sub(device)),
        value: None,
        chevron: true,
        danger: false,
    };
    row(ui, svgs, &spec, pal)
        .clicked()
        .then_some(Intent::Go(Route::Sub(device.id, SubPage::SoundCorrection)))
}

/// A "More" group with that row alone, for a page that has no other row.
pub(crate) fn more_group(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    if !has_row(device) {
        return None;
    }
    let ui = &mut *columns::at(ui, "More");
    group_title(ui, "More", pal);
    let mut go = None;
    group(ui, pal, |ui| go = more_row(ui, core, device, svgs, pal));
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
    #[cfg(feature = "test-seams")]
    crate::testing::clear_drawn_switches(ui.ctx());
    let Page {
        banners,
        head,
        profiles,
    } = core.soundfix_page(device);
    let set = |on| Intent::SetSoundFix(device.id, on);
    let mut intent = None;
    for b in &banners {
        let kind = if b.warn {
            BannerKind::Warn
        } else {
            BannerKind::Info
        };
        let turn_off = [BannerButton {
            label: TURN_OFF,
            kind: BtnKind::Plain,
            name: None,
        }];
        let actions: &[BannerButton<'_>] = if b.turn_off { &turn_off } else { &[] };
        let (_, clicked) = banner_with_actions(
            &mut columns::top(ui),
            kind,
            &b.bold,
            &b.rest,
            actions,
            svgs,
            pal,
        );
        if clicked.is_some() {
            intent = Some(set(false));
        }
    }
    let mut part = columns::next(ui);
    group_title(&mut part, TITLE, pal);
    group(&mut part, pal, |ui| {
        intent = first_group(ui, svgs, &head, pal).map(set).or(intent.take());
    });
    drop(part);
    if let Some(profiles) = &profiles {
        intent = profile_group(ui, device, profiles, svgs, pal).or(intent.take());
    }
    intent
}

/// The switch (or waiting) group. Returns the value a click asks for.
fn first_group(ui: &mut Ui, svgs: &mut Svgs, head: &Head, pal: &Palette) -> Option<bool> {
    let mut asked = None;
    match head {
        Head::Waiting(sub) => {
            row_with(ui, svgs, &spec(WAITING_TITLE, Some(sub), None), pal, |ui| {
                if btn(ui, TURN_OFF, BtnKind::Plain, true, true, pal).clicked() {
                    asked = Some(false);
                }
            });
        }
        Head::Switch {
            sub,
            ctl,
            line,
            level,
        } => {
            match *ctl {
                Ctl::Dash => {
                    row(
                        ui,
                        svgs,
                        &spec(SWITCH_TITLE, Some(sub), Some("\u{2014}")),
                        pal,
                    );
                }
                Ctl::Switch { on, waiting } => {
                    #[cfg(feature = "test-seams")]
                    crate::testing::record_switch(
                        ui.ctx(),
                        crate::testing::DrawnSwitch {
                            title: SWITCH_TITLE.to_owned(),
                            on,
                            pending: waiting,
                            enabled: true,
                        },
                    );
                    let state = if on {
                        SwitchState::On
                    } else {
                        SwitchState::Off
                    };
                    row_with(ui, svgs, &spec(SWITCH_TITLE, Some(sub), None), pal, |ui| {
                        if switch(ui, state, waiting, true, pal).clicked() && !waiting {
                            asked = Some(!on);
                        }
                    });
                }
            }
            if let Some(line) = line {
                let shown = StatusLine {
                    text: &line.text,
                    error: line.again.is_some(),
                    spinning: line.again.is_none(),
                    retry: if line.again.is_some() {
                        Retry::On
                    } else {
                        Retry::None
                    },
                };
                if status_line_in_card(ui, &shown, pal) {
                    asked = line.again;
                }
            }
            if let Some(level) = level {
                row(
                    ui,
                    svgs,
                    &spec(LEVEL_TITLE, Some(LEVEL_SUB), Some(level)),
                    pal,
                );
            }
        }
    }
    asked
}

/// The profile group: the device's profile, "Change…" with the other imported ones under it,
/// the import row and who does the correction.
fn profile_group(
    ui: &mut Ui,
    device: &DeviceSnapshot,
    profiles: &Profiles,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let open_id = egui::Id::new(("soundfix-profiles", device.id));
    let mut open = ui.data(|d| d.get_temp::<bool>(open_id).unwrap_or(false));
    let mut intent = None;
    let ui = &mut *columns::next(ui);
    group_title(ui, PROFILE_GROUP, pal);
    group(ui, pal, |ui| {
        let (title, sub, value) = match &profiles.chosen {
            Some((name, filters)) => (name.as_str(), Some(filters.as_str()), None),
            None => (NO_PROFILE, None, Some("\u{2014}")),
        };
        if profiles.others.is_empty() {
            row(ui, svgs, &spec(title, sub, value), pal);
        } else {
            row_with(ui, svgs, &spec(title, sub, None), pal, |ui| {
                if btn(ui, CHANGE, BtnKind::Plain, true, true, pal).clicked() {
                    open = !open;
                }
            });
        }
        if open {
            for name in &profiles.others {
                let pick = RowSpec {
                    chevron: true,
                    ..spec(name, None, None)
                };
                if row(ui, svgs, &pick, pal).clicked() {
                    intent = Some(Intent::UseProfile(device.id, name.clone()));
                    open = false;
                }
            }
        }
        row_with(
            ui,
            svgs,
            &spec(IMPORT_TITLE, Some(IMPORT_SUB), None),
            pal,
            |ui| {
                let enabled = !profiles.choosing;
                if btn(ui, CHOOSE_FILE, BtnKind::Plain, true, enabled, pal).clicked() {
                    intent = Some(Intent::ImportProfile(device.id));
                }
            },
        );
    });
    ui.data_mut(|d| d.insert_temp(open_id, open));
    footnote_of(ui, &profiles.note, pal);
    intent
}
