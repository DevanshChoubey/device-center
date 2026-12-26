//! The pages of the macros that a mouse stores (design/mock/macros.js, approved 2026-12-25 by the coordinator, under the
//! owner's delegation): all of them, one, and a new one. The kind "Macros" on the page of the buttons is at the end.

use dc_api::input_devices::{KeyPosition, MACRO_NAME, MOST_TIMES, MOST_WAIT_MS, MacroId};
use egui::{Align, Color32, FontId, Sense, TextEdit, Ui, WidgetInfo, WidgetType, pos2, vec2};

use super::{Page, both, notice, opened_key, plain, recorder};
use crate::core::AppCore;
use crate::input_macros::{MacroIntent, next_wait};
use crate::paint::svg::Svgs;
use crate::route::{InputSub, Route};
use crate::screens::Intent;
use crate::screens::headphones::footnote_of;
use crate::screens::home::HEAD_PAD_TOP;
use crate::screens::scenes::{buttons, head, lead};
use crate::screens::sony_touch::{note_line, pick_specs};
use crate::theme::text::{ROW_TITLE, ROW_VALUE};
use crate::theme::tokens::Palette;
use crate::view::headset::Banner;
use crate::view::input::macros::{
    self, HEAD, KIND, Line, MacrosPage, MacrosView, NewView, OneAct, OneView, READING, SHORT,
    StepLine, Storing, WORKS, seconds,
};
use crate::view::input::{ChosenKey, MacroChips, Shown};
use crate::view::time::Now;
use crate::widgets::banner::{BannerButton, BannerKind, banner_with_actions};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::chips::ChipSpec;
use crate::widgets::group::{group, group_title};
use crate::widgets::kbd::kbd;
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::seg::seg;
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};
use crate::widgets::{focus, galley};

/// The head of the page where one is made.
const NEW: &str = "New macro";
const AGAIN: &str = "Try again";
const DELETE: &str = "Delete\u{2026}";
const HIDE: &str = "Hide this entry";
const TO_MACROS: &str = "Go to Macros";
/// `.mac-old`: from "Values from 14:05." to the card below it.
const OLD_GAP: f32 = 12.0;
/// `.scn-name`.
const FIELD: egui::Vec2 = vec2(260.0, 30.0);
/// `.mac-step .row-value`.
const STEP_VALUE: f32 = 46.0;
/// `.mac-rec i`.
const DOT: f32 = 10.0;

/// Draws the page of all macros.
pub fn all(
    ui: &mut Ui,
    core: &AppCore,
    device: &Shown,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (at, tz) = core.now();
    let now = Now { at, tz };
    let (id, hub) = (device.peripheral.id, &core.input_devices);
    let ask = |intent| Intent::Macro(id, intent);
    ui.add_space(HEAD_PAD_TOP);
    head(ui, HEAD, pal);
    if let Some(note) = crate::view::input::keys_banner(device, &now) {
        notice(ui, &note, svgs, pal);
    }
    let read = hub.macros_read_ended(id).filter(|_| !hub.reads_macros(id));
    match macros::macros_page(device, read, hub.ask_macros(id), &now) {
        MacrosPage::Nothing => None,
        MacrosPage::Loading => {
            group(ui, pal, |ui| waiting(ui, READING, pal));
            None
        }
        MacrosPage::Notice(note, again) => {
            said(ui, &note, again.then_some(AGAIN), svgs, pal).then(|| ask(MacroIntent::ReadAgain))
        }
        MacrosPage::Shown(view) => {
            let again = view
                .unread
                .as_ref()
                .is_some_and(|note| said(ui, note, Some(AGAIN), svgs, pal));
            let go = list(ui, &view, svgs, pal);
            let go = go.map(|sub| Intent::Go(Route::Input(id, sub)));
            go.or(again.then(|| ask(MacroIntent::ReadAgain)))
        }
    }
}

