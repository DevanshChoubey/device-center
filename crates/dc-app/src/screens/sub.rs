//! A sub page of a device: Sound, Controls & Gestures, Battery and About (Task 18; design/mock/
//! index.html `pageSub` :725-733, `pageSound` :705-718, titles :740, the link banner :850).
//!
//! Every value comes from the snapshot it is given, and a change is an [`Intent::Write`] built from
//! the value the device last confirmed, only while the reading can be written
//! (`view::device::can_write`) and no request is outstanding (docs/m2-mock-gaps.md G8, G22, G40).
//! A switch whose write is waiting is drawn as pending; a setting the model does not have has no
//! row; a reading in error has a row with "—" and the reason.

use dc_api::{DeviceSnapshot, Equalizer, Setting};
use dc_core::{Reading, WriteState};
use egui::{Align, Layout, Rect, Sense, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2};

use super::{Intent, bluetooth_error, note_banner};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::route::SubPage;
use crate::screens::columns;
use crate::theme::size::{
    EQ_BAND_GAP, EQ_BAND_SLIDER_HEIGHT, EQ_FREQ_LINE_HEIGHT, EQ_GAP, EQ_HEIGHT, EQ_PAD_BOTTOM,
    EQ_PAD_TOP, EQ_PAD_X, EQ_VALUE_LINE_HEIGHT, RANGE_MARGIN, RANGE_THUMB, SLIDER_ROW_GAP,
    SLIDER_ROW_PAD_BOTTOM, SLIDER_ROW_PAD_TOP, SLIDER_ROW_PAD_X,
};
use crate::theme::text::{EQ_FREQ, EQ_VALUE, FOOTNOTE, ROW_VALUE, SLIDER_LABEL};
use crate::theme::tokens::Palette;
use crate::view::device::{
    LinkView, Scope, can_write, fresh_line, link_view_for, model_label, settings_notice,
};
use crate::view::galaxy::WriteLine;
use crate::view::headphones::{eq_preset_label, link_banner};
use crate::view::sub::{
    BAND_FREQUENCIES, BAND_RANGE, BATTERY_NOTE, CLEAR_BASS, PAUSE_SUB, PAUSE_TITLE,
    PRESET_SEGMENTS, PauseRow, PowerOffView, bands_after, gain_text, pause_row, power_off_sub,
    power_off_times, power_off_toggle, power_off_view, preset_after, preset_segment, stale_since,
    taps_sub,
};
use crate::view::time::{Now, day_time};
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::galley;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::seg::seg;
use crate::widgets::slider::{RangeOutcome, range, range_of_length, slider_row_columns};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};
use crate::widgets::switch::{SwitchState, switch};

/// `.footnote` margin: top, sides (design/mock/index.html:178).
const FOOTNOTE_MARGIN: (f32, f32) = (9.0, 16.0);

/// The Sound page's footnote (design/mock/index.html:714).
const SOUND_NOTE: &str = "Values shown are the ones the headphones confirmed. A change shows as pending until they confirm it.";
/// The About page's footnote (design/mock/index.html:733).
const ABOUT_NOTE: &str = "Firmware updates are done in the maker's app for now.";
/// The line under the Speak-to-Chat title (design/mock/index.html:727).
const SPEAK_TO_CHAT_SUB: &str = "Pauses music and lets sound in when you talk";
/// The line under the DSEE title (design/mock/index.html:716).
const DSEE_SUB: &str = "Upscales compressed music";

/// What a screen needs of the app while it draws.
struct Page<'a> {
    core: &'a AppCore,
    device: &'a DeviceSnapshot,
    pal: &'a Palette,
}

/// How many groups `page` has at most, for its columns. It is the model's, not the values'.
fn groups_of(device: &DeviceSnapshot, page: SubPage) -> usize {
    fn has<T>(reading: &Reading<T>) -> usize {
        match reading {
            Reading::Value { .. } | Reading::Error(_) => 1,
            Reading::Unsupported { .. } => 0,
        }
    }
    match page {
        SubPage::Sound => has(&device.equalizer).saturating_add(has(&device.dsee)),
        SubPage::Controls | SubPage::Connection => 3,
        SubPage::Microphone
        | SubPage::SoundCorrection
        | SubPage::SonyTouch
        | SubPage::OppoTouch => 2,
        SubPage::Battery
        | SubPage::About
        | SubPage::GalaxyNoise
        | SubPage::GalaxySound
        | SubPage::GalaxyAmbient
        | SubPage::GalaxyControls
        | SubPage::GalaxyEar => 1,
    }
}

