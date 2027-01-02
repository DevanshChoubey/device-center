//! The settings of these mice. What the mouse has is read whole; a change is one command, or for a G3 V2 and a V3 mouse the
//! block it is in, with all the rest as it came. Then everything is read again, a few times if the mouse still says the old
//! value. A change is never sent twice.

use std::collections::VecDeque;
use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::{
    Dpi, DpiStages, InputField, InputSetting, LiftOff, Limits, Offer, SensorMode, rotation_number,
};

use super::super::settings::{Dialog, Settings};
use super::super::{Exchange, Model, Plug};
use super::battery::{first_question, identified};
use super::hub::ANGLES;
use super::models::{Lift, Traits, traits};
use super::talk::{Ask, Got, Heard, Pending};
use super::{A5, G3, HUB, V3, left_out};

mod a5;
mod g3;
mod hub;
mod v3;

/// How often everything is read after a change, until the mouse says the new value.
const ROUNDS: u8 = 5;
/// The rest before each further time.
const REST: Duration = Duration::from_millis(400);

/// Why the resolutions of a model are only shown.
const NO_HIGHEST: &str = "no source says how high this model goes";
const NO_MODEL: &str = "through its receiver this mouse does not say which model it is, and how high it goes depends on that; \
                        it can be changed with the cable";
const NOT_IN_APP: &str = "the maker's app does not have, so it stays as it is";
/// The most stages all of them have.
const STAGES: u8 = 6;

/// The mouse of a conversation: how it is connected, and what its model has.
#[derive(Debug, Clone, Copy)]
struct Mouse {
    model: &'static Model,
    /// `None` for a V3 mouse behind a receiver, which does not say its model.
    traits: Option<&'static Traits>,
}

impl Mouse {
    fn by_cable(self) -> bool {
        self.model.plug == Plug::Cable
    }

    /// The resolutions it takes in steps of `step`; without a highest one they are only shown.
    fn stages(self, lowest: u16, step: u16) -> Offer {
        let highest = self.traits.and_then(|t| t.dpi);
        let limits = Limits::Dpi {
            min: lowest,
            max: highest.unwrap_or(26000),
            step,
            stages: STAGES,
            fewest: 1,
        };
        let mut offer = offer(InputField::DpiStages, limits);
        let why = if self.traits.is_some() {
            NO_HIGHEST
        } else {
            NO_MODEL
        };
        offer.read_only = highest.is_none().then(|| why.to_owned());
        offer
    }

    fn lift(self) -> Lift {
        self.traits.map_or(Lift::Unknown, |t| t.lift)
    }
}

fn offer(field: InputField, limits: Limits) -> Offer {
    Offer {
        field,
        limits,
        read_only: None,
        kept: true,
    }
}

fn range(min: u16, max: u16, step: u16) -> Limits {
    Limits::Range { min, max, step }
}

fn heights(all: &[LiftOff]) -> Offer {
    let numbers = all.iter().map(|h| h.number()).collect();
    offer(InputField::LiftOff, Limits::Choices(numbers))
}

/// The angle and the mode of the sensor: `angle` in degrees, and the mode by its bits, when they are ones that the maker's app has. What it does not
/// have is said as it was read, and not changed.
fn sensor(angle: i8, mode: Option<SensorMode>, bits: u8) -> [Offer; 2] {
    let number = |degrees: i8| rotation_number(degrees);
    let (min, max) = (number(*ANGLES.start()), number(*ANGLES.end()));
    let mut turned = offer(InputField::Rotation, range(min, max, 1));
    if !ANGLES.contains(&angle) {
        turned.read_only = Some(format!("the mouse says {angle}\u{b0}, which {NOT_IN_APP}"));
    }
    let all = SensorMode::OF_MCHOSE.map(SensorMode::number).to_vec();
    let mut works = offer(InputField::SensorMode, Limits::Choices(all));
    if mode.is_none() {
        works.read_only = Some(format!("the mouse says number {bits}, which {NOT_IN_APP}"));
    }
    [turned, works]
}

/// The next question, by what is known; `None` when everything is.
fn question(mouse: Mouse, got: &Got) -> Option<Ask> {
    match mouse.model.variant {
        HUB => hub::question(got),
        G3 => g3::question(got),
        V3 => v3::question(got),
        _ => a5::question(got),
    }
}

