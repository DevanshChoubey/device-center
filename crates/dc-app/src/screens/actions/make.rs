//! Making an action, or changing one (mock `ac-new*`, `ac-record`, `ac-edit`).

use dc_api::actions::{
    Library, Limit, MAX_ACTIONS, MAX_LETTERS, MAX_NAME, MAX_TIMES, TOTAL_MS, seconds,
};
use egui::{Align, FontId, TextEdit, Ui, WidgetInfo, WidgetType, vec2};

use super::{ActionsPage, FRONT, Intent, PLAIN, ask, buttons, caps, head, record, spec};
use crate::actions::{ActionIntent, Draft, DraftChange, Kind, Programs};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::route::Route;
use crate::screens::headphones::footnote_of;
use crate::theme::text::ROW_TITLE;
use crate::theme::tokens::Palette;
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::chips::ChipSpec;
use crate::widgets::group::{group, group_title};
use crate::widgets::kbd::kbd;
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::seg::seg_of;
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};

mod programs;

pub(in crate::screens) use programs::SEARCH_LETTERS;

/// The row of the name, and its field.
pub const NAME: &str = "Name";
/// The row of the kind.
pub const KIND: &str = "What it does";
/// The row of what is opened.
pub const WHAT: &str = "What to open";
/// The fields.
pub const FILE: &str = "File";
/// The field of the address.
pub const WEB: &str = "Web address";
/// The field of the text.
pub const TEXT: &str = "Text";
/// Starts recording.
pub const RECORD: &str = "Record";
/// Ends it.
pub const STOP: &str = "Stop recording";
/// While it records.
pub const RECORDING: &str = "Recording. Press the keys now. Only this window hears them.";
/// Keeps it.
pub const SAVE: &str = "Save";
const CANCEL: &str = "Cancel";
/// `.scn-name`, and the wider `.acn-in`.
const NAME_FIELD: egui::Vec2 = vec2(260.0, 30.0);
const FIELD: egui::Vec2 = vec2(330.0, 30.0);
/// The most letters a field of one line takes.
const LINE: usize = 1_000;
/// One click on "less" or "more" of a wait.
const WAIT_STEP: u32 = 50;

pub(super) fn change(change: DraftChange) -> Intent {
    ask(ActionIntent::Draft(change))
}

/// Draws the page.
pub(super) fn show(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let draft = core.actions.draft()?;
    head(ui, draft.old.as_deref().unwrap_or(super::NEW), pal);
    let mut intent = name_and_kind(ui, core, draft, svgs, pal);
    intent = match draft.kind {
        Kind::Installed | Kind::Program | Kind::File | Kind::Web => {
            opens(ui, core, draft, svgs, pal)
        }
        Kind::Text => text(ui, draft, pal),
        Kind::Keys => keys(ui, draft, svgs, pal),
        Kind::Scene => scene(ui, core, draft, svgs, pal),
        Kind::Click | Kind::Wheel | Kind::Move => super::pointer::show(ui, draft, svgs, pal),
    }
    .or(intent);
    let limit = draft.limit(core.actions.library());
    let ready = limit.is_none() && draft.recording.is_none();
    why_not(ui, core, draft, pal);
    let all = [
        (SAVE, BtnKind::Primary, ready),
        (CANCEL, BtnKind::Plain, true),
    ];
    match buttons(ui, &all, pal) {
        Some(0) => Some(ask(ActionIntent::Save)),
        Some(_) => Some(match core.actions.made_for() {
            // Back to the button it was to be for.
            Some((device, _)) => Intent::Go(Route::Input(device, crate::route::InputSub::Keys)),
            None => Intent::Go(Route::Actions(ActionsPage::List)),
        }),
        None => intent,
    }
}

/// Under the group: what is missing before it can be saved, or what is wrong and is not said beside its field.
fn why_not(ui: &mut Ui, core: &AppCore, draft: &Draft, pal: &Palette) {
    let can_choose = !matches!(core.actions.programs(), Programs::None(_));
    let Some(why) = missing(draft, core.actions.library(), can_choose) else {
        return;
    };
    ui.add_space(6.0);
    footnote_of(ui, why, pal);
}

