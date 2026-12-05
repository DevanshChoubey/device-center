//! The app's settings (Task 19): the head, the General group's Appearance row and the Privacy group.
//!
//! The mock's other General rows (tray, login, alerts) belong to M4 and are not drawn (G13). The
//! Privacy rows are facts about this build (no network, no update check, what the log never
//! holds), so they are drawn as they are, with no chevron: their sub screens are not in the mock.

use egui::{Rect, Sense, Ui, WidgetInfo, WidgetType, vec2};

use super::Intent;
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::prefs::Appearance;
use crate::theme::text::HOME_TITLE;
use crate::theme::tokens::Palette;
use crate::widgets::galley;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::seg::seg;

/// The page head (`.home-head h1`).
pub const HEAD: &str = "Settings";
/// The title of the General group.
pub const GENERAL: &str = "General";
/// The title of the Appearance row.
pub const APPEARANCE: &str = "Appearance";
/// The title of the group.
pub const PRIVACY: &str = "Privacy";

/// One row of the Privacy group: its title and the value or the line under the title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrivacyRow {
    /// The row's title.
    pub title: &'static str,
    /// The value at the right.
    pub value: Option<&'static str>,
    /// The line under the title.
    pub sub: Option<&'static str>,
}

/// The Privacy rows, in the mock's order.
// derived-doc: design/mock/index.html:757-760, commit 2428585
pub const PRIVACY_ROWS: [PrivacyRow; 3] = [
    PrivacyRow {
        title: "Network",
        value: Some("None · works fully offline"),
        sub: None,
    },
    PrivacyRow {
        title: "Check for updates",
        value: Some("Off"),
        sub: None,
    },
    PrivacyRow {
        title: "Diagnostics log",
        value: None,
        sub: Some("Device addresses and names are never written in full"),
    },
];

/// `.home-head`: padding 26 px 4 px 0, then the h1.
// derived-doc: design/mock/index.html:278-279, commit 2428585
const HEAD_PAD_TOP: f32 = 26.0;
const HEAD_PAD_SIDE: f32 = 4.0;

/// Draws the screen into the page's column (see [`super`]). It shows no state of a device; it
/// reads the theme choice from `core` and returns it again when another one is clicked.
pub fn show(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    ui.add_space(HEAD_PAD_TOP);
    let available = ui.available_width();
    let head = galley(
        ui,
        HEAD,
        HOME_TITLE,
        pal.text,
        available - 2.0 * HEAD_PAD_SIDE,
    );
    let (outer, _) = ui.allocate_exact_size(vec2(available, head.size().y), Sense::hover());
    let rect = Rect::from_min_size(outer.min + vec2(HEAD_PAD_SIDE, 0.0), head.size());
    let response = ui.interact(rect, ui.id().with("dc-settings-head"), Sense::hover());
    // A heading for assistive tools: egui has no heading widget type, so its node is set directly.
    // Its name is the gear's too; the role tells them apart (G34).
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, HEAD));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(egui::accesskit::Role::Heading);
        // The mock's `<h1>` (design/mock/index.html:751, commit 2428585).
        node.set_level(1);
        node.set_label(HEAD);
    });
    ui.painter().galley(rect.min, head, pal.text);

    let intent = general(ui, core, svgs, pal);
    group_title(ui, PRIVACY, pal);
    group(ui, pal, |ui| {
        for r in PRIVACY_ROWS {
            row(
                ui,
                svgs,
                &RowSpec {
                    icon: None,
                    title: r.title,
                    sub: r.sub,
                    value: r.value,
                    chevron: false,
                    danger: false,
                },
                pal,
            );
        }
    });
    intent
}

/// The General group: Appearance, a title and its line at the left and the System / Light / Dark
/// control at the right, System first and the default.
// derived-doc: design/mock/index.html:814-817, commit ae45a25 (`.row.noicon`, `.seg`)
fn general(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let now = core.appearance();
    let mut picked = None;
    group_title(ui, GENERAL, pal);
    group(ui, pal, |ui| {
        let spec = RowSpec {
            icon: None,
            title: APPEARANCE,
            sub: Some(now.sub()),
            value: None,
            chevron: false,
            danger: false,
        };
        row_with(ui, svgs, &spec, pal, |ui| {
            let labels = Appearance::ALL.map(Appearance::label);
            let on = Appearance::ALL.iter().position(|a| *a == now);
            let clicked = seg(ui, &labels, on, true, pal);
            picked = clicked.and_then(|i| Appearance::ALL.get(i).copied());
        });
    });
    picked.filter(|a| *a != now).map(Intent::SetAppearance)
}