fn list(ui: &mut Ui, view: &MacrosView, svgs: &mut Svgs, pal: &Palette) -> Option<InputSub> {
    let mut go = None;
    if let Some(note) = &view.said {
        said(ui, note, None, svgs, pal);
    }
    lead(ui, WORKS, pal);
    if let Some(old) = &view.old {
        footnote_of(ui, old, pal);
        ui.add_space(OLD_GAP);
    }
    group(ui, pal, |ui| {
        let sub = "To store a macro, choose its button there, then Macros";
        if link(ui, svgs, "What each button does", sub, pal) {
            go = Some(InputSub::Keys);
        }
    });
    if !view.stored.is_empty() {
        group_title(ui, "Stored by Device Center", pal);
        group(ui, pal, |ui| {
            for (id, line) in &view.stored {
                if draw_line(ui, svgs, line, true, pal) {
                    go = Some(InputSub::Macro(*id));
                }
            }
        });
    }
    group_title(ui, "In this mouse", pal);
    group(ui, pal, |ui| {
        draw_line(ui, svgs, &view.others, false, pal);
        draw_line(ui, svgs, &view.room, false, pal);
    });
    footnote_of(ui, SHORT, pal);
    go
}

/// Draws the page of one macro.
pub fn one(
    ui: &mut Ui,
    core: &AppCore,
    device: &Shown,
    which: MacroId,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (at, tz) = core.now();
    let now = Now { at, tz };
    let id = device.peripheral.id;
    let hub = &core.input_devices;
    let read = hub.macros_read_ended(id).filter(|_| !hub.reads_macros(id));
    let state = (read, hub.ask_macros(id));
    ui.add_space(HEAD_PAD_TOP);
    let Some(view) = macros::one_page(device, which, state, &now) else {
        group(ui, pal, |ui| waiting(ui, READING, pal));
        return None;
    };
    head(ui, &view.name, pal);
    if let Some(note) = crate::view::input::keys_banner(device, &now) {
        notice(ui, &note, svgs, pal);
    }
    for note in &view.said {
        said(ui, note, None, svgs, pal);
    }
    let act = |act| match act {
        OneAct::Again => Intent::Macro(id, MacroIntent::From(which)),
        OneAct::Delete => Intent::Macro(id, MacroIntent::AskDelete(which)),
        OneAct::Hide => Intent::Macro(id, MacroIntent::Hide(which)),
        OneAct::Read => Intent::Macro(id, MacroIntent::ReadAgain),
    };
    let mut asked = None;
    if let Some(text) = &view.waits {
        group(ui, pal, |ui| waiting(ui, text, pal));
    } else if let Some(offered) = view.act {
        let button = match offered {
            OneAct::Again => ("Make a new one from it", BtnKind::Primary, view.enabled),
            OneAct::Delete => (DELETE, BtnKind::Plain, view.enabled),
            OneAct::Hide => (HIDE, BtnKind::Plain, view.enabled),
            OneAct::Read => (AGAIN, BtnKind::Plain, view.enabled),
        };
        asked = buttons(ui, &[button], pal).map(|_| act(offered));
    }
    if let Some(old) = &view.old {
        footnote_of(ui, old, pal);
    }
    if !view.todo.is_empty() {
        group_title(ui, "What to do", pal);
        group(ui, pal, |ui| {
            for (line, offered) in &view.todo {
                let spec = plain(&line.title, line.sub.as_deref(), None);
                row_with(ui, svgs, &spec, pal, |ui| {
                    let label = match offered {
                        None => return,
                        Some(OneAct::Again) => "Store again\u{2026}",
                        Some(OneAct::Delete) => DELETE,
                        Some(OneAct::Hide) => HIDE,
                        Some(OneAct::Read) => AGAIN,
                    };
                    if btn(ui, label, BtnKind::Plain, true, view.enabled, pal).clicked() {
                        asked = offered.map(act);
                    }
                });
            }
        });
    }
    does(ui, &view, svgs, pal);
    asked = where_it_is(ui, device, &view, svgs, pal).or(asked);
    if view.in_mouse {
        footnote_of(ui, SHORT, pal);
    }
    asked
}

fn does(ui: &mut Ui, view: &OneView, svgs: &mut Svgs, pal: &Palette) {
    let Some((steps, plays)) = &view.does else {
        return;
    };
    group_title(ui, "What it does", pal);
    group(ui, pal, |ui| {
        for (n, step) in (1_usize..).zip(steps) {
            let waits = format!("Then waits {}", step.wait);
            row_with(
                ui,
                svgs,
                &plain(&n.to_string(), Some(&waits), None),
                pal,
                |ui| {
                    kbd(ui, &step.keys, pal);
                },
            );
        }
        row(ui, svgs, &plain("Plays", None, Some(plays)), pal);
    });
    let note = "Keys are the places on a US keyboard. What is in the mouse can't be changed. To change it, store a new one.";
    footnote_of(ui, note, pal);
}

