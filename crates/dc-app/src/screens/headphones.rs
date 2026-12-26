//! A headphones page: the hero, the link banner, "Listening mode", "More", "Forget This Device…"
//! and the footnote (Task 17, and Task 20 for Forget; design/mock/index.html `pageHeadphones`, :634-648, and `hero`, :623).
//!
//! Every value comes from the snapshot it is given. A change is returned as an
//! [`Intent::Write`] built from the value the device last confirmed, and only while the reading
//! can be written (`view::device::can_write`) and no request is outstanding.

use dc_api::works::confirmed::of_device;
use dc_api::{DeviceSnapshot, NcAsmSetting, Setting};
use dc_core::{Reading, WriteState};
use egui::{Color32, Sense, Ui, WidgetInfo, WidgetType, pos2, vec2};

use super::check::{CheckIntent, check_row};
use super::hero::{Hero, hero_card};
use super::{Intent, bluetooth_error, note_banner};
use crate::core::AppCore;
use crate::link_requests::LinkRequest;
use crate::paint::spinner::spinner;
use crate::paint::svg::{Icon, Svgs};
use crate::route::{Route, SubPage};
use crate::theme::size::{GROUP_TITLE_MARGIN_TOP, STATUS_LINE_GAP, STATUS_LINE_SPIN};
use crate::theme::text::{FOOTNOTE, STATUS_LINE};
use crate::theme::tokens::Palette;
use crate::view::device::{
    Scope, art_of, batteries as battery_views, can_write, display_name, fresh_line, link_view,
    model_label, settings_notice,
};
use crate::view::headphones::{
    DISCONNECT_SUB, DISCONNECT_TITLE, DISCONNECTING, about_more_rows, footnote as footnote_text,
    hero_is_off, hero_tone, link_banner, more_rows, offers_disconnect, sony_v2_more_rows,
};
use crate::view::labels::{ModeView, mode_block};
use crate::view::loading::{
    CONNECTING_FOOTNOTE, battery_loading, connecting_banner, connecting_first_read,
    listening_loading, more_row_loading, more_row_width,
};
use crate::view::time::Now;
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::galley;
use crate::widgets::group::{group, group_title};
use crate::widgets::modes::{ModesOutcome, modes, modes_loading};
use crate::widgets::row::{RowLoading, RowSpec, row, row_act, row_loading, row_with};
use crate::widgets::slider::RangeOutcome;

/// `.footnote` margin: top, sides (design/mock/index.html `.footnote`).
const FOOTNOTE_MARGIN: (f32, f32) = (9.0, 16.0);

/// The row's title (design/mock/index.html:647).
// derived-doc: design/mock/index.html:647, commit 2428585.
pub const FORGET_TITLE: &str = "Forget This Device\u{2026}";
/// The row's line while a forget waits for the system (G38; the mock has no such state).
pub const FORGET_PENDING: &str = "Unpairing\u{2026}";
/// The start of the row's line after the system refused a forget (G38).
pub const FORGET_REFUSED: &str = "Could not unpair:";

/// The icon colours of the "More" rows (design/mock/index.html:640-644).
const SOUND_COLOR: Color32 = Color32::from_rgb(0xe5, 0x48, 0x7a);
/// See [`SOUND_COLOR`].
const CONTROLS_COLOR: Color32 = Color32::from_rgb(0x8a, 0x5c, 0xf5);
/// See [`SOUND_COLOR`].
const ABOUT_COLOR: Color32 = Color32::from_rgb(0x8e, 0x8e, 0x93);
/// The Galaxy Noise Control row's icon colour (design/mock/index.html:1060, commit ad7aa27).
const GALAXY_NOISE_COLOR: Color32 = Color32::from_rgb(0x8a, 0x5c, 0xf5);
/// The Galaxy Ambient Sound row's icon colour (design/mock/index.html:1062, commit ad7aa27).
const GALAXY_AMBIENT_COLOR: Color32 = Color32::from_rgb(0x14, 0xa3, 0xb8);

