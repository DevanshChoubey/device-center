//! Logitech mice and keyboards, by HID++ 2.0: their name, kind and battery here, their settings in
//! the `dialog` module.
//!
//! Layout, facts only (`docs/input-id-audit.md`): report 0x10 (7 bytes) or 0x11 (20 bytes), device index,
//! feature index, function (high half) and software id (low half), parameters. A receiver passes a report on to
//! the device in the slot that is its device index. A device says at which index it has a feature; only the
//! index is then used, so what is asked is looked up first, and only for the features listed here.
//!
//! A device on Bluetooth is asked the same, with the index of one without a receiver, and takes long reports only.
//!
//! A sleeping device is asked once (a ping, which its receiver answers for it) and nothing more.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::time::Duration;

use super::guard::Frame;
use super::{Conversation, Exchange, Found, Kind, Model, Plug, Presence};

pub(super) mod buttons;
pub(super) mod dialog;
pub mod divert;
pub(super) mod extras;
mod glow;
mod line;
pub(super) mod macros;
mod models;
mod never;
mod office;
mod sector;
mod stored;
mod wire;

pub use models::MODELS;
pub(super) use models::has_battery;
pub use never::NEVER_SENT;
pub use wire::{MacroUse, SENT, command_of, command_of_feature};
pub(super) use wire::{
    button_command, extra_command, is_not_stored, leaving_command, macro_command,
};

use wire::{
    BATTERY_STATUS, DEVICE_NAME, DIRECT, Heard, LAST_INDEX, MARK, NAME_BYTES, NAME_PART, ROOT,
    ROOT_FEATURE, SLOTS, UNIFIED_BATTERY, read, short, stretched,
};

/// Whether a device that calls itself `name` is one whose light is known to be changeable: a mouse with lights in its
/// profile, or a keyboard whose light was seen to follow. Any other says it only when it is asked.
pub(super) fn is_lit(name: &str) -> bool {
    !glow::lamps(name).is_empty() || office::is_lit(name)
}

/// Logitech's USB vendor id.
pub const VENDOR: u16 = 0x046D;

/// How many reports that are not the answer are passed over.
const READS: u8 = 12;

/// Whether the Linux driver `logitech-djreceiver` has this receiver send what is typed on the very interface that
/// would be opened: then it must not be. It does so for Unifying receivers only (`docs/input-id-audit.md`).
#[must_use]
pub fn sends_typed_input(product: u16) -> bool {
    matches!(product, 0xC52B | 0xC532)
}

/// The reports a Logitech interface takes: number, and length without it.
pub(super) const REPORTS: &[(u8, usize)] = &[(0x10, 6), (0x11, 19)];
/// The longest wait for an answer.
pub(super) const LIMIT: Duration = Duration::from_secs(1);
/// The same of one on Bluetooth: long reports only.
pub(super) const REPORTS_BLUETOOTH: &[(u8, usize)] = &[(0x11, 19)];
/// The longest wait for an answer over Bluetooth, where a device that rests answers later.
pub(super) const LIMIT_BLUETOOTH: Duration = Duration::from_secs(2);

/// HID++ 1.0 error codes.
const INVALID_SUB_ID: u8 = 0x01;
const CONNECT_FAILED: u8 = 0x04;
const UNKNOWN_DEVICE: u8 = 0x08;
const RESOURCE_ERROR: u8 = 0x09;

/// `report` as `model` takes it.
fn framed(model: &Model, report: Vec<u8>) -> Vec<u8> {
    match model.plug {
        Plug::Bluetooth => stretched(report),
        Plug::Cable | Plug::Receiver => report,
    }
}

