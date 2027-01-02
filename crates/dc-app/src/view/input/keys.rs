//! The pages of what each key or button does and how deep each key must go, as plain data
//! (design/mock/inputs.js `keysPage` and `readPage`).
//!
//! What a key does is always what the device last said. A change is chosen from a list: what a person types or
//! clicks is never read.

use std::collections::BTreeSet;

use dc_api::input_devices::{
    ComputerKey, DeeperChange, DepthChange, DepthLimits, InputField, InputKeys, InputSnapshot,
    InputState, KeyAction, KeyChange, KeyCopyChoice, KeyDepth, KeyMap, KeyMemory, KeyOffer,
    KeyPosition, KeyRequest, KeySet, KeyWrite, LayerKey, LightZone, MacroId, MacroThere, MoreKeys,
    MouseFunction, NOT_STORED, PressDepth, RapidDistances, RapidMove, RapidMoves, distance_words,
};
use dc_api::{ApiError, WriteOutcome};
use dc_core::{DeviceId, Freshness, Reading};

use super::names::{
    self, Board, Kind, LAYER_HELD, OF_A_BUTTON, OF_A_KEY, OF_ITS_OWN_BUTTON, action_name,
    action_of, full_name, in_a_sentence,
};
use super::page::{loses_power, off_note, refusal, with};
use super::{Ask, ReadEnd, name, time_of, word};
use crate::input_macros::{MacroAsk, MacroState};
use crate::view::galaxy::WriteLine;
use crate::view::headset::Banner;
use crate::view::kit::sentence;
use crate::view::time::{Now, day_time};

/// What was last asked of the keys here.
pub type KeyAsk<'a> = Ask<'a, KeyRequest>;

/// What was last asked here: of the keys, and which copy is the original.
#[derive(Debug, Clone, Copy)]
pub struct KeyAsks<'a> {
    /// A change.
    pub change: KeyAsk<'a>,
    /// The choice of a copy.
    pub copy: Ask<'a, KeyCopyChoice>,
    /// Of the macros.
    pub macros: MacroState<'a>,
}

/// What is open on a page about keys. Only the page keeps it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Opened {
    /// The key.
    pub key: Option<KeyPosition>,
    /// The layer, counted from 1.
    pub layer: Option<u16>,
    /// Which keys the page of the depths is about.
    pub picks: Picks,
}

/// Copies of what the keys did that were made under another name. Nothing can be changed before one is chosen, and
/// none is chosen in advance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OlderCopies {
    /// What this is about.
    pub text: String,
    /// Each copy with its title and the line under it.
    pub copies: Vec<(DeviceId, String, String)>,
    /// Whether one can be chosen now.
    pub enabled: bool,
    /// The line about the choice.
    pub line: WriteLine,
}

mod bottom;
mod by_depth;
mod deeper;
mod jobs;
mod layers;
mod ready;
mod several;
mod together;

pub use bottom::LineAt;
use bottom::zone_of;
pub use by_depth::{DEEP_POINTS, DeepCell, DeepDraft, DeepPoint, DeepRow, DeepView};
pub use deeper::{DOES_TITLE, DeeperRow, DeeperView, GUARD_TITLE, PRESSES, Slides};
use deeper::{changed_deeper, time_before};
pub(in crate::view::input) use jobs::jobs_sub;
pub use jobs::{
    ChosenJob, JOBS_ROW, JOBS_TITLE, JobCell, JobClick, JobDraft, JobKind, JobsView, PairWay,
    SecondKey, TapTime, has_jobs, jobs_page,
};
pub use layers::LayerPart;
pub use ready::{
    PUT_BACK, READY, READY_LEAD, ReadyChange, ReadyList, ReadyView, ready_list, ready_name,
    ready_page, ready_sub,
};
pub(super) use several::few;
pub use several::{Choice, Picked, Picks, Target};
use several::{asked_moves, hint_of_several};
use together::is_several;
pub use together::{Together, TogetherDraft};

/// The page of the keys, or of their depths.
#[derive(Debug, Clone, PartialEq)]
pub enum KeysPage<T> {
    /// The first read is in flight.
    Loading {
        /// The title over the skeleton.
        title: &'static str,
        /// What is waited for.
        note: String,
    },
    /// They could not be read: why.
    Notice(Banner),
    /// Nothing: the banner of the page says why.
    Nothing,
    /// The keys.
    Shown(Box<T>),
}

/// How the keys are drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum Drawing {
    /// A keyboard.
    Board(Board),
    /// A list, and the places of some of them in the drawing of a mouse.
    List(Vec<(usize, [f32; 2])>),
}

/// How many keys were changed here, in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Count {
    /// The words.
    pub text: String,
    /// Whether there are any.
    pub some: bool,
}

/// One key or button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyCell {
    /// Which one.
    pub position: KeyPosition,
    /// Its name in words.
    pub name: String,
    /// What it does, as the device said it.
    pub now: Option<KeyAction>,
    /// What its cap shows.
    pub cap: String,
    /// What it does.
    pub does: String,
    /// The same, when that is not what is printed on it.
    pub instead: Option<String>,
    /// It does something else than before the first change here.
    pub changed: bool,
    /// It cannot be changed here.
    pub fixed: bool,
    /// A change of it waits.
    pub pending: bool,
}

/// An action to choose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionChip {
    /// Its label.
    pub label: String,
    /// What a click asks for.
    pub change: KeyChange,
    /// The key does it now.
    pub on: bool,
    /// A change to it waits.
    pub pending: bool,
}

impl ActionChip {
    /// The whole name of what it asks for, where the label is short.
    #[must_use]
    pub fn whole(&self) -> String {
        action_of(self.change).map_or_else(|| self.label.clone(), action_name)
    }
}

/// The macros to choose from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroChips {
    /// Those in the mouse, with whether the button has it and whether that waits.
    pub all: Vec<(MacroId, String, bool, bool)>,
    /// Whether there is room for a new one.
    pub room: bool,
    /// In place of them, while they are not known, and whether that is a wait.
    pub instead: Option<(String, bool)>,
    /// The one the button has, and what it does.
    pub has: Option<(MacroId, String, String)>,
}

/// The key that is chosen in the drawing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChosenKey {
    /// Which one.
    pub position: KeyPosition,
    /// Its name.
    pub name: String,
    /// "Does now: …".
    pub does: String,
    /// The same as the device said it.
    pub now: Option<KeyAction>,
    /// What it did before, or why it cannot be changed.
    pub sub: String,
    /// Whether "Put the original back" can be used; `None` for a key that cannot be changed.
    pub back: Option<bool>,
    /// The kinds of action; none for a key that cannot be changed.
    pub kinds: Vec<Kind>,
    /// The kind of what it does now.
    pub kind: Kind,
}

/// Which of the keyboard's profiles is in use, and the others.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfilePick {
    /// "Profile 1" and so on, in the order the keyboard has them.
    pub labels: Vec<String>,
    /// The one in use.
    pub in_use: usize,
    /// What to know about them.
    pub note: String,
    /// Whether another one can be chosen now.
    pub enabled: bool,
    /// The line about the last change of it.
    pub line: WriteLine,
}

/// The page of what each key or button does.
#[derive(Debug, Clone, PartialEq)]
pub struct KeysView {
    /// The title over the drawing.
    pub title: &'static str,
    /// The choice between older copies, when there is one to make.
    pub older: Option<OlderCopies>,
    /// The saved copy is one that no key can be changed against: whether a new one can be made now.
    pub renew: Option<bool>,
    /// The profiles of the keyboard, when it goes through several of them.
    pub profiles: Option<ProfilePick>,
    /// The layers, when there are several, and the one that is shown.
    pub layers: Option<(Vec<u16>, u16)>,
    /// The two layers are the two presses of a key.
    pub presses: bool,
    /// What the second layer of a mouse is, and whether a button leads there.
    pub layer_note: Option<String>,
    /// Its keys, in the order of the offers.
    pub keys: Vec<KeyCell>,
    /// How they are drawn.
    pub drawing: Drawing,
    /// How many are changed; `None` when none can be.
    pub count: Option<Count>,
    /// How to choose one.
    pub hint: String,
    /// The one that is chosen.
    pub chosen: Option<ChosenKey>,
    /// The macros it can have, on a mouse that stores them.
    pub macros: Option<MacroChips>,
    /// The line about the last change.
    pub line: WriteLine,
    /// What "Try again" asks for, when the line offers it.
    pub retry: Option<KeyRequest>,
    /// "Put every original back": whether it can be used and what it says; `None` when no key can be changed.
    pub back_all: Option<(bool, String)>,
    /// The footnote.
    pub footnote: String,
    /// The change that waits.
    waits: Option<KeyRequest>,
    /// What a button can do to the mouse itself.
    functions: Vec<MouseFunction>,
    /// What a key can do besides.
    more: MoreKeys,
    /// What a button cannot be given.
    not_possible: Vec<(KeyPosition, KeyChange)>,
    /// "Layers" and "Tap and hold" for the chosen key.
    layer_parts: [Vec<LayerPart>; 2],
    /// What to know before the chosen key is changed: a title and a text each.
    pub layer_notes: Vec<(String, String)>,
    /// Whether anything can be changed now.
    pub enabled: bool,
}

impl KeysView {
    /// The change that waits for the device.
    #[must_use]
    pub fn waits_for(&self) -> Option<KeyRequest> {
        self.waits
    }

    /// The line under those chips, where one of them does more than its name says.
    #[must_use]
    pub fn chips_note(&self, kind: Kind) -> Option<&'static str> {
        let sleep = MouseFunction::Computer(ComputerKey::Sleep);
        let has = kind == Kind::Computer && self.functions.contains(&sleep);
        has.then_some("\u{201c}Computer sleeps\u{201d}: the computer goes to sleep at once.")
    }

    /// The actions of `kind` for the chosen key.
    #[must_use]
    pub fn chips(&self, kind: Kind) -> Vec<ActionChip> {
        let Some(chosen) = &self.chosen else {
            return Vec::new();
        };
        let chip = |change: KeyChange| {
            let action = action_of(change)?;
            let on = chosen.now == Some(action);
            Some(ActionChip {
                label: action_name(action),
                change,
                on,
                pending: !on && self.waits == Some(KeyRequest::One(chosen.position, change)),
            })
        };
        let changes = kind.changes(&self.functions);
        // What this button would refuse has no chip.
        let can = |c: &KeyChange| !self.not_possible.contains(&(chosen.position, *c));
        changes.into_iter().filter(can).filter_map(chip).collect()
    }
}

/// Whether the device has a page of its keys, or is still to say so.
#[must_use]
pub fn has_keys(s: &InputSnapshot, read: ReadEnd<'_>) -> bool {
    s.keys.is_some() || !matches!(read, Some(Err(ApiError::NotSupported { .. })))
}

