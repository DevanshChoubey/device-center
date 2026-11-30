//! A Galaxy device's sub pages. Task 3 holds the dispatch; Task 16 adds the frame helpers and
//! Tasks 6 to 8 own one page each.

use dc_api::DeviceSnapshot;
use egui::Ui;

use super::Intent;
use super::headphones::footnote_of;
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::route::SubPage;
use crate::theme::tokens::Palette;
use crate::view::device::{model_label, settings_notice};
use crate::view::galaxy::{GalaxyStatus, WriteLine, about_firmware_sub, status};
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row};
use crate::widgets::status_line::{StatusLine, status_line};

pub mod about;
pub mod ambient;
pub mod controls;
pub mod noise;
pub mod sound;

/// Draws `page` of a Galaxy `device` into the page's column (see [`super`]). The shell calls it
/// for the four Galaxy pages, and for About once `galaxy::owns` the device.
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    page: SubPage,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    // A state that replaces the settings (the mock's `gs`) shows only the About group on every
    // page (mock :1076), so no page can forget it.
    if gs_about(ui, device, svgs, pal) {
        return None;
    }
    match page {
        SubPage::GalaxyNoise => noise::show(ui, core, device, svgs, pal),
        SubPage::GalaxySound => sound::show(ui, core, device, svgs, pal),
        SubPage::GalaxyAmbient => ambient::show(ui, core, device, svgs, pal),
        SubPage::GalaxyControls => controls::show(ui, core, device, svgs, pal),
        SubPage::About => about::show(ui, core, device, svgs, pal),
        // The Sony pages: the shell draws them with `screens::sub` and redirects them on a
        // Galaxy device that `galaxy::owns`, so this is never asked to draw them.
        SubPage::Sound | SubPage::Controls | SubPage::Battery => None,
    }
}

/// The banner a page opens with when the device's settings are not all drawn (the interim
/// `settings_notice`; none on a device whose settings are all drawn).
#[expect(
    dead_code,
    reason = "Tasks 6 to 8 draw the pages with it; drop this when the first does"
)]
pub(crate) fn notice(ui: &mut Ui, device: &DeviceSnapshot, svgs: &mut Svgs, pal: &Palette) {
    if let Some(text) = settings_notice(device) {
        banner(ui, BannerKind::Info, text, "", svgs, pal);
    }
}

/// The line under a group about the write of one of its fields (mock `gMsg`, :1019-1027). Returns
/// whether "Try again" was clicked.
#[expect(
    dead_code,
    reason = "Tasks 6 to 8 draw the pages with it; drop this when the first does"
)]
pub(crate) fn write_line(ui: &mut Ui, line: &WriteLine, pal: &Palette) -> bool {
    let (text, error, spinning, retry) = match line {
        WriteLine::None => return false,
        WriteLine::Waiting(text) => (text, false, true, false),
        WriteLine::NotConfirmed { text } => (text, true, false, true),
        WriteLine::Refused(text) => (text, true, false, false),
    };
    let line = StatusLine {
        text,
        error,
        spinning,
        retry,
    };
    status_line(ui, &line, pal)
}

/// A titled group with its write line and footnote (mock `grp`, :1070). `rows` draws the rows.
/// Returns whether "Try again" was clicked.
#[expect(
    dead_code,
    reason = "Tasks 6 to 8 draw the pages with it; drop this when the first does"
)]
pub(crate) fn grp(
    ui: &mut Ui,
    title: &str,
    pal: &Palette,
    rows: impl FnOnce(&mut Ui),
    line: &WriteLine,
    note: Option<&str>,
) -> bool {
    group_title(ui, title, pal);
    group(ui, pal, rows);
    let retry = write_line(ui, line, pal);
    if let Some(note) = note {
        footnote_of(ui, note, pal);
    }
    retry
}

/// For a device whose page replaces its settings (the mock's `gs`, :976-986) draws the About
/// group of the device page (mock :1042, :1076) and returns `true`: every sub page then draws
/// nothing else. Returns `false` for a device whose settings are drawn.
pub(crate) fn gs_about(
    ui: &mut Ui,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> bool {
    let Some(st) = status(device).filter(|st| *st != GalaxyStatus::Ready) else {
        return false;
    };
    let sub = about_firmware_sub(device, st);
    group_title(ui, "About", pal);
    group(ui, pal, |ui| {
        let model = model_label(device);
        let plain = |title, value| RowSpec {
            icon: None,
            title,
            sub: None,
            value,
            chevron: false,
            danger: false,
        };
        row(ui, svgs, &plain("Model", Some(&model)), pal);
        let firmware = RowSpec {
            sub: sub.as_deref(),
            ..plain("Firmware", Some("\u{2014}"))
        };
        row(ui, svgs, &firmware, pal);
    });
    true
}