fn offers(mouse: Mouse, got: &Got) -> Vec<Offer> {
    match mouse.model.variant {
        HUB => hub::offers(mouse, got),
        G3 => g3::offers(mouse),
        V3 => v3::offers(mouse, got),
        _ => a5::offers(mouse),
    }
}

fn value(mouse: Mouse, got: &Got, field: InputField) -> Option<InputSetting> {
    match mouse.model.variant {
        HUB => hub::value(mouse, got, field),
        G3 => g3::value(got, field),
        V3 => v3::value(mouse, got, field),
        _ => a5::value(got, field),
    }
}

fn writes(mouse: Mouse, got: &Got, wanted: &InputSetting) -> Option<Vec<Ask>> {
    match mouse.model.variant {
        HUB => hub::writes(mouse, got, wanted),
        G3 => g3::writes(got, wanted),
        V3 => v3::writes(mouse, got, wanted),
        _ => a5::writes(got, wanted),
    }
}

/// The place of value `i` in a table that begins at `start`, with `size` bytes for each.
fn at(start: usize, i: usize, size: usize) -> usize {
    start.saturating_add(i.saturating_mul(size))
}

/// Two bytes, the low one first.
fn word(block: &[u8], at: usize) -> Option<u16> {
    let bytes = block.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes([*bytes.first()?, *bytes.get(1)?]))
}

fn put(block: &mut [u8], at: usize, value: u16) -> Option<()> {
    let bytes = block.get_mut(at..at.checked_add(2)?)?;
    bytes.copy_from_slice(&value.to_le_bytes());
    Some(())
}

/// The stages that are used; `None` when the one in use is not one of them.
fn stages(stages: Option<Vec<Dpi>>, active: u8) -> Option<InputSetting> {
    let stages = stages.filter(|s| usize::from(active) < s.len())?;
    Some(InputSetting::DpiStages(DpiStages { stages, active }))
}

fn from_minutes(minutes: u8) -> InputSetting {
    InputSetting::SleepAfter(u16::from(minutes).saturating_mul(60))
}

fn to_minutes(seconds: u16) -> Option<u8> {
    u8::try_from(seconds / 60).ok()
}

/// Where the dialog is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum At {
    /// Asking which mouse is there.
    First,
    /// Reading everything; so often since the change, 0 before it.
    Read(u8),
    Write,
    Done,
}

#[derive(Debug)]
struct Talk {
    mouse: Mouse,
    wanted: Option<InputSetting>,
    at: At,
    pending: Option<Pending>,
    got: Got,
    writes: VecDeque<Ask>,
    rest: bool,
    offers: Vec<Offer>,
    values: Vec<(InputField, Result<InputSetting, ReadError>)>,
}

/// Whether a source says that `model` has settings, or a receiver may carry one that has.
fn readable(model: &Model) -> bool {
    model.plug == Plug::Receiver || traits(model.product).is_some()
}

fn talk(model: &'static Model, wanted: Option<InputSetting>) -> Option<Box<dyn Dialog>> {
    if !readable(model) {
        return None;
    }
    // One whose settings are left alone is not asked for them; the page says why.
    let asks = left_out(model).is_none();
    Some(Box::new(Talk {
        mouse: Mouse {
            model,
            traits: None,
        },
        wanted,
        at: if asks { At::First } else { At::Done },
        pending: asks.then(|| Pending::new(model, first_question(model))),
        got: Got::new(),
        writes: VecDeque::new(),
        rest: false,
        offers: Vec::new(),
        values: Vec::new(),
    }))
}

/// Asks for every setting.
#[must_use]
pub fn read(model: &'static Model) -> Option<Box<dyn Dialog>> {
    talk(model, None)
}

/// Changes one setting. The dialog reads the mouse again first, and writes only what it then still takes.
#[must_use]
pub fn change(model: &'static Model, wanted: &InputSetting) -> Option<Box<dyn Dialog>> {
    talk(model, Some(wanted.clone()))
}