/// Draws the screen into the page's column (see [`super`]).
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    ui.push_id(("headphones", device.id), |ui| {
        let (at, tz) = core.now();
        let now = Now { at, tz };
        hero(ui, core, device, &now, svgs, pal);
        // The Connecting page's own banner (design/mock/index.html:760, commit c447411), else
        // the link's.
        let note = connecting_banner(device)
            .or_else(|| link_banner(device, &now, Scope::Device, core.link_request(device.id)));
        let open = note.and_then(|n| note_banner(ui, core, device.id, &n, svgs, pal));
        bluetooth_error(ui, core, svgs, pal);
        let open = open.or(super::music::call_banner(ui, core, device, svgs, pal));
        // An OPPO-family model whose settings the approved page draws: those settings, More and
        // Forget, in place of the notice (design/mock/index.html `pageOppo`, G105).
        if crate::view::oppo::has_page(device) {
            let stop = super::oppo::find::banner(ui, core, device, svgs, pal);
            let write = super::oppo::show(ui, core, device, svgs, pal);
            let go = more(ui, core, device, &now, svgs, pal);
            let forget = forget(ui, core, device, svgs, pal);
            return stop.or(open).or(write).or(go).or(forget);
        }
        // A brand whose settings the page kit draws (`view::brands`).
        if crate::view::brands::has_page(device) {
            let put_right = super::buds_trial::banner(ui, core, Some(device), svgs, pal);
            let write = super::kit::show(ui, core, device, svgs, pal);
            let tried = super::buds_trial::on_page(ui, core, device, svgs, pal);
            let go = more(ui, core, device, &now, svgs, pal);
            let forget = forget(ui, core, device, svgs, pal);
            let asked = open.or(put_right).or(write).or(tried);
            return asked.or(go).or(forget);
        }
        if let Some(notice) = settings_notice(device) {
            banner(ui, BannerKind::Info, notice, "", svgs, pal);
            let music = super::music::switch_group(ui, core, device, svgs, pal);
            let go = super::soundfix::more_group(ui, core, device, svgs, pal).or(music);
            let forget = forget(ui, core, device, svgs, pal);
            footnote(ui, device, pal);
            return open.or(go).or(forget);
        }
        let intent = listening(ui, core, device, &now, svgs, pal);
        let go = more(ui, core, device, &now, svgs, pal);
        let forget = forget(ui, core, device, svgs, pal);
        if connecting_first_read(device) {
            footnote_of(ui, CONNECTING_FOOTNOTE, pal);
        } else {
            footnote(ui, device, pal);
        }
        open.or(intent).or(go).or(forget)
    })
    .inner
}

fn hero(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    now: &Now,
    svgs: &mut Svgs,
    pal: &Palette,
) {
    let hero = Hero {
        name: &display_name(device),
        model: &model_label(device),
        fresh: &fresh_line(&link_view(device), now, false),
        batteries: &battery_views(device),
        battery_line: None,
        loading: &battery_loading(device, now),
        art: art_of(device),
        tone: hero_tone(core.devices(), device),
        off: hero_is_off(device),
    };
    hero_card(ui, &hero, svgs, pal);
}

/// "Listening mode": the segments, the status line and, in Ambient, the level and voice rows.
/// Returns the write a click asks for.
fn listening(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    now: &Now,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    // A line drawn in an earlier frame is not this frame's (test seam).
    #[cfg(feature = "test-seams")]
    crate::testing::clear_mode_status(ui.ctx());
    // The read is in flight: the strip is a skeleton (design/mock/index.html:662-666, :774).
    if listening_loading(device, now) && !device.listening_modes.is_empty() {
        group_title(ui, "Listening mode", pal);
        group(ui, pal, |ui| {
            modes_loading(ui, device.listening_modes.len(), false, pal);
        });
        return None;
    }
    let refusal = core
        .write_refusal(device.id)
        .filter(|(setting, _)| matches!(setting, Setting::Listening(_)))
        .map(|(_, error)| error);
    let block = match mode_block(device, now, refusal) {
        ModeView::Block(block) => block,
        // A model without a listening mode has no such group.
        ModeView::Unsupported => return None,
        // The reading's own message, never a guessed mode (G8).
        ModeView::Unavailable(message) => {
            group_title(ui, "Listening mode", pal);
            group(ui, pal, |ui| {
                row(
                    ui,
                    svgs,
                    &RowSpec {
                        icon: None,
                        title: "Listening mode",
                        sub: Some(&message),
                        value: Some("—"),
                        chevron: false,
                        danger: false,
                    },
                    pal,
                );
            });
            return None;
        }
    };
    group_title(ui, "Listening mode", pal);
    #[cfg(feature = "test-seams")]
    crate::testing::record_mode_status(ui.ctx(), &block.status);
    let tone = hero_tone(core.devices(), device);
    let mut outcome = ModesOutcome::None;
    group(ui, pal, |ui| {
        outcome = modes(ui, &block, &display_name(device), tone, false, svgs, pal);
    });
    let (Reading::Value { value, .. }, true) = (
        &device.listening,
        can_write(device, &device.listening) && !core.write_pending(device.id),
    ) else {
        return None;
    };
    write_for(device, value, outcome)
}

