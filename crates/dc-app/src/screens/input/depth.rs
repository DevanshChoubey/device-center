//! The page of how deep each magnetic key must go (design/mock/inputs.js `deepPage`): one key or several at once
//! (design/mock/magnetic.js), and whether they have rapid trigger. A keyboard whose depths are only read has no control.

use dc_api::input_devices::{DepthChange, KeyPosition, KeyRequest, PressDepth, RapidDistances};
use egui::{
    Align, Color32, Layout, Rect, Sense, Shape, Stroke, Ui, UiBuilder, WidgetInfo, WidgetType,
    pos2, vec2,
};

use super::keys::{BACK, Cell, back_icon};
use super::{Page, notice, plain, skeleton};
use crate::paint::svg::Svgs;
use crate::screens::Intent;
use crate::screens::check::CheckIntent;
use crate::screens::headphones::footnote_of;
use crate::screens::sony_touch::write_line;
use crate::theme::color::{Mix, mix};
use crate::theme::size::{RANGE_THUMB, ROW_PAD_X, SLIDER_ROW_PAD_X};
use crate::theme::text::{ROW_SUB, ROW_TITLE, TextSpec};
use crate::theme::tokens::Palette;
use crate::view::headset::Banner;
use crate::view::input::{
    BOTH, BottomRow, Choice, ChosenDepth, DEPTH_TITLE, DepthCell, DepthSlider, DepthView, Drawing,
    ForAll, KeepRow, KeysPage, LineAt, Picked, Picks, ProfileDepthView, RapidWay, Target,
    depth_mark,
};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::group::{group, group_title, not_a_row};
use crate::widgets::row::row_with;
use crate::widgets::slider::{RangeOutcome, depth_range, slider_under_row};
use crate::widgets::switch::{SwitchState, switch};
use crate::widgets::{faded, galley, radius};

/// `.in-side`: the drawing of a pressed key, in the page and in its own units.
const SIDE: egui::Vec2 = vec2(172.0, 137.6);
const SIDE_UNITS: f32 = 150.0;
/// Its top, and what one millimetre is, in those units.
const ZERO: f32 = 26.0;
const MILLIMETRE: f32 = 22.0;
/// The deepest mark that fits in it, in hundredths of a millimetre.
const FITS: u16 = 400;
/// `.in-foot`: its height, and the depth from which it warns.
const FOOT: f32 = 50.0;
const SHALLOW: PressDepth = PressDepth(30);
const TOP: &str = "At the top";
const TOP_ROW: &str = "Dead zone at the top";
const BOTTOM: &str = "At the bottom";
const LET_GO: &str = "Letting go, and the bottom";
const LET_GO_ROW: &str = "Number for letting go";
const BOTTOM_ROW: &str = "Dead zone at the bottom";
/// What a key with distances nobody knows gets first ([`BOTH`]).
const BACK_SEVERAL: &str = "Put the originals back";
const SET_BOTH: &str = "Set both to 0.2 mm";
/// `.in-big`.
const BIG: TextSpec = TextSpec {
    size: 17.0,
    weight: 600,
    ..ROW_TITLE
};
const MARK: TextSpec = TextSpec {
    size: 15.0,
    weight: 600,
    ..ROW_TITLE
};

/// Above depths that are only shown.
fn only_read() -> Banner {
    Banner {
        warn: false,
        title: "Key depth can be seen here and not changed yet.".to_owned(),
        text: "Device Center does not know a safe way to set it on this keyboard.".to_owned(),
    }
}