/// Why "Save" cannot be clicked, unless the page says it already. `can_choose`: there can be a list of programs.
fn missing(draft: &Draft, library: &Library, can_choose: bool) -> Option<&'static str> {
    if draft.recording.is_some() {
        return Some("Stop recording first, then you can save it.");
    }
    if draft.old.is_none() && library.actions.len() >= MAX_ACTIONS {
        return Some("There are 50 actions already. Delete one first, then you can save this one.");
    }
    let first = draft.does().check().err();
    match first.or_else(|| draft.limit(library))? {
        Limit::Empty => Some(match draft.kind {
            Kind::Installed if can_choose => "To save it, choose a program.",
            Kind::Installed | Kind::Program => "To save it, write the program.",
            Kind::File => "To save it, choose or write the file.",
            Kind::Web => "To save it, write the web address.",
            Kind::Text => "To save it, write the text.",
            Kind::Keys => "To save it, record the keys.",
            Kind::Scene => "To save it, choose a scene.",
            Kind::Move => "To save it, say how far the pointer goes.",
            // Neither is ever without a button or a way.
            Kind::Click | Kind::Wheel => return None,
        }),
        Limit::Name if draft.name.trim().is_empty() => Some("To save it, give it a name."),
        Limit::Name => {
            Some("The name has letters that cannot be shown. Change it, then you can save it.")
        }
        Limit::Address => Some(
            "To save it, write an address that starts with https:, http: or mailto: and has no spaces.",
        ),
        Limit::Program => Some(
            "The program, or what it is started with, is too long. Make it shorter to save it.",
        ),
        Limit::TooMuch => Some(
            "All your actions together are too much to keep. Make this one shorter, or delete another one.",
        ),
        Limit::Unseen if draft.kind != Kind::Text => {
            Some("It has letters that cannot be shown. Take them out to save it.")
        }
        // The page says these beside what they are about.
        Limit::Taken
        | Limit::TooMany
        | Limit::TooLong
        | Limit::Unseen
        | Limit::Path
        | Limit::Keys
        | Limit::Wait
        | Limit::Times
        | Limit::Far
        | Limit::Lasts => None,
    }
}

/// A line in red.
fn wrong(ui: &mut Ui, text: &str, pal: &Palette) {
    let line = StatusLine {
        text,
        error: true,
        spinning: false,
        retry: Retry::None,
    };
    status_line_in_card(ui, &line, pal);
}

/// `.scn-name`: the frame of a field.
fn frame(pal: &Palette) -> egui::Frame {
    egui::Frame::NONE
        .fill(pal.fill)
        .stroke(egui::Stroke::new(1.0, pal.line))
        .corner_radius(crate::widgets::radius(10.0))
}

/// A field of one line; what is in it after a key was pressed.
pub(in crate::screens) fn field(
    ui: &mut Ui,
    name: &str,
    now: &str,
    size: egui::Vec2,
    most: usize,
    pal: &Palette,
) -> Option<String> {
    let (area, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().add(frame(pal).paint(area.shrink(1.0)));
    let mut text = now.to_owned();
    let font = FontId::new(ROW_TITLE.size, egui::FontFamily::Proportional);
    let hint = egui::RichText::new(name).color(pal.text_3a);
    let field = TextEdit::singleline(&mut text)
        .id(ui.id().with(("dc-action", name)))
        .frame(egui::Frame::NONE)
        .font(font)
        .text_color(pal.text)
        .hint_text(if most == SEARCH_LETTERS {
            hint
        } else {
            "".into()
        })
        .vertical_align(Align::Center)
        .char_limit(most);
    let inside = area.shrink2(vec2(12.0, 2.0));
    // A child of its own: the field is drawn in its frame and moves nothing of what follows.
    let mut inner = ui.new_child(egui::UiBuilder::new().id_salt(name).max_rect(inside));
    let response = inner.add_sized(inside.size(), field);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, name));
    let node = text.clone();
    ui.ctx()
        .accesskit_node_builder(response.id, |n| n.set_value(node));
    crate::widgets::focus::register(&response, 8.0);
    (text != now).then_some(text)
}

fn name_and_kind(
    ui: &mut Ui,
    core: &AppCore,
    draft: &Draft,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    const KINDS: [&str; 5] = [
        "Open",
        "Type a text",
        "Press keys",
        "Put a scene on",
        "Use the mouse",
    ];
    let mut intent = None;
    group(ui, pal, |ui| {
        row_with(ui, svgs, &spec(NAME, None), pal, |ui| {
            if let Some(name) = field(ui, NAME, &draft.name, NAME_FIELD, MAX_NAME, pal) {
                intent = Some(change(DraftChange::Name(name)));
            }
        });
        if draft.limit(core.actions.library()) == Some(Limit::Taken) {
            let text = format!("There is an action called {} already.", draft.name.trim());
            wrong(ui, &text, pal);
        }
        row_with(ui, svgs, &spec(KIND, None), pal, |ui| {
            let on = match draft.kind {
                Kind::Installed | Kind::Program | Kind::File | Kind::Web => 0,
                Kind::Text => 1,
                Kind::Keys => 2,
                Kind::Scene => 3,
                Kind::Click | Kind::Wheel | Kind::Move => 4,
            };
            let kind = match seg_of(ui, KIND, &KINDS, Some(on), pal) {
                Some(0) => Kind::Installed,
                Some(1) => Kind::Text,
                Some(2) => Kind::Keys,
                Some(3) => Kind::Scene,
                Some(_) => Kind::Click,
                None => return,
            };
            intent = Some(change(DraftChange::Kind(kind)));
        });
    });
    intent
}

