//! A Galaxy device's page. Task 3 holds only the hook; Task 4 owns this file afterwards.

use dc_api::DeviceSnapshot;
use egui::Ui;

use super::{Intent, headphones};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::theme::tokens::Palette;

/// Whether this screen draws the device's page and its About page. Until Task 4 it does not: a
/// Galaxy device keeps the interim pages (`headphones::show` and `sub::show`, each with the
/// `settings_notice` banner).
pub fn owns(device: &DeviceSnapshot) -> bool {
    let _ = device;
    false
}

/// Draws the device page into the page's column (see [`super`]). Unreachable until [`owns`] is
/// true; it draws the interim page so it never draws nothing.
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    headphones::show(ui, core, device, svgs, pal)
}