impl Page<'_> {
    pub(super) fn depth(
        &self,
        ui: &mut Ui,
        page: &KeysPage<DepthView>,
        svgs: &mut Svgs,
    ) -> Option<Intent> {
        let pal = self.pal;
        let view = match page {
            KeysPage::Nothing => return None,
            KeysPage::Notice(note) => {
                notice(ui, note, svgs, pal);
                return None;
            }
            KeysPage::Loading { title, note } => {
                skeleton(ui, title, note, svgs, pal);
                return None;
            }
            KeysPage::Shown(view) => view,
        };
        let asked = self.older(ui, view.older.as_ref(), svgs);
        if view.only_read {
            notice(ui, &only_read(), svgs, pal);
        }
        let mut write = self.profile_depth(ui, view, svgs);
        group_title(ui, DEPTH_TITLE, pal);
        group(ui, pal, |ui| {
            let opens = view.choice.and_then(|c| self.choose(ui, &c));
            let picked = self.depths(ui, view);
            let clicks = view.choice.zip(picked).and_then(|(c, key)| c.click(key));
            if let Some(picks) = opens.or(clicks) {
                ui.data_mut(|d| d.insert_temp(self.id.with("picks"), picks));
                ui.ctx().request_repaint();
            }
            let one = view.choice.is_none_or(|c| c.now == Picked::One);
            self.remember(ui, picked.filter(|_| one));
            self.legend(ui, view.count.as_ref(), view.hint);
        });
        let mut check = false;
        if let Some(chosen) = &view.chosen {
            group_title(ui, &chosen.name, pal);
            group(ui, pal, |ui| {
                write = self.chosen_depth(ui, chosen, svgs).or(write.take());
                // A group that is not there any more has no line.
                let there = match view.line_at {
                    LineAt::Profile => false,
                    LineAt::Key => true,
                    LineAt::Top => chosen.top.is_none(),
                    LineAt::Bottom => chosen.bottom.is_none(),
                };
                if there {
                    let again = write_line(ui, &view.line, view.retry.as_ref(), pal);
                    write = again.or(write.take());
                }
                if chosen.slider.is_some() {
                    if chosen
                        .rapid
                        .as_ref()
                        .is_some_and(|r| r.way == Some(RapidWay::Check))
                    {
                        check = unknown_distances(ui, chosen, svgs, pal);
                    } else {
                        write = rapid(ui, chosen, svgs, pal).or(write.take());
                    }
                    write = distances(ui, chosen, svgs, pal).or(write.take());
                    check |= odd(ui, chosen, svgs, pal);
                }
            });
            write = at_the_top(ui, view, chosen, svgs, pal).or(write.take());
            write = at_the_bottom(ui, view, chosen, svgs, pal).or(write.take());
        }
        let deeper = view.deeper.as_ref();
        let deeper = deeper.and_then(|deeper| self.deeper(ui, deeper, svgs));
        if let Some(keep) = &view.keep
            && self.keep_row(ui, keep, svgs)
        {
            write = Some(KeyRequest::Keep);
        }
        let back = self.back_all(ui, view.back_all.as_ref(), svgs);
        let back = back.or(view.ready.and_then(|sub| self.ready_row(ui, sub, svgs)));
        footnote_of(ui, &view.footnote, pal);
        write
            .map(|requested| Intent::ChangeKeys(self.device, requested))
            .or(check.then_some(Intent::Check(CheckIntent::Open(self.device))))
            .or(deeper)
            .or(back)
            .or(asked)
    }

    /// Shows a stored profile default and edits it with hundredth-millimetre precision.
    fn profile_depth(&self, ui: &mut Ui, view: &DepthView, svgs: &mut Svgs) -> Option<KeyRequest> {
        let pal = self.pal;
        let profile = view.profile.as_ref()?;
        let mut write = None;
        group_title(ui, "Profile default actuation", pal);
        group(ui, pal, |ui| {
            let words = format!("{} mm", depth_mark(profile.depth));
            let spec = plain(
                &words,
                Some(
                    "Only keys that use the profile default follow this value. Reselect the profile to apply a new default.",
                ),
                None,
            );
            let draft_id = self.id.with("profile-depth");
            let mut depth = ui
                .data(|d| d.get_temp::<(u8, u16, u16)>(draft_id))
                .filter(|(number, stored, _)| {
                    *number == profile.profile && *stored == profile.depth.0
                })
                .map_or(profile.depth.0, |(_, _, draft)| draft);
            row_with(ui, svgs, &spec, pal, |ui| {
                if profile.back && btn(ui, BACK, BtnKind::Plain, true, true, pal).clicked() {
                    write = Some(KeyRequest::Depths(profile.keys, DepthChange::Original));
                }
            });
            if edit_default(ui, profile, &mut depth, pal) {
                write = Some(KeyRequest::Depths(
                    profile.keys,
                    DepthChange::To(PressDepth(depth)),
                ));
            }
            ui.data_mut(|d| {
                d.insert_temp(draft_id, (profile.profile, profile.depth.0, depth));
            });
            if view.line_at == LineAt::Profile {
                let again = write_line(ui, &view.line, view.retry.as_ref(), pal);
                write = again.or(write.take());
            }
        });
        write
    }

    /// "When it is unplugged"; whether "Keep it" was clicked.
    fn keep_row(&self, ui: &mut Ui, keep: &KeepRow, svgs: &mut Svgs) -> bool {
        let pal = self.pal;
        let mut asked = false;
        group_title(ui, "When it is unplugged", pal);
        group(ui, pal, |ui| {
            let spec = plain(keep.title, Some(&keep.sub), None);
            row_with(ui, svgs, &spec, pal, |ui| {
                if let Some(can) = keep.button {
                    asked = btn(ui, "Keep it", BtnKind::Plain, true, can, pal).clicked();
                }
            });
            write_line::<KeyRequest>(ui, &keep.line, None, pal);
        });
        if let Some(note) = &keep.note {
            footnote_of(ui, note, pal);
        }
        asked
    }

    /// The row of choices above the keyboard; what a click opens.
    pub(super) fn choose(&self, ui: &mut Ui, choice: &Choice) -> Option<Picks> {
        let shown = choice.shown();
        let labels: Vec<&str> = shown.iter().map(|p| p.label()).collect();
        let now = shown.iter().position(|p| *p == choice.now);
        let clicked = self.chips(ui, &labels, now)?;
        shown.get(clicked).map(|p| choice.open(*p))
    }

    fn depths(&self, ui: &mut Ui, view: &DepthView) -> Option<KeyPosition> {
        let cells: Vec<Cell<'_>> = view.keys.iter().map(cell).collect();
        match &view.drawing {
            Drawing::Board(board) => self.board(ui, board, &cells),
            // Only a mouse has a list, and no mouse has depths.
            Drawing::List(_) => None,
        }
    }

    /// `.in-depth`: the key from the side, its depth, and the slider where it can be changed.
    fn chosen_depth(
        &self,
        ui: &mut Ui,
        chosen: &ChosenDepth,
        svgs: &mut Svgs,
    ) -> Option<KeyRequest> {
        let pal = self.pal;
        let top = ui.cursor().min;
        let width = ui.available_width();
        let right = width - 14.0 - SIDE.x;
        let mut inner = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(
            pos2(top.x + 14.0 + SIDE.x, top.y + 6.0),
            vec2(right, SIDE.y),
        )));
        inner.set_width(right);
        let big = galley(ui, &chosen.words, BIG, pal.text, f32::INFINITY);
        let spec = plain("Counts as pressed after", chosen.sub.as_deref(), None);
        if chosen.slider.is_none() {
            // The two rows stand in the middle of the drawing's height.
            inner.add_space(12.0);
        }
        row_with(&mut inner, svgs, &spec, pal, |ui| {
            let (rect, response) = ui.allocate_exact_size(big.size(), Sense::hover());
            let words = chosen.words.clone();
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, words.clone()));
            ui.painter().galley(rect.min, big, pal.text);
        });
        let asked = if let Some(slider) = &chosen.slider {
            self.slider(&mut inner, chosen, *slider, svgs)
        } else {
            let y = inner.cursor().top();
            let x = inner.max_rect().x_range().shrink(ROW_PAD_X);
            if chosen.rapid.is_some() {
                ui.painter().hline(x, y, Stroke::new(1.0, pal.line));
            }
            rapid(&mut inner, chosen, svgs, pal);
            None
        };
        let used = (inner.min_rect().bottom() - top.y).max(SIDE.y + 6.0);
        ui.allocate_exact_size(vec2(width, used), Sense::hover());
        not_a_row(ui);
        self.side(ui, top + vec2(14.0, 6.0), chosen);
        asked
    }

    /// The slider with its ends, and "Put the original back". It asks once, where it is let go.
    fn slider(
        &self,
        ui: &mut Ui,
        chosen: &ChosenDepth,
        slider: DepthSlider,
        svgs: &mut Svgs,
    ) -> Option<KeyRequest> {
        let pal = self.pal;
        let words = format!("{}, {}", chosen.name, chosen.words);
        let to = range(ui, slider, &words, pal);
        let mut asked = to.map(|to| chosen.target.ask(DepthChange::To(slider.depth(to))));
        let end = |what, place| format!("{what}, {} mm", depth_mark(slider.depth(place)));
        ends(
            ui,
            &end("Light touch", slider.min),
            &end("All the way", slider.max),
            pal,
        );
        if self.put_back_line(ui, chosen, slider, svgs) {
            asked = Some(chosen.target.ask(DepthChange::Original));
        }
        asked
    }

    /// `.in-foot`: whether "Put the original back" was clicked.
    fn put_back_line(
        &self,
        ui: &mut Ui,
        chosen: &ChosenDepth,
        slider: DepthSlider,
        svgs: &mut Svgs,
    ) -> bool {
        let pal = self.pal;
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), FOOT), Sense::hover());
        let row = area.shrink2(vec2(ROW_PAD_X, 0.0));
        let mut inner = ui.new_child(
            UiBuilder::new()
                .max_rect(row)
                .layout(Layout::right_to_left(Align::Center)),
        );
        let icon = back_icon(ui, svgs, pal, slider.back);
        let (back, note) = match chosen.target {
            Target::One(_) => (BACK, "This shallow, a resting finger can press the key."),
            Target::Several(_) => (
                BACK_SEVERAL,
                "This shallow, a resting finger can press the keys.",
            ),
        };
        let clicked = self.back_button(&mut inner, back, slider.back, &icon);
        if chosen.press.is_some_and(|p| p <= SHALLOW) {
            let room = inner.available_width() - 8.0;
            let text = galley(ui, note, ROW_SUB, pal.text_2a, room);
            let at = pos2(row.left(), row.center().y - text.size().y / 2.0);
            let place = Rect::from_min_size(at, text.size());
            let response = ui.interact(place, self.id.with("shallow"), Sense::hover());
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, note));
            ui.painter().galley(at, text, pal.text_2a);
        }
        clicked
    }

    fn side(&self, ui: &Ui, at: egui::Pos2, chosen: &ChosenDepth) {
        let pal = self.pal;
        let scale = SIDE.x / SIDE_UNITS;
        let to = |x: f32, y: f32| at + vec2(x, y) * scale;
        let y =
            |PressDepth(depth): PressDepth| ZERO + f32::from(depth.min(FITS)) / 100.0 * MILLIMETRE;
        let ink = Stroke::new(2.0 * scale, pal.text_2a);
        let faint = Stroke::new(2.0 * scale, faded(pal.text_2a, 0.35));
        let painter = ui.painter();
        let cap = [
            to(30.0, 26.0),
            to(36.0, 10.0),
            to(82.0, 10.0),
            to(88.0, 26.0),
        ];
        painter.add(Shape::convex_polygon(cap.to_vec(), self.body(), ink));
        let line = |y: f32, to_x: f32, stroke| {
            painter.line_segment([to(20.0, y), to(to_x, y)], stroke);
        };
        line(ZERO, 98.0, faint);
        let words = |text: &str, y: f32, spec: TextSpec, ink: Color32| {
            let text = galley(ui, text, spec, ink, f32::INFINITY);
            let at = to(110.0, y) - vec2(0.0, text.size().y / 2.0);
            painter.galley(at, text, ink);
        };
        let pressed = chosen.press;
        // A mark that would touch the depth's own is left out.
        let clear = |mark: f32| pressed.is_none_or(|p| (y(p) - mark).abs() > 11.0);
        if clear(ZERO) {
            words("0", ZERO, ROW_SUB, pal.text_2a);
        }
        if let Some(most) = chosen.most {
            line(y(most), 98.0, faint);
            if clear(y(most)) {
                words(&depth_mark(most), y(most), ROW_SUB, pal.text_2a);
            }
        }
        let Some(press) = pressed else { return };
        let way = Rect::from_min_max(to(30.0, ZERO), to(88.0, y(press)));
        painter.rect_filled(way, radius(0.0), mix(self.tone, 30, Mix::Transparent));
        painter.line_segment(
            [to(59.0, ZERO), to(59.0, 36.0)],
            Stroke::new(2.0 * scale, faded(pal.text_2a, 0.5)),
        );
        line(y(press), 104.0, Stroke::new(3.0 * scale, self.tone));
        words(&depth_mark(press), y(press), MARK, pal.text);
    }
}

