//! The resolution now and the stages of the DPI button.

use dc_api::input_devices::{Colour, Dpi, DpiStages, InputSetting};
use egui::{
    Align, Color32, CursorIcon, Id, Layout, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder,
    WidgetInfo, WidgetType, pos2, vec2,
};

use super::light::{Picked, Picker};
use super::{Page, plain};
use crate::paint::svg::{Icon, Svgs};
use crate::screens::sony_touch::write_line;
use crate::theme::color::{Mix, mix};
use crate::theme::effect::DISABLED_OPACITY;
use crate::theme::size::{ROW_PAD_X, SLIDER_ROW_PAD_X};
use crate::theme::text::{ROW_SUB, ROW_TITLE};
use crate::view::input::{DpiRow, Resolutions, StageColoursRow, StagesRow, colour_name, dpi_words};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::chips::outline;
use crate::widgets::entry::entry;
use crate::widgets::group::not_a_row;
use crate::widgets::row::{row, row_with};
use crate::widgets::slider::{RangeOutcome, range_in_words, slider_under_row};
use crate::widgets::{faded, focus, galley, paint_icon, radius, square};

/// The last place of the slider; its places are not equally far apart, so that low values are easy to hit.
const LAST: i8 = 127;
/// `.in-step`: the height of the number with its buttons, and the width of a button and of the number.
const STEP_HEIGHT: f32 = 32.0;
const NUMBER_WIDTH: f32 = 54.0;
const STAGE_HEIGHT: f32 = 58.0;
const STAGE_MAX_WIDTH: f32 = 150.0;
const STAGE_GAP: f32 = 8.0;
const STAGE_RADIUS: f32 = 16.0;
const STAGE_VALUE: crate::theme::text::TextSpec = crate::theme::text::TextSpec {
    size: 18.0,
    weight: 600,
    ..ROW_TITLE
};
const EDIT_HEIGHT: f32 = 46.0;
const EDIT_GAP: f32 = 14.0;
const FOOT_HEIGHT: f32 = 50.0;
const TRASH: f32 = 26.0;
/// `.in-stno`: the number of a stage that is being edited.
const NUMBER: f32 = 24.0;

/// `.in-tint`: the dot with the colour of a stage, and the room above it.
const TINT: f32 = 18.0;
const TINT_GAP: f32 = 5.0;

/// `.in-stages`: where the tiles of `count` stages are.
fn places(ui: &mut Ui, count: usize) -> Vec<Rect> {
    let n = crate::widgets::count(count.max(1));
    let room = ui.available_width() - 2.0 * ROW_PAD_X;
    let width = ((room - STAGE_GAP * (n - 1.0)) / n).min(STAGE_MAX_WIDTH);
    let size = vec2(ui.available_width(), STAGE_HEIGHT + 18.0);
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    not_a_row(ui);
    let place = |i| {
        let left = area.left() + ROW_PAD_X + (width + STAGE_GAP) * crate::widgets::count(i);
        Rect::from_min_size(pos2(left, area.top() + 2.0), vec2(width, STAGE_HEIGHT))
    };
    (0..count).map(place).collect()
}

/// The slider's place for `value`: equal ratios are equal distances.
fn place(takes: Resolutions, value: u16) -> i8 {
    let (min, max) = (f32::from(takes.min.max(1)), f32::from(takes.max.max(2)));
    let part = (f32::from(value.max(1)) / min).ln() / (max / min).ln();
    (part * f32::from(LAST)).round().clamp(0.0, f32::from(LAST)) as i8
}

/// The value at a place.
#[expect(clippy::cast_sign_loss, reason = "clamped to the u16 range first")]
fn value_at(takes: Resolutions, place: i8) -> u16 {
    if place == LAST {
        return takes.max;
    }
    let (min, max) = (f32::from(takes.min.max(1)), f32::from(takes.max.max(2)));
    let value = min * (max / min).powf(f32::from(place) / f32::from(LAST));
    takes.round(value.round().clamp(0.0, 65_535.0) as u16)
}

