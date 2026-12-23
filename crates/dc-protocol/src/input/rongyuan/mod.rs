//! Keyboards and mice on `RongYuan` hardware (`MonsGeek`, Akko and others), by their wireless receiver.
//!
//! Every report is 64 bytes: a command, its argument, zeros, and in byte 7 the value that makes the first eight
//! bytes add up to FF. A receiver answers `F7` itself, with the levels of its keyboard (slot 0) and its mouse
//! (slot 1). The model id of the keyboard is asked through the receiver: `F6` picks the keyboard as the one
//! the next command goes to, `8F` asks, `F7` says when the answer is there, `FC` fetches it.
//!
//! What its keys do is asked only of a keyboard itself, on its cable ([`keymap`]).
//!
//! None of the sources has a battery command for a keyboard on its cable, so no cable id is listed.
//! Layout and sources: `docs/input-id-audit.md`.

use std::time::Duration;

use super::guard::{Frame, Proof, Purpose, Sent};
use super::{Conversation, Exchange, Family, Found, Kind, Model, Presence};

pub mod keymap;
pub mod magnetic;
mod models;
mod names;
mod never;

pub use models::MODELS;
pub use names::name_of;
pub use never::NEVER_SENT;

/// The length of the report.
pub const REPORT: usize = 64;

const INFO: u8 = 0x8F;
const SELECT: u8 = 0xF6;
const STATUS: u8 = 0xF7;
const FETCH: u8 = 0xFC;
/// The argument of [`SELECT`] that means the keyboard.
const KEYBOARD: u8 = 0x0A;

/// How often the status is asked for before the receiver is given up.
const TRIES: u8 = 3;
/// How often it is asked while the receiver is busy, or the keyboard has not answered.
const POLLS: u8 = 5;
/// The pause between two of those.
const POLL: Duration = Duration::from_millis(100);
/// The pause the receiver needs before it takes the next report.
const NEXT: Duration = Duration::from_millis(70);

macro_rules! sharkfin {
    ($at:literal) => {
        concat!(
            "https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/",
            $at
        )
    };
}
macro_rules! monsgeek {
    ($at:literal) => {
        concat!(
            "https://github.com/echtzeit-solutions/monsgeek-akko-linux/blob/b9bce32ba9aaeb8e8c4703946f7c5bc980b3deaa/",
            $at
        )
    };
}
macro_rules! wdbm {
    ($at:literal) => {
        concat!(
            "https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/c745b8f81357fd368a506d3080117f50b14d82f7/",
            $at
        )
    };
}

macro_rules! openfun60 {
    ($at:literal) => {
        concat!(
            "https://github.com/inarisound/OpenFun60/blob/2da31a06067833f379e3e4be3b84286beb98ab3c/",
            $at
        )
    };
}

const fn sent(command: u8, name: &'static str, real: &'static str, second: &'static str) -> Sent {
    Sent {
        command: command as u16,
        name,
        purpose: Purpose::Ask,
        proofs: [
            Proof {
                url: real,
                real: true,
            },
            Proof {
                url: second,
                real: false,
            },
        ],
    }
}

/// Every command we send.
pub static SENT: &[Sent] = &[
    sent(
        STATUS,
        "receiver status",
        sharkfin!("docs/PROTOCOL.md#L73-L84"),
        monsgeek!("docs/PROTOCOL.md#L146-L150"),
    ),
    sent(
        SELECT,
        "send the next command to the keyboard",
        sharkfin!("docs/PROTOCOL.md#L86-L95"),
        wdbm!("src/drivers/rongyuan.cpp#L16-L23"),
    ),
    sent(
        INFO,
        "model id",
        sharkfin!("docs/PROTOCOL.md#L168-L170"),
        monsgeek!("docs/PROTOCOL.md#L152-L158"),
    ),
    sent(
        FETCH,
        "fetch the keyboard's answer",
        sharkfin!("docs/PROTOCOL.md#L86-L95"),
        monsgeek!("docs/PROTOCOL.md#L205-L209"),
    ),
    sent(
        keymap::PROFILE,
        "profile in use",
        openfun60!("docs/PROTOCOL.md?plain=1#L27"),
        sharkfin!("docs/PROTOCOL.md?plain=1#L414-L425"),
    ),
    sent(
        keymap::KEYS,
        "what the keys do",
        openfun60!("docs/PROTOCOL.md?plain=1#L35"),
        sharkfin!("docs/PROTOCOL.md?plain=1#L213-L219"),
    ),
    sent(
        magnetic::TABLE,
        "how the magnetic keys react",
        openfun60!("docs/PROTOCOL.md?plain=1#L70-L80"),
        sharkfin!("docs/PROTOCOL.md?plain=1#L648"),
    ),
    Sent {
        command: keymap::SET as u16,
        name: "set what one key does",
        purpose: Purpose::Change {
            read_back: keymap::KEYS as u16,
        },
        proofs: [
            Proof {
                url: openfun60!("docs/PROTOCOL.md?plain=1#L35"),
                real: true,
            },
            Proof {
                url: "https://github.com/ravileal/epomaker-linux/blob/792cf51668ad912e98bd220182ddb86e8667d2f4/README.md?plain=1#L159",
                real: true,
            },
        ],
    },
];