/// The default keeps its typed entry. Both that and the slider stage a value until Apply.
fn edit_default(ui: &mut Ui, profile: &ProfileDepthView, depth: &mut u16, pal: &Palette) -> bool {
    let limits = profile.limits;
    let [Ok(at), Ok(min), Ok(max)] = [*depth, limits.min.0, limits.max.0].map(i16::try_from) else {
        return false;
    };
    let words = format!(
        "Profile default actuation, {} mm",
        depth_mark(PressDepth(*depth))
    );
    slider_under_row(ui, |ui| {
        ui.horizontal(|ui| {
            // Room for the typed value, Apply and two gaps, as in design/mock/inputs.js.
            ui.spacing_mut().item_spacing.x = 6.0;
            let size = vec2((ui.available_width() - 132.0).max(RANGE_THUMB), RANGE_THUMB);
            let moved = ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
                depth_range(ui, (at, min, max), &words, false, profile.enabled, pal)
            });
            if let RangeOutcome::Dragging(to) | RangeOutcome::Released(to) = moved.inner {
                *depth = u16::try_from(to).unwrap_or(*depth);
            }
            let entry = egui::DragValue::new(depth)
                .range(limits.min.0..=limits.max.0)
                .suffix(" mm")
                .custom_formatter(|value, _| format!("{:.2}", value / 100.0))
                .custom_parser(|text| text.parse::<f64>().ok().map(|mm| (mm * 100.0).round()));
            ui.visuals_mut().button_frame = false;
            ui.add_enabled(profile.enabled, entry)
                .on_hover_text("Profile default actuation");
            let changed = profile.enabled && *depth != profile.depth.0;
            btn(ui, "Apply", BtnKind::Plain, true, changed, pal).clicked()
        })
        .inner
    })
}