/// Draws the screen into the page's column (see [`super`]).
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    page: SubPage,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    ui.push_id(("sub", device.id, page), |ui| {
        #[cfg(feature = "test-seams")]
        crate::testing::clear_drawn_switches(ui.ctx());
        let (at, tz) = core.now();
        let now = Now { at, tz };
        columns::begin(ui, columns::Sheet::Groups(groups_of(device, page)));
        let mut above = columns::top(ui);
        // The link banner first (:850), drawn from the same view data as the device page's.
        let open = link_banner(device, &now, Scope::Sub(page), core.link_request(device.id))
            .and_then(|n| note_banner(&mut above, core, device.id, &n, svgs, pal));
        bluetooth_error(&mut above, core, svgs, pal);
        // Earbuds that may be ringing can be stopped from each of the device's pages (G142).
        let open = open.or(super::oppo::find::banner(
            &mut above, core, device, svgs, pal,
        ));
        // A device whose settings the app has no screens for has no sub page: it says so and
        // draws no control (a Sony model's pages would show values that are not its own).
        // An OPPO-family one has two pages of its own: Touch Controls and About (design/mock/
        // index.html `pageOppo`, `pageOppoTouch`, G142).
        let drawn = match page {
            SubPage::OppoTouch => crate::view::oppo::touch::has_page(device),
            SubPage::About => crate::view::oppo::has_page(device),
            // This computer's, whatever the app knows of the device's settings.
            SubPage::SoundCorrection => true,
            SubPage::Sound
            | SubPage::Controls
            | SubPage::Battery
            | SubPage::GalaxyNoise
            | SubPage::GalaxySound
            | SubPage::GalaxyAmbient
            | SubPage::GalaxyControls
            | SubPage::GalaxyEar
            | SubPage::Microphone
            | SubPage::SonyTouch
            | SubPage::Connection => false,
        };
        if !drawn && let Some(notice) = settings_notice(device) {
            banner(&mut above, BannerKind::Info, notice, "", svgs, pal);
            return open;
        }
        // G8: on a live link whose values are from an earlier one, the device page's capsule says
        // so. A sub page has no capsule: it draws the same line, from the same view data, as a
        // note, so no old value (About's firmware included) reads as current. On a link that is
        // current, a single reading still from an earlier link is marked the same way (G40).
        // A connection attempt over values kept from an earlier link is marked by `link_banner`
        // above (G41), so its arm below draws nothing more.
        let link = link_view_for(device, Scope::Sub(page));
        match link {
            LinkView::Earlier { .. } => {
                let text = fresh_line(&link, &now, false);
                banner(&mut above, BannerKind::Warn, "", &text.text, svgs, pal);
            }
            LinkView::Live { .. } | LinkView::Snapshot { .. } => {
                if let Some(since) = stale_since(page, device) {
                    let text = format!("Values from {}", day_time(since, &now));
                    banner(&mut above, BannerKind::Warn, "", &text, svgs, pal);
                }
            }
            LinkView::Lost { .. }
            | LinkView::Reconnecting { .. }
            | LinkView::NotResponding { .. }
            | LinkView::NotConnected { .. }
            | LinkView::Busy
            | LinkView::NoValues
            | LinkView::Connecting { .. } => {}
        }
        drop(above);
        let page_ctx = Page { core, device, pal };
        let intent = match page {
            SubPage::Sound => sound(ui, &page_ctx, svgs),
            SubPage::Controls => controls(ui, &page_ctx, svgs),
            SubPage::Battery => battery(ui, &page_ctx, svgs),
            SubPage::About => {
                about(ui, &page_ctx, svgs);
                None
            }
            // The shell sends a Galaxy page to `galaxy_sub::show` and redirects it on any other
            // device, so these arms are never reached.
            SubPage::GalaxyNoise
            | SubPage::GalaxySound
            | SubPage::GalaxyAmbient
            | SubPage::GalaxyControls
            | SubPage::GalaxyEar => None,
            SubPage::Microphone => crate::screens::microphone::show(ui, core, device, svgs, pal),
            SubPage::Connection => crate::screens::connection::show(ui, core, device, svgs, pal),
            SubPage::SoundCorrection => crate::screens::soundfix::show(ui, core, device, svgs, pal),
            SubPage::SonyTouch => crate::screens::sony_touch::show(ui, core, device, svgs, pal),
            SubPage::OppoTouch => crate::screens::oppo::touch::show(ui, core, device, svgs, pal),
        };
        open.or(intent)
    })
    .inner
}

