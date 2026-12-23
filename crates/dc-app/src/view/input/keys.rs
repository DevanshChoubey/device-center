//! The pages of what each key or button does and how deep each key must go, as plain data
//! (design/mock/inputs.js `keysPage` and `readPage`).
//!
//! What a key does is always what the device last said. A change is chosen from a list: what a person types or
//! clicks is never read. The depths are only shown, because no second source confirms the command that sets them.

use dc_api::input_devices::{
    DepthChange, InputKeys, InputSnapshot, InputState, KeyAction, KeyChange, KeyDepth, KeyMap,
    KeyOffer, KeyPosition, KeyRequest, KeyWrite, PressDepth,
};
use dc_api::{ApiError, WriteOutcome};
use dc_core::{Freshness, Reading};

use super::names::{
    self, Board, Kind, OF_A_BUTTON, OF_A_KEY, action_name, action_of, full_name, in_a_sentence,
};
use super::page::{off_note, refusal};
use super::{Ask, ReadEnd, name, time_of, word};
use crate::view::galaxy::WriteLine;
use crate::view::headset::Banner;
use crate::view::kit::sentence;
use crate::view::time::{Now, day_time};

/// What was last asked of the keys here.
pub type KeyAsk<'a> = Ask<'a, KeyRequest>;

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

/// One key or button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyCell {
    /// Which one.
    pub position: KeyPosition,
    /// Its name in words.
    pub name: String,
    /// What its cap shows.
    pub cap: String,
    /// What it does.
    pub does: String,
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
    pub kinds: &'static [Kind],
    /// The kind of what it does now.
    pub kind: Kind,
}

/// The page of what each key or button does.
#[derive(Debug, Clone, PartialEq)]
pub struct KeysView {
    /// The title over the drawing.
    pub title: &'static str,
    /// Every key, in the order of the offers.
    pub keys: Vec<KeyCell>,
    /// How they are drawn.
    pub drawing: Drawing,
    /// How many are changed, in words; `None` when none can be.
    pub count: Option<String>,
    /// How to choose one.
    pub hint: String,
    /// The one that is chosen.
    pub chosen: Option<ChosenKey>,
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
    /// Whether anything can be changed now.
    pub enabled: bool,
}

