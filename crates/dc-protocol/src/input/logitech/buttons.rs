//! What the buttons of a mouse do, in the stored profile it uses: reading it, changing one, putting the profile back.
//!
//! The left and the right button are never changed, and a profile without a left click is never stored. What a button
//! does while G-Shift is held has places of its own, on a mouse that says it can do that.

use dc_core::ReadError;
use dc_core::input::InputField;
use dc_core::input_keys::{
    ComputerKey, KeyBinding, KeyChange, KeyMap, KeyOffer, KeyPosition, MouseFunction,
};

use super::glow;
use super::line::{Line, Walk};
use super::sector::{self, Binding, HELD, NORMAL, Shape};
use super::stored::{BLANK, DAMAGED, Decides, Held, NOT_A_MOUSE, Part, Stored, was_seen};
use super::wire::{MacroUse, ONBOARD_PROFILES};
use crate::input::keys::{
    KeyBackup, KeyDialog, KeyOutcome, KeyReading, Layout, NotChanged, PLAYS_MACRO as MACRO, RawKey,
    RestorePlan,
};
use crate::input::macros::{ButtonTo, MacroCopy, Place};
use crate::input::{Exchange, Model};

const MAIN: &str = "the main buttons stay as they are";
const COMPUTER: &str = "the mouse's onboard profiles are switched off, so its buttons do what the computer makes of them";

/// The buttons that are never changed: left and right.
const MAINS: u8 = 2;

/// Whether these bytes are a whole profile with that layout, and `keys` are its buttons.
pub(in crate::input) fn is_whole(
    layout: Layout,
    profile: u8,
    keys: &[RawKey],
    stored: &[u8],
) -> bool {
    let Some(shape) = Shape::of_copy(layout) else {
        return false;
    };
    (1..=super::wire::PROFILES).contains(&profile)
        && stored.len() == usize::from(shape.size)
        && sector::is_whole(stored)
        && shape.has_left(stored)
        && shape.keys(stored) == keys
}

/// What `block` of a backup did.
pub(in crate::input) fn decode(block: [u8; 7]) -> dc_core::input_keys::KeyAction {
    let [a, b, c, d, ..] = block;
    sector::decode([a, b, c, d])
}

/// Of a copy and what is stored now: which settings differ that the profile has beside its buttons.
pub(in crate::input) fn settings_differ(
    layout: Layout,
    name: &str,
    copy: &[u8],
    now: &[u8],
) -> Vec<InputField> {
    let Some(shape) = Shape::of_copy(layout).filter(|_| !copy.is_empty() && !now.is_empty()) else {
        return Vec::new();
    };
    // Of a damaged profile nothing is known: all of it goes back.
    let damaged = !sector::is_whole(now);
    // With other resolutions the numbers of the steps mean something else.
    let same = shape.resolutions(copy) == shape.resolutions(now);
    let differ = [
        (InputField::DpiStages, damaged || !same),
        (
            InputField::DpiShift,
            !damaged && same && shape.shift(copy) != shape.shift(now),
        ),
        (
            InputField::DpiStart,
            !damaged && same && shape.first(copy) != shape.first(now),
        ),
        (
            InputField::LiftOff,
            !damaged && same && shape.is_wide() && shape.lift_off(copy) != shape.lift_off(now),
        ),
        (
            InputField::PollingRate,
            damaged
                || sector::rates(copy).get(..shape.rates())
                    != sector::rates(now).get(..shape.rates()),
        ),
    ];
    let differ = differ.into_iter().filter(|(_, differs)| *differs);
    let lights = glow::differ(glow::lamps(name), copy, now);
    let fields = differ.map(|(field, _)| field);
    fields.chain(lights.map(InputField::Light)).collect()
}

/// What is stored to go back from `now` to `copy`, and the buttons that cannot go back.
///
/// Buttons, resolutions, rate and the lights that are changed here go back; what else the profile has stays. A damaged one goes back whole.
fn back(shape: Shape, name: &str, copy: &[u8], now: &[u8]) -> (Vec<u8>, Vec<KeyPosition>) {
    if !(sector::is_whole(now) && shape.has_left(now)) {
        return whole_back(shape, copy);
    }
    let mut new = now.to_vec();
    let start = copy.iter().zip(&mut new).take(shape.settings());
    for (was, is) in start {
        *is = *was;
    }
    glow::put_back(glow::lamps(name), copy, &mut new);
    let mut left_out = Vec::new();
    for key in shape.keys(copy) {
        let [a, b, c, d, ..] = key.block;
        let was = [a, b, c, d];
        if shape.binding(now, key.layer, key.position) == Some(was) {
            continue;
        }
        // The macro it played may be another one by now.
        if sector::is_macro(was) {
            let position = sector::position(&key);
            if !left_out.contains(&position) {
                left_out.push(position);
            }
        } else {
            shape.set_binding(&mut new, key.layer, key.position, was);
        }
    }
    sector::seal(&mut new);
    (new, left_out)
}