/// Whether the device has a page of its key depths, or is still to say so.
#[must_use]
pub fn has_depths(s: &InputSnapshot, read: ReadEnd<'_>) -> bool {
    match &s.keys {
        Some(keys) => keys.uses_profile_defaults() || !keys.depths.is_empty(),
        None => word(s) == "keyboard" && has_keys(s, read),
    }
}

/// "What each key does", or button.
#[must_use]
pub fn keys_title(s: &InputSnapshot) -> &'static str {
    if word(s) == "mouse" {
        "What each button does"
    } else {
        "What each key does"
    }
}

/// The title of the page of the depths, and of the row that leads to it.
pub const DEPTH_TITLE: &str = "How deep each key must go";

/// One key or button, in a sentence.
#[must_use]
pub fn part(s: &InputSnapshot) -> &'static str {
    if word(s) == "mouse" { "button" } else { "key" }
}

/// "2 keys".
fn some(n: usize, part: &str) -> String {
    format!("{n} {part}{}", if n == 1 { "" } else { "s" })
}

/// How many keys were changed here: what they do, or how deep they go.
fn all_changed(keys: &InputKeys) -> usize {
    let mut all: Vec<KeyPosition> = keys.changed.iter().map(|b| b.position).collect();
    let jobs = keys.changed_jobs.iter().map(|(position, _)| *position);
    all.extend(changed_in_depth(keys).chain(jobs));
    if keys.deeper.is_some() {
        // What its second press does is of the same key.
        for position in &mut all {
            *position = position.of_layer().1.into();
        }
    }
    all.sort_unstable();
    all.dedup();
    all.len()
}

/// The keys that react in another way than before: their depth, or rapid trigger.
fn changed_in_depth(keys: &InputKeys) -> impl Iterator<Item = KeyPosition> {
    let depths = keys.changed_depths.iter().map(|(position, _)| *position);
    let rapid = keys.changed_rapid.iter().map(|(position, _)| *position);
    let moves = keys.changed_moves.iter().map(|(position, _)| *position);
    let bottoms = keys.changed_bottoms.iter().map(|(position, _)| *position);
    let ends = keys.changed_let_go.iter().chain(&keys.changed_tops);
    let ends: BTreeSet<KeyPosition> = ends.map(|(position, _)| *position).collect();
    let low = |p: &KeyPosition| keys.changed_bottoms.iter().any(|(d, _)| d == p);
    let deep = |p: &KeyPosition| keys.changed_depths.iter().any(|(d, _)| d == p);
    let quick = |p: &KeyPosition| keys.changed_rapid.iter().any(|(d, _)| d == p);
    let far = |p: &KeyPosition| keys.changed_moves.iter().any(|(d, _)| d == p);
    let farther = |p: &KeyPosition| keys.changed_moves.iter().any(|(d, _)| d == p);
    depths
        .chain(rapid.filter(move |p| !deep(p)))
        .chain(moves.filter(move |p| !deep(p) && !quick(p)))
        .chain(bottoms.filter(move |p| !deep(p) && !quick(p) && !far(p)))
        .chain(
            ends.into_iter()
                .filter(move |p| !deep(p) && !quick(p) && !far(p) && !low(p)),
        )
        .chain(changed_deeper(keys).filter(move |p| !deep(p) && !quick(p) && !farther(p)))
        // A changed profile default can alter every effective depth without changing a single key.
        .filter(|_| keys.profile_keys.is_empty())
        .chain(
            keys.profile_keys
                .iter()
                .filter(|k| k.changed)
                .map(|k| k.position),
        )
}

/// The settings of these that go back with the buttons, in a sentence, in the order of the page.
fn settings_in_words(has: impl Fn(InputField) -> bool) -> Vec<&'static str> {
    let lights = [LightZone::Whole, LightZone::Logo, LightZone::Stages];
    let all = [
        (has(InputField::DpiStages), "the DPI stages"),
        (has(InputField::DpiShift), "the shift DPI"),
        (has(InputField::DpiStart), "the DPI at the start"),
        (has(InputField::LiftOff), "the lift-off distance"),
        (
            lights.into_iter().any(|z| has(InputField::Light(z))),
            "the lights",
        ),
        (has(InputField::PollingRate), "the polling rate"),
    ];
    let has = all.into_iter().filter(|(has, _)| *has);
    has.map(|(_, words)| words).collect()
}

/// "a, b and c".
pub(super) fn listed_of(all: &[String]) -> String {
    let all: Vec<&str> = all.iter().map(String::as_str).collect();
    listed(&all)
}

fn listed(all: &[&str]) -> String {
    match all {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// The settings that go back with the buttons, in a sentence; `None` when none was changed.
fn changed_settings(keys: &InputKeys) -> Option<String> {
    let words = settings_in_words(|f| keys.changed_settings.contains(&f));
    (!words.is_empty()).then(|| listed(&words))
}

/// What putting every original back does, for its dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PutBack {
    /// The question's text.
    pub text: String,
    /// The part it is about.
    pub part: String,
    /// The effect.
    pub effect: String,
}

/// The dialog of putting every original back. `None` while that cannot be done.
#[must_use]
pub fn put_back(s: &InputSnapshot) -> Option<PutBack> {
    let keys = s.keys.as_ref()?;
    let (n, part) = (all_changed(keys), part(s));
    let settings = changed_settings(keys);
    if (n == 0 && settings.is_none() && !keys.kept_here) || !keys.has_backup || is_old(s, &keys.map)
    {
        return None;
    }
    if let Some(settings) = settings {
        let too = if n == 0 {
            String::new()
        } else {
            format!("{} and ", some(n, part))
        };
        return Some(PutBack {
            text: format!(
                "Every {part} does again what it did before the first change made here, and {settings} are as they were \
                 then, too. Your changes will be gone."
            ),
            part: {
                // These two always; the others are named when they were changed.
                let always = [InputField::DpiStages, InputField::PollingRate];
                let words = settings_in_words(|f| {
                    always.contains(&f) || keys.changed_settings.contains(&f)
                });
                let all = format!("All {part}s");
                let parts: Vec<&str> = std::iter::once(all.as_str()).chain(words).collect();
                format!("{}, in the profile in use", listed(&parts))
            },
            effect: format!("{too}{settings} put back"),
        });
    }
    let (deep, all) = if keys.limits.is_some() {
        (
            ", and goes as deep as it did,",
            "All keys and depths, in this profile".to_owned(),
        )
    } else {
        ("", format!("All {part}s, in the profile in use"))
    };
    if n == 0 {
        return Some(PutBack {
            text: "The profile in the keyboard gets back what it had before the first change made here."
                .to_owned(),
            part: all,
            effect: "What the profile had is stored again".to_owned(),
        });
    }
    let changes = some(n, "change");
    let what = if keys.uses_profile_defaults() {
        "Each key gets back its original settings, including which ones follow the profile. The profile default stays as it is.".to_owned()
    } else {
        format!("Every {part} does again what it did{deep} before the first change made here.")
    };
    Some(PutBack {
        text: format!("{what} Your {changes} will be gone."),
        part: all,
        effect: format!("{} put back", some(n, part)),
    })
}

/// In place of the original of a button whose copy was made while it played a macro of this app.
const NO_ORIGINAL: &str =
    "What it did before can't be put back. Choose what it should do; the macro stays in the mouse.";
/// Why no key is changed while the keyboard can be using a profile that has no copy.
const OTHER_KEYS: &str = "Some keys do neither what they did at first nor what you changed them to. This keyboard has several \
                          profiles and doesn't say which one it uses, so nothing is changed here. Choose the profile you \
                          changed first, or undo what another program changed.";

/// The line under the row that leads to the page of the keys.
pub(super) fn keys_sub(s: &InputSnapshot, read: ReadEnd<'_>) -> Option<String> {
    let Some(keys) = &s.keys else {
        return match read {
            None | Some(Ok(()) | Err(ApiError::NotSupported { .. })) => None,
            Some(Err(_)) => Some("Not read".to_owned()),
        };
    };
    Some(if keys.other_keys.is_some() {
        "The keyboard can be using another profile".to_owned()
    } else if keys.fixed.is_some() || keys.offers.iter().all(|o| o.read_only.is_some()) {
        "They can't be changed here".to_owned()
    } else if keys.older.is_empty() {
        count(keys.changed.len()).text
    } else {
        "Choose first which ones are the original".to_owned()
    })
}

/// The line under the row that leads to the page of the depths.
pub(super) fn depths_sub(s: &InputSnapshot) -> Option<String> {
    let all = || s.keys.iter().flat_map(|k| &k.depths).map(|d| d.press);
    let (least, most) = (all().min()?, all().max()?);
    Some(if least == most {
        mm(most)
    } else {
        format!("{} to {}", number(least), mm(most))
    })
}

/// The change of a key that was asked for and did not end well.
pub(super) fn asked(s: &InputSnapshot) -> Option<&KeyRequest> {
    match s.keys.as_ref()?.change.as_ref()? {
        KeyWrite::NotConfirmed { requested, .. } | KeyWrite::OtherChanged { requested, .. } => {
            Some(requested)
        }
        // It was done.
        KeyWrite::Pending { .. } | KeyWrite::NotStored { .. } => None,
    }
}

/// The change of a key that the device did not confirm, for its notice.
pub(super) fn failed(s: &InputSnapshot) -> Option<String> {
    let keys = s.keys.as_ref()?;
    let requested = match &keys.change {
        Some(KeyWrite::NotConfirmed { requested, .. }) => requested,
        Some(KeyWrite::OtherChanged { .. }) => {
            return Some(format!("A change reached another {}", part(s)));
        }
        Some(KeyWrite::Pending { .. } | KeyWrite::NotStored { .. }) | None => return None,
    };
    let told = Told {
        s,
        keys,
        ask: Ask::Nothing,
        macros: MacroState::Nothing,
        old: is_old(s, &keys.map),
        waits: None,
        enabled: false,
    };
    Some(match requested {
        KeyRequest::PutAllBack => format!("Not every {} has its original back", part(s)),
        KeyRequest::Profile(at) => {
            format!("Profile {} is not in use", u16::from(*at).saturating_add(1))
        }
        KeyRequest::Keep => "How the keys react was not stored whole".to_owned(),
        KeyRequest::Ready(set) => format!("Not every key has \u{201c}{}\u{201d}", ready_name(*set)),
        KeyRequest::Unready => "Not every key has back what it had before the set".to_owned(),
        KeyRequest::One(position, _) | KeyRequest::Macro(position) => {
            let still = told.sentence(*position).filter(|_| !told.old);
            let still = still.map_or_else(
                || "what it does now is not known".to_owned(),
                |does| format!("still {does}"),
            );
            format!("{}: {still}", told.named(*position))
        }
        KeyRequest::Job(position, _) => jobs::failed_job(&told, *position),
        KeyRequest::Deeper(position, change) => {
            let still = deeper::still(keys, *position, *change).filter(|_| !told.old);
            let still = still.unwrap_or_else(|| "what it has now is not known".to_owned());
            format!("{}: {still}", told.switch(*position))
        }
        KeyRequest::Depths(..) => "Not every key took the change of its depth".to_owned(),
        KeyRequest::Depth(position, change) => {
            let depth = told.depth(*position).filter(|_| !told.old);
            let still = depth.map_or_else(
                || "how deep it goes now is not known".to_owned(),
                |d| format!("still {}", still_is(*change, *d)),
            );
            format!("{}: {still}", told.switch(*position))
        }
    })
}

pub(super) fn count(n: usize) -> Count {
    Count {
        text: if n == 0 {
            "Nothing is changed here".to_owned()
        } else {
            format!("{n} changed")
        },
        some: n > 0,
    }
}

/// A depth in millimetres, with one decimal place or two.
fn number(PressDepth(depth): PressDepth) -> String {
    let (whole, rest) = (depth.div_euclid(100), depth.rem_euclid(100));
    let text = format!("{whole}.{rest:02}");
    text.strip_suffix('0').map(str::to_owned).unwrap_or(text)
}

/// What of `now` a change of it would have changed.
fn moves_in_words(moves: RapidMoves) -> String {
    let (press, release) = (distance_words(moves.press), distance_words(moves.release));
    format!("{press} down and {release} up")
}

fn still_is(change: DepthChange, now: KeyDepth) -> String {
    match (change, now.rapid) {
        (DepthChange::Rapid(_), true) => "with rapid trigger".to_owned(),
        (DepthChange::Rapid(_), false) => "without rapid trigger".to_owned(),
        (DepthChange::Distances(_), _) if let Some(moves) = now.moves => {
            format!("with {}", moves_in_words(moves))
        }
        (DepthChange::Top(_), _) if let Some(top) = now.ends.and_then(|e| e.top) => {
            distance_words(top)
        }
        (DepthChange::LetGo(_), _) if let Some(release) = now.ends.and_then(|e| e.release) => {
            distance_words(release)
        }
        (DepthChange::Bottom(_), _) if let Some(ends) = now.ends => distance_words(ends.bottom),
        (
            DepthChange::To(_)
            | DepthChange::Distances(_)
            | DepthChange::Bottom(_)
            | DepthChange::LetGo(_)
            | DepthChange::Top(_)
            | DepthChange::Original,
            _,
        ) => mm(now.press),
    }
}

fn mm(depth: PressDepth) -> String {
    format!("{} mm", number(depth))
}

/// The page while there are no keys to show.
fn without_keys<T>(s: &InputSnapshot, read: ReadEnd<'_>, title: &'static str) -> KeysPage<T> {
    let (it, part) = (word(s), part(s));
    match (&s.state, read) {
        (InputState::On, Some(Err(error))) => KeysPage::Notice(Banner {
            warn: true,
            title: format!("Device Center could not read the {part}s of this {it}."),
            text: format!(
                "{} It is tried again every minute.",
                sentence(&error.to_string())
            ),
        }),
        (InputState::On | InputState::NotReadYet, _) => KeysPage::Loading {
            title,
            note: format!(
                "Waiting for the {it} to say what its {part}s do. This can take some seconds."
            ),
        },
        (
            InputState::Off
            | InputState::NoAnswer
            | InputState::NoAccess
            | InputState::Unplugged
            | InputState::Failed(_),
            _,
        ) => KeysPage::Nothing,
    }
}

/// Whether what the keys do is not current.
fn is_old(s: &InputSnapshot, map: &Reading<KeyMap>) -> bool {
    let stale = match map {
        Reading::Value { freshness, .. } => match freshness {
            Freshness::Stale { .. } => true,
            Freshness::Live { .. } | Freshness::Snapshot { .. } => false,
        },
        Reading::Unsupported { .. } | Reading::Error(_) => true,
    };
    stale || s.state != InputState::On
}

pub(super) fn from_words(map: &Reading<KeyMap>, now: &Now) -> String {
    time_of(map).map_or_else(String::new, |at| {
        format!("Values from {}. ", day_time(at, now))
    })
}

/// The page of what each key or button of `s` does, with `opened` open.
#[must_use]
pub fn keys_page(
    s: &InputSnapshot,
    read: ReadEnd<'_>,
    asks: KeyAsks<'_>,
    opened: Opened,
    now: &Now,
) -> KeysPage<KeysView> {
    let title = keys_title(s);
    match &s.keys {
        Some(keys) => {
            let told = Told::new(s, keys, asks);
            KeysPage::Shown(Box::new(told.view(title, asks.copy, opened, now)))
        }
        None => without_keys(s, read, title),
    }
}

/// In place of what was changed, while that depends on a choice.
const CHOOSE: &str = "Choose above which ones are the original.";

/// What the parts of the page need to know.
struct Told<'a> {
    s: &'a InputSnapshot,
    keys: &'a InputKeys,
    ask: KeyAsk<'a>,
    macros: MacroState<'a>,
    old: bool,
    waits: Option<KeyRequest>,
    enabled: bool,
}