/// The name a device gives, without what must not reach a screen or a list: bytes that are no text, control
/// characters and characters that change the direction of the text. `None` when nothing is left.
fn clean(bytes: &[u8]) -> Option<String> {
    let text = bytes.split(|b| *b == 0).next().unwrap_or_default();
    let text: String = String::from_utf8_lossy(text)
        .chars()
        .filter(|c| {
            !c.is_control()
                && !matches!(
                    c,
                    '\u{FFFD}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}'
                )
        })
        .collect();
    let words: Vec<&str> = text.split_whitespace().collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// The name shown: the maker's, then the device's.
fn full_name(name: &str) -> String {
    if name.starts_with("Logitech ") || name.starts_with("Logi ") {
        name.to_owned()
    } else {
        format!("Logitech {name}")
    }
}

/// The kind a device says it is.
fn kind_of(byte: u8) -> Kind {
    match byte {
        // Keyboard, number pad.
        0 | 2 => Kind::Keyboard,
        // Mouse, touchpad, trackball.
        3..=5 => Kind::Mouse,
        // Remote control, presenter, receiver, headset and whatever comes later.
        _ => Kind::Other,
    }
}

/// The question that is being asked of one device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Ping,
    FindName,
    NameLength,
    NameText,
    NameKind,
    FindLevel,
    Level,
    FindUnified,
    Capabilities,
    Unified,
}

/// What was learned of the device that is being asked.
#[derive(Debug)]
struct Asked {
    device: u8,
    step: Step,
    /// The index of the feature that is being asked.
    index: u8,
    name: Vec<u8>,
    name_length: u8,
    name_done: Option<String>,
    kind: Kind,
}

/// Asks a device, or every slot of a receiver.
#[derive(Debug)]
pub struct Battery {
    model: &'static Model,
    /// The device indices not asked yet.
    waiting: VecDeque<u8>,
    asked: Option<Asked>,
    sent: bool,
    reads: u8,
    found: Vec<Found>,
    unheard: Vec<u8>,
    /// Only which devices are there is asked.
    names_only: bool,
}

impl Battery {
    /// Asks which devices are there and what they are called, and not their batteries.
    pub(super) fn without_battery(model: &'static Model) -> Self {
        Self {
            names_only: true,
            ..Self::new(model)
        }
    }

    pub(super) fn new(model: &'static Model) -> Self {
        let waiting = match model.plug {
            Plug::Receiver => SLOTS.collect(),
            Plug::Cable | Plug::Bluetooth => VecDeque::from([DIRECT]),
        };
        let mut this = Self {
            model,
            waiting,
            asked: None,
            sent: false,
            reads: 0,
            found: Vec::new(),
            unheard: Vec::new(),
            names_only: !has_battery(model),
        };
        this.next_device();
        this
    }

    fn next_device(&mut self) {
        self.sent = false;
        self.reads = 0;
        self.asked = self.waiting.pop_front().map(|device| Asked {
            device,
            step: Step::Ping,
            index: ROOT,
            name: Vec::new(),
            name_length: 0,
            name_done: None,
            kind: self.model.kind,
        });
    }

    /// The slot a device index is shown as: a device without a receiver has 0.
    fn slot(device: u8) -> u8 {
        if device == DIRECT { 0 } else { device }
    }

    /// The device that is being asked is done, as `presence`.
    fn finish(&mut self, presence: Presence, percent: Option<u8>, charging: Option<bool>) {
        if let Some(asked) = self.asked.take() {
            self.found.push(Found {
                slot: Self::slot(asked.device),
                kind: asked.kind,
                name: asked.name_done.map(|n| Cow::Owned(full_name(&n))),
                presence,
                percent,
                charging,
            });
        }
        self.next_device();
    }

    /// The device that is being asked gave no answer: nothing is said of it.
    fn give_up(&mut self) {
        if let Some(asked) = self.asked.take() {
            self.unheard.push(Self::slot(asked.device));
        }
        self.next_device();
    }

    fn go_to(&mut self, step: Step, index: u8) {
        // What comes after the name is the battery.
        if step == Step::FindLevel && self.names_only {
            self.finish(Presence::On, None, None);
            return;
        }
        self.sent = false;
        self.reads = 0;
        if let Some(asked) = self.asked.as_mut() {
            asked.step = step;
            asked.index = index;
        }
    }

