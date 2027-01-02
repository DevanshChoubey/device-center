//! An OPPO-family device's settings on its device page (gap G105; design/mock/index.html
//! `pageOppo`, approved by the owner on 2026-12-16 as drawn in a8fd67f).
//!
//! The page draws the view model of [`crate::view::oppo`] and returns one [`Intent::Write`] built
//! from it. A click never moves a control: the page shows what the earbuds last confirmed (rule
//! A5). The groups under noise control are [`crate::view::oppo::sections`]' (mock `opSections`); the
//! Touch Controls page and find my earbuds are in [`touch`] and [`find`] (gap G142). The hero, the link banner, More and Forget are drawn by
//! `screens::headphones` around this.

pub mod find;
pub mod touch;

use dc_api::oppo::{CustomCurve, OppoSetting};
use dc_api::{DeviceSnapshot, Setting};
use egui::{Color32, Id, Ui};

use super::Intent;
use super::headphones::footnote_of;
use super::input::unread::status;
use super::kit::Draw;
use super::sony_touch::{note_line, pick, write_line};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::theme::size::GROUP_TITLE_MARGIN_TOP;
use crate::theme::tokens::Palette;
use crate::view::device::display_name;
use crate::view::headphones::hero_tone;
use crate::view::oppo::curve::{Draft, SAVE, curves};
use crate::view::oppo::extras::{CUSTOM_ROW, ExtraRow, groups};
use crate::view::oppo::sections::{Section, sections};
use crate::view::oppo::{
    BassRow, Control, EQ_ROW, EqChips, LEVEL_ROW, Levels, NOISE_GROUP, Noise, NoiseStrip, OppoPage,
    SwitchRow, bass_words, by_name_banner, page,
};
use crate::view::time::Now;
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::group::{group, group_title};
use crate::widgets::modes::{ModesOutcome, modes_galaxy, modes_loading};
use crate::widgets::row::{RowLoading, RowSpec, row, row_loading, row_with};
use crate::widgets::slider::{RangeOutcome, range, slider_under_row};
use crate::widgets::switch::{SwitchState, switch};

/// The dash of a row with no value (`fdash`).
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

/// Draws the settings into the page's column, for a device that has them
/// (`view::oppo::has_page`; nothing is drawn for any other). Returns the write a click asks for.
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (at, tz) = core.now();
    let now = Now { at, tz };
    let model = page(device, &core.writes, &now)?;
    let tone = hero_tone(core.devices(), device);
    if let Some(text) = by_name_banner(device, &model) {
        banner(ui, BannerKind::Info, "", text, svgs, pal);
    }
    let write = ui
        .push_id(("oppo", device.id), |ui| {
            let write = match &model {
                OppoPage::Reading(skeleton) => {
                    noise_reading(ui, skeleton.segments, pal);
                    None
                }
                OppoPage::Lines { .. } => None,
                OppoPage::Groups(groups) => {
                    noise_group(ui, device, groups.noise.as_ref(), tone, svgs, pal)
                }
            };
            let extras = groups(device, &core.writes, &now);
            let sections = sections(&model, extras);
            // The saved curves stand right below the group that lists them.
            let listed = sections
                .iter()
                .position(|s| s.rows.iter().any(|r| r.title() == Some(CUSTOM_ROW)));
            let (above, below) = sections.split_at(listed.map_or(0, |at| at.saturating_add(1)));
            let first = sections_of(ui, above, tone, svgs, pal);
            let curve = saved_curves(ui, core, device, svgs, pal);
            let rest = sections_of(ui, below, tone, svgs, pal);
            curve.or(write).or(first).or(rest)
        })
        .inner;
    write.map(|w| Intent::Write(device.id, w))
}