impl<'a> Told<'a> {
    fn new(s: &'a InputSnapshot, keys: &'a InputKeys, asks: KeyAsks<'a>) -> Self {
        let (ask, macros) = (asks.change, asks.macros);
        let old = is_old(s, &keys.map);
        let waits = match (&keys.change, ask) {
            (Some(KeyWrite::Pending { requested, .. }), _) | (_, Ask::Waiting(requested)) => {
                Some(*requested)
            }
            (
                Some(
                    KeyWrite::NotConfirmed { .. }
                    | KeyWrite::OtherChanged { .. }
                    | KeyWrite::NotStored { .. },
                )
                | None,
                Ask::Nothing | Ask::Busy | Ask::Ended(..),
            ) => match macros {
                MacroState::Waiting(MacroAsk::Give(position, _)) => {
                    Some(KeyRequest::Macro(*position))
                }
                MacroState::Waiting(
                    MacroAsk::Store | MacroAsk::Delete(..) | MacroAsk::Hide(..),
                )
                | MacroState::Nothing
                | MacroState::Ended(..) => None,
            },
        };
        let free = keys.older.is_empty() && !matches!(ask, Ask::Busy);
        Self {
            s,
            keys,
            ask,
            macros,
            old,
            waits,
            enabled: !old && waits.is_none() && free,
        }
    }

    /// The choice between older copies. Nothing is said of whose they are: another keyboard of the model has the same.
    fn older(&self, ask: Ask<'_, KeyCopyChoice>, now: &Now) -> Option<OlderCopies> {
        let (it, part) = (word(self.s), part(self.s));
        let copies = self.keys.older.iter().map(|copy| {
            let title = copy.made.map_or_else(
                || "As saved before, the day is not known".to_owned(),
                |at| format!("As saved {}", saved(at, now)),
            );
            let n = copy.differing.len();
            let differ = if n == 1 { "differs" } else { "differ" };
            (copy.id, title, format!("{} {differ} now", some(n, part)))
        });
        (!self.keys.older.is_empty()).then(|| OlderCopies {
            text: format!(
                "The {part}s of a {it} of this model were saved before, and some of them differ now. Until you \
                 choose, nothing can be changed here. No copy is deleted. You are asked only once."
            ),
            copies: copies.collect(),
            enabled: !self.old && matches!(ask, Ask::Nothing | Ask::Ended(..)),
            line: match ask {
                Ask::Waiting(_) => WriteLine::Waiting("Keeping your choice\u{2026}".to_owned()),
                Ask::Ended(_, Err(error)) => WriteLine::Refused(refusal(error)),
                Ask::Nothing | Ask::Busy | Ask::Ended(_, Ok(_)) => WriteLine::None,
            },
        })
    }

    /// No choice between older copies is open. Before it, what was changed is not known.
    fn chose(&self) -> bool {
        self.keys.older.is_empty()
    }

    fn depth(&self, position: KeyPosition) -> Option<&KeyDepth> {
        self.keys.depths.iter().find(|d| d.position == position)
    }

    /// Whether the originals can be put back of what `differs` from them. After a change that was cut off also of what does not: it
    /// may not be in effect, and that settles it.
    fn can_go_back(&self, differs: bool) -> bool {
        self.enabled && self.keys.has_backup && (differs || self.keys.cut_off)
    }

    /// "Put every original back".
    fn back_all(&self) -> (bool, String) {
        let (n, part) = (all_changed(self.keys), part(self.s));
        let settings = changed_settings(self.keys);
        let sub = match (n, self.keys.limits) {
            _ if !self.chose() => CHOOSE.to_owned(),
            (0, _) if let Some(settings) = &settings => format!("Changed: {settings}"),
            (n, None) if let Some(settings) = &settings => {
                format!("Changed: {}, {settings}", some(n, part))
            }
            (0, _) if time_before(self.keys).is_some() => {
                "Changed: how long a guard against slips lasts".to_owned()
            }
            (0, _) if self.keys.cut_off => "The last change was cut off".to_owned(),
            (0, _) if self.keys.kept_here => {
                "The profile in the keyboard is not as it was at first".to_owned()
            }
            (0, _) => count(0).text,
            (1, Some(_)) => format!(
                "{} changed: what it does, or how deep it goes",
                some(1, part)
            ),
            (n, Some(_)) => {
                format!(
                    "{} changed: what they do, or how deep they go",
                    some(n, part)
                )
            }
            (n, None) => format!("{} changed", some(n, part)),
        };
        let more = time_before(self.keys).is_some() || self.keys.kept_here;
        (self.can_go_back(n > 0 || settings.is_some() || more), sub)
    }

    fn does(&self, position: KeyPosition) -> Option<KeyAction> {
        self.keys.map.value()?.action(position)
    }

    /// What it does, in a list. A macro of ours has a name.
    fn listed(&self, position: KeyPosition) -> Option<String> {
        let own = self.s.macro_on(position).map(|m| m.name.clone());
        own.or_else(|| self.does(position).map(action_name))
    }

    /// The same in a sentence.
    fn sentence(&self, position: KeyPosition) -> Option<String> {
        let own = self.s.macro_on(position);
        let own = own.map(|m| format!("the macro {}", m.name));
        own.or_else(|| self.does(position).map(in_a_sentence))
    }

