//! The knobs, the layout options and the times for tapping and holding of a keyboard (design/mock/try-it.js, "Nine settings", approved
//! 2026-12-26 by the coordinator, under the owner's delegation). No egui.

use dc_api::ApiError;
use dc_api::WriteOutcome;
use dc_api::input_devices::{
    Extra, ExtraTakes, ExtraView, Extras, extra_action, extra_code, extra_sub, extra_title,
    extra_value, key_change,
};

use super::names::action_name;
use crate::view::galaxy::WriteLine;
use crate::view::kit::{Choice, Opt, Range, Row, Slider, Switch, Value, sentence};

/// The title of the group with the way to the page of the knobs, and of that page.
pub const KNOBS: &str = "Knobs";
/// The row that leads there.
pub const WHAT_KNOBS_DO: &str = "What each knob does";
/// The last line of that page.
pub const KEEPS: &str = "The keyboard keeps this itself, also on another computer.";
const LAYOUT: &str = "Layout";
const TAPPING: &str = "Tapping and holding";
const BACK: &str = "Put the original back";
/// The button of that row.
pub const PUT_BACK: &str = "Put it back";
/// What a knob can be given on its page, as `dcx` writes it.
const FOR_A_KNOB: [&str; 13] = [
    "mute",
    "volume-down",
    "volume-up",
    "play-pause",
    "previous-track",
    "next-track",
    "page-up",
    "page-down",
    "arrow-left",
    "arrow-right",
    "arrow-up",
    "arrow-down",
    "off",
];

/// The same for a key that the keyboard keeps by itself.
const FOR_A_KEY: [&str; 14] = [
    "esc",
    "delete",
    "insert",
    "home",
    "end",
    "f13",
    "f14",
    "mute",
    "volume-down",
    "volume-up",
    "play-pause",
    "previous-track",
    "next-track",
    "off",
];
/// The group with the way to those keys, and the title of their page.
pub const OWN_KEYS: &str = "Keys";
/// The row that leads there.
pub const WHAT_KEYS_DO: &str = "What its keys do";
/// The last line of that page.
pub const KEEPS_KEYS: &str = "The keyboard keeps this itself, also on another computer. Only keys that the keyboard says can be changed are \
                              listed.";
/// The group with the computers, and the button that opens the dialog.
pub const COMPUTERS: &str = "Other computers";
/// The button.
pub const SWITCH: &str = "Switch\u{2026}";

/// What the way to another computer asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaveStep {
    /// Open the dialog that asks first.
    Ask(u8),
    /// The dialog was confirmed.
    Go(u8),
}

/// What the dialog says before a device leaves this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaveWords {
    /// The question.
    pub title: String,
    /// What happens, and how it comes back.
    pub body: String,
    /// The whole of it.
    pub part: String,
    /// Where it goes.
    pub effect: String,
    /// The way back, short.
    pub way_back: String,
}

impl LeaveWords {
    /// For a "keyboard" or a "mouse" (`word`) that is `here` and is to go `to`; both from 0.
    #[must_use]
    pub fn new(word: &str, here: Option<u8>, to: u8) -> Self {
        let place = |at: u8| u16::from(at).saturating_add(1);
        let to = place(to);
        let keys = word == "keyboard";
        let way = match (here.map(place), keys) {
            (Some(n), true) => format!("press the key for computer {n} on the keyboard"),
            (None, true) => "press the key for this computer on the keyboard".to_owned(),
            (Some(n), false) => {
                format!("press the button on its underside until the light for {n} is on")
            }
            (None, false) => {
                "press the button on its underside until the light for this computer is on"
                    .to_owned()
            }
        };
        let hands = if keys {
            "and you can't type here with it"
        } else {
            "and you can't point here with it"
        };
        Self {
            title: format!("Switch to computer {to}?"),
            body: format!(
                "The {word} leaves this computer at once, {hands}. To bring it back, {way}."
            ),
            part: format!("The whole {word}"),
            effect: format!("Connects to computer {to}"),
            way_back: match (here.map(place), keys) {
                (Some(n), true) => format!("The key {n} on the keyboard"),
                (None, true) => "The key on the keyboard".to_owned(),
                (_, false) => "The button on its underside".to_owned(),
            },
        }
    }
}

/// The place of this computer among them, from 0.
#[must_use]
pub fn place_here(extras: &Extras) -> Option<u8> {
    extras.all.iter().find_map(|v| match (v.which, &v.value) {
        (Extra::Place(at), Ok(2)) => Some(at),
        _ => None,
    })
}

/// What a control asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtraAsk {
    /// Give it this value.
    Set(Extra, u32),
    /// Put back what it had before the first change here.
    Back(Extra),
}

impl ExtraAsk {
    fn which(self) -> Extra {
        match self {
            Self::Set(which, _) | Self::Back(which) => which,
        }
    }
}

