//! The Sound presets page (design/mock/sound-presets.js): every text, and what can be pressed.

use dc_api::sound_preset::{Original, SoundPreset, current, describe, offer_of};
use dc_api::{DeviceSnapshot, EqPreset, Equalizer};
use dc_core::{Freshness, Reading};

use super::device::{display_name, link_is_connected};
use super::headphones::eq_preset_label;

/// The page's and the row's title.
pub const TITLE: &str = "Sound presets";
/// The row's group on the Sound page.
pub const ROW_GROUP: &str = "Presets";
/// The row's line.
pub const ROW_SUB: &str = "Voices, Less boom, Night: stored in the headphones";
/// The first group.
pub const WHERE: &str = "Where it is stored";
/// The slots that are not offered.
pub const OTHER_SLOTS: &str = "Custom 1 and Custom 2";
/// Why.
pub const OTHER_SLOTS_SUB: &str =
    "Not offered: nothing shows yet that the headphones keep a sound sent to them there.";
/// The presets' group.
pub const PRESETS: &str = "Presets";
/// The preset that is not offered.
pub const NEUTRAL: &str = "Closer to neutral";
/// Why.
pub const NEUTRAL_SUB: &str = "Not offered: it needs a measurement of this model that may be shared, and how many decibels one step is.";
/// The footnote.
pub const NOTE: &str = "Stored in the headphones, not on this computer. The presets are our own choice. They only lower, never raise, so loud passages do not distort because of them. The numbers are the headphones' own steps, not decibels.";
/// The question over the slot's content.
pub const ASK: &str = "Replace what is in Manual?";
/// The last group.
pub const UNDO: &str = "Undo";
/// Its row.
pub const PUT_BACK_TITLE: &str = "Put the original back";
/// The buttons.
pub const SWITCH: &str = "Switch to Manual";
/// Opens the question.
pub const STORE: &str = "Store\u{2026}";
/// Closes the question.
pub const CANCEL: &str = "Cancel";
/// Stores the preset.
pub const REPLACE: &str = "Replace";
/// Puts the original back.
pub const PUT_BACK: &str = "Put back";
/// The value of the preset that is in the slot.
pub const IN_MANUAL: &str = "In Manual";
/// The slot of headphones that are away.
pub const AWAY: &str = "Connect the headphones to see what is in it.";
/// The slot before the first reading.
pub const NOT_SAID: &str = "The headphones have not said which preset is in use.";
/// The copy could not be written.
pub const NO_COPY: &str =
    "What is in Manual could not be saved on this computer, so nothing was changed.";
/// The copy cannot be read.
pub const COPY_UNREADABLE: &str =
    "The copy of the old values on this computer cannot be read, so nothing is changed here.";

/// The copy of the old values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Copy<'a> {
    /// Being read.
    Reading,
    /// Read.
    Read(&'a Original),
    /// It cannot be read, or there is no place for one.
    Unreadable,
}

/// What runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doing {
    /// The slot is being chosen.
    Opening,
    /// A preset is being stored.
    Storing(SoundPreset),
    /// The original is being put back.
    PuttingBack,
}

/// How the last change ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// Kept.
    Kept(Doing),
    /// Not confirmed, or not kept.
    NotKept(Doing),
    /// The original is back; the preset used before, and whether it is in use again.
    Restored(Option<EqPreset>, bool),
    /// The copy could not be written.
    NoCopy,
}

/// What the page is drawn from, beside the device.
#[derive(Debug, Clone, Copy)]
pub struct State<'a> {
    /// The copy of the old values.
    pub copy: Copy<'a>,
    /// The change that runs on this device, and whether it is at its check.
    pub doing: Option<(Doing, bool)>,
    /// A change runs on some device.
    pub busy: bool,
    /// How the last one ended.
    pub notice: Option<Notice>,
}

/// A line under the slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Its words.
    pub text: String,
    /// It says something went wrong.
    pub error: bool,
    /// Something is waited for.
    pub spinning: bool,
}

/// A preset's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetRow {
    /// Which.
    pub preset: SoundPreset,
    /// What it does, and its values under it.
    pub sub: String,
    /// It is what the slot has.
    pub stored: bool,
}

/// The page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// The slot's name.
    pub slot: String,
    /// What is in the slot, or why that is not known.
    pub slot_sub: String,
    /// "Switch to Manual": `None` without the button, else whether it can be pressed.
    pub switch: Option<bool>,
    /// What runs or how it ended.
    pub line: Option<Line>,
    /// The presets.
    pub presets: Vec<PresetRow>,
    /// The slot's values, when a preset can be stored over them now.
    pub over: Option<[i8; 6]>,
    /// The line of the question, for those values.
    pub ask_sub: String,
    /// "Put the original back": its line.
    pub undo: Option<String>,
}

/// Whether the device has the page.
#[must_use]
pub fn has_page(device: &DeviceSnapshot) -> bool {
    offer_of(device).is_some()
}

