//! What the buttons of a mouse do, in the stored profile it uses: reading it, changing one, putting the profile back.
//!
//! The left and the right button are never changed, and a profile without a left click is never stored. What a button
//! does while G-Shift is held is kept in the copy and not shown.

use dc_core::ReadError;
use dc_core::input::InputField;
use dc_core::input_keys::{KeyBinding, KeyChange, KeyMap, KeyOffer, KeyPosition};

use super::line::{Line, Walk};
use super::sector::{self, Binding, Shape};
use super::stored::{BLANK, DAMAGED, Decides, Held, NOT_A_MOUSE, Part, Stored, was_seen};
use crate::input::keys::{
    KeyBackup, KeyDialog, KeyOutcome, KeyReading, Layout, NotChanged, RawKey, RestorePlan,
};
use crate::input::{Exchange, Model};

const MAIN: &str = "the main buttons stay as they are";
const MACRO: &str = "it plays a macro, which could not be put back from here";
const COMPUTER: &str = "the mouse's onboard profiles are switched off, so its buttons do what the computer makes of them";

/// The buttons that are never changed: left and right.
const MAINS: u8 = 2;
const NORMAL: u8 = 0;

/// Whether these bytes are a whole profile with that layout, and `keys` are its buttons.
pub(in crate::input) fn is_whole(
    layout: Layout,
    profile: u8,
    keys: &[RawKey],
    stored: &[u8],
) -> bool {
    let Layout::Logitech {
        format,
        size,
        buttons,
        ..
    } = layout
    else {
        return false;
    };
    Shape::is_known(format, size, buttons)
        && (1..=super::wire::PROFILES).contains(&profile)
        && stored.len() == usize::from(size)
        && sector::is_whole(stored)
        && sector::has_left(stored, buttons)
        && sector::keys(stored, buttons) == keys
}

/// What `block` of a backup did.
pub(in crate::input) fn decode(block: [u8; 7]) -> dc_core::input_keys::KeyAction {
    let [a, b, c, d, ..] = block;
    sector::decode([a, b, c, d])
}

/// Of a copy and what is stored now: which settings differ that the profile has beside its buttons.
pub(in crate::input) fn settings_differ(copy: &[u8], now: &[u8]) -> Vec<InputField> {
    if copy.is_empty() || now.is_empty() {
        return Vec::new();
    }
    let steps = sector::resolutions(copy) != sector::resolutions(now);
    let rate = sector::interval(copy) != sector::interval(now);
    // Of a damaged profile nothing is known: all of it goes back.
    let damaged = !sector::is_whole(now);
    let (steps, rate) = (steps || damaged, rate || damaged);
    let steps = steps.then_some(InputField::DpiStages);
    steps
        .into_iter()
        .chain(rate.then_some(InputField::PollingRate))
        .collect()
}

/// What is stored to go back from `now` to `copy`, and the buttons that cannot go back.
///
/// Buttons, resolutions and rate go back; what else the profile has stays. A damaged one goes back whole.
fn back(copy: &[u8], now: &[u8], buttons: u8) -> (Vec<u8>, Vec<KeyPosition>) {
    if !(sector::is_whole(now) && sector::has_left(now, buttons)) {
        return (copy.to_vec(), Vec::new());
    }
    let mut new = now.to_vec();
    let start = copy.iter().zip(&mut new).take(sector::SETTINGS);
    for (was, is) in start {
        *is = *was;
    }
    let mut left_out = Vec::new();
    for key in sector::keys(copy, buttons) {
        let [a, b, c, d, ..] = key.block;
        let was = [a, b, c, d];
        if sector::binding(now, key.layer, key.position) == Some(was) {
            continue;
        }
        // The macro it played may be another one by now.
        if sector::is_macro(was) {
            let position = key.position.into();
            if !left_out.contains(&position) {
                left_out.push(position);
            }
        } else {
            sector::set_binding(&mut new, key.layer, key.position, was);
        }
    }
    sector::seal(&mut new);
    (new, left_out)
}