fn where_it_is(
    ui: &mut Ui,
    device: &Shown,
    view: &OneView,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    if view.on.is_empty() {
        return None;
    }
    let id = device.peripheral.id;
    let mut asked = None;
    group_title(ui, "Where it is", pal);
    group(ui, pal, |ui| {
        for (line, open) in &view.on {
            if draw_line(ui, svgs, line, open.is_some(), pal)
                && let Some(position) = open
            {
                opened_key(ui.ctx(), id, *position);
                asked = Some(Intent::Go(Route::Input(id, InputSub::Keys)));
            }
        }
    });
    if let Some(note) = &view.on_note {
        footnote_of(ui, note, pal);
    }
    asked
}

/// Draws the page where one is made.
pub fn new(
    ui: &mut Ui,
    core: &AppCore,
    device: &Shown,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let id = device.peripheral.id;
    let hub = &core.input_devices;
    let draft = hub.draft(id)?;
    let mut view = macros::new_page(device, draft, hub.ask_macros(id));
    let map = device.keys.as_ref().and_then(|k| k.map.value());
    let now = map.zip(draft.position).and_then(|(map, p)| map.action(p));
    both::name(&mut view, core, now, &draft.steps);
    ui.add_space(HEAD_PAD_TOP);
    head(ui, NEW, pal);
    // While it is stored the page only shows it.
    let editable = matches!(view.storing, Storing::Not(_) | Storing::Ended { .. });
    let mut asked = None;
    let first = ui.add_enabled_ui(editable, |ui| facts(ui, &view, svgs, pal));
    asked = first.inner.or(asked);
    let keys = ui.add_enabled_ui(editable, |ui| keys(ui, &view, svgs, pal));
    asked = keys.inner.or(asked);
    let note = if view.recording {
        "Escape, Tab and Enter are recorded too. To end, click Stop recording or go to another window."
    } else {
        "Each key is pressed and let go, so none can stay down. They are the places on a US keyboard."
    };
    footnote_of(ui, note, pal);
    let asked = asked.map(|intent| Intent::Macro(id, intent));
    let ended = storing(ui, device, &view, svgs, pal);
    footnote_of(ui, &view.footnote, pal);
    ended.or(asked)
}

fn facts(ui: &mut Ui, view: &NewView, svgs: &mut Svgs, pal: &Palette) -> Option<MacroIntent> {
    let mut asked = None;
    group(ui, pal, |ui| {
        let sub = "Only here. The mouse does not store it.";
        row_with(ui, svgs, &plain("Name", Some(sub), None), pal, |ui| {
            asked = name_field(ui, &view.name, pal).map(MacroIntent::Name);
        });
        if let Some(line) = &view.button {
            draw_line(ui, svgs, line, false, pal);
        } else {
            row(
                ui,
                svgs,
                &plain("Button", Some("Which one plays it"), None),
                pal,
            );
        }
        if !view.buttons.is_empty() {
            let chips: Vec<ChipSpec<'_>> = view
                .buttons
                .iter()
                .map(|(_, name, on)| chip(name, *on, false, true))
                .collect();
            let names: Vec<String> = view
                .buttons
                .iter()
                .map(|(_, name, _)| format!("Button: {name}"))
                .collect();
            let picked = pick_specs(ui, &chips, &names, pal.accent, pal);
            if let Some((position, ..)) = picked.and_then(|i| view.buttons.get(i)) {
                asked = Some(MacroIntent::Button(*position));
            }
        }
        draw_line(ui, svgs, &view.room, false, pal);
        row_with(ui, svgs, &plain("Plays", None, None), pal, |ui| {
            let labels = ["A number of times", "While the button is held"];
            let picked = seg(ui, &labels, Some(usize::from(view.held)), true, pal);
            if let Some(held) = picked.map(|i| i == 1).filter(|held| *held != view.held) {
                asked = Some(MacroIntent::Held(held));
            }
        });
        if view.held {
            note_line(
                ui,
                "Presses the keys again and again. It does not hold a key down.",
                pal,
            );
        }
    });
    asked
}