/// The whole copy, for a damaged profile. A binding to a macro is never written from it: what was in that sector then can be
/// gone, or be another macro by now. The button does nothing instead, and is named.
fn whole_back(shape: Shape, copy: &[u8]) -> (Vec<u8>, Vec<KeyPosition>) {
    let mut new = copy.to_vec();
    // Also on the places that this mouse has no button for.
    for layer in [NORMAL, HELD] {
        for position in 1..=sector::PLACES {
            if shape
                .binding(copy, layer, position)
                .is_some_and(sector::is_macro)
            {
                shape.set_binding(&mut new, layer, position, sector::OFF);
            }
        }
    }
    sector::seal(&mut new);
    let macros = shape.keys(copy).into_iter().filter(|k| {
        let [a, b, c, d, ..] = k.block;
        sector::is_macro([a, b, c, d])
    });
    (new, macros.map(|k| sector::position(&k)).collect())
}

/// Whether a whole profile has everything back that can go back; `unknown` are the buttons whose original is not known.
pub(in crate::input) fn is_back(
    backup: &KeyBackup,
    current: &KeyReading,
    unknown: &[KeyPosition],
) -> bool {
    let (Some(shape), now) = (Shape::of_copy(backup.layout()), &current.stored) else {
        return false;
    };
    let (new, left_out) = back(shape, &current.name, backup.stored(), now);
    sector::is_whole(now) && new == *now && left_out.iter().all(|p| unknown.contains(p))
}

/// How to get from `now` to `backup`.
pub(in crate::input) fn plan(backup: &KeyBackup, now: &[u8]) -> RestorePlan {
    let Some(shape) = Shape::of_copy(backup.layout()) else {
        return RestorePlan {
            writes: Vec::new(),
            depths: Vec::new(),
            rapid: Vec::new(),
            steps: Vec::new(),
            ends: Vec::new(),
            tops: Vec::new(),
            left_out: Vec::new(),
        };
    };
    let (new, left_out) = back(shape, "", backup.stored(), now);
    let new = shape.keys(&new);
    RestorePlan {
        writes: crate::input::razer::buttons::differing(&new, &shape.keys(now)),
        depths: Vec::new(),
        rapid: Vec::new(),
        steps: Vec::new(),
        ends: Vec::new(),
        tops: Vec::new(),
        left_out,
    }
}

/// What a button has after `change`, when it had `original` first.
fn new_binding(original: Binding, change: KeyChange) -> Option<Binding> {
    match change {
        KeyChange::Original => Some(original),
        KeyChange::Off
        | KeyChange::Mouse(_)
        | KeyChange::Key(_)
        | KeyChange::Media(_)
        | KeyChange::Function(_) => sector::encode(change),
    }
}

/// What a button has that plays this macro, from its start.
fn binding_of(copy: &MacroCopy) -> Option<Binding> {
    match copy.place() {
        Place::Sector(number) => Some([0, number, 0, 0]),
        Place::Number(_) => None,
    }
}

#[derive(Debug)]
enum Job {
    Read,
    Change {
        layer: u8,
        position: u8,
        new: Binding,
    },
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
    /// What a button has that plays a macro of ours: it can be given back, so such a button is changed.
    ours: Vec<Binding>,
    /// The macros of ours that were read back a moment ago: the one that the button plays now is among them, when it does.
    takes: Vec<MacroCopy>,
    /// The macro that the button is to get. It is read back once more before the profile is written.
    gives: Option<MacroCopy>,
    /// Nothing is written.
    only_looks: bool,
}

/// What a button of this mouse can do to the mouse itself.
fn functions(held: &Held) -> Vec<MouseFunction> {
    let has = |function: &MouseFunction| match function {
        MouseFunction::DpiShift => held.shape.shifts,
        MouseFunction::ProfileNext => held.on.len() > 1,
        MouseFunction::LayerHeld => held.shape.layers,
        MouseFunction::DpiUp
        | MouseFunction::DpiDown
        | MouseFunction::DpiNext
        | MouseFunction::DpiHeld(_)
        | MouseFunction::Layers(_)
        | MouseFunction::ScrollLeft
        | MouseFunction::ScrollRight
        | MouseFunction::Computer(_) => true,
        MouseFunction::ProfilePrevious => false,
    };
    let all = [
        MouseFunction::DpiUp,
        MouseFunction::DpiDown,
        MouseFunction::DpiNext,
        MouseFunction::DpiShift,
        MouseFunction::ProfileNext,
        MouseFunction::ScrollLeft,
        MouseFunction::ScrollRight,
        MouseFunction::LayerHeld,
    ];
    let computer = ComputerKey::OF_MEDIA.map(MouseFunction::Computer);
    all.into_iter().chain(computer).filter(has).collect()
}