/// What the hub knows of the changes.
#[derive(Debug, Clone, Copy, Default)]
pub struct ExtraState<'a> {
    /// What is on its way.
    pub waits: Option<ExtraAsk>,
    /// How the last one ended.
    pub ended: Option<(ExtraAsk, &'a Result<WriteOutcome, ApiError>)>,
    /// The place it is being sent to.
    pub leaving: Option<u8>,
    /// The place it did not go to, and why.
    pub stayed: Option<(u8, &'a str)>,
    /// Whether the device is on and nothing else is changed on it.
    pub free: bool,
}

/// A row of these groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtraRow {
    /// A control of the page kit.
    Kit(Row<ExtraAsk>),
    /// A computer the device can be with.
    Place {
        /// "Computer 2".
        title: String,
        /// What the device says of it.
        sub: &'static str,
        /// Which place this is, from 0, when the device can go there.
        to: Option<u8>,
        /// It is this computer.
        here: bool,
        /// Whether the button can be clicked.
        enabled: bool,
        /// What became of it.
        line: WriteLine,
    },
    /// What it was before, with a button.
    Back {
        /// What this is.
        title: &'static str,
        /// What it had.
        sub: String,
        /// What the button asks for.
        ask: ExtraAsk,
        /// Whether it can be clicked.
        enabled: bool,
    },
}

/// A titled card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraGroup {
    /// Its title.
    pub title: &'static str,
    /// Its rows.
    pub rows: Vec<ExtraRow>,
}

/// The line under one of them about its change, and what "Try again" asks for.
fn line_of(view: &ExtraView, state: ExtraState<'_>) -> (WriteLine, Option<ExtraAsk>) {
    let ours = |ask: &ExtraAsk| ask.which() == view.which;
    let title = extra_title(view);
    if let Some(ask) = state.waits.filter(ours) {
        let text = match ask {
            ExtraAsk::Set(_, value) => {
                format!("Changing {title} to {}\u{2026}", words(&view.takes, value))
            }
            ExtraAsk::Back(_) => format!("Putting {title} back\u{2026}"),
        };
        return (WriteLine::Waiting(text), None);
    }
    match state.ended.filter(|(ask, _)| ours(ask)) {
        None | Some((_, Ok(WriteOutcome::Confirmed))) => (WriteLine::None, None),
        Some((ask, Ok(WriteOutcome::NotStored | WriteOutcome::NotConfirmed))) => {
            let still = view.value.as_ref().map_or_else(
                |_| "What it has now is not known.".to_owned(),
                |now| format!("It is still {}.", words(&view.takes, *now)),
            );
            let text = format!("The keyboard did not confirm {title}. {still}");
            (WriteLine::NotConfirmed { text }, state.free.then_some(ask))
        }
        Some((_, Err(error))) => (WriteLine::Refused(sentence(&error.to_string())), None),
    }
}

fn control(view: &ExtraView, state: ExtraState<'_>) -> Row<ExtraAsk> {
    let (title, sub) = (extra_title(view), Some(extra_sub(view.which).to_owned()));
    let Ok(now) = view.value else {
        return Row::Value(Value {
            title,
            sub,
            value: None,
        });
    };
    let enabled = state.free && state.waits.is_none() && view.read_only.is_none();
    let set = |value| ExtraAsk::Set(view.which, value);
    let (line, retry) = line_of(view, state);
    let pending = |value| state.waits == Some(set(value));
    let notes: Vec<String> = view.read_only.map(sentence).into_iter().collect();
    match &view.takes {
        ExtraTakes::Switch => Row::Switch(Switch {
            title,
            sub,
            on: now != 0,
            pending: pending(u32::from(now == 0)),
            enabled,
            notes,
            target: set(u32::from(now == 0)),
            line,
            retry,
        }),
        ExtraTakes::Choices(all) => Row::Choice(Choice {
            title,
            sub,
            options: (all.iter())
                .map(|(number, name)| Opt {
                    label: name.clone(),
                    on: *number == now,
                    pending: pending(*number),
                    target: set(*number),
                })
                .collect(),
            enabled,
            notes,
            line,
            retry,
        }),
        ExtraTakes::Range { min, max, step, .. } => {
            let int = |n: u32| i32::try_from(n).unwrap_or(i32::MAX);
            let steps = (*min..=*max).step_by(usize::try_from(*step).unwrap_or(1).max(1));
            Row::Slider(Slider {
                title,
                sub,
                value: int(now),
                words: words(&view.takes, now),
                range: Range {
                    min: int(*min),
                    max: int(*max),
                    step: int(*step).max(1),
                },
                enabled,
                notes,
                targets: steps.map(set).collect(),
                line,
                retry,
            })
        }
        ExtraTakes::Keys | ExtraTakes::Stored { .. } | ExtraTakes::Place => Row::Value(Value {
            title,
            sub,
            value: Some(words(&view.takes, now)),
        }),
    }
}