/// The report of `command` with its one argument.
fn packet(command: u8, argument: u8) -> Vec<u8> {
    packet_with(command, [argument, 0, 0, 0])
}

/// The report of `command` with up to four arguments.
fn packet_with(command: u8, arguments: [u8; 4]) -> Vec<u8> {
    let sum = arguments
        .iter()
        .fold(command, |sum, a| sum.wrapping_add(*a));
    let mut report = vec![command];
    report.extend(arguments);
    report.extend([0, 0, 0xFF_u8.wrapping_sub(sum)]);
    report.resize(REPORT, 0);
    report
}

/// The command of `bytes`, when it is exactly a report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    let command = *bytes.first()?;
    let argument = match command {
        SELECT => KEYBOARD,
        STATUS | INFO | FETCH => 0,
        keymap::PROFILE => keymap::MARK,
        keymap::KEYS | keymap::SET | magnetic::TABLE => {
            return keymap::is_ours(bytes).then_some(u16::from(command));
        }
        _ => return None,
    };
    (bytes == packet(command, argument)).then_some(u16::from(command))
}

/// What the receiver says of one of its two places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Slot {
    online: bool,
    percent: Option<u8>,
}

/// An answer to `F7`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Status {
    /// The keyboard's answer waits to be fetched.
    waiting: bool,
    /// The receiver takes a command for the keyboard.
    ready: bool,
    /// `None` when the receiver has no keyboard.
    keyboard: Option<Slot>,
    /// `None` when it has no mouse.
    mouse: Option<Slot>,
}

/// Reads an answer to `F7`; `None` when it is not one.
fn status(report: &[u8]) -> Option<Status> {
    let &[waiting, keys, mouse, keys_off, mouse_off, ready, paired] = report.first_chunk::<7>()?;
    let flags = [waiting, keys_off, mouse_off, ready];
    // 1 has a keyboard, 2 a mouse, 3 both.
    if report.len() != REPORT || flags.iter().any(|f| *f > 1) || !(1..=3).contains(&paired) {
        return None;
    }
    let slot = |off: u8, level: u8| Slot {
        online: off == 0,
        // A level of one that is away is an old one, and 0 is not yet known (rules A1 and A2).
        percent: Some(level).filter(|l| off == 0 && (1..=100).contains(l)),
    };
    Some(Status {
        waiting: waiting == 1,
        ready: ready == 1,
        keyboard: (paired & 1 != 0).then(|| slot(keys_off, keys)),
        mouse: (paired & 2 != 0).then(|| slot(mouse_off, mouse)),
    })
}

/// The model id in a fetched answer.
fn model_id(report: &[u8]) -> Option<u32> {
    match report.first_chunk::<5>()? {
        &[INFO, a, b, c, d] if report.len() == REPORT => Some(u32::from_le_bytes([a, b, c, d])),
        _ => None,
    }
}

/// What the family is called when the model is not known.
fn family_name(model: &Model, kind: Kind) -> &'static str {
    match (model.vendor, model.product, kind) {
        (0x38EE, _, Kind::Keyboard) => "MonsGeek or Akko keyboard",
        (0x38EE, _, Kind::Mouse) => "MonsGeek or Akko mouse",
        (0x3151, 0x5038, Kind::Keyboard) => "MonsGeek keyboard",
        (_, _, Kind::Keyboard) => "RongYuan keyboard",
        (_, _, Kind::Mouse) => "RongYuan mouse",
    }
}

/// Where the conversation stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Asking for the levels.
    Levels,
    /// Waiting until the receiver takes a command.
    Ready,
    /// Picking the keyboard.
    Select,
    /// Asking the keyboard which model it is.
    Info,
    /// Waiting for its answer.
    Answer,
    /// Fetching it.
    Fetch,
    Done,
}

