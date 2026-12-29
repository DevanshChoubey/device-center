//! One colour on all devices (design/mock/one-colour.js, approved 2026-12-25 by the coordinator, under the owner's
//! delegation), and its row on Home. What each device does and how it ended are sentences of `dc_api::one_colour`.

use dc_api::input_devices::{Colour, InputState};
use dc_api::one_colour::{
    End, Goal, Kept, Line, Losses, MayBeSame, Plan, Run, Shows, State, Wish, not_read,
    own_by_itself, plan, plan_back, what_is_kept,
};
use dc_core::DeviceId;
use egui::{Color32, Sense, Stroke, Ui, WidgetInfo, WidgetType, vec2};

use super::Intent;
use super::headphones::footnote_of;
use super::home::HEAD_PAD_TOP;
use super::input::light::{Picked, Picker};
use super::scenes::{buttons, head, lead, note_in, spec};
use crate::core::AppCore;
use crate::one_colour::{OneIntent, Step};
use crate::paint::spinner::spinner;
use crate::paint::svg::Svgs;
use crate::route::Route;
use crate::theme::text::TextSpec;
use crate::theme::tokens::Palette;
use crate::view::input::Shown;
use crate::view::time::{Now, at_phrase};
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::button::BtnKind;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};
use crate::widgets::switch::{SwitchState, switch};
use crate::widgets::{galley, square};

/// The page's head, and the row's title on Home.
pub const HEAD: &str = "One colour on all devices";
/// The row's line on Home.
pub const ROW_SUB: &str = "Sets the lights of your mice and keyboards together, or turns them off";
/// Under the head.
pub const LEAD: &str = "Sends one colour, or Off, to every connected mouse and keyboard whose lights Device Center can \
                        set. Nothing is sent until you press the button, and nothing by itself when a device connects.";
/// The group of the swatches.
pub const COLOUR: &str = "Colour";
/// Its row, before one is chosen.
pub const CHOOSE: &str = "Choose a colour, or Off";
/// The groups of devices.
pub const CAN: &str = "Can be set";
/// What each does for the colour.
pub const WILL: &str = "What will happen";
/// Those that get nothing.
pub const LEFT: &str = "Left out";
/// While it is sent, and after it.
pub const DEVICES: &str = "Devices";
/// The same for what was before, and the button.
pub const PUT_BACK: &str = "Put back";
/// Under what will happen.
pub const NOTE: &str = "A device counts only when it says that it has the colour. Colours look different from device to device.";
/// What a device can do, before a colour is chosen.
pub const BOTH: &str = "Colour and Off";
/// It has no colour to choose.
pub const ONLY_BRIGHTNESS: &str = "Only brightness";
/// Its colour is not certain.
pub const ONLY_OFF: &str = "Only Off";
/// When nothing can be set.
pub const NONE: &str = "No connected mouse or keyboard has lights that can be set here now.";
/// Reads the devices again.
pub const LOOK: &str = "Look again";
/// The button when nothing would be sent.
pub const NOTHING: &str = "Nothing to send";
/// Ends a run early.
pub const STOP: &str = "Stop after this one";
/// Under that.
pub const STOPS: &str = "A device that has its colour already keeps it. You can put it back.";
/// Of the device whose turn it is.
pub const WAITS: &str = "Waiting for it to confirm";
/// The same, before anything is sent to it.
pub const READS: &str = "Reading what it has now";
/// Of the ones after it.
pub const LATER: &str = "Its turn comes later";
/// After an end that was not all well.
pub const NOT_AGAIN: &str = "Nothing is tried again by itself.";
/// Makes a scene of it.
pub const KEEP_SCENE: &str = "Keep as a scene\u{2026}";
/// The question before a light that something else changed is put back.
pub const ELSEWHERE: (&str, &str) = (
    "A light was changed elsewhere since.",
    "Look below before you put it back.",
);
/// The same when only this is asked: what is kept under another port or connection may be of a device that is here.
pub const SAME: (&str, &str) = (
    "One of these may be a device you changed before.",
    "Turn it on only if it is the same one.",
);
/// Gives up what was kept, and the question before it.
pub const FORGET: &str = "Forget what was kept\u{2026}";
/// That question.
pub const FORGET_ASK: (&str, &str) = (
    "Forget what the lights showed before?",
    "Their lights stay as they are now, and it can never be put back.",
);
/// Does it.
pub const FORGET_NOW: &str = "Forget";
/// Does not.
pub const CANCEL: &str = "Cancel";
/// Before the time that Put back goes to.
pub const BACK_TO: &str = "Put back goes to what each device had before the first colour, read";
/// For a keyboard that was told to show its own lights again and never says whether it does.
pub const OWN_IF_NOT: &str = "If it does not show its own lights, unplug it and plug it in again.";
/// Before the names of those that are away.
pub const WHEN_BACK: &str = "It can be tried again when it is back.";

