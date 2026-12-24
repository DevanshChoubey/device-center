//! Groups of rows (mock `.group-title`, `.group`, design/mock/index.html:160-164).

use egui::epaint::RectShape;
use egui::{
    CornerRadius, Id, Rect, Response, Sense, Shape, Stroke, Ui, WidgetInfo, WidgetType, vec2,
};

use super::{galley, radius};
use crate::theme::size::{
    GROUP_BORDER_RADIUS, GROUP_BORDER_WIDTH, GROUP_TITLE_MARGIN_BOTTOM, GROUP_TITLE_MARGIN_SIDE,
    GROUP_TITLE_MARGIN_TOP,
};
use crate::theme::text::GROUP_TITLE;
use crate::theme::tokens::Palette;

/// What the rows of one group tell each other while the group is drawn.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct GroupState {
    /// Whether the row above had an icon; `None` before the first row.
    pub(crate) prev_icon: Option<bool>,
    /// The row under the pointer that is a link, whose hover fill the group paints.
    pub(crate) hover: Option<Rect>,
}

/// Where a group keeps its state in the `Ui` its rows are drawn into.
pub(crate) fn state_id(ui: &Ui) -> Id {
    ui.id().with("dc-group")
}

/// Marks that what was drawn last in the group is not a row (a chip picker, a status line), so
/// the next row draws no separator above it (`.row + .row::before`, design/mock/index.html:203).
pub(crate) fn not_a_row(ui: &mut Ui) {
    let key = state_id(ui);
    if let Some(mut state) = ui.data(|d| d.get_temp::<GroupState>(key)) {
        state.prev_icon = None;
        ui.data_mut(|d| d.insert_temp(key, state));
    }
}

/// Draws a group's title with the mock's margins (30 above, 10 below, 6 at the side).
pub fn group_title(ui: &mut Ui, text: &str, pal: &Palette) -> Response {
    ui.add_space(GROUP_TITLE_MARGIN_TOP);
    let available = ui.available_width();
    let galley = galley(
        ui,
        text,
        GROUP_TITLE,
        pal.text,
        available - 2.0 * GROUP_TITLE_MARGIN_SIDE,
    );
    let (outer, _) = ui.allocate_exact_size(vec2(available, galley.size().y), Sense::hover());
    let rect = Rect::from_min_size(
        outer.min + vec2(GROUP_TITLE_MARGIN_SIDE, 0.0),
        galley.size(),
    );
    let response = ui.interact(rect, ui.id().with(("dc-group-title", text)), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
    ui.painter().galley(rect.min, galley, pal.text);
    ui.add_space(GROUP_TITLE_MARGIN_BOTTOM);
    response
}

/// Draws `add` (rows) in a rounded surface with a 1 px border; the rows' separators and the
/// hover fill of a link row are drawn by the rows and clipped to the rounded corners here.
pub fn group(ui: &mut Ui, pal: &Palette, add: impl FnOnce(&mut Ui)) -> Response {
    group_of(ui, ui.available_width(), pal, add)
}

/// A [`group`] of this width.
pub fn group_of(ui: &mut Ui, width: f32, pal: &Palette, add: impl FnOnce(&mut Ui)) -> Response {
    let inner_width = width - 2.0 * GROUP_BORDER_WIDTH;
    let frame = egui::Frame::new()
        .fill(pal.surface)
        .stroke(Stroke::new(GROUP_BORDER_WIDTH, pal.line))
        .corner_radius(radius(GROUP_BORDER_RADIUS));
    frame
        .show(ui, |ui| {
            ui.set_width(inner_width);
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let key = state_id(ui);
            ui.data_mut(|d| d.insert_temp(key, GroupState::default()));
            let top = ui.max_rect().top();
            let slot = ui.painter().add(Shape::Noop);
            add(ui);
            let bottom = ui.min_rect().bottom();
            let state: GroupState = ui.data(|d| d.get_temp(key)).unwrap_or_default();
            if let Some(hover) = state.hover {
                // Inside the 1 px border, so the corners are one point less round.
                let inner = GROUP_BORDER_RADIUS - GROUP_BORDER_WIDTH;
                let (round_top, round_bottom) =
                    (hover.top() <= top + 0.5, hover.bottom() >= bottom - 0.5);
                let corners = CornerRadius {
                    nw: if round_top { radius(inner).nw } else { 0 },
                    ne: if round_top { radius(inner).ne } else { 0 },
                    sw: if round_bottom { radius(inner).sw } else { 0 },
                    se: if round_bottom { radius(inner).se } else { 0 },
                };
                ui.painter()
                    .set(slot, RectShape::filled(hover, corners, pal.surface_2));
            }
        })
        .response
}