    /// The macros for the chosen button.
    fn macro_chips(&self, position: KeyPosition) -> Option<MacroChips> {
        if !self.s.stores_macros {
            return None;
        }
        let (stored, room, instead) = match &self.s.macros {
            None => (
                &[][..],
                false,
                Some((super::macros::READING.to_owned(), true)),
            ),
            Some(Reading::Value { value, .. }) => (&*value.stored, value.free > 0, None),
            Some(Reading::Unsupported { .. }) => return None,
            Some(Reading::Error(_)) => (
                &[][..],
                false,
                Some((super::macros::UNREAD_HERE.to_owned(), false)),
            ),
        };
        let has = self.s.macro_on(position).map(|m| m.id);
        let waits = |id| match self.macros {
            MacroState::Waiting(MacroAsk::Give(of, which)) => (*of, *which) == (position, id),
            MacroState::Waiting(MacroAsk::Store | MacroAsk::Delete(..) | MacroAsk::Hide(..))
            | MacroState::Nothing
            | MacroState::Ended(..) => false,
        };
        let whole = stored.iter().filter(|m| m.there == MacroThere::Whole);
        let all = whole.clone().map(|m| {
            let on = has == Some(m.id);
            (m.id, m.name.clone(), on, !on && waits(m.id))
        });
        let mut one = whole.filter(|m| has == Some(m.id));
        Some(MacroChips {
            all: all.collect(),
            room,
            instead,
            has: one
                .next()
                .map(|m| (m.id, m.name.clone(), super::macros::what(m))),
        })
    }

    /// What it did before the first change here; `None` when it still does.
    fn did(&self, position: KeyPosition) -> Option<KeyAction> {
        let mut changed = self.keys.changed.iter();
        changed.find(|b| b.position == position).map(|b| b.action)
    }

    fn named(&self, position: KeyPosition) -> String {
        let offer = self.keys.offers.iter().find(|o| o.position == position);
        // With its layer: it need not be the one that is shown.
        let named = |o: &KeyOffer| match names::layer(o) {
            Some(2) if self.keys.deeper.is_some() => {
                format!("{}, second press", names::plain_name(o))
            }
            Some(_) => o.name.clone(),
            None => full_name(o),
        };
        offer.map_or_else(|| format!("{} {}", part(self.s), position.0), named)
    }

    /// The same for what a key's switch does, which is one for all layers: its name without one.
    fn switch(&self, position: KeyPosition) -> String {
        let offer = self.keys.offers.iter().find(|o| o.position == position);
        offer.map_or_else(|| self.named(position), names::plain_name)
    }

    fn view(
        &self,
        title: &'static str,
        copy: Ask<'_, KeyCopyChoice>,
        opened: Opened,
        now: &Now,
    ) -> KeysView {
        let (it, part) = (word(self.s), part(self.s));
        let mut all = self.keys.offers.clone();
        if let Some(why) = self.keys.fixed {
            for offer in &mut all {
                offer.read_only = Some(why.to_owned());
            }
        }
        let fixed = all.iter().all(|o| o.read_only.is_some());
        let (layers, offers) = layer(&all, opened);
        let drawing = drawing(self.s, &offers);
        let (mut line, mut retry) = self.line();
        let mut profiles = self.profiles();
        if self.is_about_a_profile() {
            // The line belongs to the profiles, not to the chosen key.
            if let Some(profiles) = &mut profiles {
                profiles.line = std::mem::replace(&mut line, WriteLine::None);
                retry = None;
            }
        }
        let footnote = if self.old {
            format!("{}{}", from_words(&self.keys.map, now), off_note(self.s))
        } else if self.keys.other_keys.is_some() {
            format!("{OTHER_KEYS} Each {part} shows what the {it} last said.")
        } else if fixed {
            format!("Each {part} shows what the {it} last said.")
        } else {
            let does = if part == "button" { "click" } else { "type" };
            let kept = if self.keys.memory == KeyMemory::Stored {
                format!(
                    "The {it} keeps this itself, in the profile in use, also on another computer."
                )
            } else {
                format!(
                    "The {it} can forget a change when it {}.",
                    loses_power(self.s)
                )
            };
            let kept = format!(
                "{kept} Device Center never reads what you {does}: you choose from the list. Letters are those of a \
                 US keyboard."
            );
            let kept = with(kept, self.s.layer_unsure().map(str::to_owned));
            let not_tried = self.s.keys_not_tried();
            let not_tried = not_tried.or_else(|| self.s.layer_not_tried());
            let not_tried = not_tried.or_else(|| self.s.media_not_tried());
            let kept = with(kept, not_tried.or_else(|| self.s.more_not_tried()));
            with(
                kept,
                self.s
                    .stores_macros
                    .then(|| super::macros::SHORT.to_owned()),
            )
        };
        let shown = self.offer_shown(&offers, opened.key);
        let free = shown.filter(|o| self.stays(o).is_none());
        KeysView {
            title,
            older: self.older(copy, now),
            profiles,
            renew: self.renew(),
            layers,
            presses: self.keys.deeper.is_some(),
            layer_note: self.layer_note(),
            keys: offers.iter().map(|o| self.cell(o)).collect(),
            hint: hint(&drawing, offers.len(), part),
            drawing,
            count: (!fixed && self.chose()).then(|| count(self.keys.changed.len())),
            chosen: shown.map(|o| self.chosen(o)),
            macros: free.and_then(|o| self.macro_chips(o.position)),
            line,
            retry,
            back_all: (!fixed).then(|| self.back_all()),
            footnote,
            waits: self.waits,
            functions: self.keys.functions.clone(),
            more: self.keys.more,
            not_possible: self.keys.not_possible.clone(),
            layer_parts: free.map_or_else(Default::default, |o| self.layer_parts(o.position)),
            layer_notes: free.map_or_else(Vec::new, |o| self.layer_notes(o.position)),
            enabled: self.enabled,
        }
    }

    /// The line under the layers of a mouse, and of a keyboard whose second one is that of its Fn key: others have their own ways
    /// to them.
    fn layer_note(&self) -> Option<String> {
        if self.keys.deeper.is_some() {
            // Its second layer is that of the second press, and its name says so.
            return None;
        }
        let offers = || self.keys.offers.iter().map(names::layer);
        let of_fn = offers().any(|l| l.is_none()) && offers().any(|l| l == Some(2));
        if of_fn && word(self.s) == "keyboard" {
            return Some("Layer 2 is what the keys do while the Fn key is held.".to_owned());
        }
        let held = KeyAction::Function(MouseFunction::LayerHeld);
        let has = self.keys.functions.contains(&MouseFunction::LayerHeld);
        let mut does = self.keys.map.value()?.keys.iter();
        let leads = does.any(|k| k.action == held && k.position.of_layer().0 == 0);
        let none = if leads {
            ""
        } else {
            " No button does that yet."
        };
        has.then(|| {
            format!(
                "Layer 2 is what the buttons do while a button with \u{201c}{LAYER_HELD}\u{201d} is held.{none}"
            )
        })
    }

