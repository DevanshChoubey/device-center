//! The groups of an OPPO-family page under noise control, in the order they are drawn
//! (design/mock/index.html `opSections`; approved 2026-12-24 by the coordinator, under the owner's
//! delegation). "Sound" holds the EQ preset, the custom presets directly after it, the bass level, the
//! sound switches and the hearing profile at the end; "Controls" and "Connected devices" follow. A page
//! without values has its one "Settings" group in place of the first two, in the same order.
//!
//! What each row says is worked out by [`super::page`] and [`super::extras`]; this only places them.

use super::extras::{CUSTOM_ROW, Extra, ExtraRow, HEARING_ROW};
use super::{
    CONTROLS_GROUP, Control, EQ_ROW, GAME_ROW, NOISE_GROUP, OppoPage, READING_NOTE, SETTINGS_GROUP,
    SOUND_GROUP,
};

/// One group as it is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    /// The heading.
    pub title: &'static str,
    /// Its rows. None: only the footnote is drawn (a page with no row but noise control's).
    pub rows: Vec<ExtraRow>,
    /// The footnote under it.
    pub note: Option<String>,
}

/// The groups of `page` with `extras` in their places.
pub fn sections(page: &OppoPage, extras: Vec<Extra>) -> Vec<Section> {
    let (sound, controls, note) = own_rows(page);
    let first = match page {
        OppoPage::Lines { .. } => SETTINGS_GROUP,
        OppoPage::Reading(_) | OppoPage::Groups(_) => SOUND_GROUP,
    };
    let (mut custom, mut hearing, mut after) = (Vec::new(), Vec::new(), Vec::new());
    for extra in extras {
        match extra.title {
            CUSTOM_ROW => custom = joined(extra, note.as_deref()),
            HEARING_ROW => hearing = joined(extra, note.as_deref()),
            _ => after.push(Section {
                title: extra.title,
                rows: extra.rows,
                note: extra.note,
            }),
        }
    }
    let mut sound = with_custom(sound, custom);
    let mut controls = controls;
    // Game mode is about the sound's delay: alone, it needs no heading of its own.
    let one_leftover = matches!(&controls[..], [row] if row.title() == Some(GAME_ROW));
    if one_leftover && !(sound.is_empty() && hearing.is_empty()) {
        sound.append(&mut controls);
    }
    sound.append(&mut hearing);
    let mut all: Vec<Section> = [(first, sound), (CONTROLS_GROUP, controls)]
        .into_iter()
        .filter(|(_, rows)| !rows.is_empty())
        .map(|(title, rows)| Section {
            title,
            rows,
            note: None,
        })
        .collect();
    // The page's footnote is under the last group of its settings.
    match all.last_mut() {
        Some(last) => last.note = note,
        None if note.is_some() => all.push(Section {
            title: first,
            rows: Vec::new(),
            note,
        }),
        None => {}
    }
    all.append(&mut after);
    all
}

/// The page's own rows: of "Sound" (or "Settings"), of "Controls", and the footnote.
fn own_rows(page: &OppoPage) -> (Vec<ExtraRow>, Vec<ExtraRow>, Option<String>) {
    match page {
        OppoPage::Reading(skeleton) => {
            let rows = |rows: &[(&'static str, f32)]| {
                rows.iter()
                    .map(|(title, width)| ExtraRow::Reading(title, *width))
                    .collect()
            };
            (
                rows(&skeleton.sound),
                rows(&skeleton.controls),
                Some(READING_NOTE.to_owned()),
            )
        }
        OppoPage::Lines { rows, note } => {
            let dash = |(title, line): &(&'static str, String)| {
                ExtraRow::Control(Control::Dash {
                    title,
                    line: line.clone(),
                })
            };
            (
                rows.iter().map(dash).collect(),
                Vec::new(),
                note.map(str::to_owned),
            )
        }
        OppoPage::Groups(groups) => {
            let rows = |c: &[Control]| c.iter().cloned().map(ExtraRow::Control).collect();
            let note = (!groups.note.is_empty()).then(|| groups.note.clone());
            (rows(&groups.sound), rows(&groups.controls), note)
        }
    }
}

/// The rows of `extra` inside a group with others. The presets the earbuds keep stand under a row
/// that names them and has their note; any other note is a line under its row. A note the page's
/// footnote (`page_note`) says already is not said twice.
fn joined(extra: Extra, page_note: Option<&str>) -> Vec<ExtraRow> {
    let note = extra.note.filter(|n| Some(n.as_str()) != page_note);
    let mut rows = extra.rows;
    if extra.entries {
        rows.insert(0, ExtraRow::Heading(extra.title, note));
    } else {
        rows.extend(note.map(ExtraRow::Note));
    }
    rows
}

/// `custom` directly after the EQ preset; without one, first, but never over noise control.
fn with_custom(mut rows: Vec<ExtraRow>, custom: Vec<ExtraRow>) -> Vec<ExtraRow> {
    let at = [EQ_ROW, NOISE_GROUP]
        .into_iter()
        .find_map(|title| rows.iter().position(|r| r.title() == Some(title)))
        .map_or(0, |i| i.saturating_add(1));
    rows.splice(at..at, custom);
    rows
}

#[cfg(test)]
mod tests;