/// The dot of a colour.
const DOT: f32 = 20.0;
/// The room of the spinner.
const SPIN: f32 = 14.0;
/// The gap at the right of a row.
const GAP: f32 = 10.0;
/// `.one-mark`: 12 px, 600.
const MARK: TextSpec = TextSpec {
    size: 12.0,
    weight: 600,
    letter_spacing_em: 0.0,
    line_height: None,
};

fn ask(intent: OneIntent) -> Intent {
    Intent::OneColour(intent)
}

/// The row on Home, in a group that is open.
pub(super) fn home_row(ui: &mut Ui, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let link = RowSpec {
        chevron: true,
        ..spec(HEAD, Some(ROW_SUB))
    };
    let clicked = row(ui, svgs, &link, pal).clicked();
    clicked.then_some(Intent::Go(Route::OneColour))
}

/// Draws the page.
pub fn show(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    ui.add_space(HEAD_PAD_TOP);
    head(ui, HEAD, pal);
    if let Some(Err(error)) = core.one_colour.kept() {
        banner(ui, BannerKind::Err, &error.to_string(), "", svgs, pal);
    }
    match core.one_colour.step() {
        Step::Before => before(ui, core, svgs, pal),
        Step::AskBack => ask_back(ui, core, svgs, pal),
        Step::AskForget => ask_forget(ui, core, svgs, pal),
        Step::Sending | Step::Ended(_) => running(ui, core, svgs, pal),
    }
}

/// One mouse or keyboard before anything is sent.
struct Device<'a> {
    id: DeviceId,
    shown: &'a Shown,
    plan: Plan,
}

impl Device<'_> {
    fn name(&self) -> String {
        crate::view::input::name(self.shown)
    }

    /// Whether it is changed, as the switches stand.
    fn goes(&self, core: &AppCore) -> bool {
        matches!(&self.plan, Plan::Does(d) | Plan::Tells(d) if core.one_colour.is_on(self.id, &d.loses))
    }
}

/// Every connected device and what it does for `wish`.
fn devices<'a>(core: &'a AppCore, wish: Wish, kept: &Kept) -> Vec<Device<'a>> {
    let of = |shown: &'a Shown| {
        let id = shown.peripheral.id;
        let plan = match plan(shown, wish, kept) {
            Plan::NotRead => Plan::LeftOut(
                core.one_colour
                    .look_failed(id)
                    .map_or_else(|| "Has not been read yet".to_owned(), not_read),
            ),
            told @ (Plan::LeftOut(_) | Plan::Nothing { .. } | Plan::Does(_) | Plan::Tells(_)) => {
                told
            }
        };
        Device { id, shown, plan }
    };
    let here = core.input_devices.each().iter();
    here.filter(|s| s.state != InputState::Unplugged)
        .map(of)
        .collect()
}

fn picker(
    ui: &mut Ui,
    core: &AppCore,
    svgs: &mut Svgs,
    pal: &Palette,
    enabled: bool,
) -> Option<Intent> {
    let wish = core.one_colour.wish();
    let title = wish.map_or_else(|| CHOOSE.to_owned(), AppCore::wish_name);
    let mut picked = None;
    group_title(ui, COLOUR, pal);
    group(ui, pal, |ui| {
        row(ui, svgs, &spec(&title, None), pal);
        let swatches = Picker {
            tone: pal.accent,
            pal,
            title: "Colour",
            now: match wish {
                Some(Wish::Colour(colour)) => Some(colour),
                Some(Wish::Off) | None => None,
            },
            waits: None,
            off: Some(wish == Some(Wish::Off)),
            enabled,
        };
        picked = swatches.show(ui, egui::Id::new("dc-one-colour-own"));
    });
    picked.map(|p| {
        ask(OneIntent::Choose(match p {
            Picked::Colour(colour) => Wish::of(colour),
            Picked::Off => Wish::Off,
        }))
    })
}

