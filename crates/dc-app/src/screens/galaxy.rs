//! A Galaxy Buds device's page (Galaxy Task 4): the hero, the link banner, "Earbuds", "Listening
//! mode", "More", "Forget This Device…" and the footnote (design/mock/index.html `pageGalaxy`,
//! :1029-1067, commit ad7aa27). What it says is `view::galaxy::page`; this file draws it.
//!
//! A change is returned as an [`Intent::Write`] built from the value the device last confirmed,
//! and only while the reading can be written and no write waits (`view::galaxy::can_change`).

use dc_api::{DeviceSnapshot, GalaxySetting, ListeningMode, NoiseControl, Setting};
use egui::{
    Align, Color32, Layout, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder,
    WidgetInfo, WidgetType, pos2, vec2,
};

use super::check::{CheckIntent, check_row};
use super::galaxy_sub::{find_banner_of, write_line};
use super::headphones::{
    FORGET_PENDING, FORGET_REFUSED, FORGET_TITLE, busy, disconnect_row, footnote_of,
};
use super::{FindIntent, Intent, bluetooth_error, note_banner};
use crate::core::AppCore;
use crate::paint::gradient::Radial;
use crate::paint::svg::{ArtStyle, Icon, Svgs, shadow_margin};
use crate::route::{Route, SubPage};
use crate::theme::color::{Mix, mix};
use crate::theme::size::{
    GROUP_TITLE_MARGIN_TOP, HERO_ART_SIZE, HERO_BORDER_RADIUS, RANGE_MARGIN, RANGE_THUMB,
    SLIDER_ROW_GAP, SLIDER_ROW_PAD_BOTTOM, SLIDER_ROW_PAD_TOP, SLIDER_ROW_PAD_X,
    STATUS_LINE_PAD_BOTTOM,
};
use crate::theme::text::{HERO_MODEL, HERO_NAME, ROW_VALUE, SLIDER_LABEL};
use crate::theme::tokens::{GALAXY_TONE, Palette};
use crate::view::device::{art_of, display_name, model_label, stop_sound_name};
use crate::view::galaxy::find::{FIND_TITLE, FindControl};
use crate::view::galaxy::page::{AmbView, AncView, GalaxyPage, HeroView, ModeGroup, page};
use crate::view::galaxy::{GalaxyStatus, WriteLine};
use crate::view::headphones::{hero_is_off, hero_tone};
use crate::view::loading::more_row_width;
use crate::view::time::Now;
use crate::widgets::battery::batteries_with;
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::fresh::fresh;
use crate::widgets::group::{group, group_title};
use crate::widgets::modes::{
    ModeStatusLine, ModesOutcome, mode_status_line, modes_galaxy, modes_loading,
};
use crate::widgets::row::{RowLoading, RowSpec, row, row_act, row_loading, row_with};
use crate::widgets::seg::{GalaxySeg, seg_galaxy};
use crate::widgets::slider::{RangeOutcome, range, slider_row_columns};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};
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

/// The Galaxy More rows' icon colours (design/mock/index.html:1059-1063, commit ad7aa27).
const NOISE_COLOR: Color32 = Color32::from_rgb(0x8a, 0x5c, 0xf5);
/// See [`NOISE_COLOR`].
const SOUND_COLOR: Color32 = Color32::from_rgb(0xe5, 0x48, 0x7a);
/// See [`NOISE_COLOR`].
const AMBIENT_COLOR: Color32 = Color32::from_rgb(0x14, 0xa3, 0xb8);
/// See [`NOISE_COLOR`].
const CONTROLS_COLOR: Color32 = Color32::from_rgb(0x8a, 0x5c, 0xf5);
/// See [`NOISE_COLOR`] (`fRows`, New features 3).
const EAR_COLOR: Color32 = Color32::from_rgb(0x14, 0xa3, 0xb8);
/// See [`NOISE_COLOR`].
const ABOUT_COLOR: Color32 = Color32::from_rgb(0x8e, 0x8e, 0x93);
/// The ambient slider's value column: `.val.wide` (design/mock/index.html:1035).
const WIDE_VALUE: f32 = 52.0;

