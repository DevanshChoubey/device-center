//! Several keys at once on one key (design/mock/layer-keys.js, `several`; scenes `in-several*`). What is chosen is only the page's own until "Use it".

use dc_api::input_devices::{KeyAction, KeyChange, KeyPosition, KeyRequest, KeyStroke};

use super::KeysView;
use crate::view::input::names::{self, Kind};

/// The keys that can be held, those of the left side, with their bits.
const HELD: [(u8, &str); 4] = [
    (0x01, "Ctrl"),
    (0x02, "Shift"),
    (0x04, "Alt"),
    (0x08, "Win"),
];
/// The bits of all of them.
const CHIPS: u8 = 0x0F;
/// Where the last key is chosen.
const LISTS: [Kind; 3] = [Kind::Letters, Kind::Special, Kind::FKeys];

/// Whether this is a key with others held, as they are put together here.
pub(super) fn is_several(key: KeyStroke) -> bool {
    key.modifiers() != 0 && key.usage() != 0
}

/// What is put together for one key and not sent yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TogetherDraft {
    /// For which key.
    pub key: KeyPosition,
    held: u8,
    last: u8,
    list: Kind,
}

/// One choice: its label, whether it is on, and what a click makes of the draft; `None` where it cannot be chosen now.
pub(super) type Part = (String, bool, Option<TogetherDraft>);

/// The part of the page where several keys are put together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Together {
    /// How many can be held.
    pub sub: &'static str,
    /// What is held.
    pub held: Vec<Part>,
    /// The lists of the last key.
    pub lists: Vec<Part>,
    /// The keys of the open one.
    pub keys: Vec<Part>,
    /// What the key will type, or what is missing.
    pub line: String,
    /// What "Use it" asks for.
    pub use_it: Option<KeyRequest>,
}

impl KeysView {
    /// What is put together for the chosen key: what the person chose, or what the key has.
    #[must_use]
    pub fn together(&self, draft: Option<TogetherDraft>) -> Option<Together> {
        let chosen = self.chosen.as_ref()?;
        let most = u32::from(self.more.held);
        let now = match chosen.now {
            Some(KeyAction::Key(key)) if is_several(key) => Some(key),
            Some(_) | None => None,
        };
        let draft = draft.filter(|d| d.key == chosen.position);
        let draft = draft.unwrap_or_else(|| start(chosen.position, now));
        let can = |to: TogetherDraft| self.enabled.then_some(to);
        let held = HELD.map(|(bit, label)| {
            let on = draft.held & bit != 0;
            let held = draft.held ^ bit;
            let fits = held.count_ones() <= most;
            let to = can(TogetherDraft { held, ..draft }).filter(|_| fits);
            (label.to_owned(), on, to)
        });
        let lists = LISTS.map(|list| {
            let on = list == draft.list;
            // Looking is always possible.
            (
                list.label().to_owned(),
                on,
                Some(TogetherDraft { list, ..draft }),
            )
        });
        let keys = keys_of(draft.list).map(|last| {
            let label = KeyStroke::new(0, last).map(names::stroke_name);
            let to = can(TogetherDraft { last, ..draft });
            (label.unwrap_or_default(), last == draft.last, to)
        });
        let whole = KeyStroke::new(draft.held, draft.last).filter(|key| is_several(*key));
        let line = match whole {
            None => "Choose what is held, and one more key.".to_owned(),
            Some(key) if Some(key) == now => format!("{}: in use.", names::stroke_name(key)),
            Some(key) => format!("The key will type {}.", names::stroke_name(key)),
        };
        let use_it = whole.filter(|key| Some(*key) != now && self.enabled);
        let ask = |key| KeyRequest::One(chosen.position, KeyChange::Key(key));
        Some(Together {
            sub: if most > 1 {
                "One or two of these. They are the left ones."
            } else {
                "One of these. They are the left ones."
            },
            held: held.to_vec(),
            lists: lists.to_vec(),
            keys: keys.collect(),
            line,
            use_it: use_it.map(ask),
        })
    }
}

/// What the key has, or nothing.
fn start(key: KeyPosition, now: Option<KeyStroke>) -> TogetherDraft {
    let last = now.map_or(0, KeyStroke::usage);
    let mut lists = LISTS.into_iter();
    TogetherDraft {
        key,
        // Only what has a chip: nobody could take out the others.
        held: now.map_or(0, KeyStroke::modifiers) & CHIPS,
        last,
        list: lists
            .find(|list| keys_of(*list).any(|k| k == last))
            .unwrap_or(Kind::Letters),
    }
}

/// The keys of a list that type something: not those that are held.
fn keys_of(list: Kind) -> impl Iterator<Item = u8> {
    let changes = list.changes(&[]).into_iter();
    changes.filter_map(|change| match change {
        KeyChange::Key(key) if key.modifiers() == 0 => Some(key.usage()),
        KeyChange::Key(_)
        | KeyChange::Mouse(_)
        | KeyChange::Media(_)
        | KeyChange::Function(_)
        | KeyChange::Off
        | KeyChange::Original => None,
    })
}