/// "read at 14:31".
fn back_note(core: &AppCore) -> Option<String> {
    let kept = core.one_colour.kept()?.as_ref().ok()?;
    let (first, _) = kept.read_at()?;
    let (at, tz) = core.now();
    Some(format!("{BACK_TO} {}.", at_phrase(first, &Now { at, tz })))
}

fn before(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    lead(ui, LEAD, pal);
    if let Some((read, all)) = core.one_colour.reading() {
        let intent = picker(ui, core, svgs, pal, true);
        group_title(ui, DEVICES, pal);
        group(ui, pal, |ui| {
            let text = format!("Reading the lights of {all} devices: {read} read\u{2026}");
            let line = StatusLine {
                text: &text,
                error: false,
                spinning: true,
                retry: Retry::None,
            };
            status_line_in_card(ui, &line, pal);
        });
        return intent;
    }
    let none = Kept::default();
    let kept = core.one_colour.kept().and_then(|k| k.as_ref().ok());
    let Some(wish) = core.one_colour.wish() else {
        return choose(ui, core, kept.unwrap_or(&none), svgs, pal);
    };
    let all = devices(core, wish, kept.unwrap_or(&none));
    let mut intent = picker(ui, core, svgs, pal, true);
    let listed: Vec<&Device<'_>> = all
        .iter()
        .filter(|d| !matches!(d.plan, Plan::LeftOut(_)))
        .collect();
    if !listed.is_empty() {
        group_title(ui, WILL, pal);
        group(ui, pal, |ui| {
            for device in listed {
                intent = will(ui, core, device, svgs, pal).or(intent.take());
            }
        });
        footnote_of(ui, NOTE, pal);
    }
    let go: Vec<(DeviceId, String)> = all
        .iter()
        .filter(|d| d.goes(core))
        .map(|d| (d.id, d.name()))
        .collect();
    let label = match (go.len(), wish) {
        (0, _) => NOTHING.to_owned(),
        (n, Wish::Colour(_)) => format!("Set on {}", counted(n)),
        (n, Wish::Off) => format!("Turn off {}", counted(n)),
    };
    let send = (
        label.as_str(),
        BtnKind::Primary,
        !go.is_empty() && kept.is_some(),
    );
    intent = under(ui, core, Some(send), OneIntent::Send(go), pal).or(intent);
    left_out(ui, &all, svgs, pal);
    intent
}

/// "1 device", "3 devices".
fn counted(n: usize) -> String {
    if n == 1 {
        "1 device".to_owned()
    } else {
        format!("{n} devices")
    }
}

/// The buttons under the devices: the one that sends, Put back when there is something, and Look again.
fn under(
    ui: &mut Ui,
    core: &AppCore,
    send: Option<(&str, BtnKind, bool)>,
    does: OneIntent,
    pal: &Palette,
) -> Option<Intent> {
    let back = back_note(core);
    let mut all: Vec<((&str, BtnKind, bool), OneIntent)> = Vec::new();
    all.extend(send.map(|s| (s, does)));
    if back.is_some() {
        all.push(((PUT_BACK, BtnKind::Plain, true), OneIntent::PutBack));
    }
    all.push(((LOOK, BtnKind::Plain, true), OneIntent::Look));
    if back.is_some() {
        all.push(((FORGET, BtnKind::Plain, true), OneIntent::Forget));
    }
    let specs: Vec<_> = all.iter().map(|(s, _)| *s).collect();
    let clicked = buttons(ui, &specs, pal).map(|i| ask(all.swap_remove(i).1));
    if let Some(note) = back {
        note_in(ui, &note, pal.text_2a);
    }
    clicked
}