/// Draws the screen into the page's column (see [`super`]).
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (at, tz) = core.now();
    let now = Now { at, tz };
    let view = page(device, &core.writes, &now, core.link_request(device.id))?;
    ui.push_id(("galaxy", device.id), |ui| {
        hero(ui, core, device, &view.hero, view.status, svgs, pal);
        let stop = find_banner_of(ui, core, device, svgs, pal);
        let open = view
            .banner
            .as_ref()
            .and_then(|n| note_banner(ui, core, device.id, n, svgs, pal));
        let open = stop.or(open);
        bluetooth_error(ui, core, svgs, pal);
        if view.hero.loading {
            return open.or(loading_page(ui, core, device, svgs, pal));
        }
        if view.status != GalaxyStatus::Ready {
            // The mock's `gs`: the About group and Forget only (:1076).
            super::galaxy_sub::gs_about(ui, device, false, svgs, pal);
            return open.or(forget(ui, core, device, svgs, pal));
        }
        let tone = hero_tone(core.devices(), device);
        let mut intent = None;
        earbuds(ui, &view, svgs, pal);
        if let Some(mode) = &view.mode {
            intent = listening(ui, device, mode, tone, svgs, pal);
        }
        let go = more(ui, core, device, &view, svgs, pal);
        let gone = forget(ui, core, device, svgs, pal);
        if let Some(text) = &view.footnote {
            footnote_of(ui, text, pal);
        }
        open.or(intent).or(go).or(gone)
    })
    .inner
}

/// The Connecting page below the banner (design/mock/index.html:1117-1123, commit c447411): every
/// group is a placeholder until the earbuds answer. Changes are off, so it returns no write.
fn loading_page(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    group_title(ui, "Earbuds", pal);
    group(ui, pal, |ui| {
        for title in ["Left earbud", "Right earbud"] {
            let spec = RowSpec {
                icon: None,
                title,
                sub: None,
                value: None,
                chevron: false,
                danger: false,
            };
            row_loading(ui, svgs, &spec, RowLoading::Value(EARBUD_WIDTH), pal);
        }
    });
    group_title(ui, "Listening mode", pal);
    group(ui, pal, |ui| {
        // The strip has a button for each mode the model takes (the Buds Pro: Noise Cancelling,
        // Ambient and Off, design/mock/index.html:548, :555, :570), so the placeholder has as many.
        let count = match crate::view::galaxy::offered_modes(device).len() {
            0 => GALAXY_MODE_COUNT,
            n => n,
        };
        modes_loading(ui, count, false, pal);
    });
    group_title(ui, "More", pal);
    let mut go = None;
    group(ui, pal, |ui| {
        for (page, icon, color, title) in [
            (SubPage::GalaxyNoise, Icon::Nc, NOISE_COLOR, "Noise Control"),
            (SubPage::GalaxySound, Icon::Sound, SOUND_COLOR, "Sound"),
            (
                SubPage::GalaxyAmbient,
                Icon::Ambient,
                AMBIENT_COLOR,
                "Ambient Sound",
            ),
            (
                SubPage::GalaxyControls,
                Icon::Hand,
                CONTROLS_COLOR,
                "Controls & Gestures",
            ),
        ] {
            let spec = RowSpec {
                icon: Some((icon, color)),
                title,
                sub: None,
                value: None,
                chevron: true,
                danger: false,
            };
            let width = more_row_width(page);
            row_loading(ui, svgs, &spec, RowLoading::Sub(width), pal);
        }
        go = super::soundfix::more_row(ui, core, device, svgs, pal);
    });
    super::galaxy_sub::gs_about(ui, device, true, svgs, pal);
    let gone = forget(ui, core, device, svgs, pal);
    footnote_of(ui, "Changes are off until the earbuds answer.", pal);
    go.or(gone)
}

/// The modes of a Galaxy model, for the strip placeholder before they are known.
const GALAXY_MODE_COUNT: usize = 3;