// ---- Sound ----

/// "Equalizer" and "Enhancements" (:705-718).
fn sound(ui: &mut Ui, page: &Page<'_>, svgs: &mut Svgs) -> Option<Intent> {
    let (device, pal) = (page.device, page.pal);
    let mut intent = None;
    match &device.equalizer {
        Reading::Value { value, .. } => {
            let usable = can_write(device, &device.equalizer);
            let ui = &mut *columns::next(ui);
            group_title(ui, "Equalizer", pal);
            group(ui, pal, |ui| {
                intent = equalizer(ui, page, value, usable, svgs);
            });
            refusal(ui, page, |s| {
                matches!(s, Setting::EqPreset(_) | Setting::EqBands(_))
            });
            note(ui, SOUND_NOTE, pal);
        }
        Reading::Unsupported { .. } => {}
        Reading::Error(error) => {
            unreadable(ui, svgs, "Equalizer", "Equalizer", &error.to_string(), pal);
        }
    }
    let dsee = match &device.dsee {
        Reading::Value { value, .. } => {
            let usable = can_write(device, &device.dsee);
            let ui = &mut *columns::next(ui);
            group_title(ui, "Enhancements", pal);
            let mut clicked = false;
            group(ui, pal, |ui| {
                clicked = switch_row(
                    ui,
                    svgs,
                    page,
                    ("DSEE Extreme", Some(DSEE_SUB)),
                    *value.shown(),
                    matches!(value, WriteState::Pending { .. }),
                    usable,
                );
            });
            refusal(ui, page, |s| matches!(s, Setting::Dsee(_)));
            clicked.then(|| Intent::Write(device.id, Setting::Dsee(!*value.shown())))
        }
        Reading::Unsupported { .. } => None,
        Reading::Error(error) => {
            unreadable(
                ui,
                svgs,
                "Enhancements",
                "DSEE Extreme",
                &error.to_string(),
                pal,
            );
            None
        }
    };
    intent.or(dsee)
}

/// The Equalizer group: the preset, the five bands and Clear Bass.
fn equalizer(
    ui: &mut Ui,
    page: &Page<'_>,
    state: &WriteState<Equalizer>,
    usable: bool,
    svgs: &mut Svgs,
) -> Option<Intent> {
    let (device, pal) = (page.device, page.pal);
    // One request at a time (G22): while one waits, the controls are drawn disabled.
    let free = usable && !page.core.write_pending(device.id);
    let shown = state.shown();
    let mut intent = None;

    // The preset. A preset the mock's control has no segment for is named, never left unsaid (G3, G40).
    let current = preset_segment(shown.preset)
        .is_none()
        .then(|| format!("Currently {}", eq_preset_label(shown.preset)));
    let spec = RowSpec {
        icon: None,
        title: "Preset",
        sub: current.as_deref(),
        value: None,
        chevron: false,
        danger: false,
    };
    let names: Vec<&str> = PRESET_SEGMENTS.iter().map(|(name, _)| *name).collect();
    let mut picked = None;
    row_with(ui, svgs, &spec, pal, |ui| {
        picked = seg(ui, &names, preset_segment(shown.preset), free, pal);
    });
    if let Some(preset) = picked.and_then(|i| preset_after(state, i)) {
        intent = Some(Intent::Write(device.id, Setting::EqPreset(preset)));
    }

    // The five bands, 400 Hz to 16 kHz, are gains 1 to 5; Clear Bass is gain 0.
    if let Some((index, level)) = bands(ui, *shown, free, pal)
        && let Some(all) = bands_after(state, index, level)
    {
        intent = Some(Intent::Write(device.id, Setting::EqBands(all)));
    }
    if let Some(bass) = shown.bands.get(CLEAR_BASS).copied() {
        let outcome = clear_bass_row(ui, bass, free, pal);
        if let RangeOutcome::Released(level) = outcome
            && let Some(all) = bands_after(state, CLEAR_BASS, level)
        {
            intent = Some(Intent::Write(device.id, Setting::EqBands(all)));
        }
    }
    intent
}