    /// The report of a step, and the feature it is to.
    fn question(asked: &Asked) -> (u16, Vec<u8>) {
        let (device, index) = (asked.device, asked.index);
        let look_up = |feature: u16| {
            let [high, low] = feature.to_be_bytes();
            (ROOT_FEATURE, short(device, ROOT, 0, [high, low, 0]))
        };
        let ask = |feature, number, params| (feature, short(device, index, number, params));
        let have = u8::try_from(asked.name.len()).unwrap_or(NAME_BYTES);
        match asked.step {
            Step::Ping => (
                ROOT_FEATURE,
                short(device, ROOT, 1, [0, 0, MARK.wrapping_add(device)]),
            ),
            Step::FindName => look_up(DEVICE_NAME),
            Step::FindLevel => look_up(BATTERY_STATUS),
            Step::FindUnified => look_up(UNIFIED_BATTERY),
            Step::NameLength => ask(DEVICE_NAME, 0, [0; 3]),
            Step::NameText => ask(DEVICE_NAME, 1, [have, 0, 0]),
            Step::NameKind => ask(DEVICE_NAME, 2, [0; 3]),
            Step::Level => ask(BATTERY_STATUS, 0, [0; 3]),
            Step::Capabilities => ask(UNIFIED_BATTERY, 0, [0; 3]),
            Step::Unified => ask(UNIFIED_BATTERY, 1, [0; 3]),
        }
    }

    /// Takes in the answer of a step.
    fn take(&mut self, params: &[u8]) {
        let Some(asked) = self.asked.as_mut() else {
            return;
        };
        let at = |i: usize| params.get(i).copied().unwrap_or(0);
        let index = asked.index;
        // An index we could not ask at is as good as none.
        let looked = (1..=LAST_INDEX).contains(&at(0)).then(|| at(0));
        match asked.step {
            Step::Ping => {
                if at(0) >= 2 {
                    self.go_to(Step::FindName, ROOT);
                } else {
                    self.finish(Presence::On, None, None);
                }
            }
            Step::FindName => match looked {
                Some(i) => self.go_to(Step::NameLength, i),
                None => self.go_to(Step::FindLevel, ROOT),
            },
            Step::NameLength => {
                asked.name_length = at(0).min(NAME_BYTES);
                if asked.name_length == 0 {
                    self.go_to(Step::NameKind, index);
                } else {
                    self.go_to(Step::NameText, index);
                }
            }
            Step::NameText => {
                let left = usize::from(asked.name_length).saturating_sub(asked.name.len());
                let part = params.iter().take(left.min(usize::from(NAME_PART)));
                let before = asked.name.len();
                asked.name.extend(part);
                if asked.name.len() >= usize::from(asked.name_length) {
                    asked.name_done = clean(&asked.name);
                    self.go_to(Step::NameKind, index);
                } else if asked.name.len() == before.saturating_add(usize::from(NAME_PART)) {
                    self.go_to(Step::NameText, index);
                } else {
                    // Shorter than it said: half a name is not shown.
                    self.go_to(Step::NameKind, index);
                }
            }
            Step::NameKind => {
                asked.kind = kind_of(at(0));
                self.go_to(Step::FindLevel, ROOT);
            }
            Step::FindLevel => match looked {
                Some(i) => self.go_to(Step::Level, i),
                None => self.go_to(Step::FindUnified, ROOT),
            },
            Step::Level => {
                let (percent, charging) = level_status(params);
                self.finish(Presence::On, percent, charging);
            }
            Step::FindUnified => match looked {
                Some(i) => self.go_to(Step::Capabilities, i),
                None => self.finish(Presence::On, None, None),
            },
            Step::Capabilities => {
                // Without this bit the device has levels only, and its percentage means nothing.
                if at(1) & 0x02 == 0 {
                    self.finish(Presence::On, None, None);
                } else {
                    self.go_to(Step::Unified, index);
                }
            }
            Step::Unified => {
                let (percent, charging) = unified(params);
                self.finish(Presence::On, percent, charging);
            }
        }
    }