/// How to get from `now` to `backup`.
pub(in crate::input) fn plan(backup: &KeyBackup, now: &[u8]) -> RestorePlan {
    let Layout::Logitech { buttons, .. } = backup.layout() else {
        return RestorePlan {
            writes: Vec::new(),
            depths: Vec::new(),
            left_out: Vec::new(),
        };
    };
    let (new, left_out) = back(backup.stored(), now, buttons);
    let new = sector::keys(&new, buttons);
    RestorePlan {
        writes: crate::input::razer::buttons::differing(&new, &sector::keys(now, buttons)),
        depths: Vec::new(),
        left_out,
    }
}

#[derive(Debug)]
enum Job {
    Read,
    Change { position: u8, new: Binding },
    Restore,
}

/// The copy a change or a restore goes by.
#[derive(Debug)]
struct Copy {
    layout: Layout,
    number: u8,
    stored: Vec<u8>,
}

/// Talks with one mouse about its buttons.
#[derive(Debug)]
pub(in crate::input) struct Buttons {
    line: Line,
    job: Job,
    copy: Option<Copy>,
}

fn reading(held: &Held, sector: &[u8]) -> KeyReading {
    let buttons = held.shape.buttons;
    let whole = sector::is_whole(sector) && sector::has_left(sector, buttons);
    let raw = sector::keys(sector, buttons);
    let normal = || raw.iter().filter(|k| k.layer == NORMAL);
    let offer = |k: &RawKey| {
        let [a, b, c, d, ..] = k.block;
        let why = match k.position {
            _ if !whole => Some(DAMAGED),
            ..=MAINS => Some(MAIN),
            _ if sector::is_macro([a, b, c, d]) => Some(MACRO),
            _ => None,
        };
        KeyOffer {
            position: k.position.into(),
            name: sector::button_name(&held.name, k.position),
            read_only: why.map(str::to_owned),
        }
    };
    KeyReading {
        layout: Some(held.layout()),
        map: KeyMap {
            profile: held.number,
            keys: normal()
                .map(|k| KeyBinding {
                    position: k.position.into(),
                    action: decode(k.block),
                })
                .collect(),
        },
        offers: normal().map(offer).collect(),
        depths: Vec::new(),
        limits: None,
        // The profile is in the memory of the mouse.
        kept: true,
        not_tried: !was_seen(&held.name, Part::Buttons),
        depths_not_tried: false,
        raw,
        raw_depths: Vec::new(),
        stored: sector.to_vec(),
    }
}

impl Buttons {
    fn new(model: &'static Model, slot: u8, job: Job, copy: Option<&KeyBackup>) -> Option<Self> {
        Some(Self {
            line: Line::new(model, slot)?,
            job,
            copy: copy.map(|c| Copy {
                layout: c.layout(),
                number: c.profile(),
                stored: c.stored().to_vec(),
            }),
        })
    }

    pub(in crate::input) fn read(model: &'static Model, slot: u8) -> Option<Self> {
        Self::new(model, slot, Job::Read, None)
    }

    pub(in crate::input) fn change(
        model: &'static Model,
        slot: u8,
        backup: &KeyBackup,
        position: KeyPosition,
        change: KeyChange,
    ) -> Result<Self, NotChanged> {
        let of_copy = |p| sector::binding(backup.stored(), NORMAL, p);
        let position = u8::try_from(position.0).map_err(|_| NotChanged::NoSuchKey)?;
        let there = backup.keys().iter().any(|k| k.position == position);
        let original = of_copy(position).filter(|_| there);
        let original = original.ok_or(NotChanged::NoSuchKey)?;
        if position <= MAINS {
            return Err(NotChanged::ReadOnly(MAIN));
        }
        if sector::is_macro(original) {
            return Err(NotChanged::ReadOnly(MACRO));
        }
        let new = sector::encode(change).unwrap_or(original);
        let job = Job::Change { position, new };
        Self::new(model, slot, job, Some(backup)).ok_or(NotChanged::Model)
    }

    pub(in crate::input) fn restore(
        model: &'static Model,
        slot: u8,
        backup: &KeyBackup,
    ) -> Option<Self> {
        Self::new(model, slot, Job::Restore, Some(backup))
    }