fn opens(
    ui: &mut Ui,
    core: &AppCore,
    draft: &Draft,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    const WHATS: [&str; 3] = ["Program", "File", "Web address"];
    let mut intent = None;
    group_title(ui, "Open", pal);
    group(ui, pal, |ui| {
        row_with(ui, svgs, &spec(WHAT, None), pal, |ui| {
            let on = match draft.kind {
                Kind::File => 1,
                Kind::Web => 2,
                Kind::Installed
                | Kind::Program
                | Kind::Text
                | Kind::Keys
                | Kind::Scene
                | Kind::Click
                | Kind::Wheel
                | Kind::Move => 0,
            };
            let kind = match seg_of(ui, WHAT, &WHATS, Some(on), pal) {
                Some(0) => Kind::Installed,
                Some(1) => Kind::File,
                Some(_) => Kind::Web,
                None => return,
            };
            intent = Some(change(DraftChange::Kind(kind)));
        });
        intent = match draft.kind {
            Kind::Installed | Kind::Program => programs::show(ui, core, draft, svgs, pal),
            Kind::File => file(ui, core, draft, svgs, pal),
            Kind::Web => web(ui, draft, svgs, pal),
            Kind::Text | Kind::Keys | Kind::Scene | Kind::Click | Kind::Wheel | Kind::Move => None,
        }
        .or(intent.take());
    });
    let note = match draft.kind {
        Kind::Program => Some(programs::NOTE),
        Kind::File => Some("It opens in the program your system uses for such files."),
        Kind::Web => Some("It opens in your browser."),
        Kind::Installed
        | Kind::Text
        | Kind::Keys
        | Kind::Scene
        | Kind::Click
        | Kind::Wheel
        | Kind::Move => None,
    };
    if let Some(note) = note {
        footnote_of(ui, note, pal);
    }
    intent
}

/// A file that was dropped on the window, as text.
fn dropped(ui: &Ui) -> Option<String> {
    let path = ui.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()))?;
    path.into_os_string().into_string().ok()
}

fn file(
    ui: &mut Ui,
    core: &AppCore,
    draft: &Draft,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let mut intent = dropped(ui).map(|path| change(DraftChange::File(path)));
    let sub = "Its full path. You can also drop it on this page.";
    row_with(ui, svgs, &spec(FILE, Some(sub)), pal, |ui| {
        if dc_api::actions::CAN_CHOOSE {
            let can = !core.actions.chooses_file();
            if btn(ui, "Choose\u{2026}", BtnKind::Plain, true, can, pal).clicked() {
                intent = Some(ask(ActionIntent::ChooseFile));
            }
        }
        if let Some(path) = field(ui, FILE, &draft.file, FIELD, LINE, pal) {
            intent = Some(change(DraftChange::File(path)));
        }
    });
    if !draft.file.trim().is_empty() && draft.does().check() == Err(Limit::Path) {
        wrong(ui, "Write the full path of the file.", pal);
    }
    super::about_a_program(ui, core, &draft.does(), pal);
    intent
}

fn web(ui: &mut Ui, draft: &Draft, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let mut intent = None;
    let sub = "It starts with https:, http: or mailto:";
    row_with(ui, svgs, &spec(WEB, Some(sub)), pal, |ui| {
        if let Some(address) = field(ui, WEB, &draft.web, FIELD, LINE, pal) {
            intent = Some(change(DraftChange::Web(address)));
        }
    });
    intent
}

/// `2310` as "2,310".
fn thousands(n: usize) -> String {
    let (more, rest) = (n.div_euclid(1_000), n.rem_euclid(1_000));
    if more == 0 {
        rest.to_string()
    } else {
        format!("{more},{rest:03}")
    }
}