fn reading(held: &Held, sector: &[u8]) -> KeyReading {
    let shape = held.shape;
    let whole = sector::is_whole(sector) && shape.has_left(sector);
    let raw = shape.keys(sector);
    let shown = || raw.iter().filter(|k| k.layer == NORMAL || shape.layers);
    let offer = |k: &RawKey| {
        let [a, b, c, d, ..] = k.block;
        let why = match k.position {
            _ if !whole => Some(DAMAGED),
            ..=MAINS => Some(MAIN),
            _ if sector::is_macro([a, b, c, d]) => Some(MACRO),
            _ => None,
        };
        KeyOffer {
            position: sector::position(k),
            name: sector::place_name(&held.name, k.layer, k.position),
            read_only: why.map(str::to_owned),
        }
    };
    KeyReading {
        layout: Some(held.layout()),
        map: KeyMap {
            profile: held.number,
            keys: shown()
                .map(|k| KeyBinding {
                    position: sector::position(k),
                    action: decode(k.block),
                })
                .collect(),
        },
        offers: shown().map(offer).collect(),
        depths: Vec::new(),
        limits: None,
        // The profile is in the memory of the mouse.
        kept: true,
        not_tried: !was_seen(&held.name, Part::Buttons),
        media_not_tried: false,
        firmware: None,
        layer_unsure: false,
        layer_not_tried: shape.layers
            && was_seen(&held.name, Part::Buttons)
            && !was_seen(&held.name, Part::Layer),
        functions: functions(held),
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
        stored: sector.to_vec(),
        name: held.name.clone(),
    }
}