/// A preset's name here, where the page speaks of both custom slots.
fn label(preset: EqPreset) -> String {
    if preset == EqPreset::Custom1 {
        "Custom 1".to_owned()
    } else {
        eq_preset_label(preset)
    }
}

/// What the headphones last confirmed on this link, also while a change waits.
fn shown(device: &DeviceSnapshot) -> Option<Equalizer> {
    if !link_is_connected(device) {
        return None;
    }
    let Reading::Value { value, freshness } = &device.equalizer else {
        return None;
    };
    match freshness {
        Freshness::Live { .. } | Freshness::Snapshot { .. } => Some(*value.shown()),
        Freshness::Stale { .. } => None,
    }
}

fn line(name: &str, state: &State<'_>, in_slot: bool) -> Option<Line> {
    let wait = |text| Line {
        text,
        error: false,
        spinning: true,
    };
    let said = |text, error| Line {
        text,
        error,
        spinning: false,
    };
    if let Some((doing, checking)) = state.doing {
        return Some(wait(match doing {
            Doing::Opening => format!("Waiting for {name} to switch to Manual\u{2026}"),
            Doing::Storing(p) if checking => {
                format!("Checking that {name} kept {}\u{2026}", p.name())
            }
            Doing::Storing(p) => format!("Waiting for {name} to confirm {}\u{2026}", p.name()),
            Doing::PuttingBack => "Putting the original back\u{2026}".to_owned(),
        }));
    }
    let Some(notice) = state.notice else {
        return (state.copy == Copy::Unreadable).then(|| said(COPY_UNREADABLE.to_owned(), true));
    };
    let above = if in_slot {
        " What Manual has now is shown above."
    } else {
        ""
    };
    Some(match notice {
        Notice::Kept(Doing::Storing(p)) => said(format!("{name} kept {}.", p.name()), false),
        Notice::Kept(Doing::Opening | Doing::PuttingBack) => return None,
        Notice::NotKept(Doing::Opening) => said(
            format!("{name} did not confirm the switch to Manual."),
            true,
        ),
        Notice::NotKept(Doing::Storing(p)) => said(
            format!("{name} did not confirm that it kept {}.{above}", p.name()),
            true,
        ),
        Notice::NotKept(Doing::PuttingBack) => said(
            format!("{name} did not confirm that the original is back.{above}"),
            true,
        ),
        Notice::Restored(None | Some(EqPreset::Manual), _) => {
            said("The original is back in Manual.".to_owned(), false)
        }
        Notice::Restored(Some(before), again) => {
            let before = label(before);
            if again {
                let text = format!("The original is back in Manual, and {before} is in use again.");
                said(text, false)
            } else {
                let text = format!(
                    "The original is back in Manual. {name} did not confirm the switch to {before}."
                );
                said(text, true)
            }
        }
        Notice::NoCopy => said(NO_COPY.to_owned(), true),
    })
}

/// The page of `device`; `None` for a model that is not offered presets. `writing`: a request of
/// the device waits for its answer.
#[must_use]
pub fn page(device: &DeviceSnapshot, state: State<'_>, writing: bool) -> Option<Page> {
    let offer = offer_of(device)?;
    let name = display_name(device);
    let shown = shown(device);
    let in_slot = shown.filter(|e| e.preset == offer.slot).map(|e| e.bands);
    let free = !state.busy && !writing && matches!(state.copy, Copy::Read(_));
    let connected = link_is_connected(device);
    let slot_sub = match (shown, in_slot) {
        (_, Some(bands)) => format!("Now in it: {}", describe(bands)),
        (Some(other), None) => format!(
            "{} is in use. The headphones show what is in Manual only while it is in use.",
            label(other.preset)
        ),
        (None, None) if connected => NOT_SAID.to_owned(),
        (None, None) => AWAY.to_owned(),
    };
    let presets = offer
        .presets
        .iter()
        .map(|(preset, bands)| PresetRow {
            preset: *preset,
            sub: format!("{}\n{}", preset.about(), describe(*bands)),
            stored: in_slot == Some(*bands) && state.doing.is_none(),
        })
        .collect();
    let undo = match state.copy {
        Copy::Read(original) => original.replaced.as_ref().map(|r| {
            let old = describe(r.bands);
            match original.before.filter(|b| *b != offer.slot) {
                Some(before) => format!("{old}. Then {} is in use again.", label(before)),
                None => format!("{old}."),
            }
        }),
        Copy::Reading | Copy::Unreadable => None,
    };
    Some(Page {
        slot: label(offer.slot),
        slot_sub,
        switch: (shown.is_some() && in_slot.is_none()).then_some(free && current(device).is_some()),
        line: line(&name, &state, in_slot.is_some()),
        presets,
        over: current(device).and(in_slot).filter(|_| free),
        ask_sub: in_slot.map_or_else(String::new, |bands| {
            format!(
                "Now in it: {}. It is kept on this computer, so you can put it back.",
                describe(bands)
            )
        }),
        undo,
    })
}

#[cfg(test)]
mod tests;
