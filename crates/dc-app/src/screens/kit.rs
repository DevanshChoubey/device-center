//! Draws a [`Page`] of the page kit (`view::kit`) under the hero, for any brand of
//! `view::brands`.
//!
//! The widgets are those of the OPPO page. A click never moves a control: the page shows what the
//! device last confirmed (rule A5). The hero, the link banner, More and Forget are drawn by
//! `screens::headphones` around this.

use dc_api::airpods::AirpodsSetting;
use dc_api::earbuds::{Choice as EarbudsChoice, Curve, EarbudsSetting, What};
use dc_api::{DeviceSnapshot, Setting};
use dc_core::DeviceId;
use egui::{Color32, Id, Ui};

use super::Intent;
use super::headphones::footnote_of;
use super::input::unread::{Sends, status};
use super::sony_touch::{note_line, pick_specs, write_line};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::theme::size::GROUP_TITLE_MARGIN_TOP;
use crate::theme::tokens::Palette;
use crate::view::device::display_name;
use crate::view::headphones::hero_tone;
use crate::view::input::unread::UnreadLine;
use crate::view::kit::{Choice, ModeStrip, Page, Row, Skeleton, Slider, Switch, Value};
use crate::view::time::Now;
use crate::widgets::banner::{BannerButton, BannerKind, banner, banner_with_actions};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::chips::ChipSpec;
use crate::widgets::group::{group, group_title};
use crate::widgets::modes::{StripOutcome, modes_kit, modes_loading};
use crate::widgets::row::{RowLoading, RowSpec, row, row_loading, row_with};
use crate::widgets::slider::{RangeOutcome, range_in_words, slider_under_row};
use crate::widgets::switch::{SwitchState, switch};

/// The dash of a row with no value (`fdash`).
const DASH: &str = "\u{2014}";

/// What the rows are drawn with.
pub(super) struct Draw<'a> {
    pub(super) name: String,
    pub(super) tone: Color32,
    pub(super) pal: &'a Palette,
}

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

/// Draws the settings of a brand of `view::brands` into the page's column; nothing for any other
/// device. Returns the write a click asks for.
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (at, tz) = core.now();
    let page = crate::view::brands::page(device, &core.writes, &Now { at, tz })?;
    let page = match core.buds_trials.trials(device.id).opened {
        Some(opened) => crate::view::buds_trial::beside(page, &opened),
        None => page,
    };
    let own = own_link(ui, device, svgs, pal);
    let kit = draw(ui, core, device, &page, svgs, pal);
    let curve = own_equalizer(ui, core, device, svgs, pal);
    own.or_else(|| sends(ui, core, device, svgs, pal))
        .or(curve)
        .or(kit)
}

/// The banner of a link to `AirPods` that is chosen by hand, over their page.
fn own_link(
    ui: &mut Ui,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let link = crate::view::brands::airpods::own_link(device)?;
    let button = |label, kind| BannerButton {
        label,
        kind,
        name: None,
    };
    let buttons: Vec<_> = [
        link.connect
            .then(|| (true, button("Connect", BtnKind::Primary))),
        link.turn_off
            .then(|| (false, button("Turn off", BtnKind::Plain))),
    ]
    .into_iter()
    .flatten()
    .collect();
    let actions: Vec<_> = buttons.iter().map(|(_, b)| *b).collect();
    let (_, clicked) = banner_with_actions(
        ui,
        BannerKind::Info,
        link.title,
        &link.text,
        &actions,
        svgs,
        pal,
    );
    let (on, _) = buttons.get(clicked?)?;
    Some(Intent::AppleLink(device.id, *on))
}

/// The rows of what `AirPods` are sent and never say back, under their page.
fn sends(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (at, tz) = core.now();
    let page = crate::view::brands::airpods::sends(device, &core.writes, &Now { at, tz })?;
    let draw = Sends {
        id: Id::new(("airpods-send", device.id)),
        tone: hero_tone(core.devices(), device),
        pal,
    };
    let what = draw.rows(ui, &page, svgs)?;
    let setting = Setting::Airpods(AirpodsSetting::Send(what));
    Some(Intent::Write(device.id, setting))
}