fn keys(ui: &mut Ui, view: &NewView, svgs: &mut Svgs, pal: &Palette) -> Option<MacroIntent> {
    let mut asked = None;
    group_title(ui, "Keys", pal);
    group(ui, pal, |ui| {
        if view.recording {
            recording(ui, svgs, pal, &mut asked);
        } else {
            let title = if view.steps.is_empty() {
                "Record the keys"
            } else {
                "Record them again"
            };
            let sub = "You press them in this window. Nothing is heard outside it, and nothing before you click.";
            row_with(ui, svgs, &plain(title, Some(sub), None), pal, |ui| {
                if btn(ui, "Record", BtnKind::Plain, true, true, pal).clicked() {
                    asked = Some(MacroIntent::Record(true));
                }
            });
        }
        for (n, step) in view.steps.iter().enumerate() {
            asked = step_row(ui, n, step, view.recording, svgs, pal).or(asked.take());
        }
        if !view.held && !view.recording && !view.steps.is_empty() {
            row_with(ui, svgs, &plain("How many times", None, None), pal, |ui| {
                let less = (view.times > 1).then(|| view.times.saturating_sub(1));
                let more = (view.times < MOST_TIMES).then(|| view.times.saturating_add(1));
                let times = view.times.to_string();
                if let Some(times) = stepper(ui, "How many times", &times, (less, more), pal) {
                    asked = Some(MacroIntent::Times(times));
                }
            });
        }
        for line in &view.notes {
            draw_line(ui, svgs, line, false, pal);
        }
    });
    asked
}

/// The line of a recording that runs, which hears the keys.
fn recording(ui: &mut Ui, svgs: &mut Svgs, pal: &Palette, asked: &mut Option<MacroIntent>) {
    let sub = "Press the keys now. Only this window hears them.";
    row_with(ui, svgs, &plain("Recording", Some(sub), None), pal, |ui| {
        // The click is of the mouse only: Space and Enter are keys to record.
        if btn(ui, "Stop recording", BtnKind::Plain, true, true, pal).clicked() {
            *asked = Some(MacroIntent::Record(false));
        }
        let (dot, _) = ui.allocate_exact_size(vec2(DOT + 10.0, DOT), Sense::hover());
        ui.painter().circle_filled(dot.center(), DOT / 2.0, pal.red);
        if asked.is_none() {
            *asked = recorder::listen(ui);
        }
    });
}

/// The keys of a step, the wait after it and "Remove".
fn step_row(
    ui: &mut Ui,
    n: usize,
    step: &StepLine,
    recording: bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<MacroIntent> {
    let mut asked = None;
    let title = step.keys.join(" ");
    // The keys are drawn in place of the title.
    let spec = plain("", None, None);
    let drawn = row_with(ui, svgs, &spec, pal, |ui| {
        if recording {
            text(ui, &step.wait, pal);
        } else {
            if named(ui, "Remove", &format!("Remove: {title}"), pal) {
                asked = Some(MacroIntent::Remove(n));
            }
            let less = next_wait(step.wait_ms, false);
            let more = next_wait(step.wait_ms, true);
            let less = (step.wait_ms > 0).then_some(less);
            let more = (step.wait_ms < MOST_WAIT_MS).then_some(more);
            let name = format!("Wait after {title}");
            if let Some(ms) = stepper(ui, &name, &seconds(step.wait_ms), (less, more), pal) {
                asked = Some(MacroIntent::Wait(n, ms));
            }
        }
        text(ui, "then wait", pal);
    });
    let left = drawn.rect.left() + crate::theme::size::ROW_PAD_X;
    let area = egui::Rect::from_min_max(
        pos2(left, drawn.rect.center().y - 10.5),
        drawn.rect.right_bottom(),
    );
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(area));
    kbd(&mut inner, &step.keys, pal);
    asked
}

