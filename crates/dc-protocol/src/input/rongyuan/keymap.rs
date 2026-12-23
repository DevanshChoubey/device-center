//! What the keys of a `RongYuan` keyboard do. Only reading, only on its cable, and only the `MonsGeek` FUN60 Ultra
//! with model id 2307.
//!
//! The same number means different things on different boards, so the keyboard is first asked which model and
//! firmware it is (`8F`). For any other model nothing more is sent. Then `8A` gives the four bytes of each key, in
//! eight pages, for the profile in use (`84`).
//!
//! A page has no mark of its own, and a keyboard that is busy gives back the question, or the answer before. So the
//! profile is asked before every page and once at the end: an old answer is then one that can be recognised.
//!
//! Setting keys (`0A`) and depths (`65`) stay on [`super::NEVER_SENT`]; why, and what is missing:
//! `docs/research/input/remapping.md`.

use std::time::Duration;

use dc_core::ReadError;
use dc_core::input_keys::{
    KeyAction, KeyBinding, KeyMap, KeyOffer, KeyPosition, KeyStroke, MediaKey, OtherAction,
};

use super::{INFO, REPORT, magnetic, model_id, packet, packet_with};
use crate::input::guard::Frame;
use crate::input::keys::{KeyDialog, KeyOutcome, KeyReading, Layout};
use crate::input::{Exchange, Family, Model};

pub(super) const PROFILE: u8 = 0x84;
pub(super) const KEYS: u8 = 0x8A;

/// The model id of the one keyboard whose places were tried by a person.
const FUN60_ULTRA: u32 = 2307;
/// The argument of [`PROFILE`]. It means nothing: an answer has the profile in its place, and a question that comes
/// back unanswered still has this.
pub(super) const MARK: u8 = 0xEE;
/// How many profiles it has, from 0.
const PROFILES: u8 = 4;
/// How many pages its keys have.
const PAGES: u8 = 8;
/// What the second argument of [`KEYS`] is for a page.
const PAGE: u8 = 0xFF;
/// The layer of a key that is simply pressed.
const LAYER: u8 = 0;
/// How often a question is sent before it is given up.
const TRIES: u8 = 3;
/// The time the keyboard gets for an answer.
const WAIT: Duration = Duration::from_millis(10);
/// And when it was busy: storing something takes it about a quarter of a second.
const BUSY: Duration = Duration::from_millis(300);

const READ_ONLY: &str = "the keys of this keyboard can only be read here";

/// Its keys, by place and what is printed on them. Not here: right Alt, Fn, Menu and right Ctrl, for whose places the
/// sources differ.
#[rustfmt::skip]
static PLACES: [(u8, &str); 57] = [
    (1, "Esc"), (7, "1"), (13, "2"), (19, "3"), (25, "4"), (31, "5"), (37, "6"), (43, "7"), (49, "8"), (55, "9"),
    (61, "0"), (67, "-"), (73, "="), (79, "Backspace"),
    (2, "Tab"), (8, "Q"), (14, "W"), (20, "E"), (26, "R"), (32, "T"), (38, "Y"), (44, "U"), (50, "I"), (56, "O"),
    (62, "P"), (68, "["), (74, "]"), (80, "\\"),
    (3, "Caps Lock"), (9, "A"), (15, "S"), (21, "D"), (27, "F"), (33, "G"), (39, "H"), (45, "J"), (51, "K"),
    (57, "L"), (63, ";"), (69, "'"), (81, "Enter"),
    (4, "Left Shift"), (16, "Z"), (22, "X"), (28, "C"), (34, "V"), (40, "B"), (46, "N"), (52, "M"), (58, ","),
    (64, "."), (70, "/"), (76, "Right Shift"),
    (5, "Left Ctrl"), (17, "Left Win"), (23, "Left Alt"), (41, "Space"),
];

/// Whether `bytes` is exactly a question for a page that exists.
pub(super) fn is_ours(bytes: &[u8]) -> bool {
    let Some(&[command, a, b, c, d]) = bytes.first_chunk::<5>() else {
        return false;
    };
    let fits = match command {
        KEYS => a < PROFILES && b == PAGE && c < PAGES && d == LAYER,
        magnetic::TABLE => magnetic::is_ours(a, c) && b == 1 && d == 0,
        _ => false,
    };
    fits && bytes == packet_with(command, [a, b, c, d])
}

