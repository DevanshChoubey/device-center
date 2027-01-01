//! Lights that follow (design/mock/live-lights.js, proposed 2027-01-01): what they follow, and which devices can.

use dc_api::desktop::ambient::NoSource;
use dc_api::live_lights::Pace;
use dc_core::DeviceId;
use dc_core::input::Colour;
use egui::{Color32, Ui};

use super::Intent;
use super::headphones::footnote_of;
use super::home::HEAD_PAD_TOP;
use super::scenes::{head, lead, spec};
use super::sony_touch::{PICK_PAD, pick_specs};
use crate::core::AppCore;
use crate::core::Follow;
use crate::core::Unkept;
use crate::paint::svg::Svgs;
use crate::theme::tokens::Palette;
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::chips::ChipSpec;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{row, row_with};
use crate::widgets::switch::{SwitchState, switch};

/// The page's head, and the row on a device's page.
pub const HEAD: &str = "Lights that follow";
/// The row's line.
pub const ROW_SUB: &str = "The colour of the screen, the sound, or colours of your own";
const LEAD: &str = "The light takes the colour of the screen, follows how loud the computer plays, or goes through \
     colours of your own. It is off until you switch it on, and off again when Device Center starts.";
const NOTE: &str = "Only lights whose change is not stored in the device follow, so its memory does not wear. The screen \
     and the sound are read only while this is on, stay on this computer and are never stored. Stopping puts the light \
     back as it was.";
const SOURCES: [(Follow, &str); 4] = [
    (Follow::Off, "Off"),
    (Follow::Screen, "The screen"),
    (Follow::Sound, "The sound"),
    (Follow::Own, "Colours of my own"),
];
/// The colours that can be chosen.
const COLOURS: [(&str, [u8; 3]); 8] = [
    ("White", [255, 255, 255]),
    ("Red", [255, 0, 0]),
    ("Orange", [255, 128, 0]),
    ("Yellow", [255, 255, 0]),
    ("Green", [0, 255, 0]),
    ("Cyan", [0, 255, 255]),
    ("Blue", [0, 0, 255]),
    ("Purple", [160, 0, 255]),
];
const NOTHING_CAN: &str = "No connected mouse or keyboard has a light that can follow";
const NOTHING_CAN_SUB: &str = "Only lights whose change is not stored in the device can.";

/// What this page asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveIntent {
    /// Follow this.
    Follow(Follow),
    /// The colour that gets louder and quieter.
    Colour(Colour),
    /// Take a colour into the sequence, or out of it.
    Toggle(Colour),
    /// How long each colour lasts.
    Pace(Pace),
    /// Whether one turns into the next.
    Fade(bool),
}

fn ask(intent: LiveIntent) -> Intent {
    Intent::Live(intent)
}

fn of([r, g, b]: [u8; 3]) -> Colour {
    Colour { r, g, b }
}

/// A group of chips under a title; the one that was clicked. `dots`: each chip is one of [`COLOURS`] and shows it.
fn chips(
    ui: &mut Ui,
    title: &str,
    labels: &[&str],
    on: impl Fn(usize) -> bool,
    dots: bool,
    pal: &Palette,
) -> Option<usize> {
    let mut clicked = None;
    group_title(ui, title, pal);
    group(ui, pal, |ui| {
        let specs: Vec<ChipSpec<'_>> = labels
            .iter()
            .enumerate()
            .map(|(i, label)| ChipSpec {
                label,
                on: on(i),
                pending: false,
                enabled: true,
                dot: COLOURS
                    .get(i)
                    .filter(|_| dots)
                    .map(|(_, [r, g, b])| Color32::from_rgb(*r, *g, *b)),
            })
            .collect();
        let names: Vec<String> = labels.iter().map(|l| format!("{title}: {l}")).collect();
        ui.push_id(title, |ui| {
            ui.add_space(PICK_PAD.1);
            clicked = pick_specs(ui, &specs, &names, pal.accent, pal);
        });
    });
    clicked
}

fn colour_at(i: usize) -> Option<Colour> {
    COLOURS.get(i).map(|(_, c)| of(*c))
}

/// The sequence of the person's own colours.
fn own(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let state = &core.live_lights;
    let mut intent = None;
    let labels: Vec<&str> = COLOURS.iter().map(|(l, _)| *l).collect();
    let chosen = &state.sequence.colours;
    let on = |i: usize| colour_at(i).is_some_and(|c| chosen.contains(&c));
    let title = "Colours, in the order you choose them";
    if let Some(c) = chips(ui, title, &labels, on, true, pal).and_then(colour_at) {
        intent = Some(ask(LiveIntent::Toggle(c)));
    }
    let paces = ["Slow", "Medium", "Fast"];
    let now = state.sequence.pace;
    let on = |i: usize| Pace::ALL.get(i) == Some(&now);
    if let Some(p) = chips(ui, "How fast", &paces, on, false, pal).and_then(|i| Pace::ALL.get(i)) {
        intent = Some(ask(LiveIntent::Pace(*p)));
    }
    group_title(ui, "Change", pal);
    let fade = state.sequence.fade;
    group(ui, pal, |ui| {
        let line = spec("Fade from one to the next", None);
        row_with(ui, svgs, &line, pal, |ui| {
            let on = if fade {
                SwitchState::On
            } else {
                SwitchState::Off
            };
            let drawn = switch(ui, on, false, true, pal);
            drawn.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, fade, "Fade")
            });
            if drawn.clicked() {
                intent = Some(ask(LiveIntent::Fade(!fade)));
            }
        });
    });
    intent
}

