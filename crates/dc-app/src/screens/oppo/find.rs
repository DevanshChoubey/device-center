//! Find my earbuds on an OPPO-family device (gap G142; design/mock/index.html `oxFindRow`,
//! `oxBanner`, `oxFindDialog`), drawn from [`crate::view::oppo::find`]: the row over Disconnect,
//! the banner with Stop on each page of the device, and the dialog.
//!
//! The row only opens the dialog. The dialog's "Play Sound" is the one control that starts the
//! sound, with the confirmation made when the dialog opened (rule A4). Stop asks nothing first.

use dc_api::DeviceSnapshot;
use egui::{Context, Ui};

use crate::core::AppCore;
use crate::paint::svg::{Icon, Svgs};
use crate::screens::headphones::busy;
use crate::screens::sony_touch::note_line;
use crate::screens::{FindIntent, Intent};
use crate::theme::tokens::Palette;
use crate::view::device::{display_name, model_label};
use crate::view::headphones::BannerTone;
use crate::view::oppo::find::{
    self as view, BODY, EFFECT, End, PLAY, PLAYS_ON, STOP, TITLE, dialog_title, stop_name,
};
use crate::view::time::Now;
use crate::widgets::banner::{BannerButton, BannerKind, banner_with_actions};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::dialog::{DialogOutcome, DialogSpec, dialog as draw_dialog};
use crate::widgets::row::{RowSpec, row as draw_row, row_with};

fn now_of(core: &AppCore) -> Now {
    let (at, tz) = core.now();
    Now { at, tz }
}

/// The row; nothing for a device this app does not ring.
pub(crate) fn row(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (ring, refusal) = (core.find_ring(device.id), core.find_refusal(device.id));
    let r = view::row(device, ring, refusal.as_ref(), &now_of(core))?;
    let spec = RowSpec {
        icon: Some((Icon::Find, pal.orange)),
        title: TITLE,
        sub: Some(&r.sub),
        value: None,
        chevron: r.end == End::Open,
        danger: false,
    };
    let mut intent = None;
    match r.end {
        End::Open => {
            if draw_row(ui, svgs, &spec, pal).clicked() {
                intent = Some(Intent::Find(FindIntent::Open(device.id)));
            }
        }
        End::Off => {
            draw_row(ui, svgs, &spec, pal);
        }
        End::Busy(words) => {
            row_with(ui, svgs, &spec, pal, |ui| busy(ui, words, pal));
        }
        End::Stop => {
            row_with(ui, svgs, &spec, pal, |ui| {
                let button = btn(ui, STOP, BtnKind::Plain, true, true, pal);
                let name = stop_name(device);
                ui.ctx()
                    .accesskit_node_builder(button.id, |node| node.set_label(name));
                if button.clicked() {
                    intent = Some(Intent::Find(FindIntent::Stop(device.id)));
                }
            });
        }
    }
    if let Some(line) = &r.refused {
        note_line(ui, line, pal);
    }
    intent
}

/// The banner while the earbuds may be ringing; nothing otherwise.
pub(crate) fn banner(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let b = view::banner(device, core.find_ring(device.id), &now_of(core))?;
    let kind = match b.tone {
        BannerTone::Warn => BannerKind::Warn,
        BannerTone::Info => BannerKind::Info,
        BannerTone::Err => BannerKind::Err,
    };
    let name = stop_name(device);
    let stop = [BannerButton {
        label: STOP,
        kind: BtnKind::Primary,
        name: Some(&name),
    }];
    let buttons = if b.stop { &stop[..] } else { &[] };
    let (_, clicked) = banner_with_actions(ui, kind, &b.bold, &b.rest, buttons, svgs, pal);
    clicked.map(|_| Intent::Find(FindIntent::Stop(device.id)))
}

/// Draws the open find-my-earbuds dialog, if there is one, and returns what the user did with it.
pub(crate) fn dialog(
    ctx: &Context,
    core: &AppCore,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    // The Galaxy dialog has its own words (`screens::confirm`).
    let device = core.find_dialog().filter(|d| d.galaxy.is_none())?;
    let (name, model) = (display_name(device), model_label(device));
    let title = dialog_title(device);
    let facts = [
        ("Device", name.as_str()),
        ("Model", model.as_str()),
        ("Plays on", PLAYS_ON),
        ("Effect", EFFECT),
    ];
    let spec = DialogSpec {
        icon: Icon::Speaker,
        icon_color: pal.orange_text,
        title: &title,
        body: &BODY,
        facts: &facts,
        cancel: "Cancel",
        confirm: PLAY,
        confirm_kind: BtnKind::Primary,
    };
    match draw_dialog(ctx, &spec, svgs, pal) {
        DialogOutcome::Open => None,
        DialogOutcome::Cancel | DialogOutcome::Escape => Some(Intent::CancelDialog),
        DialogOutcome::Confirm => Some(Intent::Find(FindIntent::Confirm)),
    }
}