/// The write a control's outcome asks for, from the confirmed value (never the requested one).
fn write_for(
    device: &DeviceSnapshot,
    state: &WriteState<NcAsmSetting>,
    outcome: ModesOutcome,
) -> Option<Intent> {
    let shown = *state.shown();
    let setting = match outcome {
        ModesOutcome::None => return None,
        ModesOutcome::Pick(mode) => NcAsmSetting { mode, ..shown },
        ModesOutcome::TryAgain => match state {
            WriteState::NotConfirmed { requested, .. } => *requested,
            WriteState::Confirmed(_) | WriteState::Pending { .. } => return None,
        },
        ModesOutcome::Voice => NcAsmSetting {
            focus_on_voice: !shown.focus_on_voice,
            ..shown
        },
        ModesOutcome::Ambient(range) => match range {
            RangeOutcome::Idle | RangeOutcome::Dragging(_) => return None,
            RangeOutcome::Released(level) => NcAsmSetting {
                ambient_level: u8::try_from(level).ok()?,
                ..shown
            },
        },
    };
    // Nothing to change: a slider let go where it was, or the mode already confirmed.
    if setting == shown && !matches!(outcome, ModesOutcome::TryAgain) {
        return None;
    }
    Some(Intent::Write(device.id, Setting::Listening(setting)))
}

/// The Microphone row's tile (design/mock/index.html `fRows`, `color: "#d9534f"`).
pub(crate) const MIC_COLOR: Color32 = Color32::from_rgb(0xd9, 0x53, 0x4f);
const MIC_ROW: &str = crate::view::microphone::ROW_TITLE;
const CONNECTION_ROW: &str = crate::view::connection::ROW_TITLE;