/// `.mac-step`: − and +, with the value between them. The right side of a row is laid out from the right.
fn stepper<T>(
    ui: &mut Ui,
    name: &str,
    value: &str,
    (less, more): (Option<T>, Option<T>),
    pal: &Palette,
) -> Option<T> {
    let mut asked = None;
    let mut end = |ui: &mut Ui, sign: &str, what: &str, to: Option<T>| {
        let button = btn(ui, sign, BtnKind::Plain, true, to.is_some(), pal);
        let name = format!("{name}: {what}");
        ui.ctx()
            .accesskit_node_builder(button.id, |node| node.set_label(name));
        if button.clicked() {
            asked = to;
        }
    };
    end(ui, "+", "more", more);
    let value = galley(ui, value, ROW_VALUE, pal.text_2a, f32::INFINITY);
    let size = vec2(value.size().x.max(STEP_VALUE), value.size().y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, value.text()));
    ui.painter()
        .galley(rect.center() - value.size() / 2.0, value, pal.text_2a);
    end(ui, "\u{2212}", "less", less);
    asked
}

/// What is under the keys: the buttons, the step it is at, or how it ended.
fn storing(
    ui: &mut Ui,
    device: &Shown,
    view: &NewView,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let id = device.peripheral.id;
    let to = |sub| Some(Intent::Go(Route::Input(id, sub)));
    match &view.storing {
        Storing::Step(n, text) => {
            ui.add_space(14.0);
            let line = format!("Step {n} of 3. {text} Leave the mouse plugged in.");
            group(ui, pal, |ui| waiting(ui, &line, pal));
            None
        }
        Storing::Not(why) => {
            if let Some(note) = why {
                said(ui, note, None, svgs, pal);
            }
            let all = [
                ("Store in the mouse", BtnKind::Primary, view.ready),
                ("Cancel", BtnKind::Plain, true),
            ];
            match buttons(ui, &all, pal) {
                Some(0) => Some(Intent::Macro(id, MacroIntent::Store)),
                Some(_) => Some(Intent::Back),
                None => None,
            }
        }
        Storing::Ended {
            said: note,
            again,
            buttons: open,
        } => {
            let opened = said(ui, note, open.then_some("Open\u{2026}"), svgs, pal);
            if *again {
                let all = [
                    (AGAIN, BtnKind::Primary, view.ready),
                    (TO_MACROS, BtnKind::Plain, true),
                ];
                match buttons(ui, &all, pal) {
                    Some(0) => return Some(Intent::Macro(id, MacroIntent::Store)),
                    Some(_) => return to(InputSub::Macros),
                    None => {}
                }
            } else if buttons(ui, &[(TO_MACROS, BtnKind::Primary, true)], pal).is_some() {
                return to(InputSub::Macros);
            }
            if opened { to(InputSub::Keys) } else { None }
        }
    }
}

/// The field of the name; what is in it after a key was pressed.
fn name_field(ui: &mut Ui, now: &str, pal: &Palette) -> Option<String> {
    let mut text = now.to_owned();
    let field = TextEdit::singleline(&mut text)
        .id(ui.id().with("dc-macro-name"))
        .font(FontId::new(ROW_TITLE.size, egui::FontFamily::Proportional))
        .text_color(pal.text)
        .background_color(pal.fill)
        .vertical_align(Align::Center)
        .char_limit(MACRO_NAME);
    let response = ui.add_sized(FIELD, field);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, "Name of the macro"));
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_value(text.clone()));
    focus::register(&response, 8.0);
    (text != now).then_some(text)
}

// ---- Small parts

fn waiting(ui: &mut Ui, text: &str, pal: &Palette) {
    let line = StatusLine {
        text,
        error: false,
        spinning: true,
        retry: Retry::None,
    };
    status_line_in_card(ui, &line, pal);
}

/// A banner, with a button when `action` names one; whether that was clicked.
fn said(ui: &mut Ui, note: &Banner, action: Option<&str>, svgs: &mut Svgs, pal: &Palette) -> bool {
    let kind = if note.warn {
        BannerKind::Warn
    } else {
        BannerKind::Info
    };
    let button = |label| BannerButton {
        label,
        kind: BtnKind::Plain,
        name: None,
    };
    let actions: Vec<BannerButton<'_>> = action.map(button).into_iter().collect();
    let (_, clicked) = banner_with_actions(ui, kind, &note.title, &note.text, &actions, svgs, pal);
    clicked.is_some()
}

fn link(ui: &mut Ui, svgs: &mut Svgs, title: &str, sub: &str, pal: &Palette) -> bool {
    let spec = RowSpec {
        chevron: true,
        ..plain(title, Some(sub), None)
    };
    row(ui, svgs, &spec, pal).clicked()
}