/// The width of an earbud's wear value block (`skValueRow("Left earbud", 90)`, :1120).
const EARBUD_WIDTH: f32 = 90.0;

/// "Earbuds": one row per earbud (mock :1047-1048).
fn earbuds(ui: &mut Ui, view: &GalaxyPage, svgs: &mut Svgs, pal: &Palette) {
    group_title(ui, "Earbuds", pal);
    group(ui, pal, |ui| {
        for e in &view.earbuds {
            row(
                ui,
                svgs,
                &RowSpec {
                    icon: None,
                    title: e.title,
                    sub: e.sub.as_deref(),
                    value: Some(&e.value),
                    chevron: false,
                    danger: false,
                },
                pal,
            );
        }
    });
}

fn setting(s: GalaxySetting) -> Setting {
    Setting::Galaxy(s)
}

/// The noise control a mode button sets.
fn noise_control_of(mode: ListeningMode) -> NoiseControl {
    match mode {
        ListeningMode::NoiseCancelling => NoiseControl::NoiseReduction,
        ListeningMode::Ambient => NoiseControl::Ambient,
        ListeningMode::Off => NoiseControl::Off,
        // `ADAPTIVE_SEGMENT`: no Galaxy model has Wind.
        ListeningMode::Wind => NoiseControl::Adaptive,
    }
}

/// "Listening mode": the segments and their status, then the level of the mode (mock :1076).
fn listening(
    ui: &mut Ui,
    device: &DeviceSnapshot,
    mode: &ModeGroup,
    tone: Color32,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    // A line drawn in an earlier frame is not this frame's (test seam).
    #[cfg(feature = "test-seams")]
    crate::testing::clear_mode_status(ui.ctx());
    #[cfg(feature = "test-seams")]
    crate::testing::record_mode_status(ui.ctx(), &mode.block.status);
    group_title(ui, "Listening mode", pal);
    let mut intent = None;
    let mut ask = |s: GalaxySetting| intent = Some(Intent::Write(device.id, setting(s)));
    group(ui, pal, |ui| {
        let outcome = modes_galaxy(ui, &mode.block, &display_name(device), tone, svgs, pal);
        match outcome {
            ModesOutcome::Pick(picked) => {
                ask(GalaxySetting::NoiseControl(noise_control_of(picked)));
            }
            ModesOutcome::TryAgain => {
                // `mode_retry` is `None` while the mode cannot be changed (plan :727).
                if let Some(nc) = mode.mode_retry {
                    ask(GalaxySetting::NoiseControl(nc));
                }
            }
            ModesOutcome::None | ModesOutcome::Ambient(_) | ModesOutcome::Voice => {}
        }
        // `.status-line` with no padding above it: the box of the line over it.
        if let Some(note) = &mode.adaptive_note {
            let line = ModeStatusLine {
                text: note,
                error: false,
                retry: None,
            };
            let (response, _) = mode_status_line(ui, &line, pal);
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, note));
        }
        if let Some(anc) = &mode.anc
            && let Some(level) = anc_row(ui, anc, tone, svgs, pal)
        {
            ask(GalaxySetting::AncLevel(level));
        }
        if let Some(amb) = &mode.amb {
            match amb {
                AmbView::Slider {
                    top,
                    value,
                    enabled,
                } => {
                    if let RangeOutcome::Released(v) =
                        ambient_row(ui, (*value, *top), *enabled, pal)
                        && let Ok(v) = u8::try_from(v)
                        && v != *value
                    {
                        ask(GalaxySetting::AmbientLevel(v));
                    }
                }
                AmbView::Missing(why) => missing_row(ui, "Ambient level", why, svgs, pal),
            }
        }
        if mode.anc.is_some() || mode.amb.is_some() {
            let again = write_line(ui, &mode.line, mode.line_enabled, pal);
            if !matches!(mode.line, WriteLine::None) {
                ui.add_space(STATUS_LINE_PAD_BOTTOM);
            }
            if let (true, Some(retry)) = (again, mode.line_retry) {
                ask(retry);
            }
        }
    });
    intent
}