/// The colour that gets louder and quieter.
fn sound(ui: &mut Ui, core: &AppCore, pal: &Palette) -> Option<Intent> {
    let now = core.live_lights.colour;
    let labels: Vec<&str> = COLOURS.iter().map(|(l, _)| *l).collect();
    let on = |i: usize| colour_at(i) == Some(now);
    let clicked = chips(ui, "Colour", &labels, on, true, pal).and_then(colour_at);
    clicked.map(|c| ask(LiveIntent::Colour(c)))
}

/// Why something does not follow, above the choices.
fn banners(
    ui: &mut Ui,
    core: &AppCore,
    all: &[(DeviceId, String)],
    svgs: &mut Svgs,
    pal: &Palette,
) {
    let state = &core.live_lights;
    let follow = state.follow();
    let failed = state.failed();
    match (follow, state.no) {
        (Follow::Screen, Some(_)) => {
            banner(
                ui,
                BannerKind::Warn,
                "The screen cannot be read here.",
                "This works on Linux with X11 and on Windows.",
                svgs,
                pal,
            );
        }
        (Follow::Sound, Some(no)) => {
            banner(
                ui,
                BannerKind::Warn,
                "The sound cannot be read here.",
                match no {
                    NoSource::NoProgram => {
                        "On Linux it needs the programs parec and pactl (PulseAudio or PipeWire)."
                    }
                    NoSource::NotHere => "This works on Linux.",
                    NoSource::Sandbox => "Sound is not available in the Flatpak.",
                },
                svgs,
                pal,
            );
        }
        _ => {}
    }
    if let Some(why) = state.quiet() {
        let title = "It does not follow right now.";
        let text = format!("{why} It is tried again.");
        banner(ui, BannerKind::Warn, title, &text, svgs, pal);
    }
    if let Some(unkept) = state.unkept() {
        let (title, text) = match unkept {
            Unkept::Old => (
                "The old light could not be written down.",
                "No light follows without it. It is tried again.",
            ),
            Unkept::Colour => (
                "The colour could not be written down.",
                "The old light is kept. No further colour is sent until it can be; it is tried again.",
            ),
        };
        banner(ui, BannerKind::Warn, title, text, svgs, pal);
    }
    if follow != Follow::Off && core.lights_paused() {
        let text = "A game, a scene or the dark screen has the lights.";
        banner(ui, BannerKind::Info, "Paused.", text, svgs, pal);
    }
    for (_, name) in all.iter().filter(|(id, _)| failed.contains(id)) {
        banner(
            ui,
            BannerKind::Warn,
            &format!("{name} did not take a colour."),
            "It is left as it is now. Choose again to try once more.",
            svgs,
            pal,
        );
    }
}

/// Draws the page.
pub fn show(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let state = &core.live_lights;
    let follow = state.follow();
    ui.add_space(HEAD_PAD_TOP);
    head(ui, HEAD, pal);
    lead(ui, LEAD, pal);
    let failed = state.failed();
    let all = core.followers();
    banners(ui, core, &all, svgs, pal);
    let mut intent = None;
    let sources: Vec<&str> = SOURCES.iter().map(|(_, l)| *l).collect();
    let on = |i: usize| SOURCES.get(i).is_some_and(|s| s.0 == follow);
    if let Some(i) = chips(ui, "Follow", &sources, on, false, pal) {
        intent = SOURCES.get(i).map(|(f, _)| ask(LiveIntent::Follow(*f)));
    }
    if follow == Follow::Own {
        intent = own(ui, core, svgs, pal).or(intent);
    }
    if follow == Follow::Sound {
        intent = sound(ui, core, pal).or(intent);
    }
    group_title(ui, "Devices", pal);
    group(ui, pal, |ui| {
        if all.is_empty() {
            row(ui, svgs, &spec(NOTHING_CAN, Some(NOTHING_CAN_SUB)), pal);
        }
        for (id, name) in &all {
            let sub = if state.left(*id) {
                "Paused: its light was changed. Choose again to follow."
            } else if failed.contains(id) {
                "Did not take a colour"
            } else if follow == Follow::Off {
                "Can follow"
            } else {
                "Following"
            };
            ui.push_id(id, |ui| row(ui, svgs, &spec(name, Some(sub)), pal));
        }
    });
    footnote_of(ui, NOTE, pal);
    intent
}
