//! A row of a group (mock `.row`, design/mock/index.html:162-177).

use egui::{
    Align, Color32, CursorIcon, Layout, Rect, Response, Sense, Stroke, Ui, UiBuilder, WidgetInfo,
    WidgetType, pos2, vec2,
};

use super::group::{GroupState, state_id};
use super::{faded, galley, paint_icon, radius, square};
use crate::paint::svg::{Icon, Svgs};
use crate::theme::color::{Mix, mix};
use crate::theme::effect::DISABLED_OPACITY;
use crate::theme::size::{
    CHEV_SIZE, ROW_GAP, ROW_ICON_GLYPH, ROW_ICON_SIZE, ROW_MIN_HEIGHT, ROW_PAD_X, ROW_PAD_Y,
    ROW_SEP_INSET, ROW_SEP_INSET_ICON, ROW_SUB_MARGIN_TOP,
};
use crate::theme::text::{ROW_SUB, ROW_TITLE, ROW_VALUE};
use crate::theme::tokens::Palette;

/// What a row shows.
#[derive(Clone, Copy, Debug)]
pub struct RowSpec<'a> {
    /// The round icon and its colour (`--c`).
    pub icon: Option<(Icon, Color32)>,
    /// The title.
    pub title: &'a str,
    /// The line under the title.
    pub sub: Option<&'a str>,
    /// The value at the right.
    pub value: Option<&'a str>,
    /// A chevron: the row is a link (`.row.link`) and reports clicks.
    pub chevron: bool,
    /// The title is red (`.danger`).
    pub danger: bool,
}

/// Draws a row. Inside [`group`](super::group::group) it also draws the separator above it
/// (inset 60 px when both it and the row above have an icon, else 16 px) and, for a link, its
/// hover fill.
pub fn row(ui: &mut Ui, svgs: &mut Svgs, spec: &RowSpec<'_>, pal: &Palette) -> Response {
    row_with(ui, svgs, spec, pal, |_| {})
}

/// As [`row`], with `right` drawn at the right of the row (a switch, a button), left of the
/// chevron and right of the value, vertically centred.
pub fn row_with(
    ui: &mut Ui,
    svgs: &mut Svgs,
    spec: &RowSpec<'_>,
    pal: &Palette,
    right: impl FnOnce(&mut Ui),
) -> Response {
    row_inner(ui, svgs, spec, pal, None, right)
}

/// A row that acts when clicked but is not a link: the mock's `.row` with `data-act`
/// (design/mock/index.html:571, :647), drawn without a chevron or a hover fill. It reports clicks
/// only while `enabled`; otherwise it is drawn dimmed (`DISABLED_OPACITY`) and is a disabled
/// button for assistive tools.
pub fn row_act(
    ui: &mut Ui,
    svgs: &mut Svgs,
    spec: &RowSpec<'_>,
    enabled: bool,
    pal: &Palette,
) -> Response {
    row_inner(ui, svgs, spec, pal, Some(enabled), |_| {})
}

/// The row, with `act` set for an action row: `Some(enabled)`.
fn row_inner(
    ui: &mut Ui,
    svgs: &mut Svgs,
    spec: &RowSpec<'_>,
    pal: &Palette,
    act: Option<bool>,
    right: impl FnOnce(&mut Ui),
) -> Response {
    let width = ui.available_width();
    let id = ui.next_auto_id();
    let height_key = id.with("dc-row-height");
    let height: f32 = ui
        .data(|d| d.get_temp(height_key))
        .unwrap_or(ROW_MIN_HEIGHT);
    let clickable = spec.chevron || act == Some(true);
    let sense = if clickable {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
    let kind = if spec.chevron || act.is_some() {
        WidgetType::Button
    } else {
        WidgetType::Label
    };
    response.widget_info(|| WidgetInfo::labeled(kind, act != Some(false), spec.title));
    if clickable {
        response.clone().on_hover_cursor(CursorIcon::PointingHand);
    }
    if let Some(sub) = spec.sub {
        // The second line is read aloud with the title.
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_description(sub));
    }
    group_decor(ui, rect, spec, response.hovered(), pal);

    let inner = rect.shrink2(vec2(ROW_PAD_X, ROW_PAD_Y));
    let used = draw_right(ui, svgs, spec, pal, inner, right);
    let used_width = if used.width() > 0.0 {
        used.width() + ROW_GAP
    } else {
        0.0
    };

    let icon_width = if spec.icon.is_some() {
        ROW_ICON_SIZE + ROW_GAP
    } else {
        0.0
    };
    let text_left = inner.left() + icon_width;
    let text_width = (inner.right() - used_width - text_left).max(0.0);
    let title_ink = if spec.danger { pal.red } else { pal.text };
    let title_ink = if act == Some(false) {
        faded(title_ink, DISABLED_OPACITY)
    } else {
        title_ink
    };
    let title = galley(ui, spec.title, ROW_TITLE, title_ink, text_width);
    let sub = spec
        .sub
        .map(|s| galley(ui, s, ROW_SUB, pal.text_2, text_width));
    let text_height = title.size().y
        + sub
            .as_ref()
            .map_or(0.0, |g| ROW_SUB_MARGIN_TOP + g.size().y);

    // The height this row wants; when it is not the one just allocated, draw again at it.
    let wanted = (text_height.max(used.height()) + 2.0 * ROW_PAD_Y).max(ROW_MIN_HEIGHT);
    if (wanted - height).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(height_key, wanted));
        ui.ctx().request_discard("a row changed height");
    }

    let middle = rect.center().y;
    if let Some((icon, color)) = spec.icon {
        icon_chip(ui, svgs, icon, color, pos2(inner.left(), middle));
    }
    let top = middle - text_height / 2.0;
    let sub_top = top + title.size().y + ROW_SUB_MARGIN_TOP;
    let painter = ui.painter();
    painter.galley(pos2(text_left, top), title, title_ink);
    if let Some(sub) = sub {
        painter.galley(pos2(text_left, sub_top), sub, pal.text_2);
    }
    response
}