    /// The key that is shown below the drawing: the one that was chosen, or one that can be changed.
    fn offer_shown<'o>(
        &self,
        offers: &[&'o KeyOffer],
        chosen: Option<KeyPosition>,
    ) -> Option<&'o KeyOffer> {
        let offers = || offers.iter().copied();
        let picked = offers().find(|o| Some(o.position) == chosen);
        let free = || offers().filter(|o| o.read_only.is_none());
        picked
            .or_else(|| free().find(|o| self.did(o.position).is_some()))
            .or_else(|| free().next())
            .or_else(|| offers().next())
    }

    fn is_second_press(&self, offer: &KeyOffer) -> bool {
        self.keys.deeper.is_some() && names::layer(offer) == Some(2)
    }

    fn cell(&self, offer: &KeyOffer) -> KeyCell {
        let position = offer.position;
        let does = self.does(position);
        let changed = self.did(position).is_some();
        KeyCell {
            position,
            name: full_name(offer),
            // A second press that does nothing says which key it is of.
            cap: match does {
                Some(KeyAction::Off) if self.is_second_press(offer) => names::cap_of(offer, None),
                _ => names::on_cap(offer, does),
            },
            now: does,
            does: self
                .listed(position)
                .unwrap_or_else(|| "Not read".to_owned()),
            instead: match does {
                Some(a) if names::as_printed(offer, a) => None,
                Some(_) => self.listed(position),
                None => Some("Not read".to_owned()),
            },
            changed,
            fixed: self.stays(offer).is_some(),
            pending: match self.waits {
                Some(KeyRequest::One(of, _) | KeyRequest::Macro(of)) => of == position,
                Some(KeyRequest::PutAllBack) => changed,
                Some(
                    KeyRequest::Depth(..)
                    | KeyRequest::Depths(..)
                    | KeyRequest::Job(..)
                    | KeyRequest::Deeper(..)
                    | KeyRequest::Ready(_)
                    | KeyRequest::Unready
                    | KeyRequest::Keep
                    | KeyRequest::Profile(_),
                )
                | None => false,
            },
        }
    }

    /// Why it cannot be changed now.
    fn stays(&self, offer: &KeyOffer) -> Option<String> {
        let own = offer.read_only.clone();
        own.or_else(|| self.way_back_stays(offer.position))
    }

    /// The kinds of which the key at `position` can be given something.
    fn kinds_of(&self, position: KeyPosition, stays: bool) -> Vec<Kind> {
        let kinds = match (stays, part(self.s)) {
            (true, _) => &[],
            (false, "button") if self.keys.functions.is_empty() => OF_A_BUTTON,
            (false, "button") => OF_ITS_OWN_BUTTON,
            (false, _) => OF_A_KEY,
        };
        let mut kinds = kinds.to_vec();
        // What the device cannot do has no place here.
        let functions = &self.keys.functions;
        kinds.retain(|k| {
            let own = matches!(k, Kind::Computer | Kind::Profile);
            let has = !own || !k.changes(functions).is_empty();
            // A button always can.
            let clicks = part(self.s) == "button" || self.keys.more.mouse;
            let more = &self.keys.more;
            let can = match k {
                Kind::Mouse => clicks,
                Kind::Several => more.held > 0,
                Kind::Layers => more.layers.is_some_and(|layers| layers.count > 1),
                Kind::TapHold => more.layers.is_some(),
                Kind::Own
                | Kind::Actions
                | Kind::Macros
                | Kind::Media
                | Kind::Computer
                | Kind::Profile
                | Kind::Special
                | Kind::Letters
                | Kind::FKeys
                | Kind::Nothing => true,
            };
            // A kind of which this button can take nothing is not shown.
            let changes = k.changes(functions);
            let refused = |c: &KeyChange| self.keys.not_possible.contains(&(position, *c));
            let some = changes.is_empty() || !changes.iter().all(refused);
            has && can && some
        });
        kinds
    }

    fn chosen(&self, offer: &KeyOffer) -> ChosenKey {
        let position = offer.position;
        let stays = self.stays(offer);
        let (does, did) = (self.does(position), self.did(position));
        let original = did.is_some()
            && !self.keys.no_original.contains(&position)
            && self.keys.way_back(position, KeyChange::Original).is_ok();
        let sub = match (&stays, did) {
            (Some(why), _) => {
                let why = why.trim_end_matches('.');
                format!("It can't be changed here: {why}.")
            }
            (None, _) if self.keys.no_original.contains(&position) => NO_ORIGINAL.to_owned(),
            (None, Some(did)) => names::original_line(did),
            (None, None) if !self.chose() => CHOOSE.to_owned(),
            (None, None) => "Not changed here.".to_owned(),
        };
        let mut kinds = self.kinds_of(position, stays.is_some());
        if stays.is_none() && self.macro_chips(position).is_some() {
            // Beside what the app does itself.
            let actions = kinds.iter().position(|k| *k == Kind::Actions);
            let at = actions.map_or(kinds.len(), |at| at.saturating_add(1));
            kinds.insert(at, Kind::Macros);
        }
        let own = self.s.macro_on(position).map(|_| Kind::Macros);
        let has = |kind: &&Kind| {
            let changes = kind.changes(&self.keys.functions);
            let mut all = changes.into_iter().filter_map(action_of);
            all.any(|a| Some(a) == does)
        };
        let kind = kinds.iter().find(has).or(kinds.first()).copied();
        let several = matches!(does, Some(KeyAction::Key(key)) if is_several(key));
        let several = several.then_some(Kind::Several);
        let own = own.or(several).or(does.and_then(layers::kind_of));
        let own = own.filter(|k| kinds.contains(k));
        let kind = own.or(kind);
        ChosenKey {
            position,
            name: full_name(offer),
            now: does,
            does: self.sentence(position).map_or_else(
                || "What it does was not read".to_owned(),
                |does| format!("Does now: {does}"),
            ),
            sub,
            // One that stays for the way back can still have an original that may return.
            back: (offer.read_only.is_none() && (stays.is_none() || original))
                .then_some(self.enabled && self.keys.has_backup && original),
            kinds,
            kind: kind.unwrap_or(Kind::Nothing),
        }
    }

    /// A change in words: "Caps Lock as Left Ctrl".
    fn say(&self, requested: KeyRequest) -> String {
        match requested {
            KeyRequest::Profile(at) => format!("profile {}", u16::from(at).saturating_add(1)),
            KeyRequest::One(position, change) => {
                let key = self.named(position);
                match action_of(change) {
                    Some(KeyAction::Off) => format!("that {key} does nothing"),
                    Some(KeyAction::Function(MouseFunction::Layers(LayerKey::Below))) => {
                        format!("{key} as in the layer below")
                    }
                    Some(action) => format!("{key} as {}", in_a_sentence(action)),
                    None => format!("the original of {key}"),
                }
            }
            KeyRequest::Job(position, change) => self.say_job(position, change),
            KeyRequest::Deeper(position, change) => self.say_deeper(position, change),
            KeyRequest::Depths(keys, change) if self.keys.profile_depth_keys() == Some(keys) => {
                match change {
                    DepthChange::To(depth) => format!("the profile default of {}", mm(depth)),
                    DepthChange::Original => "the original profile default".to_owned(),
                    DepthChange::Rapid(_)
                    | DepthChange::Distances(_)
                    | DepthChange::Bottom(_)
                    | DepthChange::LetGo(_)
                    | DepthChange::Top(_) => self.say_several(keys, change),
                }
            }
            KeyRequest::Depths(keys, change) => self.say_several(keys, change),
            KeyRequest::Depth(position, change) => {
                let key = self.switch(position);
                match change {
                    DepthChange::To(depth) => format!("{key} at {}", mm(depth)),
                    DepthChange::Rapid(true) => format!("rapid trigger of {key}"),
                    DepthChange::Rapid(false) => format!("{key} without rapid trigger"),
                    DepthChange::Distances(new) => {
                        format!("rapid trigger of {key} with {}", asked_moves(new))
                    }
                    DepthChange::Bottom(zone) => zone_of(zone, "bottom", &key),
                    DepthChange::Top(zone) => zone_of(zone, "top", &key),
                    DepthChange::LetGo(number) => {
                        format!("that {key} has {} for letting go", mm(number))
                    }
                    DepthChange::Original => format!("the original depth of {key}"),
                }
            }
            KeyRequest::PutAllBack => "the originals".to_owned(),
            KeyRequest::Keep => "that it keeps how its keys react".to_owned(),
            KeyRequest::Ready(set) => {
                let plan = self.keys.ready_plan(set);
                let n = plan.map_or(0, |p| p.keys.len());
                format!("\u{201c}{}\u{201d} for {n} keys", ready_name(set))
            }
            KeyRequest::Unready => "what the keys had before the set".to_owned(),
            KeyRequest::Macro(position) => {
                let given = match self.macros {
                    MacroState::Waiting(MacroAsk::Give(_, which))
                    | MacroState::Ended(MacroAsk::Give(_, which), _) => Some(*which),
                    MacroState::Waiting(_) | MacroState::Ended(..) | MacroState::Nothing => None,
                };
                let all = self.s.macros.as_ref().and_then(Reading::value);
                let mut all = all.into_iter().flat_map(|m| &m.stored);
                let given = all.find(|m| Some(m.id) == given);
                let what = given.map_or("a macro".to_owned(), |m| format!("the macro {}", m.name));
                format!("{what} on the {}", small(&self.named(position)))
            }
        }
    }

    /// The line about the last change, and what "Try again" asks for.
    fn renew(&self) -> Option<bool> {
        let can = !self.old && self.waits.is_none();
        self.keys.more.no_keys_in_copy.then_some(can)
    }

    fn profiles(&self) -> Option<ProfilePick> {
        let profiles = self.keys.more.profiles.filter(|p| p.count > 1)?;
        let tried = if profiles.not_tried {
            " As far as we know, nobody has tried to change it on this model yet."
        } else {
            ""
        };
        Some(ProfilePick {
            labels: (1..=profiles.count)
                .map(|n| format!("Profile {n}"))
                .collect(),
            in_use: profiles.in_use.into(),
            note: format!(
                "Each profile has its own keys and depths. This page shows the one in use.{tried} A change counts only when the \
                 keyboard confirms it."
            ),
            enabled: self.enabled,
            line: WriteLine::None,
        })
    }

    /// Whether the last or the waiting change is one of the profile.
    fn is_about_a_profile(&self) -> bool {
        let ended = match (self.ask, &self.keys.change) {
            (Ask::Ended(requested, _), _)
            | (
                _,
                Some(
                    KeyWrite::NotConfirmed { requested, .. }
                    | KeyWrite::OtherChanged { requested, .. }
                    | KeyWrite::NotStored { requested },
                ),
            ) => Some(*requested),
            (Ask::Nothing | Ask::Busy | Ask::Waiting(_), Some(KeyWrite::Pending { .. }) | None) => {
                None
            }
        };
        matches!(self.waits.or(ended), Some(KeyRequest::Profile(_)))
    }

    fn line(&self) -> (WriteLine, Option<KeyRequest>) {
        let (line, again) = self.last_change();
        let Some(why) = self.s.read_by_another().map(sentence) else {
            return (line, again);
        };
        let line = match line {
            WriteLine::None => WriteLine::Refused(why),
            WriteLine::NotConfirmed { text } => WriteLine::NotConfirmed {
                text: format!("{text} {why}"),
            },
            // It says why itself, or is about something else.
            WriteLine::Waiting(_) | WriteLine::Refused(_) | WriteLine::NotOffered(_) => line,
        };
        (line, again)
    }

    /// How the last change ended.
    fn last_change(&self) -> (WriteLine, Option<KeyRequest>) {
        let name = name(self.s);
        if let Some(waits) = self.waits {
            let text = format!("Waiting for {name} to confirm {}\u{2026}", self.say(waits));
            return (WriteLine::Waiting(text), None);
        }
        if let MacroState::Ended(MacroAsk::Give(..), Err(error)) = self.macros {
            return (WriteLine::Refused(refusal(error)), None);
        }
        let none: &[KeyPosition] = &[];
        let (requested, differing) = match (self.ask, &self.keys.change) {
            // It was so when the change was asked for, and is not so now.
            (Ask::Ended(_, Err(error)), _) if self.s.was_read_by_another(error) => {
                return (WriteLine::None, None);
            }
            (Ask::Ended(_, Err(error)), _) => return (WriteLine::Refused(refusal(error)), None),
            (_, Some(KeyWrite::NotStored { .. })) => {
                return (WriteLine::NotOffered(NOT_STORED.to_owned()), None);
            }
            (_, Some(KeyWrite::OtherChanged { requested, changed })) => {
                return (self.reached_another(*requested, changed), None);
            }
            (
                _,
                Some(KeyWrite::NotConfirmed {
                    requested,
                    differing,
                }),
            ) => (*requested, differing.as_slice()),
            (
                Ask::Ended(requested, Ok(WriteOutcome::NotStored | WriteOutcome::NotConfirmed)),
                _,
            ) => (*requested, none),
            (
                Ask::Nothing
                | Ask::Busy
                | Ask::Waiting(_)
                | Ask::Ended(_, Ok(WriteOutcome::Confirmed)),
                Some(KeyWrite::Pending { .. }) | None,
            ) => {
                let wrong = self.s.may_be_wrong().filter(|_| !self.old);
                let line = wrong.map(WriteLine::Refused);
                return (line.unwrap_or(WriteLine::None), None);
            }
        };
        if let KeyRequest::Job(position, change) = requested {
            return self.job_not_taken((position, change));
        }
        if let KeyRequest::Depths(keys, change) = requested {
            let text = if self.keys.profile_depth_keys() == Some(keys) {
                "The keyboard did not confirm the profile default.".to_owned()
            } else {
                self.not_all_took(keys, change, differing)
            };
            let again = self.enabled.then_some(requested);
            return (WriteLine::NotConfirmed { text }, again);
        }
        if let KeyRequest::Ready(_) | KeyRequest::Unready = requested {
            let text = self.set_not_whole(requested);
            return (
                WriteLine::NotConfirmed { text },
                self.enabled.then_some(requested),
            );
        }
        let still = self.what_it_still_has(requested, differing);
        let text = format!("{name} did not confirm {}.{still}", self.say(requested));
        if matches!(requested, KeyRequest::Macro(_)) {
            // It is chosen again from the list: a macro is read back first.
            return (WriteLine::Refused(text), None);
        }
        (
            WriteLine::NotConfirmed { text },
            self.enabled.then_some(requested),
        )
    }

    /// The end of the line about a change that was not confirmed: what the keyboard has now, or that nobody knows.
    fn what_it_still_has(&self, requested: KeyRequest, differing: &[KeyPosition]) -> String {
        match requested {
            KeyRequest::Depths(..)
            | KeyRequest::Job(..)
            | KeyRequest::Ready(_)
            | KeyRequest::Unready => String::new(),
            KeyRequest::Profile(_) => {
                self.keys
                    .more
                    .profiles
                    .filter(|_| !self.old)
                    .map_or_else(String::new, |p| {
                        format!(
                            " Profile {} is still in use.",
                            u16::from(p.in_use).saturating_add(1)
                        )
                    })
            }
            KeyRequest::Deeper(..) if self.old => " What it has now is not known.".to_owned(),
            KeyRequest::Deeper(..) => " It still has what is shown here.".to_owned(),
            KeyRequest::Depth(..) if self.old => " How deep it goes now is not known.".to_owned(),
            _ if self.old => " What it does now is not known.".to_owned(),
            KeyRequest::One(position, _) | KeyRequest::Macro(position) => self
                .sentence(position)
                .map_or_else(String::new, |now| format!(" Still {now}.")),
            KeyRequest::Depth(position, change) => self
                .depth(position)
                .map_or_else(String::new, |d| format!(" Still {}.", still_is(change, *d))),
            KeyRequest::PutAllBack => self.not_back(differing),
            KeyRequest::Keep => self.keep_failed(differing),
        }
    }

    /// The change went to these keys instead.
    fn reached_another(&self, requested: KeyRequest, changed: &[KeyPosition]) -> WriteLine {
        let name = name(self.s);
        let now = |p: &KeyPosition| {
            let does = self.sentence(*p).filter(|_| !self.old);
            does.map_or_else(
                || self.named(*p),
                |does| format!("{} is now {does}", self.named(*p)),
            )
        };
        let keys: Vec<String> = changed.iter().take(5).map(now).collect();
        let text = format!(
            "{name} was asked for {} and changed something else: {}. Nothing more was sent, and no more keys are \
             changed here.",
            self.say(requested),
            keys.join(", ")
        );
        // Not one to try again.
        WriteLine::Refused(text)
    }

    /// Which keys are not back.
    fn not_back(&self, differing: &[KeyPosition]) -> String {
        const NAMED: usize = 5;
        let names: Vec<String> = differing
            .iter()
            .take(NAMED)
            .map(|p| self.named(*p))
            .collect();
        match differing.len().saturating_sub(NAMED) {
            _ if names.is_empty() => String::new(),
            0 => format!(" Not back: {}.", names.join(", ")),
            more => format!(" Not back: {} and {more} more.", names.join(", ")),
        }
    }
}