/// Before a colour is chosen: what each device can do.
fn choose(
    ui: &mut Ui,
    core: &AppCore,
    kept: &Kept,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let any = Wish::Colour(Colour {
        r: 255,
        g: 255,
        b: 255,
    });
    let (coloured, dark) = (devices(core, any, kept), devices(core, Wish::Off, kept));
    let can = |one: &Device<'_>, off: &Device<'_>| match (&one.plan, &off.plan) {
        (Plan::Tells(_), _) => Some(BOTH),
        (Plan::Does(d), _) if d.shows != Shows::Same => Some(BOTH),
        (Plan::Nothing { shows, .. }, _) if *shows != Shows::Same => Some(BOTH),
        (Plan::Does(_) | Plan::Nothing { .. }, _) => Some(ONLY_BRIGHTNESS),
        (
            Plan::LeftOut(_) | Plan::NotRead,
            Plan::Does(_) | Plan::Nothing { .. } | Plan::Tells(_),
        ) => Some(ONLY_OFF),
        (Plan::LeftOut(_) | Plan::NotRead, Plan::LeftOut(_) | Plan::NotRead) => None,
    };
    let rows: Vec<(String, &str)> = coloured
        .iter()
        .zip(&dark)
        .filter_map(|(one, off)| Some((one.name(), can(one, off)?)))
        .collect();
    let mut intent = None;
    if rows.is_empty() {
        left_out(ui, &dark, svgs, pal);
        lead(ui, NONE, pal);
    } else {
        intent = picker(ui, core, svgs, pal, true);
        group_title(ui, CAN, pal);
        group(ui, pal, |ui| {
            for (name, what) in &rows {
                row(ui, svgs, &spec(name, Some(what)), pal);
            }
        });
    }
    intent = under(ui, core, None, OneIntent::Look, pal).or(intent);
    if !rows.is_empty() {
        left_out(ui, &dark, svgs, pal);
    }
    intent
}

fn left_out(ui: &mut Ui, all: &[Device<'_>], svgs: &mut Svgs, pal: &Palette) {
    let left: Vec<(String, &str)> = all
        .iter()
        .filter_map(|d| match &d.plan {
            Plan::LeftOut(why) => Some((d.name(), why.as_str())),
            Plan::NotRead | Plan::Nothing { .. } | Plan::Does(_) | Plan::Tells(_) => None,
        })
        .collect();
    if left.is_empty() {
        return;
    }
    group_title(ui, LEFT, pal);
    group(ui, pal, |ui| {
        for (name, why) in &left {
            row(ui, svgs, &spec(name, Some(why)), pal);
        }
    });
}

/// The row of a device that can do something for the colour.
fn will(
    ui: &mut Ui,
    core: &AppCore,
    device: &Device<'_>,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let on = device.goes(core);
    let mut loses = Losses::default();
    let (text, shows, turns) = match &device.plan {
        Plan::Does(deed) | Plan::Tells(deed) => {
            let text = match &deed.no_way_back {
                None => deed.line.clone(),
                Some(why) if on || deed.loses.is_empty() => format!("{}. {why}", deed.line),
                Some(why) => format!("{why}, so it is left out unless you turn it on"),
            };
            loses = deed.loses.clone();
            let lost = !deed.loses.is_empty() && !on;
            (text, if lost { Shows::Same } else { deed.shows }, true)
        }
        Plan::Nothing { line, shows, .. } => (line.clone(), *shows, false),
        Plan::LeftOut(_) | Plan::NotRead => return None,
    };
    let name = device.name();
    let mut intent = None;
    row_with(ui, svgs, &spec(&name, Some(&text)), pal, |ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        if turns {
            let state = if on {
                SwitchState::On
            } else {
                SwitchState::Off
            };
            if switch(ui, state, false, true, pal).clicked() {
                intent = Some(ask(OneIntent::Turn(device.id, !on, loses)));
            }
        }
        dot(ui, shows, pal);
    });
    intent
}

