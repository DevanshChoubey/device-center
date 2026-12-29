//! A Galaxy device's Controls & Gestures page (Galaxy Task 8; mock `pageGSub` case `g-controls`,
//! design/mock/index.html:1088-1090, commit ad7aa27).
//!
//! The page draws the view model of [`crate::view::galaxy::controls`] and returns one
//! [`Intent::Write`] built from it. A click never moves a control: the page shows what the
//! earbuds last confirmed (rule A5). A noise control cycle that would leave an earbud with no
//! mode is refused here, before anything is sent, and the refusal is drawn under the group until
//! the next write or until the page is left.

use dc_api::{DeviceSnapshot, GalaxySetting, Setting};
use egui::{Id, Ui};

use super::grp_gated;
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::screens::Intent;
use crate::theme::size::ROW_GAP;
use crate::theme::text::ROW_TITLE;
use crate::theme::tokens::Palette;
use crate::view::galaxy::controls::{
    CYCLE_ROW, Chip, ControlsPage, CycleBody, DASH, NOISE_CYCLE, SwitchRow, TOUCH_AND_HOLD,
    TOUCH_PANEL, TouchBody, TouchSide, page, why,
};
use crate::view::galaxy::more::Place;
use crate::view::galaxy::{Cell, Side};
use crate::view::time::{Now, clock_time};
use crate::widgets::chips::{ChipSpec, chips};
use crate::widgets::galley;
use crate::widgets::row::{RowSpec, row_with};
use crate::widgets::seg::{GalaxySeg, seg_galaxy};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};
use crate::widgets::switch::{SwitchState, switch};

/// Where the page remembers that it refused a cycle, per device.
fn refused_key(device: &DeviceSnapshot) -> Id {
    Id::new(("galaxy-cycle-refused", device.id))
}

/// What a click on the page asks for.
enum Click {
    /// A write of the device.
    Write(GalaxySetting),
    /// A cycle that would leave an earbud with no mode: nothing is sent.
    Refused,
}

/// "as of 14:29" for a value that went stale (the link dropped), or `None` (as the Noise page).
fn as_of(stale: Option<dc_core::Timestamp>, now: &Now) -> Option<String> {
    stale.map(|at| format!("as of {}", clock_time(at, &now.tz)))
}

/// `a` and `b` on one line, with the mock's separator, whichever of them there is.
fn joined(a: Option<&str>, b: Option<String>) -> Option<String> {
    match (a, b) {
        (Some(a), Some(b)) => Some(format!("{a} \u{b7} {b}")),
        (Some(a), None) => Some(a.to_owned()),
        (None, b) => b,
    }
}

/// Draws the page into the page's column (see [`super::super`]).
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (at, tz) = core.now();
    let now = Now { at, tz };
    let key = refused_key(device);
    if crate::widgets::page_entered(ui.ctx()) {
        ui.data_mut(|d| d.remove_temp::<bool>(key));
    }
    let refused = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
    let model = page(device, &core.writes).with_cycle_refused(refused);
    let tone = super::page_tone(core, device);
    let click = panel_group(ui, svgs, &model, &now, pal)
        .or_else(|| touch_group(ui, svgs, &model, &now, tone, pal))
        .or_else(|| cycle_group(ui, svgs, &model, &now, tone, pal));
    let more = super::more(ui, core, device, Place::Controls, svgs, pal);
    let Some(click) = click else {
        return more;
    };
    match click {
        Click::Write(write) => {
            ui.data_mut(|d| d.remove_temp::<bool>(key));
            Some(Intent::Write(device.id, Setting::Galaxy(write)))
        }
        Click::Refused => {
            ui.data_mut(|d| d.insert_temp(key, true));
            // The refusal is drawn on the next frame, so ask for one.
            ui.ctx().request_repaint();
            None
        }
    }
}