/// The equalizer that is sent and never read back, under the page: the sliders keep a draft until it is sent.
fn own_equalizer(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (at, tz) = core.now();
    let key = Id::new(("own-equalizer", device.id));
    let draft: Option<Curve> = ui.data(|d| d.get_temp(key));
    let now = Now { at, tz };
    let own = crate::view::brands::earbuds::own_equalizer(device, &core.writes, &now, draft)?;
    // Not `draw_page`: what the tests noted of the page above stays.
    let draw = Draw {
        name: display_name(device),
        tone: hero_tone(core.devices(), device),
        pal,
    };
    let moved = ui
        .push_id(("own-equalizer", device.id), |ui| {
            draw.page(ui, &own.page, svgs)
        })
        .inner;
    let write = |curve| {
        let setting = Setting::Earbuds(EarbudsSetting {
            what: What::Curve,
            choice: EarbudsChoice::Curve(curve),
        });
        Intent::Write(device.id, setting)
    };
    let mut asked = None;
    if let Some(curve) = moved {
        if own.confirmed {
            asked = Some(write(curve));
        } else {
            ui.data_mut(|d| d.insert_temp(key, curve));
            ui.ctx().request_repaint();
        }
    }
    if own.button.is_some() || own.line != UnreadLine::None {
        ui.add_space(GROUP_TITLE_MARGIN_TOP);
        group(ui, pal, |ui| {
            if let Some(b) = &own.button {
                row_with(ui, svgs, &spec(b.title, Some(b.sub), None), pal, |ui| {
                    if btn(ui, b.word, BtnKind::Primary, true, b.enabled, pal).clicked() {
                        asked = Some(write(b.curve));
                    }
                    // Only the draft moves; nothing is sent.
                    if let Some(flat) = b.flat
                        && btn(ui, "Flat", BtnKind::Plain, true, b.enabled, pal).clicked()
                    {
                        ui.data_mut(|d| d.insert_temp(key, flat));
                        ui.ctx().request_repaint();
                    }
                });
            }
            status(ui, &own.line, pal);
        });
    }
    footnote_of(ui, &own.footnote, pal);
    asked
}

/// Draws one page of the kit into the page's column. Returns the write a click asks for.
pub(super) fn draw(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    page: &Page,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let who = (display_name(device), hero_tone(core.devices(), device));
    draw_page(ui, device.id, who, page, svgs, pal).map(|setting| Intent::Write(device.id, setting))
}

/// [`draw`] for groups under those another page has drawn: what the tests noted of that page stays.
pub(super) fn draw_below(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    page: &Page,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let draw = Draw {
        name: display_name(device),
        tone: hero_tone(core.devices(), device),
        pal,
    };
    ui.push_id(("kit", device.id), |ui| draw.page(ui, page, svgs))
        .inner
        .map(|setting| Intent::Write(device.id, setting))
}

