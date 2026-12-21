//! The banner (mock `.banner`, design/mock/index.html:242-252).

use egui::text::LayoutJob;
use egui::{Response, Sense, Shape, StrokeKind, Ui, WidgetInfo, WidgetType, pos2, vec2};

use super::button::{BtnKind, btn};
use super::{count, galley, paint_icon, radius};
use crate::paint::svg::{Icon, Svgs};
use crate::theme::color::{Mix, mix};
use crate::theme::size::{
    BANNER_BORDER_RADIUS, BANNER_GAP, BANNER_ICON, BANNER_ICON_TOP, BANNER_MARGIN_TOP,
    BANNER_PAD_X, BANNER_PAD_Y, BTN_SMALL_HEIGHT, BTN_SMALL_PAD_X, GROUP_BORDER_WIDTH,
};
use crate::theme::text::{self, BANNER, BANNER_BOLD, BTN_SMALL};
use crate::theme::tokens::Palette;

/// The banner's tone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerKind {
    /// `.banner.warn`: orange tint and icon.
    Warn,
    /// `.banner.info`: plain, grey icon.
    Info,
    /// `.banner.err`: red icon. The mock draws no error banner; it uses the warning icon.
    Err,
}

/// Draws a banner: `bold` in weight 600, a space, then `rest`; with `bold` empty, `rest` alone in
/// the regular weight. A banner with buttons uses [`banner_with_actions`].
pub fn banner(
    ui: &mut Ui,
    kind: BannerKind,
    bold: &str,
    rest: &str,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Response {
    banner_with_actions(ui, kind, bold, rest, &[], svgs, pal).0
}

/// `.banner .f-acts { max-width: 180px; gap: 8px; flex-wrap: wrap }` (design/mock/index.html:541,
/// :544).
const ACTS_MAX_WIDTH: f32 = 180.0;
/// `.f-acts { gap: 8px }`, across and down.
const ACTS_GAP: f32 = 8.0;

/// A button of a banner.
#[derive(Clone, Copy, Debug)]
pub struct BannerButton<'a> {
    /// The word on it.
    pub label: &'a str,
    /// How it looks.
    pub kind: BtnKind,
    /// The accessible name and tooltip, when the word alone does not say what it acts on.
    pub name: Option<&'a str>,
}

/// One button of a banner: its index among the actions, label, kind and width.
#[derive(Clone, Copy)]
struct Act<'a> {
    index: usize,
    label: &'a str,
    kind: BtnKind,
    name: Option<&'a str>,
    width: f32,
}

/// The rows the buttons `acts` wrap into within [`ACTS_MAX_WIDTH`], in order.
fn rows<'a>(acts: &[Act<'a>]) -> Vec<Vec<Act<'a>>> {
    let mut rows: Vec<Vec<Act<'a>>> = Vec::new();
    let mut used = 0.0;
    for act in acts {
        match rows.last_mut() {
            Some(row) if used + ACTS_GAP + act.width <= ACTS_MAX_WIDTH => {
                used += ACTS_GAP + act.width;
                row.push(*act);
            }
            // The first button, or one that does not fit: a row of its own, however wide.
            Some(_) | None => {
                used = act.width;
                rows.push(vec![*act]);
            }
        }
    }
    rows
}

