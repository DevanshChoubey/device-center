//! A Galaxy device's Noise Control page. Until Task 6, which owns this file, fills it, it draws the
//! device's `settings_notice` banner.

use dc_api::DeviceSnapshot;
use egui::Ui;

use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::screens::Intent;
use crate::theme::tokens::Palette;
use crate::view::device::settings_notice;
use crate::widgets::banner::{BannerKind, banner};

/// Draws the page into the page's column (see [`super::super`]).
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let _ = core;
    if let Some(notice) = settings_notice(device) {
        banner(ui, BannerKind::Info, notice, "", svgs, pal);
    }
    None
}