/// The row's round icon: its colour at 20% behind the glyph, the chip's left edge at `left_middle`.
fn icon_chip(ui: &mut Ui, svgs: &mut Svgs, icon: Icon, color: Color32, left_middle: egui::Pos2) {
    let center = pos2(left_middle.x + ROW_ICON_SIZE / 2.0, left_middle.y);
    ui.painter().circle_filled(
        center,
        ROW_ICON_SIZE / 2.0,
        mix(color, 20, Mix::Transparent),
    );
    paint_icon(
        ui,
        svgs,
        icon,
        color,
        Rect::from_center_size(center, square(ROW_ICON_GLYPH)),
    );
}

/// Draws the right side of a row (chevron, then `right`, then the value, from the right edge
/// inward) in `inner` and returns the space it took.
fn draw_right(
    ui: &mut Ui,
    svgs: &mut Svgs,
    spec: &RowSpec<'_>,
    pal: &Palette,
    inner: Rect,
    right: impl FnOnce(&mut Ui),
) -> Rect {
    let mut right_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::right_to_left(Align::Center)),
    );
    right_ui.spacing_mut().item_spacing.x = ROW_GAP;
    if spec.chevron {
        let tex = svgs.icon(ui.ctx(), Icon::Chev, pal.text_3, CHEV_SIZE);
        right_ui.add(egui::Image::new(egui::load::SizedTexture::new(
            tex.id(),
            square(CHEV_SIZE),
        )));
    }
    let title_key = super::row_title_key();
    right_ui.data_mut(|d| d.insert_temp(title_key, spec.title.to_owned()));
    right(&mut right_ui);
    right_ui.data_mut(|d| d.remove_temp::<String>(title_key));
    if let Some(value) = spec.value {
        right_ui.add(
            egui::Label::new(egui::WidgetText::from(
                egui::text::LayoutJob::single_section(
                    value.to_owned(),
                    crate::theme::text::format(ROW_VALUE, pal.text_2),
                ),
            ))
            .selectable(false),
        );
    }
    right_ui.min_rect()
}

/// The separator above a row inside a group, and a link row's hover fill (the group paints it,
/// clipped to its corners); outside a group, the row paints its own hover fill.
fn group_decor(ui: &mut Ui, rect: Rect, spec: &RowSpec<'_>, hovered: bool, pal: &Palette) {
    let key = state_id(ui);
    let state: Option<GroupState> = ui.data(|d| d.get_temp(key));
    let has_icon = spec.icon.is_some();
    let hover = spec.chevron && hovered;
    match state {
        Some(mut state) => {
            if let Some(previous) = state.prev_icon {
                let inset = if previous && has_icon {
                    ROW_SEP_INSET_ICON
                } else {
                    ROW_SEP_INSET
                };
                let y = rect.top() + 0.5;
                ui.painter().line_segment(
                    [
                        pos2(rect.left() + inset, y),
                        pos2(rect.right() - ROW_SEP_INSET, y),
                    ],
                    Stroke::new(1.0, pal.sep),
                );
            }
            state.prev_icon = Some(has_icon);
            if hover {
                state.hover = Some(rect);
            }
            ui.data_mut(|d| d.insert_temp(key, state));
        }
        None => {
            if hover {
                ui.painter().rect_filled(rect, radius(0.0), pal.surface_2);
            }
        }
    }
}
