//! What the keys of a `SteelSeries` Apex Pro TKL (2023) and an Apex Pro TKL Gen 3 do, on the cable.
//!
//! Feature reports of 644 bytes without a number. A key is its own number of the USB keyboard page. `B6`, the layer, how
//! many keys, then six bytes a key with its number first asks what they do; the answer is `B6 00`, the layer, how many,
//! then the number of each key and five bytes: `51` with up to four keys, `61` with a media key, `00` for nothing, and others
//! that are only shown as something this program does not know. `36` sets them in the same form, without the `00`.
//!
//! Only layer 0 is asked for and changed: 1 is what a key does with the key of the maker held, 2 its second, deeper step.
//! The number FF of keys would bring every default back and is never sent. The Fn key always stays as it is.
//!
//! The change is in the working memory. The keyboard itself stores all of that later, when something is changed in its own
//! menu, so a change can be lost or be kept.
//!
//! Sources, facts only: `docs/input-id-audit.md`, "Apex Pro TKL (2023)".

use std::time::Duration;

use dc_core::ReadError;
use dc_core::input_keys::{
    KeyAction, KeyBinding, KeyChange, KeyMap, KeyOffer, KeyPosition, OtherAction,
};

use super::{SENDS, SETTLE, buttons};
use crate::input::guard::Frame;
use crate::input::keys::{
    KeyBackup, KeyDialog, KeyOutcome, KeyReading, Layout, NotChanged, RawKey, RestorePlan, printed,
};
use crate::input::razer::buttons::{Block, add, differing, put};
use crate::input::{Exchange, Family, Model};

/// The length of its feature report.
pub(super) const LENGTH: usize = 644;
/// The question, and the change.
pub(super) const GET: u8 = 0xB6;
pub(super) const SET: u8 = 0x36;

/// Its product id.
pub(super) const PRODUCT: u16 = 0x1628;
/// The Apex Pro TKL Gen 3. The maker's description of it includes that of the other (`Ven0m0/steelseriesgg-rs` 15572915,
/// `.claude/rules/experimental-protocol.md` L39), its firmware has the same commands (`docs/development/firmware-notes.md` L299 and L305 there, and
/// PashOK7/HallJoy `753f88f8`), and nobody is known to have changed a key.
pub(super) const GEN_3: u16 = 0x1642;
const LAYER: u8 = 0;
/// The profile of a backup: it is asked what its keys do now. It has five, each with its own keys, and one is chosen on
/// the keyboard; which one is not known, so nothing is written over keys that are not ours (`KeyBackup::is_other`).
const LIVE: u8 = 0;
/// A key with its number.
const FIELD: usize = 6;
/// The key the maker calls the `SteelSeries` key.
const FN_KEY: u8 = 0xF0;
/// Any key, to see that the keyboard is there.
pub(super) const ONE: &[u8] = &[0x04];
/// How long it gets to take a change before it is asked.
const TAKES: Duration = Duration::from_millis(300);

const FN: &str = "the Fn key always stays the Fn key";

/// Its keys but Fn, in the order they are shown. The two keys that only a keyboard with a tall Enter has, and those of a
/// Japanese one, are left out: it does not say which it is.
#[rustfmt::skip]
const NAMES: &[&str] = &[
    "Esc", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
    "`", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "-", "=", "Backspace",
    "Tab", "Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P", "[", "]", "\\",
    "Caps Lock", "A", "S", "D", "F", "G", "H", "J", "K", "L", ";", "'", "Enter",
    "Left Shift", "Z", "X", "C", "V", "B", "N", "M", ",", ".", "/", "Right Shift",
    "Left Ctrl", "Left Win", "Left Alt", "Space", "Right Alt", "Right Win", "Right Ctrl",
    "Insert", "Home", "Page Up", "Delete", "End", "Page Down", "Up", "Left", "Down", "Right",
];

/// The number and the name of every key that is shown.
fn keys() -> impl Iterator<Item = (u8, &'static str)> {
    let named = NAMES.iter().filter_map(|n| Some((printed::usage(n)?, *n)));
    named.chain([(FN_KEY, "Fn")])
}

fn can_change(key: u8) -> bool {
    key != FN_KEY && keys().any(|(k, _)| k == key)
}

/// Whether `model` is this keyboard.
pub(in crate::input) fn is(model: &Model) -> bool {
    model.family == Family::SteelSeries && [PRODUCT, GEN_3].contains(&model.product)
}