/// The `.eq` block: five vertical sliders with the gain above and the frequency below. Returns
/// the gain index and level of a slider let go this frame.
fn bands(ui: &mut Ui, eq: Equalizer, free: bool, pal: &Palette) -> Option<(usize, i8)> {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, EQ_HEIGHT), Sense::hover());
    let count = count_f32(BAND_FREQUENCIES.len());
    let inner = width - 2.0 * EQ_PAD_X;
    let column = (inner - EQ_GAP * (count - 1.0)) / count;
    let top = rect.top() + EQ_PAD_TOP;
    let mut released = None;
    for (i, frequency) in BAND_FREQUENCIES.iter().enumerate() {
        // The gains from index 1: index 0 is Clear Bass.
        let index = i + 1;
        let gain = eq.bands.get(index).copied();
        let center = rect.left() + EQ_PAD_X + (column + EQ_GAP) * count_f32(i) + column / 2.0;
        let value = gain.and_then(gain_text).unwrap_or_default();
        let value_galley = galley(ui, &value, EQ_VALUE, pal.text, f32::INFINITY);
        let label = galley(ui, frequency, EQ_FREQ, pal.text_2a, f32::INFINITY);
        // The range input has the browser's 2 px margin and takes what the column leaves, after
        // the line boxes of the value and the frequency, which the browser makes whole pixels
        // (gap G44) and egui does not.
        let (value_height, label_height) = (EQ_VALUE_LINE_HEIGHT, EQ_FREQ_LINE_HEIGHT);
        let slider_height = (rect.bottom()
            - EQ_PAD_BOTTOM
            - top
            - value_height
            - label_height
            - 2.0 * EQ_BAND_GAP
            - 2.0 * RANGE_MARGIN)
            .min(EQ_BAND_SLIDER_HEIGHT);
        let slider_top = top + value_height + EQ_BAND_GAP + RANGE_MARGIN;
        if !value.is_empty() {
            let at = pos2(center - value_galley.size().x / 2.0, top);
            named_text(
                ui,
                ("eq-value", index),
                Rect::from_min_size(at, value_galley.size()),
                &value,
            );
            ui.painter().galley(at, value_galley, pal.text);
        }
        let slider = Rect::from_min_size(
            pos2(center - RANGE_THUMB / 2.0, slider_top),
            vec2(RANGE_THUMB, slider_height),
        );
        // A gain the slider cannot hold is not drawn as a number, and the slider is off (A1).
        let usable = free && gain.is_some_and(|g| BAND_RANGE.contains(&g));
        // A child, not a scope: a scope would move the page's cursor back up to the slider.
        let mut track = ui.new_child(
            UiBuilder::new()
                .id_salt(("eq-band", index))
                .max_rect(slider)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let outcome = range_of_length(
            &mut track,
            gain.unwrap_or(0),
            *BAND_RANGE.start(),
            *BAND_RANGE.end(),
            true,
            usable,
            slider_height,
            pal,
        );
        if let RangeOutcome::Released(level) = outcome {
            released = Some((index, level));
        }
        let at = pos2(
            center - label.size().x / 2.0,
            slider_top + slider_height + RANGE_MARGIN + EQ_BAND_GAP,
        );
        named_text(
            ui,
            ("eq-freq", index),
            Rect::from_min_size(at, label.size()),
            frequency,
        );
        ui.painter().galley(at, label, pal.text_2a);
    }
    released
}

