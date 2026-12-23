//! A headphones page: the hero, the link banner, "Listening mode", "More", "Forget This Device…"
//! and the footnote (Task 17, and Task 20 for Forget; design/mock/index.html `pageHeadphones`, :634-648, and `hero`, :623).
//!
//! Every value comes from the snapshot it is given. A change is returned as an
//! [`Intent::Write`] built from the value the device last confirmed, and only while the reading
//! can be written (`view::device::can_write`) and no request is outstanding.

use dc_api::{DeviceSnapshot, NcAsmSetting, Setting};
use dc_core::{Reading, WriteState};
use egui::{
    Color32, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo, WidgetType,
    pos2, vec2,
};

use super::check::{CheckIntent, check_row};
use super::{Intent, bluetooth_error, note_banner};
use crate::core::AppCore;
use crate::link_requests::LinkRequest;
use crate::paint::gradient::Radial;
use crate::paint::spinner::spinner;
use crate::paint::svg::{Art, ArtStyle, Icon, Svgs, shadow_margin};
use crate::route::{Route, SubPage};
use crate::theme::color::{Mix, mix};
use crate::theme::size::{
    GROUP_TITLE_MARGIN_TOP, HERO_ART_SIZE, HERO_BORDER_RADIUS, STATUS_LINE_GAP, STATUS_LINE_SPIN,
};
use crate::theme::text::{FOOTNOTE, HERO_MODEL, HERO_NAME, STATUS_LINE};
use crate::theme::tokens::Palette;
use crate::view::device::{
    BatteryView, FreshLine, Scope, art_of, batteries as battery_views, can_write, display_name,
    fresh_line, link_view, model_label, settings_notice,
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
use crate::widgets::battery::batteries_with;
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::fresh::fresh;
use crate::widgets::group::{group, group_title};
use crate::widgets::modes::{ModesOutcome, modes, modes_loading};
use crate::widgets::row::{RowLoading, RowSpec, row, row_act, row_loading, row_with};
use crate::widgets::slider::RangeOutcome;
use crate::widgets::{faded, galley, half_leading_lift, radius};

/// `.hero margin-top` (design/mock/index.html:208).
const HERO_MARGIN_TOP: f32 = 4.0;
/// `.hero` padding: top, sides, bottom (:208).
const HERO_PAD: (f32, f32, f32) = (30.0, 32.0, 28.0);
/// `.hero` border (:210).
const HERO_BORDER: f32 = 1.0;
/// The grid's column gap between the art and the text (:209).
const HERO_COLUMN_GAP: f32 = 30.0;
/// The grid's row gap (:209).
const HERO_ROW_GAP: f32 = 10.0;
/// `.hero-model margin-top` (:222).
const HERO_MODEL_MARGIN_TOP: f32 = -4.0;
/// `.hero.off .hero-art opacity` (:220).
const HERO_ART_OFF_OPACITY: f32 = 0.55;
/// `.hero-art` drop shadow `0 18px 30px` at 28% (:217).
const HERO_ART_SHADOW: (f32, f32, f32) = (18.0, 30.0, 0.28);
/// The dark art's card, mixed with the tone: `#0c0e16` (:217).
const HERO_ART_DARK_CARD: Color32 = Color32::from_rgb(0x0c, 0x0e, 0x16);
/// The light art's ink, mixed with the tone: `#10121a` (:218).
const HERO_ART_LIGHT_INK: Color32 = Color32::from_rgb(0x10, 0x12, 0x1a);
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
            let write = super::kit::show(ui, core, device, svgs, pal);
            let go = more(ui, core, device, &now, svgs, pal);
            let forget = forget(ui, core, device, svgs, pal);
            return open.or(write).or(go).or(forget);
        }
        if let Some(notice) = settings_notice(device) {
            banner(ui, BannerKind::Info, notice, "", svgs, pal);
            let go = super::soundfix::more_group(ui, core, device, svgs, pal);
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

/// What the hero shows.
pub(super) struct Hero<'a> {
    pub(super) name: &'a str,
    /// The line under the name.
    pub(super) model: &'a str,
    pub(super) fresh: &'a FreshLine,
    pub(super) batteries: &'a [BatteryView],
    /// A plain line in place of the batteries, for one that cannot be read.
    pub(super) battery_line: Option<&'a str>,
    /// Which batteries are still being read.
    pub(super) loading: &'a [bool],
    pub(super) art: Art,
    pub(super) tone: Color32,
    /// Its values are not current: the art is dim.
    pub(super) off: bool,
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

/// The hero: the art, the name, the model, the freshness capsule and the batteries on a card
/// tinted with the device's tone (:210-235).
pub(super) fn hero_card(ui: &mut Ui, hero: &Hero<'_>, svgs: &mut Svgs, pal: &Palette) {
    ui.add_space(HERO_MARGIN_TOP);
    let (off, tone) = (hero.off, hero.tone);
    let outer_min = ui.cursor().min;
    let width = ui.available_width();
    let (pad_top, pad_x, pad_bottom) = HERO_PAD;
    let inset = HERO_BORDER + pad_x;
    let content_left = outer_min.x + inset;
    let content_top = outer_min.y + HERO_BORDER + pad_top;
    let text_left = content_left + HERO_ART_SIZE + HERO_COLUMN_GAP;
    let text_width = (width - 2.0 * inset - HERO_ART_SIZE - HERO_COLUMN_GAP).max(0.0);
    let backdrop = ui.painter().add(Shape::Noop);

    let mut text = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_size(
                pos2(text_left, content_top),
                vec2(text_width, f32::INFINITY),
            ))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    hero_text(&mut text, hero, svgs, pal);
    let text_height = text.min_rect().height();

    let content_height = text_height.max(HERO_ART_SIZE);
    let hero_rect = Rect::from_min_max(
        outer_min,
        pos2(
            outer_min.x + width,
            content_top + content_height + pad_bottom + HERO_BORDER,
        ),
    );
    ui.allocate_rect(hero_rect, Sense::hover());
    ui.painter()
        .set(backdrop, backdrop_shape(hero_rect, tone, pal));

    let art_rect = Rect::from_min_size(
        pos2(
            content_left,
            content_top + (content_height - HERO_ART_SIZE) / 2.0,
        ),
        vec2(HERO_ART_SIZE, HERO_ART_SIZE),
    );
    let (ink, card) = if pal.is_dark() {
        (
            Color32::WHITE,
            mix(tone, 55, Mix::Color(HERO_ART_DARK_CARD)),
        )
    } else {
        (
            mix(tone, 30, Mix::Color(HERO_ART_LIGHT_INK)),
            Color32::WHITE,
        )
    };
    let style = ArtStyle::Stage {
        drop_shadow: HERO_ART_SHADOW,
    };
    let texture = svgs.art(ui.ctx(), hero.art, style, ink, card, HERO_ART_SIZE);
    let tint = if off {
        faded(Color32::WHITE, HERO_ART_OFF_OPACITY)
    } else {
        Color32::WHITE
    };
    // `overflow: hidden`: the shadow stops at the hero's edge.
    ui.painter().with_clip_rect(hero_rect).image(
        texture.id(),
        art_rect.expand(shadow_margin(style)),
        Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
        tint,
    );
}