/// The noise cancelling level under the segments: the level clicked, if it is another one.
fn anc_row(
    ui: &mut Ui,
    anc: &AncView,
    tone: Color32,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<u8> {
    let mut picked = None;
    match anc {
        AncView::Segments {
            top,
            on,
            pending,
            enabled,
        } => {
            let spec = RowSpec {
                icon: None,
                title: "Noise cancelling level",
                sub: None,
                value: None,
                chevron: false,
                danger: false,
            };
            row_with(ui, svgs, &spec, pal, |ui| {
                let galaxy = GalaxySeg {
                    pending: *pending,
                    tone,
                    wrap: false,
                };
                let names: Vec<String> = (0..=*top).map(|n| format!("Level {n}")).collect();
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                let clicked = seg_galaxy(ui, &names, *on, *enabled, galaxy, pal);
                if let Some(level) = clicked.filter(|c| Some(*c) != *on)
                    && let Ok(level) = u8::try_from(level)
                {
                    picked = Some(level);
                }
            });
        }
        AncView::Missing(why) => missing_row(ui, "Noise cancelling level", why, svgs, pal),
    }
    picked
}

/// A row with no value: "—" and the reason under the title (mock :1034, :1049).
fn missing_row(ui: &mut Ui, title: &str, why: &str, svgs: &mut Svgs, pal: &Palette) {
    row(
        ui,
        svgs,
        &RowSpec {
            icon: None,
            title,
            sub: Some(why),
            value: Some("\u{2014}"),
            chevron: false,
            danger: false,
        },
        pal,
    );
}

/// A painted text that screen readers and the test rig can name.
fn named_text(ui: &Ui, key: &str, rect: Rect, text: &str) {
    let id = ui.id().with(("dc-galaxy-text", key));
    ui.interact(rect, id, Sense::hover())
        .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
}

/// The ambient level row (`.slider-row`, mock :1035 `gSlider`): the label, the slider 0 to 3 and
/// "N of 3".
fn ambient_row(ui: &mut Ui, (level, top): (u8, u8), enabled: bool, pal: &Palette) -> RangeOutcome {
    let width = ui.available_width();
    let shown = i8::try_from(level).unwrap_or(0);
    let text = format!("{level} of {top}");
    let value = galley(ui, &text, ROW_VALUE, pal.text_2a, f32::INFINITY);
    let columns = slider_row_columns(
        width - 2.0 * SLIDER_ROW_PAD_X,
        value.size().x.max(WIDE_VALUE),
    );
    let label = galley(
        ui,
        "Ambient level",
        SLIDER_LABEL,
        pal.text_2a,
        columns.label,
    );
    let content = label.size().y.max(value.size().y);
    let (rect, _) = ui.allocate_exact_size(
        vec2(width, SLIDER_ROW_PAD_TOP + content + SLIDER_ROW_PAD_BOTTOM),
        Sense::hover(),
    );
    let middle = rect.top() + SLIDER_ROW_PAD_TOP + content / 2.0;
    let left = rect.left() + SLIDER_ROW_PAD_X;
    let right = rect.right() - SLIDER_ROW_PAD_X;
    let label_at = pos2(left, middle - label.size().y / 2.0);
    named_text(
        ui,
        "amb-label",
        Rect::from_min_size(label_at, label.size()),
        "Ambient level",
    );
    ui.painter().galley(label_at, label, pal.text_2a);
    let at = pos2(right - value.size().x, middle - value.size().y / 2.0);
    named_text(
        ui,
        "amb-value",
        Rect::from_min_size(at, value.size()),
        &text,
    );
    ui.painter().galley(at, value, pal.text_2a);
    let track_left = left + columns.label + SLIDER_ROW_GAP + RANGE_MARGIN;
    let slider = Rect::from_min_max(
        pos2(track_left, middle - RANGE_THUMB / 2.0),
        pos2(track_left + columns.track, middle + RANGE_THUMB / 2.0),
    );
    let mut track = ui.new_child(
        UiBuilder::new()
            .id_salt("galaxy-ambient")
            .max_rect(slider)
            .layout(Layout::left_to_right(Align::Center)),
    );
    range(
        &mut track,
        shown,
        0,
        i8::try_from(top).unwrap_or(0),
        false,
        enabled,
        pal,
    )
}

/// "More": the five rows that open a sub page (mock :1059-1065).
fn more(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    view: &GalaxyPage,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    group_title(ui, "More", pal);
    let mut go = None;
    group(ui, pal, |ui| {
        for r in &view.more {
            // Before Microphone (mock `fRows`).
            if r.page == crate::route::SubPage::Microphone {
                go = super::soundfix::more_row(ui, core, device, svgs, pal).or(go.take());
            }
            let (icon, color) = match r.page {
                crate::route::SubPage::GalaxyNoise => (Icon::Nc, NOISE_COLOR),
                crate::route::SubPage::GalaxySound => (Icon::Sound, SOUND_COLOR),
                crate::route::SubPage::GalaxyAmbient => (Icon::Ambient, AMBIENT_COLOR),
                crate::route::SubPage::GalaxyControls => (Icon::Hand, CONTROLS_COLOR),
                crate::route::SubPage::GalaxyEar => (Icon::Ear, EAR_COLOR),
                crate::route::SubPage::Microphone => {
                    (Icon::Microphone, super::headphones::MIC_COLOR)
                }
                crate::route::SubPage::Connection => (Icon::Link, pal.accent),
                // Never in this list: `screens::soundfix::more_row` draws that row below.
                crate::route::SubPage::SoundCorrection => continue,
                crate::route::SubPage::About
                | crate::route::SubPage::Sound
                | crate::route::SubPage::Controls
                | crate::route::SubPage::Battery
                | crate::route::SubPage::SonyTouch
                | crate::route::SubPage::OppoTouch => (Icon::About, ABOUT_COLOR),
            };
            // The Microphone and Connection rows' lines are the sound system's, read now.
            let codec_sub;
            let sub = match r.page {
                crate::route::SubPage::Microphone => core.mic_row_sub(device),
                crate::route::SubPage::Connection => {
                    codec_sub = core.codec_row_sub(device);
                    &codec_sub
                }
                crate::route::SubPage::SoundCorrection
                | crate::route::SubPage::GalaxyNoise
                | crate::route::SubPage::GalaxySound
                | crate::route::SubPage::GalaxyAmbient
                | crate::route::SubPage::GalaxyControls
                | crate::route::SubPage::GalaxyEar
                | crate::route::SubPage::About
                | crate::route::SubPage::Sound
                | crate::route::SubPage::Controls
                | crate::route::SubPage::Battery
                | crate::route::SubPage::SonyTouch
                | crate::route::SubPage::OppoTouch => &r.sub,
            };
            let spec = RowSpec {
                icon: Some((icon, color)),
                title: r.title,
                sub: Some(sub),
                value: None,
                chevron: true,
                danger: false,
            };
            let response = row(ui, svgs, &spec, pal);
            // The mode button of the same name is on this page: the row says it opens settings,
            // so each can be named on its own.
            if r.page == crate::route::SubPage::GalaxyAmbient {
                ui.ctx().accesskit_node_builder(response.id, |node| {
                    node.set_label("Ambient Sound settings");
                });
            }
            if response.clicked() {
                go = Some(Intent::Go(Route::Sub(device.id, r.page)));
            }
        }
    });
    go
}

/// The hero: the art, the name, the model, the freshness capsule and the batteries on a card
/// tinted with the device's tone (:210-235).
fn hero(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    view: &HeroView,
    st: GalaxyStatus,
    svgs: &mut Svgs,
    pal: &Palette,
) {
    ui.add_space(HERO_MARGIN_TOP);
    let off = hero_is_off(device);
    // A state that replaces the settings keeps the device's tone while a link exists (mock
    // :694: `isLiveish(d) || d.link === "unsupported"`); only a device never read is grey.
    let tone = match st {
        GalaxyStatus::Busy | GalaxyStatus::Connecting => GALAXY_TONE,
        GalaxyStatus::Ready | GalaxyStatus::Unread => hero_tone(core.devices(), device),
    };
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
    hero_text(&mut text, device, view, svgs, pal);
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
    let texture = svgs.art(ui.ctx(), art_of(device), style, ink, card, HERO_ART_SIZE);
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
fn hero_text(
    ui: &mut Ui,
    device: &DeviceSnapshot,
    view: &HeroView,
    svgs: &mut Svgs,
    pal: &Palette,
) {
    let text_width = ui.available_width();
    let name = galley(&*ui, &display_name(device), HERO_NAME, pal.text, text_width);
    let (name_rect, name_response) = ui.allocate_exact_size(name.size(), Sense::hover());
    name_response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, name.text()));
    let lift = half_leading_lift(&*ui, &display_name(device), HERO_NAME, &name);
    ui.painter()
        .galley(name_rect.min - vec2(0.0, lift), name, pal.text);
    ui.add_space(HERO_ROW_GAP + HERO_MODEL_MARGIN_TOP);
    let model = galley(
        &*ui,
        &model_label(device),
        HERO_MODEL,
        pal.text_2a,
        text_width,
    );
    let (model_rect, model_response) = ui.allocate_exact_size(model.size(), Sense::hover());
    model_response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, model.text()));
    ui.painter().galley(model_rect.min, model, pal.text_2a);
    ui.add_space(HERO_ROW_GAP);
    fresh(ui, &view.fresh, true, pal);
    ui.add_space(HERO_ROW_GAP);
    let loading = view.batteries_loading.clone();
    batteries_with(ui, &view.batteries, &loading, svgs, pal);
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