/// `.one-dot`: the colour that the device will say, or a crossed ring for none.
fn dot(ui: &mut Ui, shows: Shows, pal: &Palette) {
    let (fill, label) = match shows {
        Shows::Colour(c) => (
            Color32::from_rgb(c.r, c.g, c.b),
            format!("Colour: {}", crate::view::input::colour_name(c)),
        ),
        Shows::Off => (Color32::TRANSPARENT, "Off".to_owned()),
        Shows::Same => return,
    };
    let (rect, response) = ui.allocate_exact_size(square(DOT), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, label.clone()));
    let ring = Stroke::new(1.0, pal.text_3);
    ui.painter()
        .circle(rect.center(), DOT / 2.0 - 0.5, fill, ring);
    if shows == Shows::Off {
        let far = DOT / 2.0 * std::f32::consts::FRAC_1_SQRT_2;
        let at = rect.center();
        ui.painter().line_segment(
            [at + vec2(-far, far), at + vec2(far, -far)],
            Stroke::new(1.5, pal.text_3a),
        );
    }
}

/// `.one-mark`: how it ended, in a word.
fn mark(ui: &mut Ui, text: &str, ink: Color32) {
    let text = galley(ui, text, MARK, ink, f32::INFINITY);
    let (rect, response) = ui.allocate_exact_size(text.size(), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text.text()));
    ui.painter().galley(rect.min, text, ink);
}

/// `.spin-s` at the right of a row.
fn waits(ui: &mut Ui, pal: &Palette) {
    let (rect, _) = ui.allocate_exact_size(square(SPIN), Sense::hover());
    spinner(ui.painter(), rect.center(), pal.accent);
}

/// A device while it is sent, and after it.
fn progress(ui: &mut Ui, core: &AppCore, l: &Line, goal: Goal, svgs: &mut Svgs, pal: &Palette) {
    let text = match &l.state {
        State::Waiting => LATER.to_owned(),
        State::Preparing => READS.to_owned(),
        State::Sending(_) => WAITS.to_owned(),
        State::Ended(_) => {
            let (at, tz) = core.now();
            let now = Now { at, tz };
            let time = |sent| at_phrase(sent, &now);
            l.outcome_at(goal, time).unwrap_or_default()
        }
    };
    row_with(ui, svgs, &spec(&l.name, Some(&text)), pal, |ui| {
        match &l.state {
            State::Waiting => mark(ui, "Waiting", pal.text_2a),
            State::Preparing | State::Sending(_) => waits(ui, pal),
            State::Ended(end) => {
                let ink = match end {
                    End::Confirmed => pal.green_text,
                    End::Already | End::Sent(_) | End::Stopped | End::LeftOut(_) => pal.text_2a,
                    // It may have it all the same.
                    End::NotConfirmed => pal.orange_text,
                    End::Refused(_) | End::NoAnswer | End::Unplugged => pal.red_text,
                };
                mark(ui, end.word(), ink);
            }
        }
    });
}

/// "A, B and C".
fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// What a run could not hear of these: they never say which colours they have.
fn only_told(names: &[String], goal: Goal) -> String {
    let (names, many) = (listed(names), names.len() > 1);
    match (goal, many) {
        (Goal::Set(_), false) => {
            format!("{names} can't say which colours it has, so it is only sent to it.")
        }
        (Goal::Set(_), true) => {
            format!("{names} can't say which colours they have, so it is only sent to them.")
        }
        (Goal::Back, false) => {
            format!("{names} was told to show its own lights again. It can't say whether it does.")
        }
        (Goal::Back, true) => format!(
            "{names} were told to show their own lights again. They can't say whether they do."
        ),
    }
}

/// The banner over a run that ended: its name, how many, and what was left as it is.
fn ended(ui: &mut Ui, core: &AppCore, goal: Goal, svgs: &mut Svgs, pal: &Palette) {
    let Some(run) = core.one_colour.run() else {
        return;
    };
    let (well, of) = run.count();
    let what = match goal {
        Goal::Set(wish) => AppCore::wish_name(wish),
        Goal::Back => PUT_BACK.to_owned(),
    };
    let bold = format!("{what}: {well} of {} confirmed it.", counted(of));
    let told = |l: &&Line| l.sent_at().is_some();
    let told: Vec<String> = run
        .lines()
        .iter()
        .filter(told)
        .map(|l| l.name.clone())
        .collect();
    if well.saturating_add(told.len()) < of {
        banner(ui, BannerKind::Warn, &bold, NOT_AGAIN, svgs, pal);
        return;
    }
    let rest = match goal {
        Goal::Set(_) | Goal::Back if !told.is_empty() => only_told(&told, goal),
        Goal::Back => String::new(),
        Goal::Set(wish) => {
            let same = devices(core, wish, run.kept())
                .iter()
                .filter(|d| run.lines().iter().all(|l| l.id != d.id))
                .filter(|d| {
                    matches!(
                        &d.plan,
                        Plan::Nothing {
                            shows: Shows::Same,
                            ..
                        }
                    )
                })
                .map(Device::name)
                .collect::<Vec<_>>();
            match same.len() {
                0 => String::new(),
                1 => format!("{} stayed as it was.", listed(&same)),
                _ => format!("{} stayed as they were.", listed(&same)),
            }
        }
    };
    banner(ui, BannerKind::Info, &bold, &rest, svgs, pal);
}