/// A name inside a sentence: "the thumb button", but "the DPI button".
pub(super) fn small(name: &str) -> String {
    let mut letters = name.chars();
    match (letters.next(), letters.next()) {
        (Some(first), Some(second)) if second.is_lowercase() => first
            .to_lowercase()
            .chain([second])
            .chain(letters)
            .collect(),
        _ => name.to_owned(),
    }
}

/// "on 3 Dec, 14:29", "yesterday, 19:05" or "today at 14:29".
fn saved(at: dc_core::Timestamp, now: &Now) -> String {
    let day = day_time(at, now);
    if !day.contains(',') {
        format!("today at {day}")
    } else if day.starts_with(|c: char| c.is_ascii_digit()) {
        format!("on {day}")
    } else {
        day
    }
}

/// The layers of a device, when it has several, with the one that is shown, and the keys of that one. A mouse names only
/// its second: a button without a layer is in the first.
fn layer(offers: &[KeyOffer], opened: Opened) -> (Option<(Vec<u16>, u16)>, Vec<&KeyOffer>) {
    let several = offers.iter().any(|o| names::layer(o).is_some());
    let layer_of = |o: &KeyOffer| names::layer(o).or(several.then_some(1));
    let mut all: Vec<u16> = offers.iter().filter_map(layer_of).collect();
    all.sort_unstable();
    all.dedup();
    let shown = opened.layer.filter(|l| all.contains(l));
    match (shown.or(all.first().copied()), all.len()) {
        (Some(shown), 2..) => {
            let keys = offers.iter().filter(|o| layer_of(o) == Some(shown));
            (Some((all, shown)), keys.collect())
        }
        (_, _) => (None, offers.iter().collect()),
    }
}

pub(super) fn drawing(s: &InputSnapshot, offers: &[&KeyOffer]) -> Drawing {
    if word(s) == "keyboard" {
        Drawing::Board(names::board(offers))
    } else {
        Drawing::List(names::spots(s.peripheral.name.as_deref(), offers))
    }
}

/// How to choose a key where a page can also be about several.
pub(super) fn hint_of(drawing: &Drawing, picked: Picked) -> String {
    match drawing {
        Drawing::Board(board) if picked != Picked::One => {
            hint_of_several(board.as_built).to_owned()
        }
        Drawing::Board(_) | Drawing::List(_) => hint(drawing, 0, "key"),
    }
}

/// How to choose a key, and which ones the drawing has not.
fn hint(drawing: &Drawing, all: usize, part: &str) -> String {
    match drawing {
        Drawing::Board(board) if board.as_built => format!("Choose a {part} in the drawing."),
        Drawing::Board(_) => {
            format!("Choose a {part}. They are in the order of a list, not as on the keyboard.")
        }
        Drawing::List(spots) if spots.is_empty() => format!("Choose a {part} in the list."),
        Drawing::List(spots) => {
            let drawn = |i: &usize| spots.iter().any(|(at, _)| at == i);
            let only: Vec<usize> = (0..all).filter(|i| !drawn(i)).collect();
            let first = only.first().map(|i| i.saturating_add(1));
            let rest = first
                .map(|first| format!(" {first} to {all} are only in the list."))
                .filter(|_| {
                    only.windows(2)
                        .all(|w| matches!(w, [a, b] if a.saturating_add(1) == *b))
                });
            format!(
                "Choose a {part} in the drawing or in the list.{}",
                rest.unwrap_or_default()
            )
        }
    }
}

/// One key and its depth.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepthCell {
    /// Which one.
    pub position: KeyPosition,
    /// Its name in words.
    pub name: String,
    /// What is printed on it.
    pub cap: String,
    /// Its depth in millimetres; a dash when the keyboard gives none that can be shown.
    pub depth: String,
    /// It goes to another depth than before the first change here.
    pub changed: bool,
    /// A change of it waits.
    pub pending: bool,
    /// It is one of those the page is about.
    pub on: bool,
}

/// The slider of a depth, in steps of one or ten hundredths of a millimetre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DepthSlider {
    step: u16,
    /// The place nearest to the depth now.
    pub at: i16,
    /// The first place.
    pub min: i16,
    /// The last.
    pub max: i16,
    /// Whether it can be moved now.
    pub enabled: bool,
    /// Whether "Put the original back" can be used.
    pub back: bool,
    /// The keys it is for have different values: it is at none of them.
    pub mixed: bool,
}

impl DepthSlider {
    fn new(press: PressDepth, limits: DepthLimits, enabled: bool, back: bool) -> Option<Self> {
        let place = |depth: u16| i16::try_from(depth).ok();
        let (min, max) = (
            place(limits.min.0.div_ceil(10))?,
            place(limits.max.0.div_euclid(10))?,
        );
        let at = place(press.0.saturating_add(5).div_euclid(10))?;
        (min < max).then_some(Self {
            step: 10,
            at: at.clamp(min, max),
            min,
            max,
            enabled,
            back,
            mixed: false,
        })
    }

    /// Profile overrides are kept in hundredths, including both distances of rapid trigger.
    fn for_keys(
        keys: &InputKeys,
        press: PressDepth,
        limits: DepthLimits,
        enabled: bool,
        back: bool,
    ) -> Option<Self> {
        if !keys.uses_profile_defaults() {
            return Self::new(press, limits, enabled, back);
        }
        let min = i16::try_from(limits.min.0).ok()?;
        let max = i16::try_from(limits.max.0).ok()?;
        let at = i16::try_from(press.0).ok()?;
        (min < max).then(|| Self {
            step: 1,
            at: at.clamp(min, max),
            min,
            max,
            enabled,
            back,
            mixed: !(min..=max).contains(&at),
        })
    }

    // A profile may report thousandths, or less than the minimum that can be asked for.
    // Still show the exact reading. A track with no matching step has no thumb until moved.
    fn distance(keys: &InputKeys, now: RapidMove, enabled: bool) -> Option<Self> {
        let press = several::hundredths(now);
        let mut slider = Self::for_keys(keys, press, keys.move_limits(), enabled, false)?;
        if keys.uses_profile_defaults() && !now.thousandths().is_multiple_of(10) {
            slider.mixed = true;
        }
        Some(slider)
    }

    /// The depth at a place.
    #[must_use]
    pub fn depth(self, place: i16) -> PressDepth {
        PressDepth(u16::try_from(place).unwrap_or(0).saturating_mul(self.step))
    }
}

/// The depth of the key that is chosen, or of several.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChosenDepth {
    /// Which.
    pub target: Target,
    /// Its name.
    pub name: String,
    /// When it counts as pressed; `None` when that is not known.
    pub press: Option<PressDepth>,
    /// The same in words.
    pub words: String,
    /// What it was before, or why it cannot be changed.
    pub sub: Option<String>,
    /// The deepest it takes, when that is known.
    pub most: Option<PressDepth>,
    /// How it is changed; `None` when it is only read.
    pub slider: Option<DepthSlider>,
    /// Whether it also reacts to a change of direction further down; `None` when that is not known.
    pub rapid: Option<RapidRow>,
    /// Of several keys, those whose rapid trigger stays as it is, in a sentence.
    pub odd: Option<String>,
    /// The dead zone at the bottom; `None` when that is not known.
    pub bottom: Option<BottomRow>,
    /// The number for letting go, once the person opened it; `None` for several keys, and with rapid trigger, which does not use it.
    pub let_go: Option<BottomRow>,
    /// The dead zone at the top, as [`Self::let_go`], but also with rapid trigger.
    pub top: Option<BottomRow>,
}

/// The row of the dead zone at the bottom, or of the number for letting go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BottomRow {
    /// Which keys it changes.
    pub target: Target,
    /// What it is, and what it was before the first change here, or why it stays as it is.
    pub sub: String,
    /// How large it is, in words.
    pub words: String,
    /// How it is changed; `None` when it is only shown.
    pub slider: Option<DepthSlider>,
}