/// What the backups of `model`, one of these, are called.
pub(in crate::input) fn layout(model: &Model) -> Layout {
    if model.product == GEN_3 {
        Layout::ApexProTklGen3
    } else {
        Layout::ApexProTkl2023
    }
}

/// Whether the backups of one of these are called so.
pub(in crate::input) fn has(layout: Layout) -> bool {
    [Layout::ApexProTkl2023, Layout::ApexProTklGen3].contains(&layout)
}

fn report(command: u8, fields: &[[u8; FIELD]]) -> Option<Vec<u8>> {
    let mut report = vec![command, LAYER, u8::try_from(fields.len()).ok()?];
    report.extend(fields.as_flattened());
    (report.len() <= LENGTH).then(|| {
        report.resize(LENGTH, 0);
        report
    })
}

/// The question about these keys.
pub(super) fn question(of: &[u8]) -> Vec<u8> {
    let fields: Vec<_> = of.iter().map(|k| [*k, 0, 0, 0, 0, 0]).collect();
    report(GET, &fields).unwrap_or_default()
}

/// What each key of `of` does, in the answer to [`question`]. `None` when it is something else, or only a part of it:
/// a keyboard that is asked too fast leaves the end empty.
pub(super) fn answer(of: &[u8], bytes: &[u8]) -> Option<Vec<RawKey>> {
    let [GET, 0, LAYER, count, rest @ ..] = bytes else {
        return None;
    };
    if bytes.len() != LENGTH || usize::from(*count) != of.len() {
        return None;
    }
    let (fields, _) = rest.as_chunks::<FIELD>();
    let key = |(asked, field): (&u8, &[u8; FIELD])| {
        let [key, does, a, b, c, d] = *field;
        (key == *asked).then_some(RawKey {
            layer: LAYER,
            position: key,
            block: [does, a, b, c, d, 0, 0],
        })
    };
    let all: Option<Vec<_>> = of.iter().zip(fields).map(key).collect();
    all.filter(|a| a.len() == of.len())
}

/// The bytes for `change`; `None` when a key here cannot do it, or for the original, which is in the backup.
fn encode(change: KeyChange) -> Option<Block> {
    match change {
        // The same bytes as for a button of the maker's mice.
        KeyChange::Off | KeyChange::Key(_) | KeyChange::Media(_) => buttons::encode(change),
        KeyChange::Mouse(_) | KeyChange::Function(_) | KeyChange::Original => None,
    }
}

/// What the bytes mean.
pub(in crate::input) fn decode(block: Block) -> KeyAction {
    let clean = match block {
        [0x00, rest @ ..] => rest == [0; 6],
        [0x61, _, rest @ ..] => rest == [0; 5],
        [0x51, first, _, _, _, 0, 0] => first != 0,
        [0x71, ..] => return KeyAction::Other(OtherAction::Macro),
        _ => false,
    };
    if clean {
        buttons::decode(block)
    } else {
        KeyAction::Other(OtherAction::Unknown)
    }
}

/// Whether these bytes may be written: what a person can choose.
fn may_write(block: Block) -> bool {
    match decode(block) {
        KeyAction::Off | KeyAction::Key(_) | KeyAction::Media(_) => true,
        KeyAction::Mouse(_) | KeyAction::Function(_) | KeyAction::Other(_) => false,
    }
}

/// The report that sets these keys; `None` when one of them is not changed here.
fn change_of(writes: &[RawKey]) -> Option<Vec<u8>> {
    let field = |k: &RawKey| {
        let [does, a, b, c, d, 0, 0] = k.block else {
            return None;
        };
        let ours = k.layer == LAYER && can_change(k.position) && may_write(k.block);
        ours.then_some([k.position, does, a, b, c, d])
    };
    let fields: Option<Vec<_>> = writes.iter().map(field).collect();
    report(SET, &fields.filter(|f| !f.is_empty())?)
}

/// Whether `bytes`, a feature report, is exactly a question or a change of this module.
pub(super) fn fits(bytes: &[u8]) -> bool {
    let all: Vec<u8> = keys().map(|(k, _)| k).collect();
    match bytes {
        [GET, ..] => bytes == question(ONE) || bytes == question(&all),
        [SET, LAYER, count, rest @ ..] => {
            let (fields, _) = rest.as_chunks::<FIELD>();
            let writes = fields.iter().take(usize::from(*count));
            let writes: Vec<RawKey> = writes
                .map(|[key, does, a, b, c, d]| RawKey {
                    layer: LAYER,
                    position: *key,
                    block: [*does, *a, *b, *c, *d, 0, 0],
                })
                .collect();
            change_of(&writes).is_some_and(|built| built == bytes)
        }
        _ => false,
    }
}