/// The slider of a resolution. The value where it is let go, unless that is where it was.
fn slider(
    ui: &mut Ui,
    takes: Resolutions,
    now: u16,
    enabled: bool,
    page: &Page<'_>,
) -> Option<u16> {
    let at = place(takes, now);
    let words = format!("{now} DPI");
    match range_in_words(ui, (at, 0, LAST), &words, enabled, page.pal) {
        RangeOutcome::Released(to) if to != at => Some(value_at(takes, to)),
        RangeOutcome::Released(_) | RangeOutcome::Dragging(_) | RangeOutcome::Idle => None,
    }
}

impl Page<'_> {
    /// `.in-step`: − and +, with the number between them, which can be typed.
    fn stepper(
        &self,
        ui: &mut Ui,
        name: &str,
        now: u16,
        takes: Resolutions,
        enabled: bool,
    ) -> Option<u16> {
        let pal = self.pal;
        let size = vec2(2.0 * STEP_HEIGHT + NUMBER_WIDTH, STEP_HEIGHT);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        ui.painter()
            .rect_filled(rect, radius(STEP_HEIGHT / 2.0), pal.fill);
        let mut asked = None;
        let ends = [
            ("\u{2212}", "less", takes.less(now), rect.left()),
            ("+", "more", takes.more(now), rect.right() - STEP_HEIGHT),
        ];
        for (sign, what, to, left) in ends {
            let to = to.filter(|_| enabled);
            let button = Rect::from_min_size(pos2(left, rect.top()), square(STEP_HEIGHT));
            let sense = if to.is_some() {
                Sense::click()
            } else {
                Sense::hover()
            };
            let response = ui.interact(button, ui.id().with(("dc-step", name, what)), sense);
            let label = format!("{name}, {what}");
            response.widget_info(|| {
                WidgetInfo::labeled(WidgetType::Button, to.is_some(), label.clone())
            });
            focus::register(&response, STEP_HEIGHT / 2.0);
            if to.is_some() && response.hovered() {
                ui.painter()
                    .rect_filled(button, radius(STEP_HEIGHT / 2.0), pal.fill_2);
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let ink = if to.is_some() {
                pal.text
            } else {
                faded(pal.text, DISABLED_OPACITY)
            };
            let sign = galley(ui, sign, STAGE_VALUE, ink, f32::INFINITY);
            ui.painter()
                .galley(button.center() - sign.size() / 2.0, sign, ink);
            if response.clicked() {
                asked = to;
            }
        }
        let field = Rect::from_center_size(rect.center(), vec2(NUMBER_WIDTH, STEP_HEIGHT));
        let typed = entry(ui, field, name, &now.to_string(), enabled, pal);
        asked.or_else(|| typed.and_then(|t| takes.typed(&t)))
    }

    pub(super) fn dpi(&self, ui: &mut Ui, r: &DpiRow, svgs: &mut Svgs) -> Option<InputSetting> {
        let mut write = None;
        if r.split() {
            // Set so by another program: each direction has its own control.
            let both = dpi_words(r.now);
            let sub = "This mouse is set to two different values.";
            row_with(
                ui,
                svgs,
                &plain("DPI now", Some(sub), Some(&both)),
                self.pal,
                |_| {},
            );
            let x = self.one(ui, ("Left and right", None), r.now.x, r, svgs);
            let y = self.one(ui, ("Forward and back", None), r.now.y, r, svgs);
            write = x
                .and_then(|v| r.across(v))
                .or_else(|| y.and_then(|v| r.along(v)));
        } else {
            let sub = "How far the pointer moves. Higher is faster.";
            if let Some(value) = self.one(ui, ("DPI now", Some(sub)), r.now.x, r, svgs) {
                write = r.both(value);
            }
        }
        write_line(ui, &r.line, r.retry.as_ref(), self.pal).or(write)
    }

    /// One value: its row with the stepper, and the slider with its ends under it.
    fn one(
        &self,
        ui: &mut Ui,
        (title, sub): (&str, Option<&str>),
        now: u16,
        r: &DpiRow,
        svgs: &mut Svgs,
    ) -> Option<u16> {
        let mut asked = None;
        row_with(ui, svgs, &plain(title, sub, None), self.pal, |ui| {
            asked = self.stepper(ui, title, now, r.takes, r.enabled);
        });
        let slid = slider_under_row(ui, |ui| slider(ui, r.takes, now, r.enabled, self));
        // `.in-ends`, under the track in the row's lower padding.
        let bottom = ui.cursor().top();
        for (value, left) in [(r.takes.min, true), (r.takes.max, false)] {
            let text = galley(
                ui,
                &value.to_string(),
                ROW_SUB,
                self.pal.text_2a,
                f32::INFINITY,
            );
            let x = if left {
                ui.max_rect().left() + SLIDER_ROW_PAD_X
            } else {
                ui.max_rect().right() - SLIDER_ROW_PAD_X - text.size().x
            };
            ui.painter()
                .galley(pos2(x, bottom - 4.0), text, self.pal.text_2a);
        }
        ui.add_space(18.0);
        asked.or(slid)
    }

    // ---- The stages

    fn draft(&self) -> Id {
        self.id.with("stages")
    }

    pub(super) fn stages(
        &self,
        ui: &mut Ui,
        r: &StagesRow,
        svgs: &mut Svgs,
    ) -> Option<InputSetting> {
        let draft: Option<DpiStages> = ui.data(|d| d.get_temp(self.draft()));
        if let Some(draft) = draft {
            return self.edit(ui, r, &draft, svgs);
        }
        let sub = if r.unmarked {
            "This mouse does not tell which one is in use."
        } else {
            "The DPI button goes through these. Choose one to use it now."
        };
        let mut open = false;
        row_with(
            ui,
            svgs,
            &plain("DPI stages", Some(sub), None),
            self.pal,
            |ui| {
                let label = if r.fixed || r.always.is_some() {
                    "Change\u{2026}"
                } else {
                    "Add or change\u{2026}"
                };
                open = btn(ui, label, BtnKind::Plain, true, r.enabled, self.pal).clicked();
            },
        );
        if open {
            ui.data_mut(|d| d.insert_temp(self.draft(), r.now.clone()));
            ui.ctx().request_repaint();
        }
        let chosen = self.tiles(ui, r).and_then(|i| r.choose(i));
        write_line(ui, &r.line, r.retry.as_ref(), self.pal).or(chosen)
    }

    /// `.in-stages`: one tile per stage. The one that was clicked.
    fn tiles(&self, ui: &mut Ui, r: &StagesRow) -> Option<usize> {
        let places = places(ui, r.now.stages.len());
        let mut clicked = None;
        for (i, (dpi, rect)) in r.now.stages.iter().zip(places).enumerate() {
            let on = !r.unmarked && usize::from(r.now.active) == i;
            let waits = r.waits.is_some_and(|w| usize::from(w) == i) && !on;
            if self.tile(ui, rect, (i, *dpi), (on, waits, r.enabled && !r.unmarked)) {
                clicked = Some(i);
            }
        }
        clicked
    }

    fn tile(
        &self,
        ui: &Ui,
        rect: Rect,
        (index, dpi): (usize, Dpi),
        (on, waits, enabled): (bool, bool, bool),
    ) -> bool {
        let pal = self.pal;
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let number = index.saturating_add(1);
        let value = dpi_words(dpi);
        let response = ui.interact(rect, ui.id().with(("dc-stage", index)), sense);
        let name = format!("Stage {number}, {value} DPI");
        response
            .widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, enabled, on, name.clone()));
        focus::register(&response, STAGE_RADIUS);
        let opacity = if enabled || waits { 1.0 } else { 0.5 };
        self.frame(ui, rect, on, opacity);
        if waits {
            outline(ui.painter(), rect, STAGE_RADIUS, self.tone);
        }
        let mark = if on { "\u{2713} " } else { "" };
        let ink = faded(if on { pal.text } else { pal.text_2a }, opacity);
        let small = format!("{mark}Stage {number}");
        let small = galley(ui, &small, ROW_SUB, ink, rect.width());
        let strong = faded(pal.text, opacity);
        let value = galley(ui, &value, STAGE_VALUE, strong, rect.width());
        let height = small.size().y + value.size().y;
        let top = rect.center().y - height / 2.0;
        let x = |w: f32| rect.center().x - w / 2.0;
        let below = top + small.size().y;
        ui.painter()
            .galley(pos2(x(small.size().x), top), small, ink);
        ui.painter()
            .galley(pos2(x(value.size().x), below), value, strong);
        if enabled && response.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        response.clicked()
    }

    /// The tile itself, without what is on it.
    fn frame(&self, ui: &Ui, rect: Rect, on: bool, opacity: f32) {
        let (fill, border) = if on {
            (mix(self.tone, 24, Mix::Transparent), self.tone)
        } else {
            (self.pal.fill, self.pal.line)
        };
        ui.painter().rect(
            rect,
            radius(STAGE_RADIUS),
            faded(fill, opacity),
            Stroke::new(1.0, faded(border, opacity)),
            StrokeKind::Inside,
        );
    }

    /// The colour of each stage: a tile for each, and the colours for the one that is open.
    pub(super) fn stage_colours(
        &self,
        ui: &mut Ui,
        r: &StageColoursRow,
        svgs: &mut Svgs,
    ) -> Option<InputSetting> {
        let kept = self.id.with("stage-colour");
        let last = r.now.len().checked_sub(1)?;
        let open: Option<usize> = ui.data(|d| d.get_temp(kept));
        let open = open.unwrap_or(r.active).min(last);
        let now = r.now.get(open).copied()?;
        let sub =
            "The light shows the colour of the stage in use. Choose a stage to change its colour.";
        let value = format!(
            "Stage {} \u{b7} {}",
            open.saturating_add(1),
            colour_name(now)
        );
        row(
            ui,
            svgs,
            &plain("Colours of the stages", Some(sub), Some(&value)),
            self.pal,
        );
        for (i, (colour, rect)) in (r.now.iter().zip(places(ui, r.now.len()))).enumerate() {
            if self.colour_tile(ui, rect, (i, *colour), i == open) {
                ui.data_mut(|d| d.insert_temp(kept, i));
                ui.ctx().request_repaint();
            }
        }
        let picker = Picker {
            tone: self.tone,
            pal: self.pal,
            title: "Colour",
            now: Some(now),
            waits: r.waiting(open),
            off: None,
            enabled: r.enabled,
        };
        let chosen = match picker.show(ui, kept.with(open)) {
            Some(Picked::Colour(colour)) => r.write(open, colour),
            Some(Picked::Off) | None => None,
        };
        write_line(ui, &r.line, r.retry.as_ref(), self.pal).or(chosen)
    }

    /// `.in-tint`: the number of a stage over its colour. Whether it was clicked, which only opens it.
    fn colour_tile(&self, ui: &Ui, rect: Rect, (index, colour): (usize, Colour), on: bool) -> bool {
        let pal = self.pal;
        let number = index.saturating_add(1);
        let response = ui.interact(
            rect,
            ui.id().with(("dc-stage-colour", index)),
            Sense::click(),
        );
        let name = format!("Colour of stage {number}: {}", colour_name(colour));
        response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, on, name.clone()));
        focus::register(&response, STAGE_RADIUS);
        self.frame(ui, rect, on, 1.0);
        let ink = if on { pal.text } else { pal.text_2a };
        let small = galley(ui, &format!("Stage {number}"), ROW_SUB, ink, rect.width());
        let height = small.size().y + TINT_GAP + TINT;
        let top = rect.center().y - height / 2.0;
        let dot = pos2(rect.center().x, top + height - TINT / 2.0);
        let left = rect.center().x - small.size().x / 2.0;
        ui.painter().galley(pos2(left, top), small, ink);
        ui.painter().circle(
            dot,
            TINT / 2.0,
            Color32::from_rgb(colour.r, colour.g, colour.b),
            Stroke::new(1.0, pal.text_3),
        );
        if !on && response.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        response.clicked() && !on
    }

    /// The list being edited. Nothing is sent before Save, and then the whole list is one write.
    fn edit(
        &self,
        ui: &mut Ui,
        r: &StagesRow,
        draft: &DpiStages,
        svgs: &mut Svgs,
    ) -> Option<InputSetting> {
        let mut next = draft.clone();
        let holds = match r.always {
            _ if r.fixed => format!(
                "Their values can be changed, and their number stays {}.",
                draft.stages.len()
            ),
            Some(profile) => format!(
                "Profile {profile} always has five: their values can be changed, and none added or removed."
            ),
            None => format!("This mouse holds up to {}.", r.most),
        };
        let sub = format!("The DPI button goes through these. {holds}");
        let added = r.added(draft);
        row_with(
            ui,
            svgs,
            &plain("DPI stages", Some(&sub), None),
            self.pal,
            |ui| {
                let can = added.is_some();
                if !r.fixed
                    && btn(ui, "Add a stage", BtnKind::Plain, true, can, self.pal).clicked()
                    && let Some(list) = added
                {
                    next = list;
                }
            },
        );
        for (i, dpi) in draft.stages.iter().enumerate() {
            let (value, remove) = self.edit_row(ui, r, draft, (i, *dpi), svgs);
            if let Some(value) = value
                && let Some(stage) = next.stages.get_mut(i)
            {
                *stage = Dpi { x: value, y: value };
            }
            if remove && let Some(list) = r.removed(draft, i) {
                next = list;
            }
        }
        let (cancel, save) = self.foot(ui, r, draft);
        let write = if save { r.save(draft) } else { None };
        if cancel || write.is_some() {
            ui.data_mut(|d| d.remove::<DpiStages>(self.draft()));
            ui.ctx().request_repaint();
        } else if next != *draft {
            ui.data_mut(|d| d.insert_temp(self.draft(), next));
            ui.ctx().request_repaint();
        }
        write_line(ui, &r.line, r.retry.as_ref(), self.pal).or(write)
    }

    /// One stage of the list being edited: its new value, and whether it is removed.
    fn edit_row(
        &self,
        ui: &mut Ui,
        r: &StagesRow,
        draft: &DpiStages,
        (index, dpi): (usize, Dpi),
        svgs: &mut Svgs,
    ) -> (Option<u16>, bool) {
        let pal = self.pal;
        let name = format!("Stage {}", index.saturating_add(1));
        let size = vec2(ui.available_width(), EDIT_HEIGHT);
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
        not_a_row(ui);
        let inner = area.shrink2(vec2(ROW_PAD_X, 0.0));
        let middle = inner.center().y;
        let number = index.saturating_add(1).to_string();
        let number = galley(ui, &number, ROW_SUB, pal.text, f32::INFINITY);
        let at = pos2(inner.left() + NUMBER / 2.0, middle);
        ui.painter().circle_filled(at, NUMBER / 2.0, pal.fill);
        ui.painter()
            .galley(at - number.size() / 2.0, number, pal.text);
        let can_remove = if r.always.is_some() {
            Err("This profile always has five stages")
        } else if draft.stages.len() > 1 {
            Ok(())
        } else {
            Err("The mouse needs at least one stage")
        };
        let trash =
            Rect::from_center_size(pos2(inner.right() - TRASH / 2.0, middle), square(TRASH));
        let removed = !r.fixed && self.trash(ui, trash, &name, can_remove, svgs);
        // Without the bin the number is at the end of the row.
        let end = if r.fixed {
            inner.right()
        } else {
            trash.left() - EDIT_GAP
        };
        let step_width = 2.0 * STEP_HEIGHT + NUMBER_WIDTH;
        let step = Rect::from_min_size(
            pos2(end - step_width, middle - STEP_HEIGHT / 2.0),
            vec2(step_width, STEP_HEIGHT),
        );
        let track = Rect::from_min_max(
            pos2(inner.left() + NUMBER + EDIT_GAP, middle - 12.0),
            pos2(step.left() - EDIT_GAP, middle + 12.0),
        );
        let child = |rect| {
            UiBuilder::new()
                .id_salt(("dc-stage-edit", index))
                .max_rect(rect)
                .layout(Layout::left_to_right(Align::Center))
        };
        let slid = slider(&mut ui.new_child(child(track)), r.takes, dpi.x, true, self);
        let stepped = self.stepper(&mut ui.new_child(child(step)), &name, dpi.x, r.takes, true);
        (stepped.or(slid), removed)
    }

    /// `.f-ico` with the bin.
    fn trash(
        &self,
        ui: &Ui,
        rect: Rect,
        name: &str,
        can: Result<(), &str>,
        svgs: &mut Svgs,
    ) -> bool {
        let enabled = can.is_ok();
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let label = format!("Remove {}", name.to_lowercase());
        let response = ui.interact(rect, ui.id().with(("dc-stage-remove", name)), sense);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label.clone()));
        focus::register(&response, TRASH / 2.0);
        let opacity = if enabled { 1.0 } else { DISABLED_OPACITY };
        let fill = if enabled && response.hovered() {
            self.pal.fill_2
        } else {
            self.pal.fill
        };
        ui.painter()
            .rect_filled(rect, radius(TRASH / 2.0), faded(fill, opacity));
        let icon = Rect::from_center_size(rect.center(), square(14.0));
        let ink = faded(self.pal.text_2a, opacity);
        paint_icon(ui, svgs, Icon::Trash, ink, icon);
        let hover = match can {
            Ok(()) => label,
            Err(why) => why.to_owned(),
        };
        response.on_hover_text(hover).clicked()
    }

    /// `.in-foot`: what is not sent yet, Cancel and Save.
    fn foot(&self, ui: &mut Ui, r: &StagesRow, draft: &DpiStages) -> (bool, bool) {
        let pal = self.pal;
        let size = vec2(ui.available_width(), FOOT_HEIGHT);
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
        not_a_row(ui);
        let changed = *draft != r.now;
        let text = if changed {
            "Not sent yet. The mouse gets the whole list when you save."
        } else {
            "Nothing is changed yet."
        };
        let inner = area.shrink2(vec2(ROW_PAD_X, 0.0));
        let mut right = ui.new_child(
            UiBuilder::new()
                .id_salt("dc-stage-foot")
                .max_rect(inner)
                .layout(Layout::right_to_left(Align::Center)),
        );
        right.spacing_mut().item_spacing.x = 8.0;
        let can = r.save(draft).is_some();
        let save = btn(&mut right, "Save", BtnKind::Primary, true, can, pal).clicked();
        let cancel = btn(&mut right, "Cancel", BtnKind::Plain, true, true, pal).clicked();
        let room = right.min_rect().left() - inner.left() - 8.0;
        let text = galley(ui, text, ROW_SUB, pal.text_2a, room);
        let at = pos2(inner.left(), inner.center().y - text.size().y / 2.0);
        let label = ui.interact(
            Rect::from_min_size(at, text.size()),
            ui.id().with("dc-stage-note"),
            Sense::hover(),
        );
        label.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text.text()));
        ui.painter().galley(at, text, pal.text_2a);
        (cancel, save)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_leads_back_to_its_value_as_near_as_the_slider_goes() {
        let takes = Resolutions {
            min: 100,
            max: 30_000,
            step: 1,
        };
        assert_eq!((place(takes, 100), place(takes, 30_000)), (0, LAST));
        assert_eq!((value_at(takes, 0), value_at(takes, LAST)), (100, 30_000));
        for value in [400, 800, 1600, 3200, 6400, 12_800] {
            let back = value_at(takes, place(takes, value));
            assert!(back.abs_diff(value) <= value / 20, "{value}: {back}");
        }
    }
}