    /// The profile to work on, or how it ends without one.
    fn held(&self) -> Walk<Result<Box<Held>, KeyOutcome>> {
        let not_read = |error| Ok(Err(KeyOutcome::NotRead(error)));
        // After the first write, how it ended is what was heard until then.
        let gone = || self.line.gone().filter(|_| !self.line.changed());
        let modern = self.line.modern()?;
        if let Some(gone) = gone() {
            return not_read(gone.clone());
        }
        if !modern {
            return not_read(ReadError::ModelNotRecognised);
        }
        let decides = self.line.decides()?;
        if let Some(gone) = gone() {
            return not_read(gone.clone());
        }
        let refused = |why| Ok(Err(KeyOutcome::Refused(NotChanged::ReadOnly(why))));
        match decides {
            Decides::Profile(held) => Ok(Ok(held)),
            // It has no buttons that are stored, or is no mouse.
            Decides::Computer { profiles: false } | Decides::Other(NOT_A_MOUSE) => {
                not_read(ReadError::ModelNotRecognised)
            }
            Decides::Computer { profiles: true } => refused(COMPUTER),
            Decides::Factory => refused(BLANK),
            Decides::Other(why) => refused(why),
        }
    }

    /// Goes through everything, as far as the answers reach.
    fn walk(&self) -> Walk<KeyOutcome> {
        let held = match self.held()? {
            Ok(held) => held,
            Err(end) => return Ok(end),
        };
        let refused = |why| Ok(KeyOutcome::Refused(why));
        let Some(copy) = &self.copy else {
            return Ok(KeyOutcome::Read(reading(&held, &held.sector)));
        };
        if copy.layout != held.layout() {
            return refused(NotChanged::OtherDevice);
        }
        if copy.number != held.number {
            return refused(NotChanged::OtherProfile);
        }
        let buttons = held.shape.buttons;
        let (new, left_out) = match self.job {
            Job::Read => (held.sector.clone(), Vec::new()),
            Job::Restore => back(&copy.stored, &held.sector, buttons),
            Job::Change { position, new } => {
                if !held.whole {
                    return refused(NotChanged::ReadOnly(DAMAGED));
                }
                let now = sector::binding(&held.sector, NORMAL, position);
                if now != Some(new) && now.is_none_or(sector::is_macro) {
                    return refused(NotChanged::ReadOnly(MACRO));
                }
                let mut sector = held.sector.clone();
                sector::set_binding(&mut sector, NORMAL, position, new);
                sector::seal(&mut sector);
                (sector, Vec::new())
            }
        };
        if !sector::has_left(&new, buttons) {
            return refused(NotChanged::LeftClick);
        }
        self.end(&held, &new, &left_out)
    }

    /// Stores it and says how that ended.
    fn end(&self, held: &Held, new: &[u8], left_out: &[KeyPosition]) -> Walk<KeyOutcome> {
        let stored = self.line.store(held, new)?;
        let differs = |now: &[u8]| {
            let buttons = held.shape.buttons;
            let mut all = left_out.to_vec();
            let asked = sector::keys(new, buttons);
            for key in crate::input::razer::buttons::differing(&asked, &sector::keys(now, buttons))
            {
                crate::input::razer::buttons::add(&mut all, key.position);
            }
            KeyOutcome::Differs(reading(held, now), all)
        };
        Ok(match stored {
            Stored::Done if !left_out.is_empty() => differs(new),
            Stored::Done if self.line.changed() => KeyOutcome::Confirmed(reading(held, new)),
            Stored::Done => KeyOutcome::Read(reading(held, new)),
            Stored::AsBefore => differs(&held.sector),
            Stored::Damaged(now) => differs(&now),
            Stored::Unknown(error) => KeyOutcome::NotConfirmed(error),
        })
    }
}

impl KeyDialog for Buttons {
    fn next(&mut self) -> Option<Exchange> {
        if let Some(waiting) = self.line.waiting() {
            return Some(waiting);
        }
        let question = self.walk().err()?;
        self.line.send(question)
    }

    fn answer(&mut self, report: &[u8]) {
        self.line.answer(report);
    }

    fn outcome(&self) -> KeyOutcome {
        self.walk().unwrap_or(if self.line.changed() {
            KeyOutcome::NotConfirmed(ReadError::NotReadYet)
        } else {
            KeyOutcome::NotRead(ReadError::NotReadYet)
        })
    }
}

#[cfg(test)]
mod tests;