    /// A step was refused.
    fn refused(&mut self) {
        let Some(step) = self.asked.as_ref().map(|a| a.step) else {
            return;
        };
        match step {
            // Without its name the battery can still be read.
            Step::FindName | Step::NameLength | Step::NameText | Step::NameKind => {
                self.go_to(Step::FindLevel, ROOT);
            }
            Step::FindLevel
            | Step::Level
            | Step::FindUnified
            | Step::Capabilities
            | Step::Unified => self.finish(Presence::On, None, None),
            // It does not answer a ping as a device does.
            Step::Ping => self.give_up(),
        }
    }

    fn error10(&mut self, code: u8) {
        let ping = self.asked.as_ref().is_some_and(|a| a.step == Step::Ping);
        match code {
            // An empty slot.
            UNKNOWN_DEVICE if ping => {
                self.asked = None;
                self.next_device();
            }
            // Asleep, switched off or out of reach.
            CONNECT_FAILED | RESOURCE_ERROR | UNKNOWN_DEVICE => {
                self.finish(Presence::Off, None, None);
            }
            // How a HID++ 1.0 device answers a ping. Its battery is not read.
            INVALID_SUB_ID if ping => self.finish(Presence::On, None, None),
            _ => self.refused(),
        }
    }
}

/// The parameters of feature 1000: level, next level, status.
fn level_status(params: &[u8]) -> (Option<u8>, Option<bool>) {
    let charging = match params.get(2) {
        // Discharging; full.
        Some(0 | 3) => Some(false),
        // Charging, almost full, charging slowly.
        Some(1 | 2 | 4) => Some(true),
        // Errors and what is not known.
        _ => None,
    };
    (percent(params.first()), charging)
}

/// The parameters of the status of feature 1004: percentage, level bits, charging state.
fn unified(params: &[u8]) -> (Option<u8>, Option<bool>) {
    let charging = match params.get(2) {
        Some(0 | 3) => Some(false),
        Some(1) => Some(true),
        // The sources disagree on 2 and 4.
        _ => None,
    };
    (percent(params.first()), charging)
}

/// 0 is how a device says that it does not know, for one while it charges (rule A1).
fn percent(byte: Option<&u8>) -> Option<u8> {
    byte.copied().filter(|p| (1..=100).contains(p))
}

impl Conversation for Battery {
    fn next(&mut self) -> Option<Exchange> {
        let asked = self.asked.as_ref()?;
        if self.sent {
            return Some(Exchange {
                frame: None,
                wait: Duration::ZERO,
                read: true,
            });
        }
        let (feature, report) = Self::question(asked);
        let report = framed(self.model, report);
        let frame = Frame::logitech(feature, report).ok()?;
        self.sent = true;
        Some(Exchange {
            frame: Some(frame),
            wait: self.model.wait,
            read: true,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(asked) = self.asked.as_ref() else {
            return;
        };
        if report.is_empty() {
            self.give_up();
            return;
        }
        // What was sent says which answer is waited for.
        let (_, question) = Self::question(asked);
        let (Some(&index), Some(&byte)) = (question.get(2), question.get(3)) else {
            return;
        };
        let ping = (asked.step == Step::Ping).then(|| MARK.wrapping_add(asked.device));
        match read(report, asked.device, index, byte) {
            // A ping gives its mark back, or it answers another one.
            Heard::Params(p) if ping.is_none_or(|mark| p.get(2) == Some(&mark)) => self.take(p),
            Heard::Error10(code) => self.error10(code),
            Heard::Error20 => self.refused(),
            Heard::Params(_) | Heard::Other => {
                self.reads = self.reads.saturating_add(1);
                if self.reads >= READS {
                    self.give_up();
                }
            }
        }
    }

    fn found(&self) -> Vec<Found> {
        self.found.clone()
    }

    fn unheard(&self) -> Vec<u8> {
        let asking = self.asked.iter().map(|a| a.device);
        let not_asked = asking.chain(self.waiting.iter().copied()).map(Self::slot);
        self.unheard.iter().copied().chain(not_asked).collect()
    }
}

#[cfg(test)]
mod tests;