impl Talk {
    /// The next question of this round, or what follows when there is none.
    fn go_on(&mut self) {
        if let Some(ask) = question(self.mouse, &self.got) {
            self.pending = Some(Pending::new(self.mouse.model, ask));
            return;
        }
        self.pending = None;
        let now = |field| value(self.mouse, &self.got, field);
        match (self.wanted.clone(), self.at) {
            (Some(wanted), At::Read(0)) => self.write(&wanted),
            (Some(wanted), At::Read(round)) => {
                let field = wanted.field();
                let now = now(field);
                if now.as_ref() == Some(&wanted) || round >= ROUNDS {
                    self.values = vec![(field, now.ok_or(ReadError::NotReported))];
                    self.at = At::Done;
                } else {
                    self.rest = true;
                    self.begin(round.saturating_add(1));
                }
            }
            (_, _) => {
                self.offers = offers(self.mouse, &self.got);
                let all = self.offers.iter().map(|o| o.field);
                self.values = all
                    .map(|f| (f, now(f).ok_or(ReadError::NotReported)))
                    .collect();
                self.at = At::Done;
            }
        }
    }

    fn write(&mut self, wanted: &InputSetting) {
        self.offers = offers(self.mouse, &self.got);
        // The mouse that is there now may take less than the one that was read before.
        let takes = self.offers.iter().any(|o| o.takes(wanted));
        let writes = writes(self.mouse, &self.got, wanted).filter(|_| takes);
        self.at = At::Done;
        if let Some(writes) = writes {
            self.writes = writes.into();
            self.at = At::Write;
            self.write_next();
        }
    }

    fn write_next(&mut self) {
        match self.writes.pop_front() {
            Some(ask) => self.pending = Some(Pending::new(self.mouse.model, ask)),
            None => self.begin(1),
        }
    }

    fn begin(&mut self, round: u8) {
        self.at = At::Read(round);
        self.got.clear();
        self.go_on();
    }

    /// Nothing usable came. A setting an A5 does not have stays open; without a block there is nothing to go on with.
    fn silence(&mut self, command: u16) {
        if self.mouse.model.variant == A5 && self.at != At::First {
            self.got.insert(command, Vec::new());
            return self.go_on();
        }
        if let (At::Read(1..), Some(wanted)) = (self.at, &self.wanted) {
            self.values = vec![(wanted.field(), Err(ReadError::NoReply))];
        }
        self.pending = None;
        self.at = At::Done;
    }

    fn take(&mut self, command: u16, value: Vec<u8>) {
        if self.at != At::First {
            self.got.insert(command, value);
            return self.go_on();
        }
        let product = identified(self.mouse.model, &value);
        self.mouse.traits = product.and_then(traits);
        // A V3 mouse behind its receiver: only what all of them have.
        let unnamed = product.is_some() && self.mouse.model.variant == V3;
        if self.mouse.traits.is_some() || unnamed {
            self.begin(0);
        } else {
            self.pending = None;
            self.at = At::Done;
        }
    }
}

impl Dialog for Talk {
    fn next(&mut self) -> Option<Exchange> {
        if self.rest {
            self.rest = false;
            return Some(Exchange {
                frame: None,
                wait: REST,
                read: false,
            });
        }
        let next = self.pending.as_mut()?.next();
        match (&next, self.at) {
            (Some(_), At::Write) => self.write_next(),
            // The guard did not let it through.
            (None, _) => {
                let command = self.pending.take().map_or(0, |p| p.command());
                if self.at == At::Write {
                    self.at = At::Done;
                } else {
                    self.silence(command);
                    return self.next();
                }
            }
            (Some(_), At::First | At::Read(_) | At::Done) => {}
        }
        next
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(mut pending) = self.pending.take() else {
            return;
        };
        match pending.answer(report) {
            Heard::NotYet => self.pending = Some(pending),
            Heard::Value(value) => self.take(pending.command(), value),
            Heard::Silence => self.silence(pending.command()),
        }
    }

    fn settings(&self) -> Settings {
        let traits = self.mouse.traits;
        let tried = |f| traits.is_some_and(|t| t.is_tried(f));
        let changeable = self.offers.iter().filter(|o| o.read_only.is_none());
        Settings {
            offers: self.offers.clone(),
            values: self.values.clone(),
            not_tried: changeable.map(|o| o.field).filter(|f| !tried(*f)).collect(),
            new_effects: Vec::new(),
            stored: None,
            unstored: Vec::new(),
            stage_by_button: false,
            by_hand_only: false,
        }
    }
}