/// Whether these are all the keys.
pub(in crate::input) fn is_whole(profile: u8, raw: &[RawKey]) -> bool {
    let have = raw.iter().map(|k| (k.layer, k.position));
    profile == LIVE
        && have.eq(keys().map(|(k, _)| (LAYER, k)))
        && raw.iter().all(|k| matches!(k.block, [.., 0, 0]))
}

/// How to get from `current` to `backup`.
pub(in crate::input) fn plan(backup: &[RawKey], current: &[RawKey]) -> RestorePlan {
    let mut plan = RestorePlan {
        writes: Vec::new(),
        depths: Vec::new(),
        rapid: Vec::new(),
        steps: Vec::new(),
        ends: Vec::new(),
        tops: Vec::new(),
        left_out: Vec::new(),
    };
    for key in differing(backup, current) {
        if can_change(key.position) && may_write(key.block) {
            plan.writes.push(key);
        } else {
            add(&mut plan.left_out, key.position);
        }
    }
    plan
}

/// What the dialog is for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Job {
    Read,
    Change { new: RawKey },
    Restore,
}

/// Where it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// What the keys do, before anything is changed.
    Before,
    Write,
    /// The same afterwards.
    After,
    Done,
}

/// Reads the keys, and changes them when that is its job.
#[derive(Debug)]
pub struct Keys {
    /// Which of the two.
    layout: Layout,
    job: Job,
    /// The copy, when something is to be changed.
    backup: Option<KeyBackup>,
    step: Step,
    questions: u8,
    /// What the whole map should be in the end.
    asked: Vec<RawKey>,
    writes: Vec<RawKey>,
    /// Whether a write went out.
    wrote: bool,
    outcome: Option<KeyOutcome>,
}

impl Keys {
    const fn new(layout: Layout, job: Job, backup: Option<KeyBackup>) -> Self {
        Self {
            layout,
            job,
            backup,
            step: Step::Before,
            questions: 0,
            asked: Vec::new(),
            writes: Vec::new(),
            wrote: false,
            outcome: None,
        }
    }

    pub(in crate::input) fn read(model: &Model) -> Self {
        Self::new(layout(model), Job::Read, None)
    }

    pub(in crate::input) fn change(
        backup: &mut KeyBackup,
        position: KeyPosition,
        change: KeyChange,
    ) -> Result<Self, NotChanged> {
        let position = u8::try_from(position.0).map_err(|_| NotChanged::NoSuchKey)?;
        if position == FN_KEY {
            return Err(NotChanged::ReadOnly(FN));
        }
        if !can_change(position) {
            return Err(NotChanged::NoSuchKey);
        }
        let original = backup.block(position).ok_or(NotChanged::BadBackup)?;
        if !may_write(original) {
            return Err(NotChanged::NoWayBack);
        }
        let block = if change == KeyChange::Original {
            original
        } else {
            encode(change).ok_or(NotChanged::NotPossible)?
        };
        let new = RawKey {
            layer: LAYER,
            position,
            block,
        };
        backup.ask(new);
        Ok(Self::new(
            backup.layout(),
            Job::Change { new },
            Some(backup.clone()),
        ))
    }

    pub(in crate::input) fn restore(backup: &KeyBackup) -> Self {
        Self::new(backup.layout(), Job::Restore, Some(backup.clone()))
    }

    fn reading(&self, raw: Vec<RawKey>) -> KeyReading {
        KeyReading {
            layout: Some(self.layout),
            map: KeyMap {
                profile: LIVE,
                keys: raw
                    .iter()
                    .map(|k| KeyBinding {
                        position: k.position.into(),
                        action: decode(k.block),
                    })
                    .collect(),
            },
            offers: keys()
                .map(|(position, name)| KeyOffer {
                    position: position.into(),
                    name: name.to_owned(),
                    read_only: (position == FN_KEY).then(|| FN.to_owned()),
                })
                .collect(),
            depths: Vec::new(),
            limits: None,
            kept: false,
            not_tried: self.layout == Layout::ApexProTklGen3,
            functions: Vec::new(),
            media_not_tried: true,
            firmware: None,
            layer_not_tried: false,
            layer_unsure: false,
            depths_not_tried: false,
            rapid_not_tried: false,
            letter_jobs: Vec::new(),
            jobs: dc_core::input_keys::KeyJobs::default(),
            raw,
            raw_depths: Vec::new(),
            fixed: None,
            rapid_needs_one: false,
            let_go: false,
            top: false,
            farthest_move: None,
            one_move: false,
            more: dc_core::input_keys::MoreKeys::default(),
            stored: Vec::new(),
            name: String::new(),
        }
    }