/// One key with its depth.
pub(super) fn cell(k: &DepthCell) -> Cell<'_> {
    Cell {
        position: k.position,
        label: format!(
            "{}, {} millimetres{}",
            k.name,
            k.depth,
            if k.changed { ", changed" } else { "" }
        ),
        cap: &k.cap,
        below: Some(&k.depth),
        under: None,
        changed: k.changed,
        pending: k.pending,
        on: k.on,
    }
}

/// The place where the slider was let go, when that is another one.
fn range(ui: &mut Ui, slider: DepthSlider, words: &str, pal: &Palette) -> Option<i16> {
    let places = (slider.at, slider.min, slider.max);
    let moved = slider_under_row(ui, |ui| {
        depth_range(ui, places, words, slider.mixed, slider.enabled, pal)
    });
    match moved {
        RangeOutcome::Released(to) if slider.mixed || to != slider.at => Some(to),
        RangeOutcome::Released(_) | RangeOutcome::Dragging(_) | RangeOutcome::Idle => None,
    }
}

/// `.in-ends`: what the two ends of a slider are, under it.
fn ends(ui: &mut Ui, least: &str, most: &str, pal: &Palette) {
    let bottom = ui.cursor().top();
    let (left, right) = (ui.max_rect().left(), ui.max_rect().right());
    for (end, first) in [(least, true), (most, false)] {
        let text = galley(ui, end, ROW_SUB, pal.text_2a, f32::INFINITY);
        let x = if first {
            left + SLIDER_ROW_PAD_X
        } else {
            right - SLIDER_ROW_PAD_X - text.size().x
        };
        ui.painter()
            .galley(pos2(x, bottom - 4.0), text, pal.text_2a);
    }
    ui.add_space(18.0);
}