impl KeysView {
    /// How many keys differ from the copy.
    #[must_use]
    pub fn changed(&self) -> usize {
        self.keys.iter().filter(|k| k.changed).count()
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
        kind.changes().into_iter().filter_map(chip).collect()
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
        Some(keys) => !keys.depths.is_empty(),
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

/// The effect of putting every original back, for its dialog. `None` while that cannot be done.
#[must_use]
pub fn put_back_words(s: &InputSnapshot) -> Option<String> {
    let keys = s.keys.as_ref()?;
    let n = keys.changed.len();
    (n > 0 && keys.has_backup && !is_old(s, &keys.map))
        .then(|| format!("{} put back", some(n, part(s))))
}

/// The line under the row that leads to the page of the keys.
pub(super) fn keys_sub(s: &InputSnapshot, read: ReadEnd<'_>) -> Option<String> {
    let Some(keys) = &s.keys else {
        return match read {
            None | Some(Ok(()) | Err(ApiError::NotSupported { .. })) => None,
            Some(Err(_)) => Some("Not read".to_owned()),
        };
    };
    Some(if keys.offers.iter().all(|o| o.read_only.is_some()) {
        "They can't be changed here".to_owned()
    } else {
        count_words(keys)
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

/// The change of a key that the device did not confirm, for Home.
pub(super) fn failed(s: &InputSnapshot) -> Option<String> {
    let keys = s.keys.as_ref()?;
    let requested = match &keys.change {
        Some(KeyWrite::NotConfirmed { requested, .. }) => requested,
        Some(KeyWrite::OtherChanged { .. }) => {
            return Some(format!("A change reached another {}", part(s)));
        }
        Some(KeyWrite::Pending { .. }) | None => return None,
    };
    let told = Told {
        s,
        keys,
        ask: Ask::Nothing,
        old: is_old(s, &keys.map),
        waits: None,
        enabled: false,
    };
    Some(match requested {
        KeyRequest::PutAllBack => format!("Not every {} has its original back", part(s)),
        KeyRequest::One(position, _) => {
            let does = told.does(*position).filter(|_| !told.old);
            let still = does.map_or_else(
                || "what it does now is not known".to_owned(),
                |a| format!("still {}", in_a_sentence(a)),
            );
            format!("{}: {still}", told.named(*position))
        }
        KeyRequest::Depth(position, _) => {
            let depth = told.depth(*position).filter(|_| !told.old);
            let still = depth.map_or_else(
                || "how far it is pressed now is not known".to_owned(),
                |d| format!("still pressed at {}", mm(d)),
            );
            format!("{}: {still}", told.named(*position))
        }
    })
}

fn count_words(keys: &InputKeys) -> String {
    match keys.changed.len() {
        0 => "Nothing is changed here".to_owned(),
        n => format!("{n} changed"),
    }
}

/// A depth in millimetres, with one decimal place or two.
fn number(PressDepth(depth): PressDepth) -> String {
    let (whole, rest) = (depth.div_euclid(100), depth.rem_euclid(100));
    let text = format!("{whole}.{rest:02}");
    text.strip_suffix('0').map(str::to_owned).unwrap_or(text)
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

fn from_words(map: &Reading<KeyMap>, now: &Now) -> String {
    time_of(map).map_or_else(String::new, |at| {
        format!("Values from {}. ", day_time(at, now))
    })
}

/// The page of what each key or button of `s` does, with `chosen` chosen in the drawing.
#[must_use]
pub fn keys_page(
    s: &InputSnapshot,
    read: ReadEnd<'_>,
    ask: KeyAsk<'_>,
    chosen: Option<KeyPosition>,
    now: &Now,
) -> KeysPage<KeysView> {
    let title = keys_title(s);
    let Some(keys) = &s.keys else {
        return without_keys(s, read, title);
    };
    let old = is_old(s, &keys.map);
    let waits = match (&keys.change, ask) {
        (Some(KeyWrite::Pending { requested, .. }), _) | (_, Ask::Waiting(requested)) => {
            Some(*requested)
        }
        (
            Some(KeyWrite::NotConfirmed { .. } | KeyWrite::OtherChanged { .. }) | None,
            Ask::Nothing | Ask::Busy | Ask::Ended(..),
        ) => None,
    };
    let told = Told {
        s,
        keys,
        ask,
        old,
        waits,
        enabled: !old && waits.is_none() && !matches!(ask, Ask::Busy),
    };
    KeysPage::Shown(Box::new(told.view(title, chosen, now)))
}

/// What the parts of the page need to know.
struct Told<'a> {
    s: &'a InputSnapshot,
    keys: &'a InputKeys,
    ask: KeyAsk<'a>,
    old: bool,
    waits: Option<KeyRequest>,
    enabled: bool,
}

impl Told<'_> {
    fn does(&self, position: KeyPosition) -> Option<KeyAction> {
        self.keys.map.value()?.action(position)
    }

    /// What it did before the first change here; `None` when it still does.
    fn did(&self, position: KeyPosition) -> Option<KeyAction> {
        let mut changed = self.keys.changed.iter();
        changed.find(|b| b.position == position).map(|b| b.action)
    }

    fn named(&self, position: KeyPosition) -> String {
        let offer = self.keys.offers.iter().find(|o| o.position == position);
        offer.map_or_else(|| format!("{} {}", part(self.s), position.0), full_name)
    }

    fn view(&self, title: &'static str, chosen: Option<KeyPosition>, now: &Now) -> KeysView {
        let (it, part) = (word(self.s), part(self.s));
        let fixed = self.keys.offers.iter().all(|o| o.read_only.is_some());
        let drawing = drawing(self.s, &self.keys.offers);
        let (line, retry) = self.line();
        let footnote = if self.old {
            format!("{}{}", from_words(&self.keys.map, now), off_note(self.s))
        } else if fixed {
            format!("Each {part} shows what the {it} last said.")
        } else {
            let does = if part == "button" { "click" } else { "type" };
            format!(
                "The {it} keeps this itself, in the profile in use, also on another computer. Device Center \
                 never reads what you {does}: you choose from the list. Letters are those of a US keyboard."
            )
        };
        KeysView {
            title,
            keys: self.keys.offers.iter().map(|o| self.cell(o)).collect(),
            hint: hint(&drawing, self.keys.offers.len(), part),
            drawing,
            count: (!fixed).then(|| count_words(self.keys)),
            chosen: self.offer_shown(chosen).map(|o| self.chosen(o)),
            line,
            retry,
            back_all: (!fixed).then(|| {
                let n = self.keys.changed.len();
                let sub = if n == 0 {
                    count_words(self.keys)
                } else {
                    format!("{} changed", some(n, part))
                };
                (self.enabled && self.keys.has_backup && n > 0, sub)
            }),
            footnote,
            waits: self.waits,
            enabled: self.enabled,
        }
    }

    /// The key that is shown below the drawing: the one that was chosen, or one that can be changed.
    fn offer_shown(&self, chosen: Option<KeyPosition>) -> Option<&KeyOffer> {
        let offers = &self.keys.offers;
        let picked = offers.iter().find(|o| Some(o.position) == chosen);
        let free = || offers.iter().filter(|o| o.read_only.is_none());
        picked
            .or_else(|| free().find(|o| self.did(o.position).is_some()))
            .or_else(|| free().next())
            .or_else(|| offers.first())
    }

    fn cell(&self, offer: &KeyOffer) -> KeyCell {
        let position = offer.position;
        let does = self.does(position);
        let changed = self.did(position).is_some();
        KeyCell {
            position,
            name: full_name(offer),
            cap: names::on_cap(offer, does),
            does: does.map_or_else(|| "Not read".to_owned(), action_name),
            changed,
            fixed: offer.read_only.is_some(),
            pending: match self.waits {
                Some(KeyRequest::One(of, _)) => of == position,
                Some(KeyRequest::PutAllBack) => changed,
                Some(KeyRequest::Depth(..)) | None => false,
            },
        }
    }

    fn chosen(&self, offer: &KeyOffer) -> ChosenKey {
        let position = offer.position;
        let (does, did) = (self.does(position), self.did(position));
        let sub = match (&offer.read_only, did) {
            (Some(why), _) => {
                let why = why.trim_end_matches('.');
                format!("It can't be changed here: {why}.")
            }
            (None, Some(did)) => names::original_line(did),
            (None, None) => "Not changed here.".to_owned(),
        };
        let kinds = match (&offer.read_only, part(self.s)) {
            (Some(_), _) => &[],
            (None, "button") => OF_A_BUTTON,
            (None, _) => OF_A_KEY,
        };
        let has = |kind: &&Kind| {
            let mut all = kind.changes().into_iter().filter_map(action_of);
            all.any(|a| Some(a) == does)
        };
        let kind = kinds.iter().find(has).or(kinds.first());
        ChosenKey {
            position,
            name: full_name(offer),
            now: does,
            does: does.map_or_else(
                || "What it does was not read".to_owned(),
                |a| format!("Does now: {}", in_a_sentence(a)),
            ),
            sub,
            back: offer
                .read_only
                .is_none()
                .then_some(self.enabled && self.keys.has_backup && did.is_some()),
            kinds,
            kind: kind.copied().unwrap_or(Kind::Nothing),
        }
    }

    /// How far a key is pressed, as it was read.
    fn depth(&self, position: KeyPosition) -> Option<PressDepth> {
        let mut depths = self.keys.depths.iter();
        depths.find(|d| d.position == position).map(|d| d.press)
    }

    /// A change in words: "Caps Lock as Left Ctrl".
    fn say(&self, requested: KeyRequest) -> String {
        match requested {
            KeyRequest::One(position, change) => {
                let key = self.named(position);
                match action_of(change) {
                    Some(KeyAction::Off) => format!("that {key} does nothing"),
                    Some(action) => format!("{key} as {}", in_a_sentence(action)),
                    None => format!("the original of {key}"),
                }
            }
            KeyRequest::Depth(position, change) => {
                let key = self.named(position);
                match change {
                    DepthChange::To(depth) => format!("{key} at {}", mm(depth)),
                    DepthChange::Original => format!("the original depth of {key}"),
                }
            }
            KeyRequest::PutAllBack => "the originals".to_owned(),
        }
    }

    /// The line about the last change, and what "Try again" asks for.
    fn line(&self) -> (WriteLine, Option<KeyRequest>) {
        let name = name(self.s);
        if let Some(waits) = self.waits {
            let text = format!("Waiting for {name} to confirm {}\u{2026}", self.say(waits));
            return (WriteLine::Waiting(text), None);
        }
        let none: &[KeyPosition] = &[];
        let (requested, differing) = match (self.ask, &self.keys.change) {
            (Ask::Ended(_, Err(error)), _) => return (WriteLine::Refused(refusal(error)), None),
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
            (Ask::Ended(requested, Ok(WriteOutcome::NotConfirmed)), _) => (*requested, none),
            (
                Ask::Nothing
                | Ask::Busy
                | Ask::Waiting(_)
                | Ask::Ended(_, Ok(WriteOutcome::Confirmed)),
                Some(KeyWrite::Pending { .. }) | None,
            ) => return (WriteLine::None, None),
        };
        let still = match requested {
            _ if self.old => " What it does now is not known.".to_owned(),
            KeyRequest::One(position, _) => self
                .does(position)
                .map_or_else(String::new, |now| format!(" Still {}.", in_a_sentence(now))),
            KeyRequest::Depth(position, _) => self
                .depth(position)
                .map_or_else(String::new, |now| format!(" Still {}.", mm(now))),
            KeyRequest::PutAllBack => self.not_back(differing),
        };
        let text = format!("{name} did not confirm {}.{still}", self.say(requested));
        (
            WriteLine::NotConfirmed { text },
            (self.enabled && !matches!(requested, KeyRequest::Depth(..))).then_some(requested),
        )
    }

    /// The change went to these keys instead.
    fn reached_another(&self, requested: KeyRequest, changed: &[KeyPosition]) -> WriteLine {
        let name = name(self.s);
        let now = |p: &KeyPosition| {
            let does = self.does(*p).filter(|_| !self.old);
            does.map_or_else(
                || self.named(*p),
                |a| format!("{} is now {}", self.named(*p), in_a_sentence(a)),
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

fn drawing(s: &InputSnapshot, offers: &[KeyOffer]) -> Drawing {
    if word(s) == "keyboard" {
        Drawing::Board(names::board(offers))
    } else {
        Drawing::List(names::spots(s.peripheral.name.as_deref(), offers))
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
}

/// The depth of the key that is chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChosenDepth {
    /// Which one.
    pub position: KeyPosition,
    /// Its name.
    pub name: String,
    /// When it counts as pressed; `None` when that is not known.
    pub press: Option<PressDepth>,
    /// The same in words.
    pub words: String,
    /// What the keyboard takes, when that is known.
    pub sub: Option<String>,
    /// The deepest it takes, when that is known.
    pub most: Option<PressDepth>,
    /// Whether it also reacts to a change of direction further down.
    pub rapid: Option<bool>,
}

/// The page of the depths.
#[derive(Debug, Clone, PartialEq)]
pub struct DepthView {
    /// Every key, in the order of the offers.
    pub keys: Vec<DepthCell>,
    /// How they are drawn.
    pub drawing: Drawing,
    /// The one that is chosen.
    pub chosen: Option<ChosenDepth>,
    /// How to choose one.
    pub hint: &'static str,
    /// The footnote.
    pub footnote: String,
}

/// A depth on a scale mark.
#[must_use]
pub fn depth_mark(depth: PressDepth) -> String {
    number(depth)
}

/// The page of how deep each key of `s` must go, with `chosen` chosen in the drawing.
#[must_use]
pub fn depth_page(
    s: &InputSnapshot,
    read: ReadEnd<'_>,
    chosen: Option<KeyPosition>,
    now: &Now,
) -> KeysPage<DepthView> {
    let Some(keys) = &s.keys else {
        return without_keys(s, read, DEPTH_TITLE);
    };
    let of = |p: KeyPosition| keys.depths.iter().find(|d| d.position == p);
    let cell = |o: &KeyOffer| DepthCell {
        position: o.position,
        name: full_name(o),
        cap: names::on_cap(
            o,
            keys.map
                .value()
                .and_then(|m| m.action(o.position))
                .filter(|_| names::unprinted(o)),
        ),
        depth: of(o.position).map_or_else(|| "\u{2014}".to_owned(), |d| number(d.press)),
    };
    let picked = keys.offers.iter().find(|o| Some(o.position) == chosen);
    let shown = |o: &KeyOffer| {
        let depth: Option<&KeyDepth> = of(o.position);
        ChosenDepth {
            position: o.position,
            name: full_name(o),
            press: depth.map(|d| d.press),
            words: depth.map_or_else(|| "\u{2014}".to_owned(), |d| mm(d.press)),
            sub: match (depth, keys.limits) {
                (None, _) => {
                    Some("The keyboard gave no depth that can be shown exactly.".to_owned())
                }
                (Some(_), Some(l)) => Some(format!(
                    "This keyboard takes {} to {}.",
                    number(l.min),
                    mm(l.max)
                )),
                (Some(_), None) => None,
            },
            most: keys.limits.map(|l| l.max),
            rapid: depth.map(|d| d.rapid),
        }
    };
    let drawing = drawing(s, &keys.offers);
    KeysPage::Shown(Box::new(DepthView {
        keys: keys.offers.iter().map(cell).collect(),
        hint: match &drawing {
            Drawing::Board(board) if !board.as_built => {
                "The number is the depth in millimetres. The keys are in the order of a list, not as on the keyboard."
            }
            Drawing::Board(_) | Drawing::List(_) => {
                "The number is the depth in millimetres. Choose a key for more."
            }
        },
        drawing,
        chosen: picked.or_else(|| keys.offers.first()).map(shown),
        footnote: if is_old(s, &keys.map) {
            from_words(&keys.map, now).trim_end().to_owned()
        } else {
            "Each key shows what the keyboard last said, for the profile in use.".to_owned()
        },
    }))
}