    fn go_to(&mut self, step: Step) {
        (self.step, self.questions) = (step, 0);
    }

    fn end(&mut self, outcome: KeyOutcome) {
        self.outcome = Some(outcome);
        self.go_to(Step::Done);
    }

    fn broken_off(&self, error: ReadError) -> KeyOutcome {
        if self.wrote {
            KeyOutcome::NotConfirmed(error)
        } else {
            KeyOutcome::NotRead(error)
        }
    }

    /// The map is read: what is to be written?
    fn decide(&mut self, raw: Vec<RawKey>) {
        if self.backup.as_ref().is_some_and(|b| b.is_other(&raw)) {
            return self.end(KeyOutcome::Refused(NotChanged::OtherKeys));
        }
        self.writes = match self.job.clone() {
            Job::Read => return self.end(KeyOutcome::Read(self.reading(raw))),
            Job::Change { new } => {
                self.asked.clone_from(&raw);
                put(&mut self.asked, new);
                let writes = differing(&self.asked, &raw);
                let before = raw.iter().find(|k| k.position == new.position);
                if !writes.is_empty() && !before.is_some_and(|k| may_write(k.block)) {
                    return self.end(KeyOutcome::Refused(NotChanged::NoWayBack));
                }
                writes
            }
            Job::Restore => {
                let backup = self.backup.as_ref().map(|b| b.keys().to_vec());
                let backup = backup.unwrap_or_default();
                let writes = plan(&backup, &raw).writes;
                self.asked = backup;
                writes
            }
        };
        if self.writes.is_empty() {
            self.compare(raw);
        } else if change_of(&self.writes).is_some() {
            self.go_to(Step::Write);
        } else {
            self.end(KeyOutcome::Refused(NotChanged::NotPossible));
        }
    }

    fn compare(&mut self, raw: Vec<RawKey>) {
        let mut wrong = Vec::new();
        for key in differing(&self.asked, &raw) {
            add(&mut wrong, key.position);
        }
        let reading = self.reading(raw);
        self.end(if !wrong.is_empty() {
            KeyOutcome::Differs(reading, wrong)
        } else if self.wrote {
            KeyOutcome::Confirmed(reading)
        } else {
            KeyOutcome::Read(reading)
        });
    }
}

impl KeyDialog for Keys {
    fn next(&mut self) -> Option<Exchange> {
        let all: Vec<u8> = keys().map(|(k, _)| k).collect();
        let bytes = match self.step {
            Step::Before | Step::After => question(&all),
            Step::Write => change_of(&self.writes)?,
            Step::Done => return None,
        };
        let Ok(frame) = Frame::new(Family::SteelSeries, bytes) else {
            self.end(self.broken_off(ReadError::NotReported));
            return None;
        };
        if self.step == Step::Write {
            // It is not answered, and never sent twice.
            self.wrote = true;
            self.go_to(Step::After);
            return Some(Exchange {
                frame: Some(frame),
                wait: TAKES,
                read: false,
            });
        }
        self.questions = self.questions.saturating_add(1);
        Some(Exchange {
            frame: Some(frame),
            wait: SETTLE,
            read: true,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        let all: Vec<u8> = keys().map(|(k, _)| k).collect();
        match (self.step, answer(&all, report)) {
            (Step::Before, Some(raw)) => self.decide(raw),
            (Step::After, Some(raw)) => self.compare(raw),
            (Step::Before | Step::After, None) if self.questions >= SENDS => {
                self.end(self.broken_off(ReadError::NoReply));
            }
            (Step::Before | Step::After, None) | (Step::Write | Step::Done, _) => {}
        }
    }

    fn outcome(&self) -> KeyOutcome {
        self.outcome
            .clone()
            .unwrap_or_else(|| self.broken_off(ReadError::NoReply))
    }
}

#[cfg(test)]
mod tests;
