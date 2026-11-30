//! A device's page (Task 17). A stub: the shell routes here and the screen draws nothing yet.

use dc_api::DeviceSnapshot;
use egui::Ui;

use super::Intent;
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::theme::tokens::Palette;

/// Draws the screen into the page's column (see [`super`]).
pub fn show(
    _ui: &mut Ui,
    _core: &AppCore,
    _device: &DeviceSnapshot,
    _svgs: &mut Svgs,
    _pal: &Palette,
) -> Option<Intent> {
    None
}
