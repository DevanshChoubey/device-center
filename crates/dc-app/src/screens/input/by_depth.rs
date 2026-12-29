//! What a key does by how deep it is, on the page of the second jobs (design/mock/by-depth.js).

use egui::{Pos2, Rect, Sense, Ui, UiBuilder, pos2, vec2};

use super::{Page, plain};
use crate::paint::svg::Svgs;
use crate::theme::size::{BTN_SMALL_HEIGHT, CHIP_HEIGHT, CHIPS_GAP, ROW_PAD_X};
use crate::theme::text::{ROW_SUB, ROW_TITLE};
use crate::view::input::{DEEP_POINTS, DeepCell, DeepRow, DeepView, JobDraft};
use crate::widgets::button::{BtnKind, btn, btn_small_sized};
use crate::widgets::chips::{ChipSpec, chip_in};
use crate::widgets::galley;
use crate::widgets::group::not_a_row;
use crate::widgets::row::row_with;
use crate::widgets::slider::{RangeOutcome, range_in_words, slider_under_row};

/// The width of the name before the points, and of "Remove" after them.
const NAME: f32 = 112.0;
const REMOVE: f32 = 74.0;
/// Below this width a key has two lines of points, and what each is stands over it.
const NARROW: f32 = 560.0;
/// The space over the heads and over and under a line of points.
const HEAD_PAD: f32 = 10.0;
const HEAD: f32 = 16.0;
const LINE_PAD: f32 = 5.0;
/// `opacity: .65` of a point at which nothing happens.
const NOTHING: f32 = 0.65;