/// One of the pages that are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Keys(u8),
    Depth(u8),
    Mode(u8),
}

/// The page at `index`, in the order they are read.
fn page(index: usize) -> Option<Page> {
    let keys = (0..PAGES).map(Page::Keys);
    let depths = (0..magnetic::DEPTH.1).map(Page::Depth);
    let modes = (0..magnetic::MODE.1).map(Page::Mode);
    keys.chain(depths).chain(modes).nth(index)
}

/// What four bytes mean, for a key that does one thing.
fn decode(bytes: [u8; 4]) -> KeyAction {
    let unknown = KeyAction::Other(OtherAction::Unknown);
    let modifier = |usage: u8| 1_u8.checked_shl(u32::from(usage & 7)).unwrap_or(0);
    let stroke = match bytes {
        [0, 0, 0, 0] => return KeyAction::Off,
        [0, 0, usage @ 0xE0..=0xE7, 0] => KeyStroke::new(modifier(usage), 0),
        [0, 0, usage, 0] => KeyStroke::new(0, usage),
        [0, held @ 0xE0..=0xE7, usage, 0] => KeyStroke::new(modifier(held), usage),
        [3, 0, low, high] => {
            let key = MediaKey::from_usage(u16::from_le_bytes([low, high]));
            return key.map_or(unknown, KeyAction::Media);
        }
        [9, ..] => return KeyAction::Other(OtherAction::Macro),
        [0x0A, 1, 0, 0] => return KeyAction::Other(OtherAction::Layer),
        // A mouse button among them: the sources number those differently.
        _ => None,
    };
    stroke.map_or(unknown, KeyAction::Key)
}

/// Where the dialog stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Which model and firmware it is.
    Info,
    /// Which profile is in use, before the page at this index, or after the last.
    Profile(usize),
    /// The page at this index.
    Page(usize),
    Done,
}

/// Reads the keys and the depths.
#[derive(Debug)]
pub struct Keys {
    model: &'static Model,
    step: Step,
    tries: u8,
    profile: Option<u8>,
    /// The answer before this one.
    last: Vec<u8>,
    blocks: Vec<u8>,
    depths: Vec<u8>,
    modes: Vec<u8>,
    outcome: KeyOutcome,
}

impl Keys {
    pub(in crate::input) fn new(model: &'static Model) -> Self {
        Self {
            model,
            step: Step::Info,
            tries: 0,
            profile: None,
            last: Vec::new(),
            blocks: Vec::new(),
            depths: Vec::new(),
            modes: Vec::new(),
            outcome: KeyOutcome::NotRead(ReadError::NotReadYet),
        }
    }

    /// The report of this step.
    fn question(&self) -> Option<Vec<u8>> {
        let profile = self.profile.unwrap_or(0);
        let table = |table: u8, page: u8| packet_with(magnetic::TABLE, [table, 1, page, 0]);
        Some(match self.step {
            Step::Info => packet(INFO, 0),
            Step::Profile(_) => packet(PROFILE, MARK),
            Step::Page(index) => match page(index)? {
                Page::Keys(page) => packet_with(KEYS, [profile, PAGE, page, LAYER]),
                Page::Depth(page) => table(magnetic::DEPTH.0, page),
                Page::Mode(page) => table(magnetic::MODE.0, page),
            },
            Step::Done => return None,
        })
    }

    fn go_to(&mut self, step: Step) {
        self.step = step;
        self.tries = 0;
    }

    fn fail(&mut self, error: ReadError) {
        self.outcome = KeyOutcome::NotRead(error);
        self.go_to(Step::Done);
    }

    fn take_info(&mut self, report: &[u8]) {
        let firmware = match report.first_chunk::<9>() {
            Some(&[.., low, high]) => u16::from_le_bytes([low, high]),
            None => 0,
        };
        // A model or a firmware whose pages or units were not seen on a real keyboard is asked nothing more.
        if model_id(report) == Some(FUN60_ULTRA) && magnetic::HUNDREDTHS.contains(&firmware) {
            self.go_to(Step::Profile(0));
        } else {
            self.fail(ReadError::ModelNotRecognised);
        }
    }

