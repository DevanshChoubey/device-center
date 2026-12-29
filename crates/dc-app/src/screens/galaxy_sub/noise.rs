//! The Galaxy Noise Control sub page (Galaxy Task 6; mock `pageGSub` "g-noise",
//! design/mock/index.html:1078-1081, commit ad7aa27). The view model is
//! `view::galaxy::noise::page`; this draws it and turns a click into an [`Intent::Write`] built
//! from the value the earbuds last confirmed.

use dc_api::{DeviceSnapshot, GalaxySetting, Setting};
use egui::Ui;

use super::grp_gated;
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::screens::Intent;
use crate::theme::tokens::Palette;
use crate::view::galaxy::more::Place;
use crate::view::galaxy::noise::{
    EARBUDS_GROUP, FOOTNOTE, SwitchRow, TIMEOUT_SEGMENTS, TIMEOUT_TITLE, TIMEOUTS, TimeoutRow,
    VOICE_GROUP, page,
};
use crate::view::time::{Now, clock_time};
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::seg::{GalaxySeg, seg_galaxy};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};
use crate::widgets::switch::{SwitchState, switch};

/// "as of 14:29" for a value that went stale (the link dropped), or `None`.
fn as_of(stale: Option<dc_core::Timestamp>, now: &Now) -> Option<String> {
    stale.map(|at| format!("as of {}", clock_time(at, &now.tz)))
}

/// A row with a switch, or "—" and the reason it has no value (mock `gSwitch`, :1033-1036).
/// Returns whether the switch was clicked while it can be used.
pub(super) fn switch_row(
    ui: &mut Ui,
    svgs: &mut Svgs,
    m: &SwitchRow,
    now: &Now,
    pal: &Palette,
) -> bool {
    let Some(on) = m.state else {
        let spec = RowSpec {
            icon: None,
            title: m.title,
            sub: m.sub.as_deref(),
            value: Some("\u{2014}"),
            chevron: false,
            danger: false,
        };
        row(ui, svgs, &spec, pal);
        return false;
    };
    let sub = match (m.sub.as_deref(), as_of(m.stale, now)) {
        (Some(a), Some(b)) => Some(format!("{a} \u{b7} {b}")),
        (Some(a), None) => Some(a.to_owned()),
        (None, b) => b,
    };
    let spec = RowSpec {
        icon: None,
        title: m.title,
        sub: sub.as_deref(),
        value: None,
        chevron: false,
        danger: false,
    };
    let state = if on {
        SwitchState::On
    } else {
        SwitchState::Off
    };
    #[cfg(feature = "test-seams")]
    crate::testing::record_switch(
        ui.ctx(),
        crate::testing::DrawnSwitch {
            title: m.title.to_owned(),
            on,
            pending: m.pending,
            enabled: m.enabled,
        },
    );
    let mut clicked = false;
    row_with(ui, svgs, &spec, pal, |ui| {
        clicked = switch(ui, state, m.pending, m.enabled, pal).clicked();
    });
    clicked && m.enabled && !m.pending
}

/// The wait row (mock :1080): the three segments, or "—" and the reason. Returns the index of
/// the segment clicked.
fn timeout_row(
    ui: &mut Ui,
    svgs: &mut Svgs,
    m: &TimeoutRow,
    now: &Now,
    tone: egui::Color32,
    pal: &Palette,
) -> Option<usize> {
    if let Some(why) = &m.reason {
        let spec = RowSpec {
            icon: None,
            title: TIMEOUT_TITLE,
            sub: Some(why),
            value: Some("\u{2014}"),
            chevron: false,
            danger: false,
        };
        row(ui, svgs, &spec, pal);
        return None;
    }
    let sub = as_of(m.stale, now);
    let spec = RowSpec {
        icon: None,
        title: TIMEOUT_TITLE,
        sub: sub.as_deref(),
        value: None,
        chevron: false,
        danger: false,
    };
    let mut clicked = None;
    row_with(ui, svgs, &spec, pal, |ui| {
        let galaxy = GalaxySeg {
            pending: m.pending,
            tone,
            wrap: false,
        };
        clicked = seg_galaxy(ui, &TIMEOUT_SEGMENTS, m.on, m.enabled, galaxy, pal);
    });
    clicked.filter(|i| m.enabled && Some(*i) != m.on)
}

/// Draws the page into the page's column (see [`super`]).
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let model = page(device, &core.writes)?;
    let (at, tz) = core.now();
    let now = Now { at, tz };
    let tone = super::page_tone(core, device);
    let write = |setting: GalaxySetting| Intent::Write(device.id, Setting::Galaxy(setting));
    let mut intent = None;
    #[cfg(feature = "test-seams")]
    crate::testing::clear_drawn_switches(ui.ctx());
    ui.push_id(("galaxy-noise", device.id), |ui| {
        let retry = grp_gated(
            ui,
            VOICE_GROUP,
            pal,
            |ui| {
                let clicked = switch_row(ui, svgs, &model.detect, &now, pal);
                if let (true, Some(on)) = (clicked, model.detect.state) {
                    intent = Some(write(GalaxySetting::DetectConversations(!on)));
                }
                if let Some(i) = timeout_row(ui, svgs, &model.timeout, &now, tone, pal)
                    && let Some(t) = TIMEOUTS.get(i)
                {
                    intent = Some(write(GalaxySetting::ConversationTimeout(*t)));
                }
                if let Some(note) = &model.timeout.note {
                    let line = StatusLine {
                        text: note,
                        error: false,
                        spinning: false,
                        retry: Retry::None,
                    };
                    status_line_in_card(ui, &line, pal);
                }
            },
            (&model.voice_line.line, model.voice_line.retry_enabled),
            None,
        );
        if retry
            && model.voice_line.retry_enabled
            && let Some(setting) = &model.voice_line.retry
        {
            intent = Some(write(*setting));
        }
        let retry = grp_gated(
            ui,
            EARBUDS_GROUP,
            pal,
            |ui| {
                let clicked = switch_row(ui, svgs, &model.one_earbud, &now, pal);
                if let (true, Some(on)) = (clicked, model.one_earbud.state) {
                    intent = Some(write(GalaxySetting::OneEarbud(!on)));
                }
            },
            (&model.earbuds_line.line, model.earbuds_line.retry_enabled),
            Some(FOOTNOTE),
        );
        if retry
            && model.earbuds_line.retry_enabled
            && let Some(setting) = &model.earbuds_line.retry
        {
            intent = Some(write(*setting));
        }
    });
    intent.or(super::more(ui, core, device, Place::Noise, svgs, pal))
}
