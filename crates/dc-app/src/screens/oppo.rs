//! An OPPO-family device's settings on its device page (gap G105; design/mock/index.html
//! `pageOppo`, approved by the owner on 2026-12-16 as drawn in a8fd67f).
//!
//! The page draws the view model of [`crate::view::oppo`] and returns one [`Intent::Write`] built
//! from it. A click never moves a control: the page shows what the earbuds last confirmed (rule
//! A5). The groups under the approved ones, the Touch Controls page and find my earbuds are in
//! [`extras`], [`touch`] and [`find`] (gap G142). The hero, the link banner, More and Forget are drawn by
//! `screens::headphones` around this.

pub mod extras;
pub mod find;
pub mod touch;

use dc_api::{DeviceSnapshot, Setting};
use egui::{Color32, Ui};

use super::Intent;
use super::headphones::footnote_of;
use super::sony_touch::{note_line, pick, write_line};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::screens::columns;
use crate::theme::tokens::Palette;
use crate::view::device::display_name;
use crate::view::headphones::hero_tone;
use crate::view::oppo::extras::groups;
use crate::view::oppo::{
    BASS_RANGE, BASS_ROW, BassRow, CONTROLS_GROUP, Control, EQ_ROW, EqChips, Groups, LEVEL_ROW,
    Levels, NOISE_GROUP, Noise, NoiseStrip, OppoPage, READING_NOTE, SETTINGS_GROUP, SOUND_GROUP,
    Skeleton, SwitchRow, bass_words, by_name_banner, page,
};
use crate::view::time::Now;
use crate::widgets::banner::{BannerKind, banner};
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
        banner(&mut columns::top(ui), BannerKind::Info, "", text, svgs, pal);
    }
    let write = ui
        .push_id(("oppo", device.id), |ui| {
            let write = match &model {
                OppoPage::Reading(skeleton) => {
                    reading(ui, skeleton, svgs, pal);
                    None
                }
                OppoPage::Lines { rows, note } => {
                    // A model with no data has no row (G125).
                    if !rows.is_empty() {
                        let ui = &mut *columns::at(ui, SETTINGS_GROUP);
                        group_title(ui, SETTINGS_GROUP, pal);
                        group(ui, pal, |ui| {
                            for (title, line) in rows {
                                row(ui, svgs, &spec(title, Some(line.as_str()), Some(DASH)), pal);
                            }
                        });
                    }
                    if let Some(note) = note {
                        footnote_of(&mut columns::stay(ui), note, pal);
                    }
                    None
                }
                OppoPage::Groups(groups) => groups_of(ui, device, groups, tone, svgs, pal),
            };
            let more = extras::groups_of(ui, &groups(device, &core.writes, &now), tone, svgs, pal);
            write.or(more)
        })
        .inner;
    write.map(|w| Intent::Write(device.id, w))
}

/// `oppo-reading`: the strip and each row's value are skeletons; changes are off.
fn reading(ui: &mut Ui, skeleton: &Skeleton, svgs: &mut Svgs, pal: &Palette) {
    if skeleton.segments > 0 {
        let ui = &mut *columns::at(ui, NOISE_GROUP);
        group_title(ui, NOISE_GROUP, pal);
        group(ui, pal, |ui| {
            modes_loading(ui, skeleton.segments, false, pal);
        });
    }
    for (title, rows) in [
        (SOUND_GROUP, &skeleton.sound),
        (CONTROLS_GROUP, &skeleton.controls),
    ] {
        if rows.is_empty() {
            continue;
        }
        let ui = &mut *columns::at(ui, title);
        group_title(ui, title, pal);
        group(ui, pal, |ui| {
            for (row_title, width) in rows {
                row_loading(
                    ui,
                    svgs,
                    &spec(row_title, None, None),
                    RowLoading::Value(*width),
                    pal,
                );
            }
        });
    }
    footnote_of(&mut columns::stay(ui), READING_NOTE, pal);
}

fn groups_of(
    ui: &mut Ui,
    device: &DeviceSnapshot,
    groups: &Groups,
    tone: Color32,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Setting> {
    // A line drawn in an earlier frame is not this frame's (test seam).
    #[cfg(feature = "test-seams")]
    crate::testing::clear_mode_status(ui.ctx());
    let mut write = None;
    // A model no owner has confirmed whose noise control is not read has no such group (G125).
    if let Some(noise_control) = &groups.noise {
        let ui = &mut *columns::at(ui, NOISE_GROUP);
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
    for (title, controls) in [
        (SOUND_GROUP, &groups.sound),
        (CONTROLS_GROUP, &groups.controls),
    ] {
        if controls.is_empty() {
            continue;
        }
        let ui = &mut *columns::at(ui, title);
        group_title(ui, title, pal);
        group(ui, pal, |ui| {
            for c in controls {
                if let Some(w) = control(ui, c, tone, svgs, pal) {
                    write = Some(w);
                }
            }
        });
    }
    if !groups.note.is_empty() {
        footnote_of(&mut columns::stay(ui), &groups.note, pal);
    }
    write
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
    row(ui, svgs, &spec(BASS_ROW, bass.note, Some(&words)), pal);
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
    let (min, max) = BASS_RANGE;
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