fn text(ui: &mut Ui, draft: &Draft, pal: &Palette) -> Option<Intent> {
    let mut intent = None;
    group_title(ui, TEXT, pal);
    group(ui, pal, |ui| {
        let mut text = draft.text.clone();
        egui::Frame::NONE
            .inner_margin(egui::Margin {
                left: 16,
                right: 16,
                top: 14,
                bottom: 4,
            })
            .show(ui, |ui| {
                let area = TextEdit::multiline(&mut text)
                    .id(ui.id().with("dc-action-text"))
                    .frame(frame(pal).inner_margin(egui::Margin::symmetric(12, 10)))
                    .font(FontId::new(ROW_TITLE.size, egui::FontFamily::Proportional))
                    .text_color(pal.text)
                    .desired_width(f32::INFINITY)
                    .desired_rows(6);
                let response = ui.add(area);
                response.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, TEXT));
                let node = text.clone();
                ui.ctx()
                    .accesskit_node_builder(response.id, |n| n.set_value(node));
                crate::widgets::focus::register(&response, 8.0);
            });
        let n = draft.text.replace("\r\n", "\n").chars().count();
        let count = format!("{} of {} letters", thousands(n), thousands(MAX_LETTERS));
        if n > MAX_LETTERS {
            wrong(ui, &format!("Too long: {count}. Make it shorter."), pal);
        } else if n > 0 && draft.does().check() == Err(Limit::Unseen) {
            wrong(ui, &Limit::Unseen.to_string(), pal);
        } else {
            crate::screens::sony_touch::note_line(ui, &count, pal);
        }
        super::about_enter(ui, &draft.does(), pal);
        if text != draft.text {
            intent = Some(change(DraftChange::Text(text)));
        }
    });
    footnote_of(ui, &format!("{FRONT} {PLAIN}"), pal);
    intent
}

/// `−`, a value and `+`; which way it was clicked.
pub(super) fn stepper(
    ui: &mut Ui,
    name: &str,
    value: &str,
    (less, more): (bool, bool),
    pal: &Palette,
) -> Option<bool> {
    let mut way = None;
    // From the right, as the row's right side is laid out.
    ui.spacing_mut().item_spacing.x = 6.0;
    let mut end = |ui: &mut Ui, sign: &str, what: &str, can: bool, up: bool| {
        let drawn = btn(ui, sign, BtnKind::Plain, true, can, pal);
        drawn.widget_info(|| {
            WidgetInfo::labeled(WidgetType::Button, can, format!("{name}: {what}"))
        });
        if drawn.clicked() {
            way = Some(up);
        }
    };
    end(ui, "+", "more", more, true);
    let text = crate::widgets::galley(
        ui,
        value,
        crate::theme::text::ROW_VALUE,
        pal.text_2a,
        f32::INFINITY,
    );
    let (rect, _) = ui.allocate_exact_size(
        vec2(46.0_f32.max(text.size().x), 28.0),
        egui::Sense::hover(),
    );
    let at = rect.center() - text.size() / 2.0;
    ui.painter().galley(at, text, pal.text_2a);
    end(ui, "\u{2212}", "less", less, false);
    way
}

fn keys(ui: &mut Ui, draft: &Draft, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let recording = draft.recording.is_some();
    let mut intent = recording.then(|| hear(ui)).flatten();
    let steps = &draft.keys.steps;
    group_title(ui, "Keys", pal);
    group(ui, pal, |ui| {
        if recording {
            intent = recording_row(ui, pal).or(intent.take());
        } else {
            let title = if steps.is_empty() {
                "Record the keys"
            } else {
                "Record them again"
            };
            let sub = "You press them in this window. Nothing is heard outside it, and nothing before you click.";
            row_with(ui, svgs, &spec(title, Some(sub)), pal, |ui| {
                if btn(ui, RECORD, BtnKind::Plain, true, true, pal).clicked() {
                    intent = Some(change(DraftChange::Record(true)));
                }
            });
        }
        for at in 0..steps.len() {
            intent = step(ui, draft, at, recording, svgs, pal).or(intent.take());
        }
        if !steps.is_empty() && !recording {
            row_with(ui, svgs, &spec("How many times", None), pal, |ui| {
                let times = draft.keys.times;
                let can = (times > 1, times < MAX_TIMES);
                if let Some(up) = stepper(ui, "How many times", &times.to_string(), can, pal) {
                    let times = if up {
                        times.saturating_add(1)
                    } else {
                        times.saturating_sub(1)
                    };
                    intent = Some(change(DraftChange::Times(times)));
                }
            });
        }
        let lasts = draft.keys.lasts_ms();
        if lasts > TOTAL_MS {
            let text = format!(
                "Too long: this takes {}. An action can last {} at most.",
                seconds(lasts),
                seconds(TOTAL_MS)
            );
            wrong(ui, &text, pal);
        }
        super::about_enter(ui, &draft.does(), pal);
    });
    let note = if recording {
        "Escape, Tab and Enter are recorded too. To end, click Stop recording or go to another window. The Windows key \
         can't be recorded."
            .to_owned()
    } else {
        format!(
            "Each key is pressed and let go. At most 100 keys. They are the places on a US keyboard. {FRONT} {PLAIN}"
        )
    };
    footnote_of(ui, &note, pal);
    intent
}

