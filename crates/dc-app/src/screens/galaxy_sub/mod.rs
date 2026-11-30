//! A Galaxy device's sub pages. Task 3 holds the dispatch; Task 16 adds the frame helpers and
//! Tasks 6 to 8 own one page each.

use dc_api::DeviceSnapshot;
use egui::Ui;

use super::Intent;
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::route::SubPage;
use crate::theme::tokens::Palette;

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