/// The Clear Bass row (`.slider-row`, :273-275 and :712): the label, the slider and the gain.
fn clear_bass_row(ui: &mut Ui, gain: i8, free: bool, pal: &Palette) -> RangeOutcome {
    let width = ui.available_width();
    let text = gain_text(gain).unwrap_or_default();
    let value = galley(ui, &text, ROW_VALUE, pal.text_2a, f32::INFINITY);
    let columns = slider_row_columns(width - 2.0 * SLIDER_ROW_PAD_X, value.size().x);
    let label = galley(ui, "Clear Bass", SLIDER_LABEL, pal.text_2a, columns.label);
    // The thumb overflows the row: `.slider-row` is as tall as its text (design/mock/index.html:273).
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
        "clear-bass-label",
        Rect::from_min_size(label_at, label.size()),
        "Clear Bass",
    );
    ui.painter().galley(label_at, label, pal.text_2a);
    if !text.is_empty() {
        let at = pos2(right - value.size().x, middle - value.size().y / 2.0);
        named_text(
            ui,
            "clear-bass-value",
            Rect::from_min_size(at, value.size()),
            &text,
        );
        ui.painter().galley(at, value, pal.text_2a);
    }
    // The browser's flex layout shrinks the label, the track and the value box to fit; the track
    // has the range input's own 2 px margin.
    let track_left = left + columns.label + SLIDER_ROW_GAP + RANGE_MARGIN;
    let slider = Rect::from_min_max(
        pos2(track_left, middle - RANGE_THUMB / 2.0),
        pos2(track_left + columns.track, middle + RANGE_THUMB / 2.0),
    );
    let usable = free && BAND_RANGE.contains(&gain);
    let mut track = ui.new_child(
        UiBuilder::new()
            .id_salt("clear-bass")
            .max_rect(slider)
            .layout(Layout::left_to_right(Align::Center)),
    );
    range(
        &mut track,
        gain,
        *BAND_RANGE.start(),
        *BAND_RANGE.end(),
        false,
        usable,
        pal,
    )
}

// ---- Controls, Battery, About ----

/// "Controls & Gestures": the touch panel (:726-728), then "Wearing" and "Taps and swipes". The
/// mock's Touch and hold and Quick Attention rows are not in the snapshot (G4).
fn controls(ui: &mut Ui, page: &Page<'_>, svgs: &mut Svgs) -> Option<Intent> {
    let touch = touch_panel(ui, page, svgs);
    let wearing = wearing(ui, page, svgs);
    touch.or(wearing)
}

/// "Touch panel": the Speak-to-Chat row (:727).
fn touch_panel(ui: &mut Ui, page: &Page<'_>, svgs: &mut Svgs) -> Option<Intent> {
    let (device, pal) = (page.device, page.pal);
    match &device.speak_to_chat {
        Reading::Value { value, .. } => {
            let usable = can_write(device, &device.speak_to_chat);
            let ui = &mut *columns::next(ui);
            group_title(ui, "Touch panel", pal);
            let mut clicked = false;
            group(ui, pal, |ui| {
                clicked = switch_row(
                    ui,
                    svgs,
                    page,
                    ("Speak-to-Chat", Some(SPEAK_TO_CHAT_SUB)),
                    *value.shown(),
                    matches!(value, WriteState::Pending { .. }),
                    usable,
                );
            });
            refusal(ui, page, |s| matches!(s, Setting::SpeakToChat(_)));
            clicked.then(|| Intent::Write(device.id, Setting::SpeakToChat(!*value.shown())))
        }
        Reading::Unsupported { .. } => None,
        Reading::Error(error) => {
            unreadable(
                ui,
                svgs,
                "Touch panel",
                "Speak-to-Chat",
                &error.to_string(),
                pal,
            );
            None
        }
    }
}

/// "Wearing": the headphones' own pause when taken off, then "Taps and swipes", which the app
/// cannot change yet (design/mock/index.html `pageSub` "controls", approved by the coordinator
/// 2026-12-05). A model without the setting has neither group.
fn wearing(ui: &mut Ui, page: &Page<'_>, svgs: &mut Svgs) -> Option<Intent> {
    let (device, pal) = (page.device, page.pal);
    let refused = page
        .core
        .write_refusal(device.id)
        .filter(|(s, _)| matches!(s, Setting::PauseWhenTakenOff(_)))
        .map(|(_, e)| e);
    let row = pause_row(device, refused)?;
    let mut intent = None;
    match &row {
        PauseRow::Switch {
            on,
            pending,
            line,
            retry,
        } => {
            let ui = &mut *columns::next(ui);
            group_title(ui, "Wearing", pal);
            let mut clicked = false;
            let mut again = false;
            group(ui, pal, |ui| {
                clicked = switch_row(
                    ui,
                    svgs,
                    page,
                    (PAUSE_TITLE, Some(PAUSE_SUB)),
                    *on,
                    *pending,
                    true,
                );
                again = pause_line(ui, line, !page.core.write_pending(device.id), pal);
            });
            if clicked {
                intent = Some(Intent::Write(device.id, Setting::PauseWhenTakenOff(!*on)));
            } else if again {
                intent = retry.map(|s| Intent::Write(device.id, s));
            }
        }
        PauseRow::LastKnown(on) => {
            let sub = format!("Last known: {}", if *on { "on" } else { "off" });
            unreadable(ui, svgs, "Wearing", PAUSE_TITLE, &sub, pal);
        }
        PauseRow::Unreadable(why) => unreadable(ui, svgs, "Wearing", PAUSE_TITLE, why, pal),
    }
    unreadable(
        ui,
        svgs,
        "Taps and swipes",
        "Change what taps and swipes do",
        &taps_sub(device),
        pal,
    );
    intent
}

