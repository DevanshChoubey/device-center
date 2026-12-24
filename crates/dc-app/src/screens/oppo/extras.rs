//! The groups under an OPPO-family page's approved ones (gap G142; design/mock/index.html
//! `oxGroups`), drawn from [`crate::view::oppo::extras`].

use dc_api::Setting;
use egui::{Color32, Ui};

use super::{control, spec};
use crate::paint::svg::Svgs;
use crate::screens::columns;
use crate::screens::headphones::footnote_of;
use crate::theme::tokens::Palette;
use crate::view::oppo::extras::{Extra, ExtraRow};
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowLoading, row, row_loading};

/// Draws the groups. Returns the write a click asks for.
pub(super) fn groups_of(
    ui: &mut Ui,
    groups: &[Extra],
    tone: Color32,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Setting> {
    let mut write = None;
    for g in groups {
        let ui = &mut *columns::at(ui, g.title);
        group_title(ui, g.title, pal);
        group(ui, pal, |ui| {
            for r in &g.rows {
                match r {
                    ExtraRow::Reading(title, width) => {
                        let spec = spec(title, None, None);
                        row_loading(ui, svgs, &spec, RowLoading::Value(*width), pal);
                    }
                    ExtraRow::Control(c) => {
                        if let Some(w) = control(ui, c, tone, svgs, pal) {
                            write = Some(w);
                        }
                    }
                    ExtraRow::Item { name, line, value } => {
                        row(ui, svgs, &spec(name, line.as_deref(), Some(value)), pal);
                    }
                }
            }
        });
        if let Some(note) = &g.note {
            footnote_of(ui, note, pal);
        }
    }
    write
}