/// Asks a receiver for the batteries of its devices, then its keyboard for its model.
#[derive(Debug)]
pub struct Battery {
    model: &'static Model,
    step: Step,
    /// How often the current step has sent its question.
    asked: u8,
    /// The last status that could be read.
    status: Option<Status>,
    /// What the keyboard said it is, the family's name for a model that is not listed; `None` when it did not say.
    name: Option<&'static str>,
}

impl Battery {
    pub(super) fn new(model: &'static Model) -> Self {
        Self {
            model,
            step: Step::Levels,
            asked: 0,
            status: None,
            name: None,
        }
    }

    fn go_to(&mut self, step: Step) {
        self.step = step;
        self.asked = 0;
    }

    fn keyboard_is_there(&self) -> bool {
        self.status
            .and_then(|s| s.keyboard)
            .is_some_and(|k| k.online)
    }

    fn take_status(&mut self, report: &[u8]) {
        let read = status(report);
        if let Some(read) = read {
            self.status = Some(read);
        }
        match (self.step, read) {
            (Step::Levels, Some(s)) => match s.keyboard {
                Some(k) if k.online && s.ready => self.go_to(Step::Select),
                Some(k) if k.online => self.go_to(Step::Ready),
                Some(_) | None => self.go_to(Step::Done),
            },
            (Step::Levels, None) if self.asked >= TRIES => self.go_to(Step::Done),
            // It fell asleep in between: its model cannot be asked now.
            (Step::Ready | Step::Answer, Some(_)) if !self.keyboard_is_there() => {
                self.go_to(Step::Done);
            }
            (Step::Ready, Some(s)) if s.ready => self.go_to(Step::Select),
            (Step::Answer, Some(s)) if s.waiting => self.go_to(Step::Fetch),
            (Step::Ready | Step::Answer, _) if self.asked >= POLLS => self.go_to(Step::Done),
            (
                Step::Levels
                | Step::Ready
                | Step::Answer
                | Step::Select
                | Step::Info
                | Step::Fetch
                | Step::Done,
                _,
            ) => {}
        }
    }

    fn found_in(&self, slot: u8, kind: Kind, state: Slot) -> Found {
        let family = family_name(self.model, kind);
        let name = match kind {
            Kind::Keyboard if state.online && self.name.is_some() => self.name,
            // Its own receiver: what it said of its model before stays, else it has the receiver's name.
            Kind::Keyboard if self.model.kind == Kind::Keyboard => None,
            Kind::Keyboard | Kind::Mouse => Some(family),
        };
        Found {
            slot,
            kind,
            name,
            presence: if state.online {
                Presence::On
            } else {
                Presence::Off
            },
            percent: state.percent,
            charging: None,
        }
    }
}

impl Conversation for Battery {
    fn next(&mut self) -> Option<Exchange> {
        let (command, argument, wait, read) = match self.step {
            Step::Levels => (STATUS, 0, self.model.wait, true),
            Step::Ready | Step::Answer => (STATUS, 0, POLL, true),
            Step::Select => (SELECT, KEYBOARD, NEXT, false),
            Step::Info => (INFO, 0, POLL, false),
            Step::Fetch => (FETCH, 0, NEXT, true),
            Step::Done => return None,
        };
        let frame = Frame::new(Family::RongYuan, packet(command, argument)).ok()?;
        self.asked = self.asked.saturating_add(1);
        // What is not read is followed at once by the next step.
        match self.step {
            Step::Select => self.go_to(Step::Info),
            Step::Info => self.go_to(Step::Answer),
            Step::Levels | Step::Ready | Step::Answer | Step::Fetch | Step::Done => {}
        }
        Some(Exchange {
            frame: Some(frame),
            wait,
            read,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        match self.step {
            Step::Levels | Step::Ready | Step::Answer => self.take_status(report),
            Step::Fetch => {
                let family = family_name(self.model, Kind::Keyboard);
                self.name = model_id(report).map(|id| name_of(id).unwrap_or(family));
                self.go_to(Step::Done);
            }
            // Nothing is read in these.
            Step::Select | Step::Info | Step::Done => {}
        }
    }

    fn found(&self) -> Vec<Found> {
        let Some(status) = self.status else {
            // Nothing is known of what it carries: only that it gave no answer.
            return vec![Found {
                slot: u8::from(self.model.kind == Kind::Mouse),
                kind: self.model.kind,
                name: None,
                presence: Presence::NoAnswer,
                percent: None,
                charging: None,
            }];
        };
        let keyboard = status.keyboard.map(|s| self.found_in(0, Kind::Keyboard, s));
        let mouse = status.mouse.map(|s| self.found_in(1, Kind::Mouse, s));
        keyboard.into_iter().chain(mouse).collect()
    }
}

#[cfg(test)]
mod tests;