/// The row of rapid trigger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RapidRow {
    /// Which keys it changes.
    pub target: Target,
    /// Whether it is on.
    pub on: bool,
    /// What it is, and what it was before the first change here.
    pub sub: String,
    /// The switch; `None` when it is only read, or cannot be on with the distances it has.
    pub switch: Option<RapidSwitch>,
    /// What there is in place of the switch, for a key with distances nobody knows.
    pub way: Option<RapidWay>,
    /// Buttons in place of the switch, for keys that do not agree.
    pub for_all: Option<ForAll>,
    /// The two distances, down and up, while it is on.
    pub distances: Vec<DistanceRow>,
}

/// "Turn on for all" and "Turn off for all".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForAll {
    /// Whether they can be used now.
    pub enabled: bool,
    /// Whether there is the second one: on some keyboards one key must keep it.
    pub can_end: bool,
}

/// The button of a key that cannot have rapid trigger with the distances it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RapidWay {
    /// "Set both to 0.2 mm".
    SetBoth {
        /// Whether it can be used now.
        enabled: bool,
    },
    /// "Check my device".
    Check,
}

/// What "Set both to 0.2 mm" sets: the default of the programs that know these keyboards.
pub const BOTH: PressDepth = PressDepth(20);

/// One distance for rapid trigger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistanceRow {
    /// Its title.
    pub title: &'static str,
    /// What it is, and what it was before the first change here.
    pub sub: String,
    /// How far it is, in words.
    pub words: String,
    /// Up, and not down.
    pub up: bool,
    /// It is the same distance for both ways.
    pub both: bool,
    /// How it is changed.
    pub slider: DepthSlider,
}

/// The title and the words of a distance that is the same down and up.
const BOTH_WAYS: (&str, &str) = (
    "Reacts again after",
    "How far it must move, down or up: the same for both",
);

impl DistanceRow {
    /// What a place of the slider asks for.
    #[must_use]
    pub fn to(&self, place: i16) -> DepthChange {
        let depth = Some(self.slider.depth(place));
        let (press, release) = if self.both {
            (depth, depth)
        } else if self.up {
            (None, depth)
        } else {
            (depth, None)
        };
        DepthChange::Distances(RapidDistances { press, release })
    }
}

/// The switch of rapid trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RapidSwitch {
    /// Whether it can be used now.
    pub enabled: bool,
    /// Whether a change of it waits.
    pub pending: bool,
}

/// The page of the depths.
#[derive(Debug, Clone, PartialEq)]
pub struct DepthView {
    /// The choice between older copies, when there is one to make.
    pub older: Option<OlderCopies>,
    /// No depth of this keyboard is changed here.
    pub only_read: bool,
    /// A separate control for the stored profile default.
    pub profile: Option<ProfileDepthView>,
    /// Which keys can be chosen at once; `None` when no depth can be changed.
    pub choice: Option<Choice>,
    /// Every key, in the order of the offers.
    pub keys: Vec<DepthCell>,
    /// How they are drawn.
    pub drawing: Drawing,
    /// How many are changed; `None` when none can be.
    pub count: Option<Count>,
    /// How to choose one.
    pub hint: &'static str,
    /// The one that is chosen.
    pub chosen: Option<ChosenDepth>,
    /// The second press and the guard of that one, on a keyboard that has them.
    pub deeper: Option<DeeperView>,
    /// The line about the last change.
    pub line: WriteLine,
    /// Which group that was about.
    pub line_at: LineAt,
    /// What "Try again" asks for, when the line offers it.
    pub retry: Option<KeyRequest>,
    /// Whether the keyboard keeps this without power, where it does not do so by itself.
    pub keep: Option<KeepRow>,
    /// "Put every original back"; `None` when no depth can be changed.
    pub back_all: Option<(bool, String)>,
    /// The line under the row that leads to the ready sets, where there are some.
    pub ready: Option<&'static str>,
    /// The footnote.
    pub footnote: String,
}

/// The profile default actuation shown on the depth page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileDepthView {
    /// The exact physical set required by the profile request.
    pub keys: KeySet,
    /// The depth read from the profile.
    pub depth: PressDepth,
    /// The identity of the currently read profile.
    pub profile: u8,
    /// The offered depth bounds.
    pub limits: DepthLimits,
    /// Whether a change can be sent now.
    pub enabled: bool,
    /// Whether the original is available and differs.
    pub back: bool,
}

/// "Keep it in the keyboard" (design/mock/magnetic.js, approved 2026-12-28 by the coordinator, under the owner's delegation).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeepRow {
    /// Its title.
    pub title: &'static str,
    /// The line under it.
    pub sub: String,
    /// The button: whether it can be used. `None` when everything is kept.
    pub button: Option<bool>,
    /// How keeping it goes.
    pub line: WriteLine,
    /// That nobody is known to have tried it.
    pub note: Option<String>,
}

/// What a depth was before the first change here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Was {
    TheSame,
    At(PressDepth),
    /// Something between two hundredths of a millimetre.
    Inexact,
}

fn source_of(inherited: bool, original: Option<bool>, before: Option<String>) -> String {
    match (inherited, original, before) {
        (false, Some(true), _) => {
            "Set for this key. Restoring it brings back the profile default.".to_owned()
        }
        (true, Some(false), _) => {
            "Uses the profile default. Restoring it brings back an individual setting.".to_owned()
        }
        (false, Some(false), Some(value)) => format!("Set for this key. The original is {value}."),
        (true, _, _) => "Uses the profile default.".to_owned(),
        (false, _, _) => "Set for this key.".to_owned(),
    }
}

/// A depth on a scale mark.
#[must_use]
pub fn depth_mark(depth: PressDepth) -> String {
    number(depth)
}

/// The page of how deep each key of `s` must go, with `opened` open.
#[must_use]
pub fn depth_page(
    s: &InputSnapshot,
    read: ReadEnd<'_>,
    asks: KeyAsks<'_>,
    opened: Opened,
    now: &Now,
) -> KeysPage<DepthView> {
    match &s.keys {
        Some(keys) => {
            let told = Told::new(s, keys, asks);
            KeysPage::Shown(Box::new(told.depths(asks.copy, opened, now)))
        }
        None => without_keys(s, read, DEPTH_TITLE),
    }
}