/// A row of plain data; whether it was clicked, when it leads somewhere.
fn draw_line(ui: &mut Ui, svgs: &mut Svgs, line: &Line, leads: bool, pal: &Palette) -> bool {
    let spec = RowSpec {
        chevron: leads,
        ..plain(&line.title, line.sub.as_deref(), None)
    };
    // Only the line under the title is red.
    let mut red = *pal;
    red.text_2a = pal.red_text;
    let ink = if line.wrong { &red } else { pal };
    let value = |ui: &mut Ui| {
        if let Some(value) = &line.value {
            text(ui, value, pal);
        }
    };
    row_with(ui, svgs, &spec, ink, value).clicked()
}

/// A value at the right of a row.
fn text(ui: &mut Ui, value: &str, pal: &Palette) {
    let value = galley(ui, value, ROW_VALUE, pal.text_2a, f32::INFINITY);
    let (rect, response) = ui.allocate_exact_size(value.size(), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, value.text()));
    ui.painter().galley(rect.min, value, pal.text_2a);
}

/// A small button whose word alone does not say what it acts on.
fn named(ui: &mut Ui, word: &str, name: &str, pal: &Palette) -> bool {
    let button = btn(ui, word, BtnKind::Plain, true, true, pal);
    ui.ctx()
        .accesskit_node_builder(button.id, |node| node.set_label(name));
    button.clicked()
}

fn chip(label: &str, on: bool, pending: bool, enabled: bool) -> ChipSpec<'_> {
    let dot: Option<Color32> = None;
    ChipSpec {
        label,
        on,
        pending,
        enabled,
        dot,
    }
}

// ---- On the page of the buttons

impl Page<'_> {
    /// The macros a button can have, "New macro…", and what the one it has does.
    pub(super) fn macro_chips(
        &self,
        ui: &mut Ui,
        core: &AppCore,
        chosen: &ChosenKey,
        m: &MacroChips,
        enabled: bool,
        svgs: &mut Svgs,
    ) -> Option<Intent> {
        const NEW_ONE: &str = "New macro\u{2026}";
        let pal = self.pal;
        let position: KeyPosition = chosen.position;
        let ask = |intent| Some(Intent::Macro(self.device, intent));
        let mut asked = None;
        note_line(ui, KIND, pal);
        if let Some(text) = both::instead_of_action(core, chosen.now) {
            note_line(ui, &text, pal);
        }
        if let Some((text, wait)) = &m.instead {
            if *wait {
                waiting(ui, text, pal);
            } else {
                note_line(ui, text, pal);
            }
        } else {
            let mut chips: Vec<ChipSpec<'_>> = m
                .all
                .iter()
                .map(|(_, name, on, pending)| chip(name, *on, *pending, enabled))
                .collect();
            chips.push(chip(NEW_ONE, false, false, enabled && m.room));
            let mut names: Vec<String> = m
                .all
                .iter()
                .map(|(_, name, ..)| format!("{}: the macro {name}", chosen.name))
                .collect();
            names.push(format!("{}: {NEW_ONE}", chosen.name));
            match pick_specs(ui, &chips, &names, self.tone, pal) {
                Some(i) if i == m.all.len() => asked = ask(MacroIntent::New(position)),
                Some(i) => {
                    let picked = m.all.get(i).filter(|(_, _, on, _)| !on);
                    asked = picked.and_then(|(id, ..)| ask(MacroIntent::Give(position, *id)));
                }
                None => {}
            }
            if !m.room {
                note_line(
                    ui,
                    "No room for a new macro. The page Macros says why.",
                    pal,
                );
            }
        }
        if let Some((id, name, what)) = &m.has {
            row_with(ui, svgs, &plain(name, Some(what), None), pal, |ui| {
                if btn(ui, "Open\u{2026}", BtnKind::Plain, true, true, pal).clicked() {
                    asked = Some(Intent::Go(Route::Input(self.device, InputSub::Macro(*id))));
                }
            });
            let device = core.input_devices.get(self.device);
            let has = device.and_then(|s| s.macro_on(position));
            if let Some((title, sub)) = has.and_then(|m| both::also_does(core, m.made_of.steps())) {
                row_with(ui, svgs, &plain(&title, Some(&sub), None), pal, |_| {});
            }
        }
        asked
    }
}
