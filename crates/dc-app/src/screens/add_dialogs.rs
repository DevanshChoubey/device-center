//! The dialogs of the Add a device flow (the pairing confirmation, the numeric comparison). Draws
//! nothing until Task 12, which owns this file, fills it.

use super::Intent;
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::theme::tokens::Palette;

/// Draws the open dialog, if any, over the page; returns what it asked for. The signature of
/// [`confirm::show`](super::confirm::show).
pub fn show(ctx: &egui::Context, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let _ = (ctx, core, svgs, pal);
    None
}
