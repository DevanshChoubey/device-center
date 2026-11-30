//! The Home screen: Needs attention and the device cards (Task 15). A stub: the shell routes here and the screen draws nothing yet.

use egui::Ui;

use super::Intent;
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::theme::tokens::Palette;

/// Draws the screen into the page's column (see [`super`]).
pub fn show(_ui: &mut Ui, _core: &AppCore, _svgs: &mut Svgs, _pal: &Palette) -> Option<Intent> {
    None
}