    fn take_profile(&mut self, next: usize, profile: u8) {
        if profile >= PROFILES {
            self.fail(ReadError::InvalidValue {
                what: "profile",
                raw: profile.into(),
            });
        } else if self.profile.is_some_and(|p| p != profile) {
            // It was changed on the keyboard meanwhile: the pages are of two profiles.
            self.fail(ReadError::NotReadYet);
        } else {
            self.profile = Some(profile);
            if page(next).is_some() {
                self.go_to(Step::Page(next));
            } else {
                self.finish(profile);
            }
        }
    }

    fn take_page(&mut self, index: usize, report: &[u8]) {
        match page(index) {
            Some(Page::Keys(_)) => self.blocks.extend(report),
            Some(Page::Depth(_)) => self.depths.extend(report),
            Some(Page::Mode(_)) => self.modes.extend(report),
            None => {}
        }
        self.go_to(Step::Profile(index.saturating_add(1)));
    }

    fn finish(&mut self, profile: u8) {
        self.outcome = match self.reading(profile) {
            Ok(reading) => KeyOutcome::Read(reading),
            Err(error) => KeyOutcome::NotRead(error),
        };
        self.go_to(Step::Done);
    }

    fn reading(&self, profile: u8) -> Result<KeyReading, ReadError> {
        let (blocks, _) = self.blocks.as_chunks::<4>();
        let mut keys = Vec::new();
        let mut depths = Vec::new();
        for (place, _) in &PLACES {
            let at = usize::from(*place);
            let block = blocks.get(at).ok_or(ReadError::NotReported)?;
            let mode = self.modes.get(at).ok_or(ReadError::NotReported)?;
            keys.push(KeyBinding {
                position: KeyPosition(*place),
                action: if magnetic::is_plain(*mode) {
                    decode(*block)
                } else {
                    KeyAction::Other(OtherAction::ByPress)
                },
            });
            depths.push(magnetic::depth(*place, &self.depths, &self.modes)?);
        }
        let offer = |(place, name): &(u8, &str)| KeyOffer {
            position: KeyPosition(*place),
            name: (*name).to_owned(),
            read_only: Some(READ_ONLY.to_owned()),
        };
        Ok(KeyReading {
            layout: Layout::Fun60Ultra,
            map: KeyMap { profile, keys },
            offers: PLACES.iter().map(offer).collect(),
            depths,
            limits: Some(magnetic::LIMITS),
            raw: Vec::new(),
        })
    }

    /// Whether `report` can be the answer to this step's question: not the question itself, and for a page not the
    /// answer before, not the FF of older boards, and not a page where a whole block of keys does nothing.
    fn is_answer(&self, report: &[u8]) -> bool {
        let asked = self.question().unwrap_or_default();
        let new = report.len() == REPORT && report.first_chunk::<8>() != asked.first_chunk();
        match self.step {
            Step::Info => new && report.first() == Some(&INFO),
            Step::Profile(_) => new && report.first() == Some(&PROFILE),
            Step::Page(index) => {
                let empty = matches!(page(index), Some(Page::Keys(0..=4)))
                    && report.iter().all(|b| *b == 0);
                new && report != self.last && !empty && report.iter().any(|b| *b != 0xFF)
            }
            Step::Done => false,
        }
    }
}

impl KeyDialog for Keys {
    fn next(&mut self) -> Option<Exchange> {
        let question = self.question()?;
        let Ok(frame) = Frame::new(Family::RongYuan, question) else {
            self.fail(ReadError::FeatureNotOnModel);
            return None;
        };
        let wait = if self.tries == 0 { WAIT } else { BUSY };
        self.tries = self.tries.saturating_add(1);
        Some(Exchange {
            frame: Some(frame),
            wait: wait.max(self.model.wait),
            read: true,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        if !self.is_answer(report) {
            if self.tries >= TRIES {
                self.fail(ReadError::NoReply);
            }
            return;
        }
        match self.step {
            Step::Info => self.take_info(report),
            Step::Profile(next) => {
                let profile = report.get(1).copied().unwrap_or(u8::MAX);
                self.take_profile(next, profile);
            }
            Step::Page(index) => self.take_page(index, report),
            Step::Done => {}
        }
        self.last = report.to_vec();
    }

    fn outcome(&self) -> KeyOutcome {
        self.outcome.clone()
    }
}

#[cfg(test)]
mod tests;