fn rows<'a>(views: impl Iterator<Item = &'a ExtraView>, state: ExtraState<'_>) -> Vec<ExtraRow> {
    let with_back = |view: &ExtraView| {
        let original = view.original.filter(|_| view.is_changed());
        let back = original.map(|original| ExtraRow::Back {
            title: BACK,
            sub: format!(
                "{} was {}.",
                extra_title(view),
                words(&view.takes, original)
            ),
            ask: ExtraAsk::Back(view.which),
            enabled: state.free && state.waits.is_none(),
        });
        std::iter::once(ExtraRow::Kit(control(view, state)))
            .chain(back)
            .collect::<Vec<_>>()
    };
    views.flat_map(with_back).collect()
}

fn is_own_key(view: &ExtraView) -> bool {
    matches!(view.which, Extra::Key(_))
}

/// The line under [`WHAT_KEYS_DO`]; `None` for a keyboard that keeps none by itself.
#[must_use]
pub fn own_keys_line(extras: &Extras) -> Option<String> {
    let keys = || extras.all.iter().filter(|v| is_own_key(v));
    keys().next()?;
    let changed = match keys().filter(|v| v.is_changed()).count() {
        0 => "Nothing is changed here".to_owned(),
        n => format!("{n} changed"),
    };
    Some(format!(
        "Kept in the keyboard, also on another computer. {changed}"
    ))
}

/// The computers a device can be with.
fn places(extras: &Extras, state: ExtraState<'_>) -> Vec<ExtraRow> {
    let row = |v: &ExtraView| {
        let Extra::Place(at) = v.which else {
            return None;
        };
        let (sub, there, here) = match v.value {
            Ok(2) => ("This one", false, true),
            Ok(1) => ("Another one was connected here", true, false),
            Ok(_) => ("Nothing was connected here", false, false),
            Err(_) => (
                "The device does not say whether one was connected here",
                false,
                false,
            ),
        };
        let line = if state.leaving == Some(at) {
            WriteLine::Waiting("Switching\u{2026}".to_owned())
        } else {
            let why = state.stayed.filter(|(to, _)| *to == at);
            why.map_or(WriteLine::None, |(_, why)| {
                WriteLine::Refused(sentence(why))
            })
        };
        Some(ExtraRow::Place {
            title: extra_title(v),
            sub,
            to: there.then_some(at),
            here,
            enabled: state.free && state.waits.is_none(),
            line,
        })
    };
    extras.all.iter().filter_map(row).collect()
}

fn is_knob(view: &ExtraView) -> bool {
    matches!(view.which, Extra::Knob { .. })
}

/// The line under [`WHAT_KNOBS_DO`]; `None` for a keyboard without knobs.
#[must_use]
pub fn knobs_line(extras: &Extras) -> Option<String> {
    let knobs = || extras.all.iter().filter(|v| is_knob(v));
    let of = |v: &ExtraView| match v.which {
        Extra::Knob { layer, knob, .. } => Some((layer, knob)),
        Extra::Layout(_) | Extra::Tap(_) | Extra::Key(_) | Extra::Place(_) => None,
    };
    let (layer, knob) = knobs().filter_map(of).max()?;
    let count = |n: u8, one: &str| {
        let n = u16::from(n).saturating_add(1);
        format!("{n} {one}{}", if n == 1 { "" } else { "s" })
    };
    let changed = knobs().filter(|v| v.is_changed()).count();
    let changed = match changed {
        0 => "Nothing is changed here".to_owned(),
        n => format!("{n} changed"),
    };
    let (knobs, layers) = (count(knob, "knob"), count(layer, "layer"));
    Some(format!("{knobs}, in {layers}. {changed}"))
}

/// The groups on the page of the device, without the knobs.
#[must_use]
pub fn extra_groups(extras: &Extras, state: ExtraState<'_>) -> Vec<ExtraGroup> {
    let layout = extras
        .all
        .iter()
        .filter(|v| matches!(v.which, Extra::Layout(_)));
    let tapping = extras
        .all
        .iter()
        .filter(|v| matches!(v.which, Extra::Tap(_)));
    let all = [
        (LAYOUT, rows(layout, state)),
        (TAPPING, rows(tapping, state)),
        (COMPUTERS, places(extras, state)),
    ];
    let groups = all.map(|(title, rows)| ExtraGroup { title, rows });
    groups.into_iter().filter(|g| !g.rows.is_empty()).collect()
}