/// The profile to work on, or how it ends without one.
pub(super) fn held(line: &Line) -> Walk<Result<Box<Held>, KeyOutcome>> {
    let not_read = |error| Ok(Err(KeyOutcome::NotRead(error)));
    // After the first write, how it ended is what was heard until then.
    let gone = || line.gone().filter(|_| !line.changed());
    let modern = line.modern()?;
    if let Some(gone) = gone() {
        return not_read(gone.clone());
    }
    if !modern {
        return not_read(ReadError::ModelNotRecognised);
    }
    let decides = line.decides()?;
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
            ours: Vec::new(),
            gives: None,
            takes: Vec::new(),
            only_looks: false,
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
        let new = |original| new_binding(original, change);
        Self::changing(model, slot, (backup, false), position, new)
    }

    /// Gives a button a macro of ours, or takes one from it. Any macro that is not in `ours` stays where it is.
    pub(in crate::input) fn with_macros(
        model: &'static Model,
        slot: u8,
        (backup, no_original): (&KeyBackup, bool),
        position: KeyPosition,
        to: ButtonTo<'_>,
        ours: &[&MacroCopy],
    ) -> Result<Self, NotChanged> {
        let mut dialog = match to {
            ButtonTo::Key(change) => {
                let new = |original| new_binding(original, change);
                Self::changing(model, slot, (backup, no_original), position, new)?
            }
            ButtonTo::Macro(new) => {
                let new = binding_of(new.copy()).ok_or(NotChanged::OtherDevice)?;
                Self::changing(model, slot, (backup, no_original), position, |_| Some(new))?
            }
        };
        dialog.ours = ours.iter().filter_map(|c| binding_of(c)).collect();
        dialog.takes = ours.iter().map(|c| (*c).clone()).collect();
        if let ButtonTo::Macro(new) = to {
            dialog.gives = Some(new.copy().clone());
        }
        Ok(dialog)
    }

    /// With `true` it ends before its first write: the button can be changed then.
    pub(in crate::input) fn only_looks(mut self, only_looks: bool) -> Self {
        self.only_looks = only_looks;
        self
    }

    /// Changes one button to what `new` makes of its original.
    fn changing(
        model: &'static Model,
        slot: u8,
        (backup, no_original): (&KeyBackup, bool),
        position: KeyPosition,
        new: impl FnOnce(Binding) -> Option<Binding>,
    ) -> Result<Self, NotChanged> {
        let shape = Shape::of_copy(backup.layout()).ok_or(NotChanged::BadBackup)?;
        let mut keys = backup.keys().iter();
        let there = keys.any(|k| sector::position(k) == position);
        let (layer, position) = position.of_layer();
        let original = shape.binding(backup.stored(), layer, position);
        let original = original.filter(|_| there);
        let original = original.ok_or(NotChanged::NoSuchKey)?;
        if position <= MAINS {
            return Err(NotChanged::ReadOnly(MAIN));
        }
        if sector::is_macro(original) && !no_original {
            return Err(NotChanged::ReadOnly(MACRO));
        }
        let job = Job::Change {
            layer,
            position,
            new: new(original).ok_or(NotChanged::NotPossible)?,
        };
        Self::new(model, slot, job, Some(backup)).ok_or(NotChanged::Model)
    }

    pub(in crate::input) fn restore(
        model: &'static Model,
        slot: u8,
        backup: &KeyBackup,
    ) -> Option<Self> {
        Self::new(model, slot, Job::Restore, Some(backup))
    }

    /// Goes through everything, as far as the answers reach.
    fn walk(&self) -> Walk<KeyOutcome> {
        let held = match held(&self.line)? {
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
        let shape = held.shape;
        let (new, left_out) = match self.job {
            Job::Read => (held.sector.clone(), Vec::new()),
            Job::Restore => back(shape, &held.name, &copy.stored, &held.sector),
            Job::Change {
                layer,
                position,
                new,
            } => {
                if layer == HELD && !shape.layers {
                    return refused(NotChanged::NoSuchKey);
                }
                if !held.whole {
                    return refused(NotChanged::ReadOnly(DAMAGED));
                }
                let now = shape.binding(&held.sector, layer, position);
                let of_another = |b| sector::is_macro(b) && !self.ours.contains(&b);
                if now != Some(new) && now.is_none_or(of_another) {
                    return refused(NotChanged::ReadOnly(MACRO));
                }
                let mut sector = held.sector.clone();
                shape.set_binding(&mut sector, layer, position, new);
                sector::seal(&mut sector);
                (sector, Vec::new())
            }
        };
        if !shape.has_left(&new) {
            return refused(NotChanged::LeftClick);
        }
        if shape.has_right(&held.sector) && !shape.has_right(&new) {
            return refused(NotChanged::RightClick);
        }
        if self.only_looks {
            return Ok(KeyOutcome::Read(reading(&held, &held.sector)));
        }
        if new != held.sector {
            // What storing a profile asks first: after the macros are read back the next thing sent is the write.
            self.line.step(0)?;
        }
        if let Some(why) = self.is_missing(&held)? {
            if let Some(gone) = self.line.gone().filter(|_| !self.line.changed()) {
                return Ok(KeyOutcome::NotRead(gone.clone()));
            }
            return refused(why);
        }
        self.end(&held, &new, &left_out)
    }

    /// Why the button cannot be changed from its macro or to it: one is not in its sector, byte for byte. Nothing was written before this.
    fn is_missing(&self, held: &Held) -> Walk<Option<NotChanged>> {
        // The one that the button plays now, too: only while it is there nothing is lost.
        let plays = |c: &&MacroCopy| match self.job {
            Job::Change {
                layer, position, ..
            } => binding_of(c) == held.shape.binding(&held.sector, layer, position),
            Job::Read | Job::Restore => false,
        };
        let old = self.takes.iter().find(plays);
        for copy in old.into_iter().chain(&self.gives) {
            let Place::Sector(number) = copy.place() else {
                return Ok(Some(NotChanged::MacroGone));
            };
            match self.line.sector(0, (0, number), held.shape.size)? {
                Ok(now) if now == copy.bytes() => {}
                Ok(now) if super::macros::is_known(&now) => {
                    return Ok(Some(NotChanged::MacroGone));
                }
                // One that could not be read, or was read wrong, says nothing of it.
                Ok(_) | Err(_) => return Ok(Some(NotChanged::MacroUnread)),
            }
        }
        Ok(None)
    }

    /// Stores it and says how that ended.
    fn end(&self, held: &Held, new: &[u8], left_out: &[KeyPosition]) -> Walk<KeyOutcome> {
        let stored = self.line.store(held, new)?;
        let differs = |now: &[u8]| {
            let mut all = left_out.to_vec();
            let (asked, now_does) = (held.shape.keys(new), held.shape.keys(now));
            for key in crate::input::razer::buttons::differing(&asked, &now_does) {
                crate::input::razer::buttons::add(&mut all, sector::position(&key));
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
        // Beside its profile it asks only for the sectors of the macros that a button gets and loses.
        let mut places = self.takes.iter().chain(&self.gives).map(MacroCopy::place);
        let about_macro = match (question.feature, question.function, &*question.params) {
            (ONBOARD_PROFILES, 5, [0, asked, ..]) => places.any(|p| p == Place::Sector(*asked)),
            _ => false,
        };
        let may = about_macro.then(MacroUse::to_read);
        self.line.send_as(question, may.as_ref())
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