/// The saved curves the earbuds keep: the sliders keep a draft until it is saved.
fn saved_curves(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Setting> {
    let key = |preset: u8| Id::new(("oppo-curve", device.id, preset));
    let cards = curves(device, &core.writes, |preset| {
        ui.data(|d| d.get_temp::<Draft>(key(preset)))
    });
    let draw = Draw {
        name: display_name(device),
        tone: hero_tone(core.devices(), device),
        pal,
    };
    let setting = |curve| Setting::Oppo(OppoSetting::CustomEq(curve));
    let mut asked = None;
    for card in cards {
        let keep = |ui: &mut Ui, curve: CustomCurve, sent: bool| {
            let draft = Draft {
                curve,
                from: card.now,
                name: card.name.clone(),
                sent,
            };
            ui.data_mut(|d| d.insert_temp(key(card.preset), draft));
            ui.ctx().request_repaint();
        };
        let moved = ui
            .push_id(("oppo-curve", card.preset), |ui| {
                draw.page(ui, &card.page, svgs)
            })
            .inner;
        if let Some(curve) = moved {
            keep(ui, curve, false);
        }
        ui.add_space(GROUP_TITLE_MARGIN_TOP);
        group(ui, pal, |ui| {
            let sub = "Nothing is sent until then";
            row_with(
                ui,
                svgs,
                &spec("Save this curve", Some(sub), None),
                pal,
                |ui| {
                    if btn(ui, SAVE, BtnKind::Primary, true, card.save, pal).clicked() {
                        keep(ui, card.draft, true);
                        asked = Some(setting(card.draft));
                    }
                    // Only the sliders move; nothing is sent.
                    if let Some(flat) = card.flat
                        && btn(ui, "Flat", BtnKind::Plain, true, card.enabled, pal).clicked()
                    {
                        keep(ui, flat, false);
                    }
                },
            );
            if let Some(before) = card.before {
                let sub = "What it was before the first change";
                row_with(
                    ui,
                    svgs,
                    &spec("The curve from before", Some(sub), None),
                    pal,
                    |ui| {
                        if btn(ui, "Put back", BtnKind::Plain, true, card.enabled, pal).clicked() {
                            ui.data_mut(|d| d.remove::<Draft>(key(card.preset)));
                            asked = Some(setting(before.put_back()));
                        }
                    },
                );
            }
            status(ui, &card.line, pal);
        });
        footnote_of(ui, &card.footnote, pal);
    }
    asked
}

/// `oppo-reading`: the strip is a skeleton.
fn noise_reading(ui: &mut Ui, segments: usize, pal: &Palette) {
    if segments > 0 {
        group_title(ui, NOISE_GROUP, pal);
        group(ui, pal, |ui| modes_loading(ui, segments, false, pal));
    }
}

/// The "Noise control" group.
fn noise_group(
    ui: &mut Ui,
    device: &DeviceSnapshot,
    noise_control: Option<&Noise>,
    tone: Color32,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Setting> {
    // A line drawn in an earlier frame is not this frame's (test seam).
    #[cfg(feature = "test-seams")]
    crate::testing::clear_mode_status(ui.ctx());
    let mut write = None;
    // A model no owner has confirmed whose noise control is not read has no such group (G125).
    if let Some(noise_control) = noise_control {
        group_title(ui, NOISE_GROUP, pal);
        group(ui, pal, |ui| match noise_control {
            Noise::Strip(strip) => write = noise(ui, device, strip, tone, svgs, pal),
            Noise::Dash(line) => {
                row(
                    ui,
                    svgs,
                    &spec(NOISE_GROUP, Some(line.as_str()), Some(DASH)),
                    pal,
                );
            }
            Noise::Value(value) => {
                row(
                    ui,
                    svgs,
                    &spec(NOISE_GROUP, None, Some(value.as_str())),
                    pal,
                );
            }
            Noise::ReadOnly { value, line } => {
                row(
                    ui,
                    svgs,
                    &spec(NOISE_GROUP, Some(line.as_str()), Some(value.as_str())),
                    pal,
                );
            }
        });
    }
    write
}

/// The groups under noise control, each with its footnote.
fn sections_of(
    ui: &mut Ui,
    sections: &[Section],
    tone: Color32,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Setting> {
    let mut write = None;
    for section in sections {
        // A model with no data has no row (G125).
        if !section.rows.is_empty() {
            group_title(ui, section.title, pal);
            group(ui, pal, |ui| {
                for r in &section.rows {
                    if let Some(w) = section_row(ui, r, tone, svgs, pal) {
                        write = Some(w);
                    }
                }
            });
        }
        if let Some(note) = &section.note {
            footnote_of(ui, note, pal);
        }
    }
    write
}

fn section_row(
    ui: &mut Ui,
    r: &ExtraRow,
    tone: Color32,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Setting> {
    match r {
        ExtraRow::Reading(title, width) => {
            let spec = spec(title, None, None);
            row_loading(ui, svgs, &spec, RowLoading::Value(*width), pal);
        }
        ExtraRow::Control(c) => return control(ui, c, tone, svgs, pal),
        ExtraRow::Item { name, line, value } => {
            row(ui, svgs, &spec(name, line.as_deref(), Some(value)), pal);
        }
        ExtraRow::Heading(title, line) => {
            row(ui, svgs, &spec(title, line.as_deref(), None), pal);
        }
        ExtraRow::Note(line) => note_line(ui, line, pal),
    }
    None
}

/// The strip, its status line, and the level row and chips (`opNoise`).
fn noise(
    ui: &mut Ui,
    device: &DeviceSnapshot,
    strip: &NoiseStrip,
    tone: Color32,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Setting> {
    #[cfg(feature = "test-seams")]
    crate::testing::record_mode_status(ui.ctx(), &strip.block.status);
    let mut write = match modes_galaxy(ui, &strip.block, &display_name(device), tone, svgs, pal) {
        ModesOutcome::Pick(mode) => strip.write(mode),
        ModesOutcome::TryAgain => strip.retry,
        ModesOutcome::None | ModesOutcome::Ambient(_) | ModesOutcome::Voice => None,
    };
    if let Some(levels) = &strip.levels
        && let Some(w) = level_rows(ui, levels, tone, svgs, pal)
    {
        write = Some(w);
    }
    write
}

fn level_rows(
    ui: &mut Ui,
    levels: &Levels,
    tone: Color32,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Setting> {
    row(ui, svgs, &spec(LEVEL_ROW, levels.note, None), pal);
    let names: Vec<String> = levels.chips.iter().map(|c| c.label.to_owned()).collect();
    pick(ui, &levels.chips, &names, levels.enabled, tone, pal).and_then(|i| levels.write(i))
}

fn control(
    ui: &mut Ui,
    c: &Control,
    tone: Color32,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Setting> {
    match c {
        Control::Eq(eq) => eq_rows(ui, eq, tone, svgs, pal),
        Control::Bass(bass) => bass_rows(ui, bass, svgs, pal),
        Control::Switch(s) => switch_rows(ui, s, svgs, pal),
        Control::Heading { title, line } => {
            row(ui, svgs, &spec(title, line.as_deref(), None), pal);
            None
        }
        Control::ReadOnly { title, line, value } => {
            row(
                ui,
                svgs,
                &spec(title, line.as_deref(), Some(value.as_str())),
                pal,
            );
            None
        }
        Control::Dash { title, line } => {
            row(ui, svgs, &spec(title, Some(line.as_str()), Some(DASH)), pal);
            None
        }
    }
}

fn eq_rows(
    ui: &mut Ui,
    eq: &EqChips,
    tone: Color32,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Setting> {
    row(ui, svgs, &spec(EQ_ROW, None, None), pal);
    let names: Vec<String> = eq.chips.iter().map(|c| c.label.to_owned()).collect();
    let mut write = pick(ui, &eq.chips, &names, eq.enabled, tone, pal).and_then(|i| eq.write(i));
    if let Some(note) = &eq.unknown {
        note_line(ui, note, pal);
    }
    if let Some(retry) = write_line(ui, &eq.line, eq.retry.as_ref(), pal) {
        write = Some(retry);
    }
    write
}

/// The bass level: its row with the confirmed level, the slider, and the lines under it. The
/// write is made when the slider is let go, never mid-drag.
fn bass_rows(ui: &mut Ui, bass: &BassRow, svgs: &mut Svgs, pal: &Palette) -> Option<Setting> {
    let words = bass_words(bass.level);
    row(
        ui,
        svgs,
        &spec(bass.title, bass.note.as_deref(), Some(&words)),
        pal,
    );
    let mut write = match bass_slider(ui, bass, pal) {
        RangeOutcome::Released(level) => bass.write(level),
        RangeOutcome::Dragging(_) | RangeOutcome::Idle => None,
    };
    if let Some(retry) = write_line(ui, &bass.line, bass.retry.as_ref(), pal) {
        write = Some(retry);
    }
    write
}

fn bass_slider(ui: &mut Ui, bass: &BassRow, pal: &Palette) -> RangeOutcome {
    let (min, max) = bass.range;
    let (level, enabled) = (bass.level, bass.enabled);
    slider_under_row(ui, |ui| range(ui, level, min, max, false, enabled, pal))
}

fn switch_rows(ui: &mut Ui, s: &SwitchRow, svgs: &mut Svgs, pal: &Palette) -> Option<Setting> {
    let mut clicked = false;
    row_with(ui, svgs, &spec(s.title, s.sub, None), pal, |ui| {
        let state = if s.on {
            SwitchState::On
        } else {
            SwitchState::Off
        };
        clicked = switch(ui, state, s.pending, s.enabled, pal).clicked();
    });
    let mut write = if clicked { s.write() } else { None };
    if let Some(retry) = write_line(ui, &s.line, s.retry.as_ref(), pal) {
        write = Some(retry);
    }
    write
}
