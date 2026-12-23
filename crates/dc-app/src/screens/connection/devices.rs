//! The Connection page's "Connected devices" and "Address" groups (design/mock/index.html
//! `pageFConn`, G123). The view model is `view::connection::devices`; this draws it and turns
//! "Show" and "Hide" into [`Intent::ShowAddress`] and [`Intent::HideAddress`]. The address is
//! turned into text only here, to paint it; nothing logs it (rule D7).

use dc_core::{DeviceClass, DeviceId};
use egui::{Ui, WidgetInfo, WidgetType};

use crate::paint::svg::Svgs;
use crate::screens::Intent;
use crate::screens::columns;
use crate::screens::headphones::footnote_of;
use crate::theme::text::ROW_VALUE;
use crate::theme::tokens::Palette;
use crate::view::connection::devices::{
    ADDRESS, ADDRESS_GROUP, AddressRow, DevicesGroup, GROUP, HIDDEN, HIDDEN_SUB, HIDE, NOTE,
    NOTE_EARBUDS, READING_WIDTH, SHOW, SHOW_NAME, SHOWN_SUB, TWO_DEVICES,
};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowLoading, RowSpec, row, row_loading, row_with};
use crate::widgets::tag::tag;

/// `.row-actions` gap (design/mock/index.html:413).
const ROW_ACTIONS_GAP: f32 = 10.0;
/// The dash of a row with no value.
const DASH: &str = "\u{2014}";

fn spec<'a>(title: &'a str, sub: Option<&'a str>, value: Option<&'a str>) -> RowSpec<'a> {
    RowSpec {
        icon: None,
        title,
        sub,
        value,
        chevron: false,
        danger: false,
    }
}

/// The "Connected devices" group, above the codec's.
pub(super) fn devices(
    ui: &mut Ui,
    page: &DevicesGroup,
    class: Option<DeviceClass>,
    svgs: &mut Svgs,
    pal: &Palette,
) {
    let ui = &mut *columns::next(ui);
    group_title(ui, GROUP, pal);
    group(ui, pal, |ui| match page {
        DevicesGroup::NotOnModel(line) => {
            row(ui, svgs, &spec(TWO_DEVICES, Some(line), Some(DASH)), pal);
        }
        DevicesGroup::Reading => {
            row_loading(
                ui,
                svgs,
                &spec(GROUP, None, None),
                RowLoading::Value(READING_WIDTH),
                pal,
            );
        }
        DevicesGroup::Dash(line) => {
            row(ui, svgs, &spec(GROUP, Some(line), Some(DASH)), pal);
        }
        DevicesGroup::List(hosts) => {
            for host in hosts {
                row_with(ui, svgs, &spec(&host.name, None, None), pal, |ui| {
                    tag(ui, host.tag, host.kind, pal);
                });
            }
        }
    });
    if matches!(page, DevicesGroup::List(_)) {
        let earbuds = class == Some(DeviceClass::Earbuds);
        footnote_of(ui, if earbuds { NOTE_EARBUDS } else { NOTE }, pal);
    }
}

/// The "Address" group, last on the page: "Show" asks for the address, "Hide" drops it.
pub(super) fn address(
    ui: &mut Ui,
    device: DeviceId,
    row_state: AddressRow,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (sub, value, button) = match row_state {
        AddressRow::Hidden => (HIDDEN_SUB, HIDDEN.to_owned(), SHOW),
        AddressRow::Shown(address) => (SHOWN_SUB, address.text(), HIDE),
    };
    let mut clicked = false;
    let ui = &mut *columns::next(ui);
    group_title(ui, ADDRESS_GROUP, pal);
    group(ui, pal, |ui| {
        row_with(ui, svgs, &spec(ADDRESS, Some(sub), None), pal, |ui| {
            // Right to left: the button, then the value before it (`.row-actions`).
            ui.spacing_mut().item_spacing.x = ROW_ACTIONS_GAP;
            let response = btn(ui, button, BtnKind::Plain, true, true, pal);
            if button == SHOW {
                response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, SHOW_NAME));
            }
            clicked = response.clicked();
            ui.add(
                egui::Label::new(egui::WidgetText::from(
                    egui::text::LayoutJob::single_section(
                        value,
                        crate::theme::text::format(ROW_VALUE, pal.text_2a),
                    ),
                ))
                .selectable(false),
            );
        });
    });
    clicked.then_some(match row_state {
        AddressRow::Hidden => Intent::ShowAddress(device),
        AddressRow::Shown(_) => Intent::HideAddress,
    })
}