/// The group of the dead zone at the top, with the line about the last change of it.
fn at_the_top(
    ui: &mut Ui,
    view: &DepthView,
    chosen: &ChosenDepth,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<KeyRequest> {
    let row = chosen.top.as_ref()?;
    group_title(ui, TOP, pal);
    let mut write = None;
    group(ui, pal, |ui| {
        if view.line_at == LineAt::Top {
            write = write_line(ui, &view.line, view.retry.as_ref(), pal);
        }
        let of = (chosen.name.as_str(), TOP_ROW);
        write = zone(ui, of, row, DepthChange::Top, svgs, pal).or(write.take());
    });
    write
}

/// The group of what counts at the bottom, with the line about the last change of it.
fn at_the_bottom(
    ui: &mut Ui,
    view: &DepthView,
    chosen: &ChosenDepth,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<KeyRequest> {
    let row = chosen.bottom.as_ref()?;
    let title = if chosen.let_go.is_some() {
        LET_GO
    } else {
        BOTTOM
    };
    group_title(ui, title, pal);
    let mut write = None;
    group(ui, pal, |ui| {
        if view.line_at == LineAt::Bottom {
            write = write_line(ui, &view.line, view.retry.as_ref(), pal);
        }
        if let Some(row) = &chosen.let_go {
            write = let_go(ui, &chosen.name, row, svgs, pal).or(write.take());
        }
        let of = (chosen.name.as_str(), BOTTOM_ROW);
        write = zone(ui, of, row, DepthChange::Bottom, svgs, pal).or(write.take());
    });
    write
}

/// The number for letting go of the key called `name`.
fn let_go(
    ui: &mut Ui,
    name: &str,
    row: &BottomRow,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<KeyRequest> {
    let (to, slider) = number_row(ui, (name, LET_GO_ROW), row, svgs, pal)?;
    let [least, most] =
        [slider.min, slider.max].map(|p| format!("{} mm", depth_mark(slider.depth(p))));
    ends(ui, &least, &most, pal);
    ui.add_space(8.0);
    to.map(|to| row.target.ask(DepthChange::LetGo(slider.depth(to))))
}

/// A row with its slider, and the place where that was let go. `None` when it is only shown.
fn number_row(
    ui: &mut Ui,
    (name, title): (&str, &str),
    row: &BottomRow,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<(Option<i16>, DepthSlider)> {
    let spec = plain(title, Some(&row.sub), Some(&row.words));
    row_with(ui, svgs, &spec, pal, |_| {});
    let slider = row.slider?;
    let words = format!("{name}, {title}, {}", row.words);
    Some((range(ui, slider, &words, pal), slider))
}

/// A dead zone of the keys that `of` names, with the title of the row; `to` makes the change of it.
fn zone(
    ui: &mut Ui,
    of: (&str, &str),
    row: &BottomRow,
    to: impl Fn(PressDepth) -> DepthChange,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<KeyRequest> {
    let (at, slider) = number_row(ui, of, row, svgs, pal)?;
    let most = format!("{} mm", depth_mark(slider.depth(slider.max)));
    ends(ui, "None", &most, pal);
    ui.add_space(8.0);
    at.map(|at| row.target.ask(to(slider.depth(at))))
}

/// The keys whose rapid trigger stays as it is; whether "Check my device" was clicked.
fn odd(ui: &mut Ui, chosen: &ChosenDepth, svgs: &mut Svgs, pal: &Palette) -> bool {
    let Some(text) = &chosen.odd else {
        return false;
    };
    let mut clicked = false;
    row_with(
        ui,
        svgs,
        &plain("Not for every key", Some(text), None),
        pal,
        |ui| {
            clicked = btn(ui, "Check my device", BtnKind::Plain, true, true, pal).clicked();
        },
    );
    clicked
}

/// Whether the key also reacts to a change of direction: a switch, or only the value where it is only read.
fn rapid(ui: &mut Ui, chosen: &ChosenDepth, svgs: &mut Svgs, pal: &Palette) -> Option<KeyRequest> {
    let row = chosen.rapid.as_ref()?;
    let title = "Rapid trigger";
    if let Some(RapidWay::SetBoth { enabled }) = row.way {
        let mut clicked = false;
        row_with(ui, svgs, &plain(title, Some(&row.sub), None), pal, |ui| {
            clicked = btn(ui, SET_BOTH, BtnKind::Plain, true, enabled, pal).clicked();
        });
        let to = DepthChange::Distances(RapidDistances::both(BOTH));
        return clicked.then(|| row.target.ask(to));
    }
    if let Some(ForAll { enabled, can_end }) = row.for_all {
        let mut asked = None;
        row_with(ui, svgs, &plain(title, Some(&row.sub), None), pal, |ui| {
            // From the right, as the row lays them out.
            for (text, on) in [("Turn off for all", false), ("Turn on for all", true)] {
                if (on || can_end) && btn(ui, text, BtnKind::Plain, true, enabled, pal).clicked() {
                    asked = Some(row.target.ask(DepthChange::Rapid(on)));
                }
            }
        });
        return asked;
    }
    let Some(can) = row.switch else {
        let value = if row.on { "On" } else { "Off" };
        let spec = plain(title, Some(&row.sub), Some(value));
        row_with(ui, svgs, &spec, pal, |_| {});
        return None;
    };
    let state = if row.on {
        SwitchState::On
    } else {
        SwitchState::Off
    };
    let mut clicked = false;
    row_with(ui, svgs, &plain(title, Some(&row.sub), None), pal, |ui| {
        clicked = switch(ui, state, can.pending, can.enabled, pal).clicked();
    });
    let to = DepthChange::Rapid(!row.on);
    clicked.then(|| row.target.ask(to))
}

/// The row of a key with distances nobody knows; whether "Check my device" was clicked.
fn unknown_distances(ui: &mut Ui, chosen: &ChosenDepth, svgs: &mut Svgs, pal: &Palette) -> bool {
    let mut clicked = false;
    let sub = chosen.rapid.as_ref().map(|r| r.sub.as_str());
    row_with(ui, svgs, &plain("Rapid trigger", sub, None), pal, |ui| {
        clicked = btn(ui, "Check my device", BtnKind::Plain, true, true, pal).clicked();
    });
    clicked
}

/// How far the key moves for rapid trigger, down and up, each with a slider that asks once, where it is let go.
fn distances(
    ui: &mut Ui,
    chosen: &ChosenDepth,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<KeyRequest> {
    let mut asked = None;
    for (rapid, row) in chosen
        .rapid
        .iter()
        .flat_map(|r| r.distances.iter().map(move |d| (r, d)))
    {
        let spec = plain(row.title, Some(&row.sub), Some(&row.words));
        row_with(ui, svgs, &spec, pal, |_| {});
        let words = format!("{}, {}, {}", chosen.name, row.title, row.words);
        if let Some(to) = range(ui, row.slider, &words, pal) {
            asked = Some(rapid.target.ask(row.to(to)));
        }
    }
    asked
}