/// Draws one page of the kit for the device `id`, called `who.0` and in the tone `who.1`. Returns
/// what a click sets.
pub(super) fn draw_page<S: Clone>(
    ui: &mut Ui,
    id: DeviceId,
    (name, tone): (String, Color32),
    page: &Page<S>,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<S> {
    // A line drawn in an earlier frame is not this frame's (test seam).
    #[cfg(feature = "test-seams")]
    {
        crate::testing::clear_mode_status(ui.ctx());
        crate::testing::clear_drawn_switches(ui.ctx());
    }
    let draw = Draw { name, tone, pal };
    ui.push_id(("kit", id), |ui| draw.page(ui, page, svgs))
        .inner
}

/// Draws one row of the kit inside a group, for a page that has rows of its own too. Returns what a
/// click sets.
pub(super) fn draw_row<S: Clone>(
    ui: &mut Ui,
    (name, tone): (&str, Color32),
    row: &Row<S>,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<S> {
    let name = name.to_owned();
    Draw { name, tone, pal }.row(ui, row, svgs)
}

impl Draw<'_> {
    pub(super) fn page<S: Clone>(&self, ui: &mut Ui, page: &Page<S>, svgs: &mut Svgs) -> Option<S> {
        let pal = self.pal;
        match page {
            Page::Notice(text) => {
                banner(ui, BannerKind::Info, text, "", svgs, pal);
                None
            }
            Page::Loading { groups, note } => {
                for (title, rows) in groups {
                    group_title(ui, title, pal);
                    group(ui, pal, |ui| {
                        for skeleton in rows {
                            placeholder(ui, skeleton, svgs, pal);
                        }
                    });
                }
                footnote_of(ui, note, pal);
                None
            }
            Page::Groups { groups, footnote } => {
                let mut write = None;
                for g in groups {
                    group_title(ui, &g.title, pal);
                    group(ui, pal, |ui| {
                        for r in &g.rows {
                            if let Some(w) = self.row(ui, r, svgs) {
                                write = Some(w);
                            }
                        }
                    });
                    if let Some(note) = &g.note {
                        footnote_of(ui, note, pal);
                    }
                }
                if let Some(note) = footnote {
                    footnote_of(ui, note, pal);
                }
                write
            }
        }
    }

    fn row<S: Clone>(&self, ui: &mut Ui, r: &Row<S>, svgs: &mut Svgs) -> Option<S> {
        match r {
            Row::ModeStrip(m) => self.strip(ui, m, svgs),
            Row::Choice(c) => self.choice(ui, c, svgs),
            Row::Switch(s) => self.switch(ui, s, svgs),
            Row::Slider(s) => self.slider(ui, s, svgs),
            Row::Value(Value { title, sub, value }) => {
                let value = value.as_deref().unwrap_or(DASH);
                row(
                    ui,
                    svgs,
                    &spec(title, sub.as_deref(), Some(value)),
                    self.pal,
                );
                None
            }
            Row::Reason(text) => {
                note_line(ui, text, self.pal);
                None
            }
        }
    }

    fn strip<S: Clone>(&self, ui: &mut Ui, m: &ModeStrip<S>, svgs: &mut Svgs) -> Option<S> {
        #[cfg(feature = "test-seams")]
        crate::testing::record_mode_status(ui.ctx(), &m.block.status);
        let write = match modes_kit(ui, &m.block, &self.name, self.tone, svgs, self.pal) {
            StripOutcome::Pick(index) => m.write(index),
            StripOutcome::TryAgain => m.retry.clone(),
            StripOutcome::None => None,
        };
        self.notes(ui, &m.notes);
        write
    }

    fn choice<S: Clone>(&self, ui: &mut Ui, c: &Choice<S>, svgs: &mut Svgs) -> Option<S> {
        row(ui, svgs, &spec(&c.title, c.sub.as_deref(), None), self.pal);
        let specs: Vec<ChipSpec<'_>> = c
            .options
            .iter()
            .map(|o| ChipSpec {
                label: &o.label,
                on: o.on,
                pending: o.pending,
                enabled: c.enabled,
                dot: None,
            })
            .collect();
        // Two choices of a page may have the same options: the name says whose it is.
        let names: Vec<String> = c
            .options
            .iter()
            .map(|o| format!("{}: {}", c.title, o.label))
            .collect();
        let write = pick_specs(ui, &specs, &names, self.tone, self.pal).and_then(|i| c.write(i));
        self.notes(ui, &c.notes);
        write_line(ui, &c.line, c.retry.as_ref(), self.pal).or(write)
    }

    fn switch<S: Clone>(&self, ui: &mut Ui, s: &Switch<S>, svgs: &mut Svgs) -> Option<S> {
        #[cfg(feature = "test-seams")]
        crate::testing::record_switch(
            ui.ctx(),
            crate::testing::DrawnSwitch {
                title: s.title.clone(),
                on: s.on,
                pending: s.pending,
                enabled: s.enabled,
            },
        );
        let mut clicked = false;
        row_with(
            ui,
            svgs,
            &spec(&s.title, s.sub.as_deref(), None),
            self.pal,
            |ui| {
                let state = if s.on {
                    SwitchState::On
                } else {
                    SwitchState::Off
                };
                clicked = switch(ui, state, s.pending, s.enabled, self.pal).clicked();
            },
        );
        let write = if clicked { s.write() } else { None };
        self.notes(ui, &s.notes);
        write_line(ui, &s.line, s.retry.as_ref(), self.pal).or(write)
    }

    /// The write is made when the slider is let go, never mid-drag.
    fn slider<S: Clone>(&self, ui: &mut Ui, s: &Slider<S>, svgs: &mut Svgs) -> Option<S> {
        row(
            ui,
            svgs,
            &spec(&s.title, s.sub.as_deref(), Some(&s.words)),
            self.pal,
        );
        let last = i8::try_from(s.targets.len().saturating_sub(1)).unwrap_or(i8::MAX);
        let at = i8::try_from(s.position()).unwrap_or(0);
        // The number beside the words (`numeric value`) is the real one where that fits.
        let base = match (i8::try_from(s.range.min), i8::try_from(s.range.max)) {
            (Ok(min), Ok(_)) if s.range.step == 1 => min,
            (Ok(_) | Err(_), Ok(_) | Err(_)) => 0,
        };
        let outcome = slider_under_row(ui, |ui| {
            range_in_words(
                ui,
                (base.saturating_add(at), base, base.saturating_add(last)),
                &s.words,
                s.enabled,
                self.pal,
            )
        });
        let write = match outcome {
            RangeOutcome::Released(to) => {
                let position = i16::from(to).saturating_sub(i16::from(base));
                usize::try_from(position).ok().and_then(|p| s.write(p))
            }
            RangeOutcome::Dragging(_) | RangeOutcome::Idle => None,
        };
        self.notes(ui, &s.notes);
        write_line(ui, &s.line, s.retry.as_ref(), self.pal).or(write)
    }

    fn notes(&self, ui: &mut Ui, notes: &[String]) {
        for note in notes {
            note_line(ui, note, self.pal);
        }
    }
}

fn placeholder(ui: &mut Ui, skeleton: &Skeleton, svgs: &mut Svgs, pal: &Palette) {
    match skeleton {
        Skeleton::Strip(segments) => modes_loading(ui, *segments, false, pal),
        Skeleton::Row(title, width) => {
            row_loading(
                ui,
                svgs,
                &spec(title, None, None),
                RowLoading::Value(*width),
                pal,
            );
        }
    }
}