/// The line under the pause row, inside its card (mock `fmsg` in the group). Returns whether "Try
/// again" was clicked; it is drawn disabled while any write waits (G22).
fn pause_line(ui: &mut Ui, line: &WriteLine, free: bool, pal: &Palette) -> bool {
    let (text, error, spinning, retry) = match line {
        WriteLine::None => return false,
        WriteLine::Waiting(text) => (text, false, true, Retry::None),
        WriteLine::NotConfirmed { text } => {
            (text, true, false, if free { Retry::On } else { Retry::Off })
        }
        WriteLine::Refused(text) => (text, true, false, Retry::None),
        WriteLine::NotOffered(text) => (text, false, false, Retry::None),
    };
    let line = StatusLine {
        text,
        error,
        spinning,
        retry,
    };
    status_line_in_card(ui, &line, pal)
}

/// "Battery": the Auto power off row and its footnote (:729-731). Charging notifications is M4
/// (G13). A model with a timer has its times as chips (G150).
fn battery(ui: &mut Ui, page: &Page<'_>, svgs: &mut Svgs) -> Option<Intent> {
    let (device, pal) = (page.device, page.pal);
    let (at, tz) = page.core.now();
    if let Some(times) = power_off_times(device, &page.core.writes, &Now { at, tz }) {
        return super::kit::draw(ui, page.core, device, &times, svgs, pal);
    }
    match &device.auto_power_off {
        Reading::Value { value, .. } => {
            let confirmed = *value.shown();
            let view = power_off_view(confirmed);
            let toggle = power_off_toggle(confirmed);
            // A timer is shown as it is and cannot be changed from a switch (G40).
            let usable = can_write(device, &device.auto_power_off) && toggle.is_some();
            let sub = power_off_sub(view);
            group_title(ui, "Battery", pal);
            let mut clicked = false;
            group(ui, pal, |ui| {
                clicked = switch_row(
                    ui,
                    svgs,
                    page,
                    ("Auto power off", Some(&sub)),
                    match view {
                        PowerOffView::Off => false,
                        PowerOffView::WhenTakenOff | PowerOffView::Timed(_) => true,
                    },
                    matches!(value, WriteState::Pending { .. }),
                    usable,
                );
            });
            refusal(ui, page, |s| matches!(s, Setting::AutoPowerOff(_)));
            note(ui, BATTERY_NOTE, pal);
            toggle
                .filter(|_| clicked)
                .map(|next| Intent::Write(device.id, Setting::AutoPowerOff(next)))
        }
        Reading::Unsupported { .. } => None,
        Reading::Error(error) => {
            unreadable(
                ui,
                svgs,
                "Battery",
                "Auto power off",
                &error.to_string(),
                pal,
            );
            None
        }
    }
}

/// "About": Model and Firmware and the footnote (:733). Serial number and Support status are G4.
fn about(ui: &mut Ui, page: &Page<'_>, svgs: &mut Svgs) {
    let (device, pal) = (page.device, page.pal);
    group_title(ui, "About", pal);
    group(ui, pal, |ui| {
        let model = model_label(device);
        let plain = |title, value| RowSpec {
            icon: None,
            title,
            sub: None,
            value,
            chevron: false,
            danger: false,
        };
        row(ui, svgs, &plain("Model", Some(&model)), pal);
        match &device.firmware {
            Reading::Value { value, .. } => {
                row(ui, svgs, &plain("Firmware", Some(value)), pal);
            }
            Reading::Unsupported { .. } => {}
            Reading::Error(error) => {
                let message = error.to_string();
                let spec = RowSpec {
                    sub: Some(&message),
                    ..plain("Firmware", Some("—"))
                };
                row(ui, svgs, &spec, pal);
            }
        }
    });
    note(ui, ABOUT_NOTE, pal);
}