/// The text column of the hero: the name, the model, the freshness capsule and the batteries.
fn hero_text(ui: &mut Ui, hero: &Hero<'_>, svgs: &mut Svgs, pal: &Palette) {
    let text_width = ui.available_width();
    let name = galley(&*ui, hero.name, HERO_NAME, pal.text, text_width);
    let (name_rect, name_response) = ui.allocate_exact_size(name.size(), Sense::hover());
    name_response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, name.text()));
    let lift = half_leading_lift(&*ui, hero.name, HERO_NAME, &name);
    ui.painter()
        .galley(name_rect.min - vec2(0.0, lift), name, pal.text);
    ui.add_space(HERO_ROW_GAP + HERO_MODEL_MARGIN_TOP);
    let model = galley(&*ui, hero.model, HERO_MODEL, pal.text_2a, text_width);
    let (model_rect, model_response) = ui.allocate_exact_size(model.size(), Sense::hover());
    model_response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, model.text()));
    ui.painter().galley(model_rect.min, model, pal.text_2a);
    ui.add_space(HERO_ROW_GAP);
    fresh(ui, hero.fresh, true, pal);
    ui.add_space(HERO_ROW_GAP);
    batteries_with(ui, hero.batteries, hero.loading, svgs, pal);
    if let Some(line) = hero.battery_line {
        battery_line(ui, line, svgs, pal);
    }
}

/// `.in-battline` (design/mock/inputs.js): the battery's icon and why there is no number.
fn battery_line(ui: &mut Ui, line: &str, svgs: &mut Svgs, pal: &Palette) {
    const ICON: f32 = 16.0;
    const GAP: f32 = 8.0;
    let width = ui.available_width();
    let text = galley(
        ui,
        line,
        crate::theme::text::ROW_TITLE,
        pal.text_2a,
        width - ICON - GAP,
    );
    let height = text.size().y.max(ICON);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, line));
    let icon = Rect::from_center_size(
        pos2(rect.left() + ICON / 2.0, rect.center().y),
        vec2(ICON, ICON),
    );
    crate::widgets::paint_icon(ui, svgs, Icon::Battery, pal.text_2a, icon);
    let at = pos2(icon.right() + GAP, rect.center().y - text.size().y / 2.0);
    ui.painter().galley(at, text, pal.text_2a);
}

/// The hero's background: the tone's 14% over the card, two radial glows and a border
/// (design/mock/index.html:210-214).
fn backdrop_shape(rect: Rect, tone: Color32, pal: &Palette) -> Shape {
    let clear = Color32::TRANSPARENT;
    let inner = rect.shrink(HERO_BORDER);
    let inner_radius = HERO_BORDER_RADIUS - HERO_BORDER;
    let top_left = Radial {
        w_pct: 90.0,
        h_pct: 120.0,
        at_x_pct: 0.0,
        at_y_pct: 0.0,
        stops: vec![(0.0, mix(tone, 70, Mix::Transparent)), (0.62, clear)],
    };
    let bottom_right = Radial {
        w_pct: 70.0,
        h_pct: 90.0,
        at_x_pct: 100.0,
        at_y_pct: 100.0,
        stops: vec![(0.0, mix(tone, 35, Mix::Transparent)), (0.70, clear)],
    };
    Shape::Vec(vec![
        Shape::rect_filled(
            rect,
            radius(HERO_BORDER_RADIUS),
            mix(tone, 14, Mix::Color(pal.card)),
        ),
        bottom_right.shape(inner, inner_radius),
        top_left.shape(inner, inner_radius),
        Shape::rect_stroke(
            rect,
            radius(HERO_BORDER_RADIUS),
            Stroke::new(HERO_BORDER, mix(tone, 35, Mix::Color(pal.line))),
            StrokeKind::Inside,
        ),
    ])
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
                SubPage::SoundCorrection => continue,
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
                | SubPage::SonyTouch
                | SubPage::OppoTouch => more_row.sub.as_deref(),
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
    go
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
    let mut check = None;
    group(ui, pal, |ui| {
        find = super::oppo::find::row(ui, core, device, svgs, pal);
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
    find.or(check)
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
