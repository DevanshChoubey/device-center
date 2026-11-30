//! A Galaxy device's About page (mock `pageGSub` case `g-about`, design/mock/index.html:1091,
//! commit ad7aa27): Model and Firmware and the footnote. A state that replaces the settings is
//! drawn by [`super::gs_about`] before this page is asked.

use dc_api::DeviceSnapshot;
use egui::Ui;

use super::grp;
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::screens::Intent;
use crate::theme::tokens::Palette;
use crate::view::galaxy::WriteLine;
use crate::view::galaxy::about::{FOOTNOTE, Firmware, about};
use crate::widgets::row::{RowSpec, row};

/// Draws the page into the page's column (see [`super::super`]).
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let _ = core;
    let page = about(device);
    grp(
        ui,
        "About",
        pal,
        |ui| {
            let plain = |title, sub, value| RowSpec {
                icon: None,
                title,
                sub,
                value,
                chevron: false,
                danger: false,
            };
            row(ui, svgs, &plain("Model", None, Some(&page.model)), pal);
            let firmware = match &page.firmware {
                Firmware::Version(v) => plain("Firmware", None, Some(v)),
                Firmware::Missing(why) => plain("Firmware", Some(why), Some("\u{2014}")),
            };
            row(ui, svgs, &firmware, pal);
        },
        &WriteLine::None,
        Some(FOOTNOTE),
    );
    None
}