/// "Forget This Device…", alone in a group of its own under "More" (:1043). The group's title
/// is an empty block whose margins collapse to the 30 px above it, so only the space is drawn.
///
/// The row opens the confirmation dialog. As in the mock it is active in every link state: an
/// unpair needs no link, and the listing says the device is paired (G7). It is off while a
/// forget is outstanding or was answered Ok and the device has not left the list yet, and it
/// shows why a refused one was refused, until the link changes or the user asks again (G38).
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
    let mut find = None;
    let mut check = None;
    let mut disconnect = None;
    group(ui, pal, |ui| {
        find = find_row_of(ui, core, device, svgs, pal);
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

/// The "Find My Buds…" row above Disconnect (design/mock/index.html `gxFindRow`, G129): a link that
/// opens the confirmation, or the Stop button while the earbuds may ring.
fn find_row_of(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let view = core.find_row(device)?;
    let spec = RowSpec {
        icon: Some((Icon::Find, pal.orange)),
        title: FIND_TITLE,
        sub: Some(&view.sub),
        value: None,
        chevron: view.control == FindControl::Open,
        danger: false,
    };
    let mut stop = false;
    let opened = row_with(ui, svgs, &spec, pal, |ui| match view.control {
        FindControl::None | FindControl::Open => {}
        FindControl::Starting => busy(ui, "Starting\u{2026}", pal),
        FindControl::Stopping => busy(ui, "Stopping\u{2026}", pal),
        FindControl::Stop => {
            let button = btn(ui, "Stop", BtnKind::Plain, true, true, pal);
            let name = stop_sound_name(device);
            ui.ctx()
                .accesskit_node_builder(button.id, |node| node.set_label(name.clone()));
            stop = button.clicked();
            button.on_hover_text(name);
        }
    })
    .clicked();
    if let Some(text) = &view.refused {
        let line = StatusLine {
            text,
            error: true,
            spinning: false,
            retry: Retry::None,
        };
        status_line_in_card(ui, &line, pal);
    }
    if stop {
        Some(Intent::Find(FindIntent::Stop(device.id)))
    } else {
        (opened && view.control == FindControl::Open)
            .then_some(Intent::Find(FindIntent::Open(device.id)))
    }
}