/// "Touch panel": the two switches.
fn panel_group(
    ui: &mut Ui,
    svgs: &mut Svgs,
    model: &ControlsPage,
    now: &Now,
    pal: &Palette,
) -> Option<Click> {
    let mut click = None;
    let retry = grp_gated(
        ui,
        TOUCH_PANEL,
        pal,
        |ui| {
            for row in &model.panel {
                if let Some(write) = switch_row(ui, svgs, row, now, pal) {
                    click = Some(Click::Write(write));
                }
            }
        },
        (&model.panel_line, model.panel_retry.is_some()),
        None,
    );
    if retry && let Some(write) = model.panel_retry {
        click = Some(Click::Write(write));
    }
    click
}

/// "Touch and hold": one row of options per earbud.
fn touch_group(
    ui: &mut Ui,
    svgs: &mut Svgs,
    model: &ControlsPage,
    now: &Now,
    tone: egui::Color32,
    pal: &Palette,
) -> Option<Click> {
    let mut click = None;
    let retry = grp_gated(
        ui,
        TOUCH_AND_HOLD,
        pal,
        |ui| {
            for side in &model.touch.sides {
                if let Some(index) = touch_row(ui, svgs, side, model, now, tone, pal)
                    && let Some(write) = model.touch.write(side.side, index)
                {
                    click = Some(Click::Write(write));
                }
            }
        },
        (&model.touch.line, model.touch.retry.is_some()),
        model.touch.note(),
    );
    if retry && let Some(write) = model.touch.retry {
        click = Some(Click::Write(write));
    }
    click
}

/// "Noise control cycle": the chips of each earbud, or the one row that says why there are none.
fn cycle_group(
    ui: &mut Ui,
    svgs: &mut Svgs,
    model: &ControlsPage,
    now: &Now,
    tone: egui::Color32,
    pal: &Palette,
) -> Option<Click> {
    let mut click = None;
    let retry = grp_gated(
        ui,
        NOISE_CYCLE,
        pal,
        |ui| match &model.cycle.body {
            CycleBody::Chips { left, right } => {
                for (side, items) in [(Side::Left, left), (Side::Right, right)] {
                    let sub = joined(model.cycle.kept(side), as_of(model.cycle.stale, now));
                    let Some(chip) = cycle_row(ui, svgs, (side, items), sub.as_deref(), tone, pal)
                    else {
                        continue;
                    };
                    match model.cycle.toggle(chip.side, chip.mode) {
                        Ok(Some(write)) => click = Some(Click::Write(write)),
                        Ok(None) => {}
                        Err(_) => click = Some(Click::Refused),
                    }
                }
            }
            CycleBody::Missing(reason) => {
                let spec = RowSpec {
                    icon: None,
                    title: CYCLE_ROW,
                    sub: Some(reason),
                    value: Some(DASH),
                    chevron: false,
                    danger: false,
                };
                row_with(ui, svgs, &spec, pal, |_| {});
            }
        },
        (&model.cycle.line, model.cycle.retry.is_some()),
        Some(model.cycle.note),
    );
    if retry && let Some(write) = model.cycle.retry {
        click = Some(Click::Write(write));
    }
    click
}

/// A switch row (mock `gSwitch`, :1029): the title, the reason under it when there is no value,
/// and the switch or "—" at the right. Returns the write a click made.
fn switch_row(
    ui: &mut Ui,
    svgs: &mut Svgs,
    row: &SwitchRow,
    now: &Now,
    pal: &Palette,
) -> Option<GalaxySetting> {
    let reason = why(&row.cell);
    let sub = joined(reason.as_deref(), as_of(row.stale, now));
    let spec = RowSpec {
        icon: None,
        title: row.title,
        sub: sub.as_deref(),
        value: reason.as_ref().map(|_| DASH),
        chevron: false,
        danger: false,
    };
    let mut clicked = false;
    row_with(ui, svgs, &spec, pal, |ui| {
        if let Cell::Value(on) = &row.cell {
            let state = if *on {
                SwitchState::On
            } else {
                SwitchState::Off
            };
            clicked = switch(ui, state, row.pending, row.enabled, pal).clicked();
        }
    });
    clicked.then_some(row.write).flatten()
}

