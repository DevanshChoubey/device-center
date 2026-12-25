//! Music quality on a headset's page (design/mock/music-quality.js): the banner while the sound is
//! in call quality, and the Keep music quality switch above "More". The words are `view::music`'s;
//! each button and the switch return an [`Intent::SetMic`], which the core asks about first when
//! apps would be left without a microphone.

use dc_api::DeviceSnapshot;
use egui::Ui;

use super::Intent;
use super::headphones::footnote_of;
use super::microphone::{control_row, status};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::theme::tokens::Palette;
use crate::view::device::display_name;
use crate::view::microphone::{
    Control, Ctl, KEEP_GROUP, KEEP_TITLE, NO_OTHER_MIC, NO_OTHER_MIC_REST, Row,
};
use crate::widgets::banner::{BannerButton, BannerKind, banner, banner_with_actions};
use crate::widgets::button::BtnKind;
use crate::widgets::group::{group, group_title};

/// The banner of `device` while it is in call quality.
pub(super) fn call_banner(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let call = core.call_now(device)?;
    let kind = if call.failed {
        BannerKind::Err
    } else {
        BannerKind::Warn
    };
    // The switch below has the same words: the accessible name tells them apart.
    let button = call
        .fix
        .map(|fix| (fix.label(), fix.name_for(&display_name(device))));
    let buttons: Vec<BannerButton<'_>> = button
        .iter()
        .map(|(label, name)| BannerButton {
            label,
            kind: BtnKind::Primary,
            name: Some(name),
        })
        .collect();
    let (_, clicked) = banner_with_actions(ui, kind, call.bold, call.rest, &buttons, svgs, pal);
    clicked.map(|_| Intent::SetMic(device.id, Control::Keep, true))
}

/// The switch's group, where there is one.
pub(super) fn switch_group(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let view = core.music_switch(device)?;
    let row = Row {
        title: KEEP_TITLE,
        sub: view.sub,
        ctl: view
            .on
            .map_or(Ctl::Dash, |(on, waiting)| Ctl::Switch { on, waiting }),
    };
    let mut click = None;
    group_title(ui, KEEP_GROUP, pal);
    group(ui, pal, |ui| {
        click = control_row(ui, svgs, &row, Control::Keep, pal);
        click = click.or(status(ui, view.line.as_ref(), Control::Keep, pal));
    });
    if let Some(note) = view.note {
        footnote_of(ui, note, pal);
    }
    if view.silent {
        let (bold, rest) = (NO_OTHER_MIC, NO_OTHER_MIC_REST);
        banner(ui, BannerKind::Warn, bold, rest, svgs, pal);
    }
    click.map(|(control, to)| Intent::SetMic(device.id, control, to))
}