/// Under the buttons: what the ones that were only told go back to, and what helps if they did not.
fn told_note(run: &Run, goal: Goal) -> Option<String> {
    let told = |l: &&Line| l.sent_at().is_some();
    let told: Vec<String> = run
        .lines()
        .iter()
        .filter(told)
        .map(|l| l.name.clone())
        .collect();
    if told.is_empty() {
        return None;
    }
    Some(match goal {
        Goal::Set(_) if told.len() > 1 => {
            format!("{} go back to their own lights.", listed(&told))
        }
        Goal::Set(_) => format!("{} goes back to its own lights.", listed(&told)),
        Goal::Back => OWN_IF_NOT.to_owned(),
    })
}

fn running(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let run = core.one_colour.run()?;
    let goal = run.goal();
    let over = core.one_colour.step() != Step::Sending;
    if let Some(error) = run.kept_error() {
        banner(ui, BannerKind::Err, &error.to_string(), "", svgs, pal);
    }
    if over {
        ended(ui, core, goal, svgs, pal);
    }
    let intent = picker(ui, core, svgs, pal, over);
    let back = goal == Goal::Back;
    group_title(ui, if back { PUT_BACK } else { DEVICES }, pal);
    group(ui, pal, |ui| {
        for line in run.lines() {
            progress(ui, core, line, goal, svgs, pal);
        }
    });
    if !back {
        footnote_of(ui, NOTE, pal);
    }
    if !over {
        let later = run.lines().iter().any(|l| l.state == State::Waiting);
        let stop = buttons(ui, &[(STOP, BtnKind::Plain, later)], pal);
        if !back {
            note_in(ui, STOPS, pal.text_2a);
        }
        return stop.map(|_| ask(OneIntent::Stop)).or(intent);
    }
    let (here, away) = run.failed(core.input_devices.list());
    let again = format!("Try again on {}", counted(here.len()));
    let mut all = Vec::new();
    if !here.is_empty() {
        all.push(((again.as_str(), BtnKind::Primary, true), OneIntent::Again));
    }
    // What was left out can be put back once its reason is gone.
    let nothing_failed = here.is_empty() && away.is_empty();
    let left = |l: &Line| matches!(l.state, State::Ended(End::LeftOut(_)));
    let asks = nothing_failed || run.lines().iter().any(left);
    let kept = back_note(core).filter(|_| !back || asks);
    if kept.is_some() {
        let kind = if here.is_empty() {
            BtnKind::Primary
        } else {
            BtnKind::Plain
        };
        all.push(((PUT_BACK, kind, true), OneIntent::PutBack));
    }
    let (well, _) = run.count();
    let nobody_failed = here.is_empty() && away.is_empty() && !run.lines().iter().any(left);
    if !back && nobody_failed && well > 0 {
        all.push(((KEEP_SCENE, BtnKind::Plain, true), OneIntent::KeepScene));
    }
    let specs: Vec<_> = all.iter().map(|(s, _)| *s).collect();
    let clicked = if specs.is_empty() {
        None
    } else {
        buttons(ui, &specs, pal)
    };
    let gone: Vec<String> = run
        .lines()
        .iter()
        .filter(|l| away.contains(&l.id))
        .map(|l| format!("{} is not plugged in. {WHEN_BACK}", l.name))
        .collect();
    let note: Vec<String> = gone
        .into_iter()
        .chain(kept)
        .chain(told_note(run, goal))
        .collect();
    if !note.is_empty() {
        note_in(ui, &note.join(" "), pal.text_2a);
    }
    clicked.map(|i| ask(all.swap_remove(i).1)).or(intent)
}