/// "More": the rows that open a sub page (:640-644).
fn more(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    now: &Now,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let rows = if crate::view::brands::sonyv2::has_page(device) {
        sony_v2_more_rows(device, now)
    } else if crate::view::oppo::has_page(device) || crate::view::brands::has_page(device) {
        about_more_rows(device)
    } else {
        more_rows(device)
    };
    let music = super::music::switch_group(ui, core, device, svgs, pal);
    group_title(ui, "More", pal);
    let mut go = None;
    group(ui, pal, |ui| {
        // Sound correction stands before Microphone, else before About, the last row (mock
        // `fRows`).
        let before = if rows.iter().any(|r| r.page == SubPage::Microphone) {
            SubPage::Microphone
        } else {
            SubPage::About
        };
        for more_row in &rows {
            if more_row.page == before {
                go = super::soundfix::more_row(ui, core, device, svgs, pal).or(go.take());
            }
            let (icon, color, title) = match more_row.page {
                SubPage::Sound | SubPage::GalaxySound => (Icon::Sound, SOUND_COLOR, "Sound"),
                SubPage::Controls | SubPage::GalaxyControls => {
                    (Icon::Hand, CONTROLS_COLOR, "Controls & Gestures")
                }
                SubPage::Battery => (Icon::Battery, pal.green, "Battery"),
                SubPage::About => (Icon::About, ABOUT_COLOR, "About"),
                // The More rows never list a Galaxy page: a Galaxy device's page is
                // `screens::galaxy`'s. The Galaxy arms (with the two that share a Sony icon and
                // title) give each its own from the mock (design/mock/index.html:1060-1063,
                // commit ad7aa27) and are not reached.
                SubPage::GalaxyNoise => (Icon::Nc, GALAXY_NOISE_COLOR, "Noise Control"),
                SubPage::GalaxyAmbient => (Icon::Ambient, GALAXY_AMBIENT_COLOR, "Ambient Sound"),
                SubPage::GalaxyEar => (Icon::Ear, GALAXY_AMBIENT_COLOR, "Ear Detection"),
                SubPage::Microphone => (Icon::Microphone, MIC_COLOR, MIC_ROW),
                SubPage::Connection => (Icon::Link, pal.accent, CONNECTION_ROW),
                // Never in these lists: `screens::soundfix::more_row` draws that row below.
                // The Sound page has the presets' row.
                SubPage::SoundCorrection | SubPage::SoundPresets | SubPage::TryIt => continue,
                // design/mock/index.html `pageWalk`: the hand, #8a5cf5.
                SubPage::SonyTouch => (Icon::Hand, CONTROLS_COLOR, crate::view::sony_touch::TITLE),
                SubPage::OppoTouch => (Icon::Hand, CONTROLS_COLOR, crate::view::oppo::touch::TITLE),
            };
            let codec_sub =
                (more_row.page == SubPage::Connection).then(|| core.codec_row_sub(device));
            let sub = match more_row.page {
                SubPage::Microphone => Some(core.mic_row_sub(device)),
                SubPage::Connection => codec_sub.as_deref(),
                SubPage::Sound
                | SubPage::Controls
                | SubPage::Battery
                | SubPage::About
                | SubPage::GalaxyNoise
                | SubPage::GalaxySound
                | SubPage::GalaxyAmbient
                | SubPage::GalaxyControls
                | SubPage::GalaxyEar
                | SubPage::SoundCorrection
                | SubPage::SoundPresets
                | SubPage::SonyTouch
                | SubPage::OppoTouch
                | SubPage::TryIt => more_row.sub.as_deref(),
            };
            let spec = RowSpec {
                icon: Some((icon, color)),
                title,
                sub,
                value: None,
                chevron: true,
                danger: false,
            };
            // design/mock/index.html:775-779: the line under the title is a skeleton.
            if more_row_loading(device, more_row.page, now) {
                let width = more_row_width(more_row.page);
                row_loading(ui, svgs, &spec, RowLoading::Sub(width), pal);
                continue;
            }
            if row(ui, svgs, &spec, pal).clicked() {
                go = Some(Intent::Go(Route::Sub(device.id, more_row.page)));
            }
        }
    });
    go.or(music)
}

/// "Forget This Device…", alone in a group of its own under "More" (:646-647). The group's title
/// is an empty block whose margins collapse to the 30 px above it, so only the space is drawn.
///
/// The row opens the confirmation dialog. As in the mock it is active in every link state: an
/// unpair needs no link, and the listing says the device is paired (G7). It is off while a
/// forget is outstanding or was answered Ok and the device has not left the list yet, and it
/// shows why a refused one was refused, until the link changes or the user asks again (G38).
/// Above it are find my earbuds, on a device this app rings (G142), "Check my device", and Disconnect.
fn forget(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    ui.add_space(GROUP_TITLE_MARGIN_TOP);
    let pending = core.forget_pending(device.id);
    let note = if pending {
        Some(FORGET_PENDING.to_owned())
    } else {
        core.forget_refusal(device.id)
            .map(|error| format!("{FORGET_REFUSED} {error}"))
    };
    let enabled = !pending;
    let mut clicked = false;
    let mut disconnect = None;
    let mut find = None;
    let mut told = None;
    let mut check = None;
    group(ui, pal, |ui| {
        find = super::oppo::find::row(ui, core, device, svgs, pal);
        told = super::report::row(ui, device.id, of_device(device), svgs, pal);
        check = check_row(ui, CheckIntent::Open(device.id), svgs, pal);
        disconnect = disconnect_row(ui, core, device, svgs, pal);
        let spec = RowSpec {
            icon: None,
            title: FORGET_TITLE,
            sub: note.as_deref(),
            value: None,
            chevron: false,
            danger: true,
        };
        clicked = row_act(ui, svgs, &spec, enabled, pal).clicked();
    });
    find.or(told)
        .or(check)
        .or(disconnect)
        .or((clicked && enabled).then_some(Intent::OpenForget(device.id)))
}

