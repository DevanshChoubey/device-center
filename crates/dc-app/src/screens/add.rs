//! The Add a device page. Task 3 draws the head only (design/mock/index.html:1154, commit
//! ad7aa27); Task 12 owns this file afterwards.

use egui::Ui;

use super::Intent;
use super::home::{HEAD_PAD_TOP, HEAD_SUB_MARGIN_TOP, head_line};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::theme::text::{HOME_SUB, HOME_TITLE};
use crate::theme::tokens::Palette;

/// The head's title (design/mock/index.html:1154).
const TITLE: &str = "Add a device";
/// The head's line under the title (design/mock/index.html:1154).
const LEAD: &str = "Put the device in pairing mode. Only devices you choose are paired.";

/// Draws the page into the page's column (see [`super`]).
pub fn show(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let _ = (core, svgs);
    // `.home-head`: the h1 and the line under it (design/mock/index.html:1154).
    ui.add_space(HEAD_PAD_TOP);
    head_line(ui, TITLE, HOME_TITLE, pal.text, true);
    ui.add_space(HEAD_SUB_MARGIN_TOP);
    head_line(ui, LEAD, HOME_SUB, pal.text_2, false);
    None
}