/// What the window heard while it records; it ends when another window is in front.
fn hear(ui: &Ui) -> Option<Intent> {
    let (focused, heard) = ui.input_mut(|i| (i.focused, record::take(&mut i.events)));
    // No button of the page keeps the focus: Enter and Space would press it.
    if let Some(id) = ui.memory(egui::Memory::focused) {
        ui.memory_mut(|m| m.surrender_focus(id));
    }
    if !focused {
        return Some(change(DraftChange::Record(false)));
    }
    let now = std::time::Instant::now();
    (!heard.is_empty()).then(|| change(DraftChange::Heard(heard, now)))
}

/// `.acn-rec`: the red dot, what is heard, and the way to end it.
fn recording_row(ui: &mut Ui, pal: &Palette) -> Option<Intent> {
    let ended = super::play::strip(ui, &super::play::Lead::Dot, RECORDING, STOP, pal);
    ended.then(|| change(DraftChange::Record(false)))
}

fn step(
    ui: &mut Ui,
    draft: &Draft,
    at: usize,
    recording: bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let step = draft.keys.steps.get(at)?;
    let names = caps(step.key);
    let label = names.join(" ");
    let mut intent = None;
    let number = at.saturating_add(1).to_string();
    let waits = seconds(step.wait_ms);
    let line = RowSpec {
        value: recording.then_some(waits.as_str()),
        ..spec(&number, Some("Then wait"))
    };
    row_with(ui, svgs, &line, pal, |ui| {
        if !recording {
            let remove = btn(ui, "Remove", BtnKind::Plain, true, true, pal);
            remove.widget_info(|| {
                WidgetInfo::labeled(WidgetType::Button, true, format!("Remove: {label}"))
            });
            if remove.clicked() {
                intent = Some(change(DraftChange::RemoveKey(at)));
            }
            let can = (
                step.wait_ms > 0,
                step.wait_ms < dc_api::actions::MAX_WAIT_MS,
            );
            let name = format!("Wait after {label}");
            if let Some(up) = stepper(ui, &name, &waits, can, pal) {
                // To the next whole step, so that a recorded wait becomes a round one.
                let below = step.wait_ms.saturating_sub(1).div_euclid(WAIT_STEP);
                let to = if up {
                    step.wait_ms.div_euclid(WAIT_STEP).saturating_add(1)
                } else {
                    below
                };
                intent = Some(change(DraftChange::Wait(at, to.saturating_mul(WAIT_STEP))));
            }
            ui.add_space(10.0);
        }
        kbd(ui, &names, pal);
    });
    intent
}

fn scene(
    ui: &mut Ui,
    core: &AppCore,
    draft: &Draft,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let scenes = &core.scenes.library().scenes;
    let mut intent = None;
    group_title(ui, "Scene", pal);
    group(ui, pal, |ui| {
        if scenes.is_empty() {
            let line = RowSpec {
                value: Some("\u{2014}"),
                ..spec("No scenes yet", Some("Make one under Settings, Scenes."))
            };
            row(ui, svgs, &line, pal);
            return;
        }
        ui.add_space(14.0);
        let on = |name: &str| draft.scene.as_deref() == Some(name);
        let chip = |label| ChipSpec {
            label,
            on: on(label),
            pending: false,
            enabled: true,
            dot: None,
        };
        let specs: Vec<ChipSpec<'_>> = scenes.iter().map(|s| chip(s.name.as_str())).collect();
        let names: Vec<String> = scenes
            .iter()
            .map(|s| format!("Scene: {}", s.name))
            .collect();
        let picked = crate::screens::sony_touch::pick_specs(ui, &specs, &names, pal.accent, pal);
        if let Some(scene) = picked.and_then(|i| scenes.get(i)) {
            intent = Some(change(DraftChange::Scene(scene.name.clone())));
        }
    });
    intent
}