/// The Disconnect row (design/mock/index.html `discRow`, New features, approved 2026-12-05),
/// drawn inside the Forget group above "Forget This Device…" while the link is up. Its small
/// "Disconnect" button sends the disconnect; while it waits, a spinner and "Disconnecting…"
/// stand in its place (`fbusy`). Shared with the Galaxy page.
pub(crate) fn disconnect_row(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    if !offers_disconnect(device) {
        return None;
    }
    let waiting = core.link_request(device.id) == Some(LinkRequest::Disconnecting);
    let spec = RowSpec {
        icon: None,
        title: DISCONNECT_TITLE,
        sub: Some(DISCONNECT_SUB),
        value: None,
        chevron: false,
        danger: false,
    };
    let mut clicked = false;
    row_with(ui, svgs, &spec, pal, |ui| {
        if waiting {
            busy(ui, DISCONNECTING, pal);
            return;
        }
        let button = btn(ui, DISCONNECT_TITLE, BtnKind::Plain, true, true, pal);
        let name = format!("Disconnect {} from this computer", display_name(device));
        ui.ctx()
            .accesskit_node_builder(button.id, |node| node.set_label(name.clone()));
        clicked = button.clicked();
        button.on_hover_text(name);
    });
    clicked.then_some(Intent::Disconnect(device.id))
}

/// A spinner and a short line in place of a button (`.f-busy`: 12 px, `--text-2a`, gap 8). Shared
/// with the find my earbuds rows.
pub(crate) fn busy(ui: &mut Ui, text: &str, pal: &Palette) {
    let words = galley(ui, text, STATUS_LINE, pal.text_2a, f32::INFINITY);
    let size = vec2(
        STATUS_LINE_SPIN + STATUS_LINE_GAP + words.size().x,
        words.size().y.max(STATUS_LINE_SPIN),
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
    spinner(
        ui.painter(),
        pos2(rect.left() + STATUS_LINE_SPIN / 2.0, rect.center().y),
        pal.accent,
    );
    ui.painter().galley(
        pos2(
            rect.left() + STATUS_LINE_SPIN + STATUS_LINE_GAP,
            rect.center().y - words.size().y / 2.0,
        ),
        words,
        pal.text_2a,
    );
}

/// The footnote under the groups (`.footnote`, margin 9px 16px 0). Shared with the sub pages.
pub(crate) fn footnote(ui: &mut Ui, device: &DeviceSnapshot, pal: &Palette) {
    let Some(text) = footnote_text(device) else {
        return;
    };
    footnote_of(ui, &text, pal);
}

/// The footnote with `text` (`.footnote`, margin 9px 16px 0): the Galaxy pages' notes use it too.
pub(crate) fn footnote_of(ui: &mut Ui, text: &str, pal: &Palette) {
    let (top, side) = FOOTNOTE_MARGIN;
    ui.add_space(top);
    let wrap = ui.available_width() - 2.0 * side;
    let galley = galley(ui, text, FOOTNOTE, pal.text_2a, wrap);
    let (outer, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, galley.text()));
    ui.painter()
        .galley(outer.min + vec2(side, 0.0), galley, pal.text_2a);
}

#[cfg(test)]
mod tests {
    use dc_core::DeviceId;

    use super::*;

    fn confirmed() -> (DeviceSnapshot, WriteState<NcAsmSetting>) {
        let device = DeviceSnapshot::not_connected(DeviceId::from_bytes([2; 16]), None, None, None);
        let state = WriteState::Confirmed(NcAsmSetting {
            mode: dc_api::ListeningMode::Ambient,
            focus_on_voice: true,
            ambient_level: 12,
        });
        (device, state)
    }

    #[test]
    fn a_slider_let_go_where_it_was_sends_nothing() {
        let (device, state) = confirmed();
        let same = write_for(
            &device,
            &state,
            ModesOutcome::Ambient(RangeOutcome::Released(12)),
        );
        assert!(same.is_none(), "{same:?}");
        let moved = write_for(
            &device,
            &state,
            ModesOutcome::Ambient(RangeOutcome::Released(13)),
        );
        assert!(moved.is_some());
    }

    #[test]
    fn the_mode_already_confirmed_sends_nothing() {
        let (device, state) = confirmed();
        let again = write_for(
            &device,
            &state,
            ModesOutcome::Pick(dc_api::ListeningMode::Ambient),
        );
        assert!(again.is_none(), "{again:?}");
    }
}