/// Something else changed a light since it was kept: what would come back, and what is there now.
fn ask_back(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let (changed, same) = (core.elsewhere(), core.may_be_same());
    let (bold, rest) = if changed.is_empty() { SAME } else { ELSEWHERE };
    banner(ui, BannerKind::Warn, bold, rest, svgs, pal);
    let none = Kept::default();
    let kept = core.one_colour.kept().and_then(|k| k.as_ref().ok());
    let kept = kept.unwrap_or(&none);
    let mut intent = None;
    group_title(ui, PUT_BACK, pal);
    group(ui, pal, |ui| {
        let asked = |id| same.iter().any(|pair| pair.is == id);
        let own = kept.devices().into_iter().filter(|(id, _)| !asked(*id));
        for (id, model) in own {
            let shown = core.input_devices.get(id);
            let name = shown.map_or_else(|| model.to_owned(), |s| crate::view::input::name(s));
            let told = changed.iter().find(|(of, _)| *of == id);
            let text = told.map_or_else(
                || match shown.map(|s| plan_back(s, kept)) {
                    Some(Plan::Does(deed) | Plan::Tells(deed)) => deed.line,
                    Some(Plan::Nothing { line, .. } | Plan::LeftOut(line)) => line,
                    Some(Plan::NotRead) => "Has not been read yet".to_owned(),
                    None => own_by_itself(kept, id)
                        .unwrap_or("Is not plugged in")
                        .to_owned(),
                },
                |(_, text)| text.clone(),
            );
            row(ui, svgs, &spec(&name, Some(&text)), pal);
        }
        for pair in &same {
            intent = may_be(ui, core, pair, svgs, pal).or(intent.take());
        }
    });
    let all = [
        (PUT_BACK, BtnKind::Primary, true),
        (CANCEL, BtnKind::Plain, true),
    ];
    let clicked = buttons(ui, &all, pal);
    if let Some(note) = back_note(core) {
        note_in(ui, &note, pal.text_2a);
    }
    let clicked = clicked.map(|i| {
        ask(if i == 0 {
            OneIntent::PutBackNow
        } else {
            OneIntent::Cancel
        })
    });
    clicked.or(intent)
}

/// A device that may be one whose lights were kept under another id. Off until the person says that it is.
fn may_be(
    ui: &mut Ui,
    core: &AppCore,
    pair: &MayBeSame,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let name = crate::view::input::name(core.input_devices.get(pair.is)?);
    let on = core.one_colour.is_same(pair.was, pair.is);
    let state = if on {
        SwitchState::On
    } else {
        SwitchState::Off
    };
    let text = format!("{}. {}", pair.text, SAME.1.trim_end_matches('.'));
    let mut intent = None;
    row_with(ui, svgs, &spec(&name, Some(&text)), pal, |ui| {
        if switch(ui, state, false, true, pal).clicked() {
            intent = Some(ask(OneIntent::Same(pair.was, pair.is, !on)));
        }
    });
    intent
}

/// Before what is kept is given up: of which devices, and what each had.
fn ask_forget(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let (bold, rest) = FORGET_ASK;
    banner(ui, BannerKind::Warn, bold, rest, svgs, pal);
    if let Some(Ok(kept)) = core.one_colour.kept() {
        group_title(ui, DEVICES, pal);
        group(ui, pal, |ui| {
            for (id, model) in kept.devices() {
                let shown = core.input_devices.get(id);
                let name = shown.map_or_else(|| model.to_owned(), |s| crate::view::input::name(s));
                let what = what_is_kept(kept, id);
                row(ui, svgs, &spec(&name, Some(&what)), pal);
            }
        });
    }
    let all = [
        (FORGET_NOW, BtnKind::Red, true),
        (CANCEL, BtnKind::Plain, true),
    ];
    let clicked = buttons(ui, &all, pal);
    if let Some(note) = back_note(core) {
        note_in(ui, &note, pal.text_2a);
    }
    clicked.map(|i| {
        ask(if i == 0 {
            OneIntent::ForgetNow
        } else {
            OneIntent::Cancel
        })
    })
}