impl Told<'_> {
    fn depths(&self, copy: Ask<'_, KeyCopyChoice>, opened: Opened, now: &Now) -> DepthView {
        let keys = self.keys;
        // Profile keyboards can include a knob and slots with no usable magnetic reading.
        let offers: Vec<&KeyOffer> = keys
            .physical()
            .filter(|o| !keys.uses_profile_defaults() || self.depth(o.position).is_some())
            .collect();
        let drawing = drawing(self.s, &offers);
        // Coming back from what a second press does, it is the same key.
        let open = opened.key.map(|key| match &keys.deeper {
            Some(_) => key.of_layer().1.into(),
            None => key,
        });
        let picked = offers.iter().find(|o| Some(o.position) == open);
        let can = keys.limits.is_some();
        let (mut line, mut retry) = self.line();
        let keep = self.keep(&mut line, &mut retry);
        let one = picked.or(offers.first()).copied();
        let choice = (can && self.chose()).then(|| self.choice(opened.picks, one));
        let of_deeper = self.is_of_deeper();
        let several = choice.filter(|c| c.now != Picked::One).map(|c| c.keys);
        let on = |p: KeyPosition| {
            several.map_or_else(|| one.is_some_and(|o| o.position == p), |s| s.contains(p))
        };
        let profile = self.profile_depth_view();
        let has_profile = profile.is_some();
        DepthView {
            older: self.older(copy, now).filter(|_| can || has_profile),
            only_read: !can && !has_profile,
            profile,
            keys: offers.iter().map(|o| self.depth_cell(o, on)).collect(),
            count: (can && self.chose()).then(|| count(changed_in_depth(keys).count())),
            choice,
            hint: match &drawing {
                Drawing::Board(board) if several.is_some() => hint_of_several(board.as_built),
                Drawing::Board(board) if !board.as_built => {
                    "The number is the depth in millimetres. The keys are in the order of a list, not as on the \
                     keyboard."
                }
                Drawing::Board(_) | Drawing::List(_) => {
                    "The number is the depth in millimetres. Choose a key for more."
                }
            },
            drawing,
            chosen: match (several, choice) {
                (Some(keys), Some(choice)) => Some(self.several(keys, choice.now)),
                (Some(_) | None, _) => one.map(|o| self.chosen_depth(o)),
            },
            line_at: self.line_at(),
            // The other groups have their own.
            line: if has_profile || can && !(of_deeper && several.is_none()) {
                line
            } else {
                WriteLine::None
            },
            retry: retry.filter(|_| has_profile || can && !(of_deeper && several.is_none())),
            deeper: match several {
                Some(_) => None,
                None => one.filter(|_| can).and_then(|o| self.deeper(o)),
            },
            keep: keep.filter(|_| can && !self.old),
            back_all: can.then(|| self.back_all()),
            ready: ready::ready_row(self.keys).filter(|_| can && self.chose()),
            footnote: self.depth_note(choice, has_profile, now),
        }
    }

    fn depth_note(&self, choice: Option<Choice>, has_profile: bool, now: &Now) -> String {
        let can = self.keys.limits.is_some();
        if self.old {
            let from = from_words(&self.keys.map, now);
            return if can || has_profile {
                format!("{from}{}", off_note(self.s))
            } else {
                from.trim_end().to_owned()
            };
        }
        let note = if !can {
            "Each key shows what the keyboard last said, for the profile in use.".to_owned()
        } else if self.keys.uses_profile_defaults() {
            let about = if has_profile {
                "The profile default has its own restore button."
            } else {
                "The profile default can't be changed here."
            };
            format!(
                "These are the settings read back from the profile. Restoring keys puts back their original settings, \
                     including which ones follow the profile. {about}"
            )
        } else {
            format!("{}{}", self.left_out(choice), self.keeps("keeps"))
        };
        with(note, self.s.depth_page_not_tried())
    }

    fn profile_depth_view(&self) -> Option<ProfileDepthView> {
        let (depth, limits) = self.keys.profile_depth?;
        let back = self
            .keys
            .original_profile_depth
            .is_some_and(|original| self.can_go_back(original != depth));
        Some(ProfileDepthView {
            keys: self.keys.profile_depth_keys()?,
            depth,
            profile: self.keys.map.value()?.profile,
            limits,
            enabled: self.enabled,
            back,
        })
    }

    /// The row about keeping it. A line about that belongs there, and not to a key.
    fn keep(&self, line: &mut WriteLine, retry: &mut Option<KeyRequest>) -> Option<KeepRow> {
        let to_keep = self.keys.to_keep.as_ref()?;
        let failed = matches!(
            (&self.keys.change, self.ask),
            (
                Some(KeyWrite::NotConfirmed {
                    requested: KeyRequest::Keep,
                    ..
                }),
                _
            ) | (_, Ask::Ended(KeyRequest::Keep, _))
        );
        let about = self.waits == Some(KeyRequest::Keep) || (self.waits.is_none() && failed);
        let own = if about {
            *retry = None;
            std::mem::replace(line, WriteLine::None)
        } else {
            WriteLine::None
        };
        let kept = to_keep.is_empty() && self.keys.kept_here;
        let sub = match to_keep.len() {
            0 if kept => {
                "Its keys react like this also after it was unplugged, and on another computer."
                    .to_owned()
            }
            0 => {
                "There is nothing to keep: the keys react as the keyboard has stored it.".to_owned()
            }
            n => format!(
                "{} differently from what the keyboard has stored. Without this, that is gone when it {}.",
                if n == 1 {
                    "1 key reacts".to_owned()
                } else {
                    format!("{n} keys react")
                },
                loses_power(self.s)
            ),
        };
        Some(KeepRow {
            title: if kept {
                "The keyboard has kept it"
            } else {
                "Keep it in the keyboard"
            },
            sub,
            button: (!kept).then(|| self.enabled && self.chose() && !to_keep.is_empty()),
            line: own,
            note: self.s.keep_not_tried(),
        })
    }

    /// Which keys the stored profile does not have, after it stopped half way.
    fn keep_failed(&self, differing: &[KeyPosition]) -> String {
        if differing.is_empty() {
            return " How much of it is stored is not known.".to_owned();
        }
        let names = self.names_of(|k| differing.contains(&k));
        format!(
            " Not stored: {}. The other keys are stored, and how the keys react now has not changed.",
            several::few(&names)
        )
    }

    /// Where a change of how the keys react is, and for how long. `does`: what the keyboard does with it.
    pub(super) fn keeps(&self, does: &str) -> String {
        let all_kept = self.keys.to_keep.as_ref().is_some_and(Vec::is_empty) && self.keys.kept_here;
        if self.keys.memory == KeyMemory::Stored || all_kept {
            format!(
                "The keyboard {does} this itself, in the profile in use, also on another computer."
            )
        } else {
            format!(
                "The keyboard {does} this itself until it {}. Then it does again what its profile has.",
                loses_power(self.s)
            )
        }
    }

    fn depth_was(&self, position: KeyPosition) -> Was {
        let mut changed = self.keys.changed_depths.iter();
        match changed.find(|(p, _)| *p == position) {
            None => Was::TheSame,
            Some((_, Some(depth))) => Was::At(*depth),
            Some((_, None)) => Was::Inexact,
        }
    }

    fn depth_cell(&self, offer: &KeyOffer, on: impl Fn(KeyPosition) -> bool) -> DepthCell {
        let position = offer.position;
        let changed = changed_in_depth(self.keys).any(|p| p == position);
        DepthCell {
            position,
            name: names::plain_name(offer),
            cap: names::cap_of(offer, self.does(position)),
            depth: self
                .depth(position)
                .map_or_else(|| "\u{2014}".to_owned(), |d| number(d.press)),
            changed,
            on: on(position),
            pending: match self.waits {
                Some(KeyRequest::Depth(of, _)) => of == position,
                Some(KeyRequest::Depths(all, _)) => {
                    self.keys.profile_depth_keys() != Some(all) && all.contains(position)
                }
                Some(KeyRequest::PutAllBack) => changed,
                Some(KeyRequest::Deeper(of, change)) => {
                    of == position && !matches!(change, DeeperChange::Lasts(_))
                }
                Some(
                    KeyRequest::One(..)
                    | KeyRequest::Macro(_)
                    | KeyRequest::Job(..)
                    | KeyRequest::Ready(_)
                    | KeyRequest::Unready
                    | KeyRequest::Keep
                    | KeyRequest::Profile(_),
                )
                | None => false,
            },
        }
    }

    fn chosen_depth(&self, offer: &KeyOffer) -> ChosenDepth {
        let position = offer.position;
        let depth = self.depth(position);
        let was = self.depth_was(position);
        // Fn has a reason of its own; that of the others is about what they do, not about their depth.
        let stays = offer.read_only.as_ref().filter(|_| offer.name == "Fn");
        let limits = self.keys.limits.filter(|l| {
            stays.is_none()
                && (!self.keys.uses_profile_defaults()
                    || self
                        .keys
                        .can_react(position, DepthChange::To(l.min))
                        .is_ok())
        });
        let sub = match (depth, limits, was, stays) {
            (None, ..) => Some("The keyboard gave no depth that can be shown exactly.".to_owned()),
            (Some(_), None, _, Some(why)) if self.keys.limits.is_some() => Some(format!(
                "It can't be changed here: {}.",
                why.trim_end_matches('.')
            )),
            (Some(_), None, ..) => None,
            (Some(_), Some(_), _, _) if !self.chose() => Some(CHOOSE.to_owned()),
            (Some(_), Some(_), _, _) if let Some(inherited) = self.keys.inherited(position) => {
                let original = self.keys.original_inherited(position).map(|flags| flags[0]);
                let before = match was {
                    Was::At(value) => Some(mm(value)),
                    Was::TheSame | Was::Inexact => None,
                };
                Some(source_of(inherited[0], original, before))
            }
            (Some(_), Some(_), Was::TheSame, _) => Some("Not changed here.".to_owned()),
            (Some(_), Some(_), Was::At(was), _) => Some(format!("The original is {}.", mm(was))),
            (Some(_), Some(_), Was::Inexact, _) => {
                Some("Changed here. The original is kept exactly.".to_owned())
            }
        };
        let changed = changed_in_depth(self.keys).any(|p| p == position);
        let back = self.can_go_back(changed)
            && (!self.keys.uses_profile_defaults()
                || self.keys.can_react(position, DepthChange::Original).is_ok());
        ChosenDepth {
            target: Target::One(position),
            odd: None,
            name: names::plain_name(offer),
            press: depth.map(|d| d.press),
            words: depth.map_or_else(|| "\u{2014}".to_owned(), |d| mm(d.press)),
            sub,
            most: limits.map(|l| l.max),
            slider: depth.zip(limits).and_then(|(d, l)| {
                DepthSlider::for_keys(self.keys, d.press, l, self.enabled, back)
            }),
            rapid: depth
                .filter(|_| self.keys.has_rapid())
                .map(|d| self.rapid(*d, limits.is_some())),
            bottom: depth
                .filter(|_| limits.is_some())
                .and_then(|d| self.bottom(&[*d], Target::One(position))),
            let_go: depth
                .filter(|_| limits.is_some())
                .and_then(|d| self.let_go(d)),
            top: depth.filter(|_| limits.is_some()).and_then(|d| self.top(d)),
        }
    }

    fn rapid(&self, depth: KeyDepth, can: bool) -> RapidRow {
        const WHAT: &str = "Also reacts when the key changes direction further down";
        let mut changed = self.keys.changed_rapid.iter();
        let was = changed
            .find(|(p, _)| *p == depth.position)
            .map(|(_, was)| was);
        let sub = match was {
            _ if let Some(flags) = self.keys.inherited(depth.position) => {
                let original = self.keys.original_inherited(depth.position).map(|f| f[1]);
                let before = was.map(|on| if *on { "on" } else { "off" }.to_owned());
                format!("{WHAT}. {}", source_of(flags[1], original, before))
            }
            None => WHAT.to_owned(),
            Some(true) => format!("{WHAT}. The original is on."),
            Some(false) => format!("{WHAT}. The original is off."),
        };
        let pending = matches!(
            self.waits,
            Some(KeyRequest::Depth(of, DepthChange::Rapid(_))) if of == depth.position
        );
        let enabled = self.enabled && self.chose();
        let refused = self
            .keys
            .rapid_refused(|k| k == depth.position, !depth.rapid)
            .filter(|_| can);
        let sub = refused.map_or(sub, crate::view::kit::sentence);
        let unknown = depth.moves.filter(|m| can && !m.are_known());
        if let Some(moves) = unknown.filter(|_| !depth.rapid) {
            let can = moves.can_change();
            let says = if moves.press == moves.release {
                distance_words(moves.press)
            } else {
                moves_in_words(moves)
            };
            return RapidRow {
                target: Target::One(depth.position),
                for_all: None,
                on: false,
                sub: if can {
                    format!(
                        "This key has no distances for rapid trigger yet (the keyboard says {says}). Set both first; you can \
                         change them afterwards."
                    )
                } else {
                    format!(
                        "The keyboard says {} for this key, and Device Center does not know such distances. Nothing was \
                         changed. A report shows what the keyboard says.",
                        moves_in_words(moves)
                    )
                },
                switch: None,
                way: Some(if can {
                    RapidWay::SetBoth { enabled }
                } else {
                    RapidWay::Check
                }),
                distances: Vec::new(),
            };
        }
        RapidRow {
            target: Target::One(depth.position),
            for_all: None,
            on: depth.rapid,
            sub,
            // Not before both distances are known.
            switch: depth
                .moves
                .filter(|_| can && refused.is_none())
                .map(|_| RapidSwitch { enabled, pending }),
            way: None,
            distances: depth
                .moves
                .filter(|m| can && depth.rapid && m.are_known())
                .map_or_else(Vec::new, |m| self.distances(depth.position, m, enabled)),
        }
    }

    fn distances(&self, key: KeyPosition, now: RapidMoves, enabled: bool) -> Vec<DistanceRow> {
        const DOWN: (&str, &str) = ("Presses again after", "How far down it must move again");
        const UP: (&str, &str) = ("Lets go after", "How far up it must move");
        let mut changed = self.keys.changed_moves.iter();
        let was = changed.find(|(p, _)| *p == key).map(|(_, was)| *was);
        let row = |(title, what): (_, &str), up: bool, now: RapidMove, was: Option<RapidMove>| {
            Some(DistanceRow {
                title,
                sub: match was.filter(|was| *was != now) {
                    before if let Some(flags) = self.keys.inherited(key) => {
                        let field =
                            |[_, _, down, release]: [bool; 4]| if up { release } else { down };
                        let original = self.keys.original_inherited(key).map(field);
                        let source = source_of(field(flags), original, before.map(distance_words));
                        format!("{what}. {source}")
                    }
                    None => what.to_owned(),
                    Some(was) => format!("{what}. The original is {}.", distance_words(was)),
                },
                words: distance_words(now),
                up,
                both: false,
                slider: DepthSlider::distance(self.keys, now, enabled)?,
            })
        };
        if self.keys.one_move {
            let one = row(BOTH_WAYS, false, now.press, was.map(|w| w.press));
            return one
                .into_iter()
                .map(|one| DistanceRow { both: true, ..one })
                .collect();
        }
        let down = row(DOWN, false, now.press, was.map(|w| w.press));
        let up = row(UP, true, now.release, was.map(|w| w.release));
        down.into_iter().chain(up).collect()
    }
}