// ---- Shared ----

/// A row with a switch, `.row.noicon` with the title, an optional line and the switch. The switch
/// is shown at `on` (what the device confirmed) and as waiting while `pending`; it reports a
/// click only while the reading is `usable` and no request is outstanding (else it is drawn
/// disabled). Returns whether it was clicked.
fn switch_row(
    ui: &mut Ui,
    svgs: &mut Svgs,
    page: &Page<'_>,
    (title, sub): (&str, Option<&str>),
    on: bool,
    pending: bool,
    usable: bool,
) -> bool {
    let spec = RowSpec {
        icon: None,
        title,
        sub,
        value: None,
        chevron: false,
        danger: false,
    };
    let state = if on {
        SwitchState::On
    } else {
        SwitchState::Off
    };
    // One write at a time (G22): while any write waits, the switch is drawn disabled (the one
    // that waits keeps its pending look), not enabled with a click that is dropped.
    let free = usable && !page.core.write_pending(page.device.id);
    #[cfg(feature = "test-seams")]
    crate::testing::record_switch(
        ui.ctx(),
        crate::testing::DrawnSwitch {
            title: title.to_owned(),
            on,
            pending,
            enabled: free,
        },
    );
    let mut clicked = false;
    row_with(ui, svgs, &spec, page.pal, |ui| {
        clicked = switch(ui, state, pending, free, page.pal).clicked();
    });
    clicked && free
}

/// A group with one row for a reading in error: "—" and the reason (G8).
fn unreadable(
    ui: &mut Ui,
    svgs: &mut Svgs,
    group_name: &str,
    title: &str,
    message: &str,
    pal: &Palette,
) {
    let ui = &mut *columns::next(ui);
    group_title(ui, group_name, pal);
    group(ui, pal, |ui| {
        row(
            ui,
            svgs,
            &RowSpec {
                icon: None,
                title,
                sub: Some(message),
                value: Some("—"),
                chevron: false,
                danger: false,
            },
            pal,
        );
    });
}

/// A footnote under a group (`.footnote`, margin 9px 16px 0, :178) with the page's own text.
fn note(ui: &mut Ui, text: &str, pal: &Palette) {
    text_block(ui, text, pal.text_2a);
}

/// The line a refused request shows, under the group of the setting it was for, in the error ink
/// (G8, G40). It stays until the link changes or the next request replaces it, which the app
/// handles (`AppCore::write_refusal`).
fn refusal(ui: &mut Ui, page: &Page<'_>, mine: impl Fn(&Setting) -> bool) {
    if let Some((setting, error)) = page.core.write_refusal(page.device.id)
        && mine(setting)
    {
        text_block(
            ui,
            &crate::view::kit::sentence(&error.to_string()),
            page.pal.red_text,
        );
    }
}

/// A block of `.footnote` text in `ink`.
fn text_block(ui: &mut Ui, text: &str, ink: egui::Color32) {
    let (top, side) = FOOTNOTE_MARGIN;
    ui.add_space(top);
    let wrap = ui.available_width() - 2.0 * side;
    let galley = galley(ui, text, FOOTNOTE, ink, wrap);
    let (outer, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, galley.text()));
    ui.painter()
        .galley(outer.min + vec2(side, 0.0), galley, ink);
}

/// Names text that is painted at `rect`, so assistive tools (and tests) can read it.
fn named_text(ui: &mut Ui, key: impl std::hash::Hash + std::fmt::Debug, rect: Rect, text: &str) {
    let id = ui.id().with(("dc-sub-text", key));
    ui.interact(rect, id, Sense::hover())
        .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
}

/// A small count as a float, for layout.
fn count_f32(n: usize) -> f32 {
    u8::try_from(n).map_or(f32::MAX, f32::from)
}