/// One way to turn a knob, in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnobCell {
    /// Which one.
    pub which: Extra,
    /// "Knob 1, turned left".
    pub name: String,
    /// What it does.
    pub does: String,
    /// It does something else than before the first change here.
    pub changed: bool,
    /// It cannot be changed.
    pub fixed: bool,
    /// A change of it is on its way.
    pub pending: bool,
}

/// The one that is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChosenKnob {
    /// Its name.
    pub name: String,
    /// What it does now.
    pub does: String,
    /// What it did before.
    pub sub: String,
    /// Whether the original can be put back.
    pub back: bool,
    /// What it can do: label, whether that is so now, whether it waits, what a click asks for.
    pub options: Vec<Opt<ExtraAsk>>,
    /// Whether a click is accepted.
    pub enabled: bool,
    /// The line about a change.
    pub line: WriteLine,
    /// What "Try again" asks for.
    pub retry: Option<ExtraAsk>,
}

/// The page "Knobs".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnobsPage {
    /// How many layers there are.
    pub layers: u8,
    /// The one that is shown, from 0.
    pub layer: u8,
    /// Its knobs.
    pub cells: Vec<KnobCell>,
    /// The open one.
    pub chosen: Option<ChosenKnob>,
}

/// A value in words, a key as the page of the keys calls it.
fn words(takes: &ExtraTakes, value: u32) -> String {
    match takes {
        ExtraTakes::Stored { .. } if value == 0 => sentence(&extra_value(takes, value))
            .trim_end_matches('.')
            .to_owned(),
        ExtraTakes::Keys | ExtraTakes::Stored { .. } => action_name(extra_action(takes, value)),
        ExtraTakes::Switch
        | ExtraTakes::Range { .. }
        | ExtraTakes::Choices(_)
        | ExtraTakes::Place => extra_value(takes, value),
    }
}

fn knob_name(view: &ExtraView) -> String {
    extra_title(view)
}

fn does(view: &ExtraView) -> String {
    let now = view.value.as_ref().map(|v| words(&view.takes, *v));
    now.unwrap_or_else(|_| "Not known".to_owned())
}

fn chosen(view: &ExtraView, state: ExtraState<'_>) -> ChosenKnob {
    let enabled = state.free && state.waits.is_none() && view.read_only.is_none();
    let option = |text: &&str| {
        let value = extra_code(&view.takes, key_change(text)?)?;
        let ask = ExtraAsk::Set(view.which, value);
        Some(Opt {
            label: words(&view.takes, value),
            on: (view.value.as_ref()).is_ok_and(|now| *now == value),
            pending: state.waits == Some(ask),
            target: ask,
        })
    };
    let (line, retry) = line_of(view, state);
    let original = view.original.filter(|_| view.is_changed());
    ChosenKnob {
        name: knob_name(view),
        does: format!("Does now: {}", does(view)),
        sub: match (view.read_only, original) {
            (Some(why), _) => sentence(why),
            (None, Some(original)) => {
                format!("The original: {}.", words(&view.takes, original))
            }
            (None, None) => "Not changed here.".to_owned(),
        },
        back: original.is_some() && enabled,
        options: if is_own_key(view) {
            FOR_A_KEY.iter().filter_map(option).collect()
        } else {
            FOR_A_KNOB.iter().filter_map(option).collect()
        },
        enabled,
        line,
        retry,
    }
}

/// Builds the page of the knobs, or of the keys that a keyboard keeps by itself (`own`). `open` is what was clicked: a layer, and a knob.
#[must_use]
pub fn knobs_page(
    extras: &Extras,
    own: bool,
    state: ExtraState<'_>,
    (layer, open): (Option<u8>, Option<Extra>),
) -> Option<KnobsPage> {
    let layer_of = |v: &ExtraView| match v.which {
        Extra::Knob { layer, .. } => (!own).then_some(layer),
        Extra::Key(_) => own.then_some(0),
        Extra::Layout(_) | Extra::Tap(_) | Extra::Place(_) => None,
    };
    let last = extras.all.iter().filter_map(layer_of).max()?;
    let layer = layer.filter(|l| *l <= last).unwrap_or(0);
    let shown: Vec<&ExtraView> = (extras.all.iter())
        .filter(|v| layer_of(v) == Some(layer))
        .collect();
    let first = || shown.first().copied();
    let open = shown.iter().find(|v| Some(v.which) == open).copied();
    Some(KnobsPage {
        layers: last.saturating_add(1),
        layer,
        cells: (shown.iter())
            .map(|v| KnobCell {
                which: v.which,
                name: knob_name(v),
                does: does(v),
                changed: v.is_changed(),
                fixed: v.read_only.is_some(),
                pending: state.waits.is_some_and(|ask| ask.which() == v.which),
            })
            .collect(),
        chosen: open.or_else(first).map(|v| chosen(v, state)),
    })
}