/// One earbud's touch and hold row (mock `tRow`, :1075). Returns the option clicked.
fn touch_row(
    ui: &mut Ui,
    svgs: &mut Svgs,
    side: &TouchSide,
    model: &ControlsPage,
    now: &Now,
    tone: egui::Color32,
    pal: &Palette,
) -> Option<usize> {
    match &side.body {
        TouchBody::Shown(value) => {
            let sub = as_of(side.stale, now);
            let spec = RowSpec {
                icon: None,
                title: side.title,
                sub: sub.as_deref(),
                value: Some(value),
                chevron: false,
                danger: false,
            };
            row_with(ui, svgs, &spec, pal, |_| {});
            None
        }
        TouchBody::Missing(reason) => {
            let value = format!("{DASH} \u{b7} {reason}");
            let spec = RowSpec {
                icon: None,
                title: side.title,
                sub: None,
                value: Some(&value),
                chevron: false,
                danger: false,
            };
            row_with(ui, svgs, &spec, pal, |_| {});
            None
        }
        TouchBody::Options {
            options,
            value_line,
            note,
        } => {
            let labels: Vec<&str> = options.iter().map(|o| o.label).collect();
            let on = options.iter().position(|o| o.on);
            let pending = options.iter().position(|o| o.pending);
            let sub = joined(value_line.as_deref(), as_of(side.stale, now));
            let spec = RowSpec {
                icon: None,
                title: side.title,
                sub: sub.as_deref(),
                value: None,
                chevron: false,
                danger: false,
            };
            // The control leaves the row's title its room, so a long control wraps.
            let title_width = galley(ui, side.title, ROW_TITLE, pal.text, f32::INFINITY)
                .size()
                .x;
            let mut clicked = None;
            row_with(ui, svgs, &spec, pal, |ui| {
                ui.set_max_width((ui.available_width() - title_width - ROW_GAP).max(0.0));
                let galaxy = GalaxySeg {
                    pending,
                    tone,
                    wrap: true,
                };
                clicked = seg_galaxy(ui, &labels, on, model.touch.enabled, galaxy, pal);
            });
            if let Some(note) = note {
                let line = StatusLine {
                    text: note,
                    error: false,
                    spinning: false,
                    retry: Retry::None,
                };
                status_line_in_card(ui, &line, pal);
            }
            clicked
        }
    }
}

/// One earbud's chips (mock `cycle`, :1073). Returns the chip clicked. Each chip is named by its
/// earbud ("Left earbud: Off"), since the two earbuds' chips read alike.
fn cycle_row<'a>(
    ui: &mut Ui,
    svgs: &mut Svgs,
    (side, items): (Side, &'a [Chip]),
    sub: Option<&str>,
    tone: egui::Color32,
    pal: &Palette,
) -> Option<&'a Chip> {
    let specs: Vec<ChipSpec<'_>> = items
        .iter()
        .map(|c| ChipSpec {
            label: c.label,
            on: c.on,
            pending: c.pending,
            enabled: c.enabled,
            dot: None,
        })
        .collect();
    let title = crate::view::galaxy::controls::side_title(side);
    let spec = RowSpec {
        icon: None,
        title,
        sub,
        value: None,
        chevron: false,
        danger: false,
    };
    let title_width = galley(ui, title, ROW_TITLE, pal.text, f32::INFINITY)
        .size()
        .x;
    let mut clicked = None;
    row_with(ui, svgs, &spec, pal, |ui| {
        // The chips leave the row's title its room, so a long line of them wraps.
        ui.set_max_width((ui.available_width() - title_width - ROW_GAP).max(0.0));
        clicked = chips(ui, &specs, tone, pal);
        // `chips` ids its chips from the id the next widget of this `ui` would take (after its
        // own allocation), so that id still names them here.
        let base = ui.auto_id_with("chips");
        for (i, chip) in items.iter().enumerate() {
            ui.ctx().accesskit_node_builder(base.with(i), |node| {
                node.set_label(chip.name.clone());
            });
        }
    });
    clicked.and_then(|i| items.get(i))
}