/// The width of one row of buttons, gaps included.
fn row_width(row: &[Act<'_>]) -> f32 {
    row.iter().map(|a| a.width).sum::<f32>() + ACTS_GAP * count(row.len().saturating_sub(1))
}

/// Draws the rows of buttons right-aligned at `right`, the first row's top at `top`
/// (`align-items: flex-start`). Returns the index of the button clicked, if one was.
fn paint_rows(
    ui: &mut Ui,
    rows: &[Vec<Act<'_>>],
    right: f32,
    top: f32,
    pal: &Palette,
) -> Option<usize> {
    let mut clicked = None;
    let mut y = top;
    for row in rows {
        let mut x = right - row_width(row);
        for button in row {
            let rect = egui::Rect::from_min_size(pos2(x, y), vec2(button.width, BTN_SMALL_HEIGHT));
            // A child that never advances this ui: the banner is already allocated.
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            let response = btn(&mut child, button.label, button.kind, true, true, pal);
            if response.clicked() {
                clicked = clicked.or(Some(button.index));
            }
            if let Some(name) = button.name {
                ui.ctx()
                    .accesskit_node_builder(response.id, |node| node.set_label(name.to_owned()));
                response.on_hover_text(name);
            }
            x += button.width + ACTS_GAP;
        }
        y += BTN_SMALL_HEIGHT + ACTS_GAP;
    }
    clicked
}

/// The height of `rows` rows of buttons, gaps included.
fn acts_height(rows: usize) -> f32 {
    if rows == 0 {
        return 0.0;
    }
    count(rows) * BTN_SMALL_HEIGHT + count(rows - 1) * ACTS_GAP
}

/// As [`banner`], with small buttons at the right end of the banner (`.banner .grow` then
/// `.f-acts`, design/mock/index.html `fBanner`), wrapped into rows
/// of at most 180 points, each row right-aligned. Returns the banner's response and the index of
/// the button clicked, if one was.
pub fn banner_with_actions(
    ui: &mut Ui,
    kind: BannerKind,
    bold: &str,
    rest: &str,
    actions: &[BannerButton<'_>],
    svgs: &mut Svgs,
    pal: &Palette,
) -> (Response, Option<usize>) {
    ui.add_space(BANNER_MARGIN_TOP);
    let (icon, icon_color) = match kind {
        BannerKind::Warn => (Icon::Warn, pal.orange_text),
        BannerKind::Info => (Icon::Info, pal.text_2a),
        BannerKind::Err => (Icon::Warn, pal.red_text),
    };
    let (fill, border) = match kind {
        BannerKind::Warn => (
            mix(pal.orange, 12, Mix::Color(pal.surface)),
            mix(pal.orange, 30, Mix::Transparent),
        ),
        BannerKind::Info | BannerKind::Err => (pal.surface, pal.line),
    };
    let width = ui.available_width();
    let inset = GROUP_BORDER_WIDTH + BANNER_PAD_X;
    let text_x = inset + BANNER_ICON + BANNER_GAP;
    let mut job = LayoutJob::default();
    job.append(bold, 0.0, text::format(BANNER_BOLD, pal.text));
    // A banner with no bold lead is all regular text (G40 (h)'s line, design/mock/index.html
    // `devices-earlier`): no space before it.
    let tail = if rest.is_empty() || bold.is_empty() {
        rest.to_owned()
    } else {
        format!(" {rest}")
    };
    job.append(&tail, 0.0, text::format(BANNER, pal.text));
    // The buttons take their own width and a gap off the text's.
    let acts: Vec<Act<'_>> = actions
        .iter()
        .enumerate()
        .map(|(index, button)| Act {
            index,
            label: button.label,
            kind: button.kind,
            name: button.name,
            width: galley(ui, button.label, BTN_SMALL, pal.text, f32::INFINITY)
                .size()
                .x
                + 2.0 * BTN_SMALL_PAD_X,
        })
        .collect();
    let rows = rows(&acts);
    let acts_width = rows.iter().map(|r| row_width(r)).fold(0.0, f32::max);
    let acts_height = acts_height(rows.len());
    let reserved = if actions.is_empty() {
        0.0
    } else {
        acts_width + BANNER_GAP
    };
    job.wrap.max_width = (width - text_x - inset - reserved).max(0.0);
    let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
    let content = galley
        .size()
        .y
        .max(BANNER_ICON + BANNER_ICON_TOP)
        .max(acts_height);
    let height = content + 2.0 * (BANNER_PAD_Y + GROUP_BORDER_WIDTH);
    let (area, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, format!("{bold}{tail}")));
    let top = area.top() + GROUP_BORDER_WIDTH + BANNER_PAD_Y;
    let painter = ui.painter();
    painter.add(Shape::Rect(egui::epaint::RectShape::new(
        area,
        radius(BANNER_BORDER_RADIUS),
        fill,
        egui::Stroke::new(GROUP_BORDER_WIDTH, border),
        StrokeKind::Inside,
    )));
    let icon_rect = egui::Rect::from_min_size(
        pos2(area.left() + inset, top + BANNER_ICON_TOP),
        vec2(BANNER_ICON, BANNER_ICON),
    );
    paint_icon(ui, svgs, icon, icon_color, icon_rect);
    ui.painter()
        .galley(pos2(area.left() + text_x, top), galley, pal.text);
    let clicked = paint_rows(ui, &rows, area.right() - inset, top, pal);
    (response, clicked)
}

#[cfg(test)]
mod tests {
    use super::*;

    // design/mock/index.html:541, :544: two buttons wider than 180 points together wrap.
    #[test]
    fn buttons_wrap_past_180_points() {
        let shape = |widths: &[f32]| {
            let acts: Vec<Act<'_>> = widths
                .iter()
                .enumerate()
                .map(|(index, width)| Act {
                    index,
                    label: "",
                    kind: BtnKind::Plain,
                    name: None,
                    width: *width,
                })
                .collect();
            rows(&acts)
                .iter()
                .map(|r| r.iter().map(|a| a.index).collect::<Vec<_>>())
                .collect::<Vec<_>>()
        };
        assert_eq!(shape(&[]), Vec::<Vec<usize>>::new());
        assert_eq!(shape(&[70.0]), vec![vec![0]]);
        assert_eq!(shape(&[70.0, 80.0]), vec![vec![0, 1]]);
        assert_eq!(shape(&[70.0, 150.0]), vec![vec![0], vec![1]]);
        // A button wider than the limit still has a row of its own.
        assert_eq!(shape(&[200.0]), vec![vec![0]]);
        assert_eq!(acts_height(2), 2.0 * BTN_SMALL_HEIGHT + ACTS_GAP);
    }
}