impl Page<'_> {
    /// The points, the button for one more key, and the keys; the draft after a click.
    pub(super) fn by_depth(
        &self,
        ui: &mut Ui,
        name: &str,
        deep: &DeepView,
        svgs: &mut Svgs,
    ) -> Option<JobDraft> {
        let pal = self.pal;
        let mut next = None;
        for point in &deep.points {
            let (words, sub) = (point.words(), point.sub());
            let spec = plain(point.title(), Some(&sub), Some(&words));
            row_with(ui, svgs, &spec, pal, |_| {});
            let said = format!("{name}, {}, {words}", point.title());
            let range = (point.at(), point.ends.0, point.ends.1);
            let moved = slider_under_row(ui, |ui| {
                range_in_words(ui, range, &said, point.enabled(), pal)
            });
            if let RangeOutcome::Released(place) = moved {
                next = point.to(place).or(next);
            }
        }
        if deep.points.is_empty() {
            let (title, sub) = DeepView::OWN_POINTS;
            row_with(ui, svgs, &plain(title, Some(sub), None), pal, |_| {});
        }
        let (label, add) = &deep.add;
        let spec = plain("What is typed", Some(&deep.sub), None);
        row_with(ui, svgs, &spec, pal, |ui| {
            let can = deep.enabled && add.is_some();
            if btn(ui, label, BtnKind::Plain, true, can, pal).clicked() {
                next = *add;
            }
        });
        let narrow = ui.available_width() < NARROW;
        if !deep.rows.is_empty() && !narrow {
            self.heads(ui);
        }
        for row in &deep.rows {
            next = self.deep_row(ui, row, deep.enabled, narrow).or(next);
            if row.choices.is_empty() {
                continue;
            }
            next = self.choices(ui, row, deep.enabled, narrow).or(next);
        }
        if !deep.rows.is_empty() {
            ui.add_space(8.0);
        }
        next
    }

    /// What each column is.
    fn heads(&self, ui: &mut Ui) {
        let area = strip(ui, HEAD_PAD + HEAD + 2.0);
        let top = area.top() + HEAD_PAD;
        for (head, cell) in DEEP_POINTS.into_iter().zip(columns(area)) {
            self.head(ui, head, pos2(cell.center().x, top));
        }
    }

    fn head(&self, ui: &Ui, head: &str, top: Pos2) {
        let text = galley(ui, head, ROW_SUB, self.pal.text_2a, f32::INFINITY);
        let at = pos2(top.x - text.size().x / 2.0, top.y);
        ui.painter().galley(at, text, self.pal.text_2a);
    }

    fn deep_row(
        &self,
        ui: &mut Ui,
        row: &DeepRow,
        enabled: bool,
        narrow: bool,
    ) -> Option<JobDraft> {
        let height = CHIP_HEIGHT + 2.0 * LINE_PAD;
        let area = strip(ui, height);
        let middle = area.center().y;
        let room = if narrow { area.width() - REMOVE } else { NAME };
        let name = galley(ui, &row.name, ROW_TITLE, self.pal.text, room - CHIPS_GAP);
        let at = pos2(area.left(), middle - name.size().y / 2.0);
        ui.painter().galley(at, name, self.pal.text);
        let size = vec2(REMOVE, BTN_SMALL_HEIGHT);
        let corner = pos2(area.right() - REMOVE, middle - BTN_SMALL_HEIGHT / 2.0);
        let place = UiBuilder::new().max_rect(Rect::from_min_size(corner, size));
        let says = format!("Remove {}", row.name);
        let mut place = ui.new_child(place.id_salt(&says));
        let remove = btn_small_sized(&mut place, "Remove", size, enabled, self.pal);
        ui.ctx()
            .accesskit_node_builder(remove.id, |node| node.set_label(says));
        let mut next = remove.clicked().then_some(row.remove);
        if !narrow {
            for (cell, at) in row.cells.iter().zip(columns(area)) {
                next = self.cell(ui, cell, at, enabled).or(next);
            }
            return next;
        }
        let mut heads = DEEP_POINTS.into_iter();
        let (lines, _) = row.cells.as_chunks::<2>();
        for line in lines {
            let area = strip(ui, HEAD + 2.0 + CHIP_HEIGHT + LINE_PAD);
            let width = (area.width() - CHIPS_GAP) / 2.0;
            let mut left = area.left();
            for cell in line {
                let at = pos2(left, area.top() + HEAD + 2.0);
                let at = Rect::from_min_size(at, vec2(width, CHIP_HEIGHT));
                let head = heads.next().unwrap_or_default();
                self.head(ui, head, pos2(at.center().x, area.top()));
                next = self.cell(ui, cell, at, enabled).or(next);
                left += width + CHIPS_GAP;
            }
        }
        next
    }

    fn cell(&self, ui: &Ui, cell: &DeepCell, at: Rect, enabled: bool) -> Option<JobDraft> {
        let spec = ChipSpec {
            label: cell.label,
            on: cell.is_open,
            pending: false,
            enabled,
            dot: None,
        };
        let opacity = if cell.is_nothing { NOTHING } else { 1.0 };
        let look = (&spec, cell.says.as_str());
        chip_in(ui, at, look, opacity, self.tone, self.pal)
            .clicked()
            .then_some(cell.draft)
    }

    /// What can happen at the point that is open, under its key.
    fn choices(&self, ui: &mut Ui, row: &DeepRow, enabled: bool, narrow: bool) -> Option<JobDraft> {
        let labels: Vec<&str> = row.choices.iter().map(|(label, ..)| *label).collect();
        let now = row.choices.iter().position(|(_, on, _)| *on);
        let left = if narrow { 0.0 } else { NAME + CHIPS_GAP };
        let clicked = self.chips_from(ui, (left, LINE_PAD), &labels, now, enabled)?;
        row.choices.get(clicked).map(|(_, _, draft)| *draft)
    }
}

/// A line of a card as wide as its rows, without what separates two rows.
fn strip(ui: &mut Ui, height: f32) -> Rect {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    not_a_row(ui);
    area.shrink2(vec2(ROW_PAD_X, 0.0))
}

/// Where the four points are in a line.
fn columns(area: Rect) -> [Rect; 4] {
    let first = area.left() + NAME + CHIPS_GAP;
    let width = (area.right() - REMOVE - CHIPS_GAP - first - 3.0 * CHIPS_GAP) / 4.0;
    [0.0, 1.0, 2.0, 3.0].map(|i: f32| {
        let left = first + i * (width + CHIPS_GAP);
        let top = area.center().y - CHIP_HEIGHT / 2.0;
        Rect::from_min_size(pos2(left, top), vec2(width, CHIP_HEIGHT))
    })
}
