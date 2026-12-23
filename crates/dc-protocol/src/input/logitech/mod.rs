//! Logitech mice and keyboards, by HID++ 2.0: their name, kind and battery. Read only.
//!
//! Layout, facts only (`docs/input-id-audit.md`): report 0x10 (7 bytes) or 0x11 (20 bytes), device index,
//! feature index, function (high half) and software id (low half), parameters. A receiver passes a report on to
//! the device in the slot that is its device index. A device says at which index it has a feature; only the
//! index is then used, so what is asked is looked up first, and only for the features listed here.
//!
//! A sleeping device is asked once (a ping, which its receiver answers for it) and nothing more.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::time::Duration;

use super::guard::{Frame, Proof, Purpose, Sent};
use super::{Conversation, Exchange, Family, Found, Kind, Model, Plug, Presence};

mod models;
mod never;

pub use models::MODELS;
pub use never::NEVER_SENT;

/// Logitech's USB vendor id.
pub const VENDOR: u16 = 0x046D;

const SHORT: u8 = 0x10;
const LONG: u8 = 0x11;
const SHORT_LENGTH: usize = 7;
const LONG_LENGTH: usize = 20;
/// Tells our answers from other programs' ones. 0 is what a device says by itself, 1 the Linux kernel; others
/// are taken by other programs (`docs/input-id-audit.md`).
const SOFTWARE_ID: u8 = 0x0C;
/// The device index of a device that is not behind a receiver.
const DIRECT: u8 = 0xFF;
/// The slots of a receiver.
const SLOTS: std::ops::RangeInclusive<u8> = 1..=6;
/// The index of the root feature, which says where the others are.
const ROOT: u8 = 0;
/// No device has more features than this. It keeps every index apart from the receiver's own register
/// commands (0x80 and up), so no report we build can be one.
const LAST_INDEX: u8 = 0x3F;
/// The mark a ping carries, to which the slot is added. An answer must give it back.
const MARK: u8 = 0x50;

const DEVICE_NAME: u16 = 0x0005;
const BATTERY_STATUS: u16 = 0x1000;
const UNIFIED_BATTERY: u16 = 0x1004;

/// The most bytes of a name that are asked for.
const NAME_BYTES: u8 = 64;
/// How many bytes of a name one answer holds.
const NAME_PART: u8 = 16;
/// How many reports that are not the answer are passed over.
const READS: u8 = 12;

/// The reports a Logitech interface takes: number, and length without it.
pub(super) const REPORTS: &[(u8, usize)] = &[(SHORT, 6), (LONG, 19)];
/// The longest wait for an answer.
pub(super) const LIMIT: Duration = Duration::from_secs(1);

/// The numbers our questions have in [`SENT`]: the feature, plus 0x2000 for each function after the first.
/// Root: looking a feature up, and the ping.
const LOOK_UP: u16 = 0x0000;
const PING: u16 = 0x2000;
const NAME_LENGTH: u16 = 0x0005;
const NAME_TEXT: u16 = 0x2005;
const NAME_KIND: u16 = 0x4005;
const LEVEL_STATUS: u16 = 0x1000;
const UNIFIED_CAPABILITIES: u16 = 0x1004;
const UNIFIED_STATUS: u16 = 0x3004;

macro_rules! solaar {
    ($at:literal) => {
        concat!(
            "https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/docs/devices/",
            $at
        )
    };
}
macro_rules! linux {
    ($at:literal) => {
        concat!(
            "https://github.com/torvalds/linux/blob/204d9a62039b78714199e4e77b03d07618af1f3e/drivers/hid/",
            $at
        )
    };
}
macro_rules! bolt_uhid {
    ($at:literal) => {
        concat!(
            "https://github.com/SuchAFuriousDeath/bolt-uhid/blob/7d836c6fe77075b4da24717613320b5632630f0a/",
            $at
        )
    };
}

const fn ask(command: u16, name: &'static str, real: &'static str, code: &'static str) -> Sent {
    Sent {
        command,
        name,
        purpose: Purpose::Ask,
        proofs: [
            Proof {
                url: real,
                real: true,
            },
            Proof {
                url: code,
                real: false,
            },
        ],
    }
}

/// Every question we send. None changes anything.
pub static SENT: &[Sent] = &[
    ask(
        PING,
        "ping",
        solaar!("MX%20Keys%20S%20B378.text#L8"),
        linux!("hid-logitech-hidpp.c#L982-L1022"),
    ),
    ask(
        LOOK_UP,
        "index of a feature",
        solaar!("MX%20Keys%20S%20B378.text#L16-L33"),
        linux!("hid-logitech-hidpp.c#L960-L980"),
    ),
    ask(
        NAME_LENGTH,
        "length of the name",
        solaar!("MX%20Keys%20S%20B378.text#L24-L25"),
        linux!("hid-logitech-hidpp.c#L1084-L1110"),
    ),
    ask(
        NAME_TEXT,
        "part of the name",
        solaar!("MX%20Keys%20S%20B378.text#L24-L25"),
        linux!("hid-logitech-hidpp.c#L1112-L1138"),
    ),
    ask(
        NAME_KIND,
        "kind of device",
        solaar!("MX%20Keys%20S%20B378.text#L26"),
        bolt_uhid!("src/hidpp/raw.rs#L354-L363"),
    ),
    ask(
        LEVEL_STATUS,
        "battery level and status",
        solaar!("MX%20Master%203%20Wireless%20Mouse%204082.txt#L33-L34"),
        linux!("hid-logitech-hidpp.c#L1266-L1296"),
    ),
    ask(
        UNIFIED_CAPABILITIES,
        "what the battery can say",
        bolt_uhid!("README.md#L109-L110"),
        linux!("hid-logitech-hidpp.c#L1593-L1641"),
    ),
    ask(
        UNIFIED_STATUS,
        "battery state",
        solaar!("MX%20Keys%20S%20B378.text#L32-L33"),
        linux!("hid-logitech-hidpp.c#L1685-L1713"),
    ),
];

/// The function of a command, in the high half of a byte, with our software id.
const fn function(number: u8) -> u8 {
    (number << 4) | SOFTWARE_ID
}

/// A short report.
fn short(device: u8, index: u8, number: u8, params: [u8; 3]) -> Vec<u8> {
    let [a, b, c] = params;
    vec![SHORT, device, index, function(number), a, b, c]
}

/// The number in [`SENT`] of `bytes`, when it is a question as the builder makes it.
///
/// A report carries a feature's index, not its id, so for an index other than the root's this is the number of
/// some question of that shape: the functions and parameters are the ones of [`SENT`], whatever the feature.
/// The conversation uses only the indices a device gave for the listed features.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    let &[SHORT, device, index, byte, a, b, c] = bytes else {
        return None;
    };
    if !(SLOTS.contains(&device) || device == DIRECT) || byte & 0x0F != SOFTWARE_ID {
        return None;
    }
    let number = byte >> 4;
    if index == ROOT {
        let looked =
            [DEVICE_NAME, BATTERY_STATUS, UNIFIED_BATTERY].contains(&u16::from_be_bytes([a, b]));
        return match number {
            0 if looked && c == 0 => Some(LOOK_UP),
            1 if (a, b) == (0, 0) && c == MARK.wrapping_add(device) => Some(PING),
            _ => None,
        };
    }
    if index > LAST_INDEX || (b, c) != (0, 0) {
        return None;
    }
    match number {
        0 if a == 0 => Some(LEVEL_STATUS),
        1 if a < NAME_BYTES && a % NAME_PART == 0 => Some(NAME_TEXT),
        2 if a == 0 => Some(NAME_KIND),
        _ => None,
    }
}

/// What the report that came is to the question that was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Heard<'a> {
    /// The answer: its parameters.
    Params(&'a [u8]),
    /// HID++ 1.0 error: the receiver, or an old device, refuses.
    Error10(u8),
    /// HID++ 2.0 error.
    Error20,
    /// Something else: an event, or another program's answer.
    Other,
}

fn read(report: &[u8], device: u8, index: u8, byte: u8) -> Heard<'_> {
    let length = match report.first() {
        Some(&SHORT) => SHORT_LENGTH,
        Some(&LONG) => LONG_LENGTH,
        _ => return Heard::Other,
    };
    // A device that is not behind a receiver may answer as index 0.
    let from = report.get(1).copied();
    let ours = from == Some(device) || (device == DIRECT && from == Some(0));
    let (Some(rest), true) = (report.get(2..), ours && report.len() == length) else {
        return Heard::Other;
    };
    match *rest {
        [0x8F, i, f, code, ..] if (i, f) == (index, byte) && length == SHORT_LENGTH => {
            Heard::Error10(code)
        }
        [0xFF, i, f, ..] if (i, f) == (index, byte) => Heard::Error20,
        [i, f, ..] if (i, f) == (index, byte) => rest.get(2..).map_or(Heard::Other, Heard::Params),
        _ => Heard::Other,
    }
}

/// HID++ 1.0 error codes.
const INVALID_SUB_ID: u8 = 0x01;
const CONNECT_FAILED: u8 = 0x04;
const UNKNOWN_DEVICE: u8 = 0x08;
const RESOURCE_ERROR: u8 = 0x09;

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
}

impl Battery {
    pub(super) fn new(model: &'static Model) -> Self {
        let waiting = match model.plug {
            Plug::Receiver => SLOTS.collect(),
            Plug::Cable => VecDeque::from([DIRECT]),
        };
        let mut this = Self {
            model,
            waiting,
            asked: None,
            sent: false,
            reads: 0,
            found: Vec::new(),
            unheard: Vec::new(),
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
        self.sent = false;
        self.reads = 0;
        if let Some(asked) = self.asked.as_mut() {
            asked.step = step;
            asked.index = index;
        }
    }

    /// The report of a step.
    fn question(asked: &Asked) -> Vec<u8> {
        let (device, index) = (asked.device, asked.index);
        let look_up = |feature: u16| {
            let [high, low] = feature.to_be_bytes();
            short(device, ROOT, 0, [high, low, 0])
        };
        let have = u8::try_from(asked.name.len()).unwrap_or(NAME_BYTES);
        match asked.step {
            Step::Ping => short(device, ROOT, 1, [0, 0, MARK.wrapping_add(device)]),
            Step::FindName => look_up(DEVICE_NAME),
            Step::FindLevel => look_up(BATTERY_STATUS),
            Step::FindUnified => look_up(UNIFIED_BATTERY),
            Step::NameLength | Step::Level | Step::Capabilities => short(device, index, 0, [0; 3]),
            Step::NameText => short(device, index, 1, [have, 0, 0]),
            Step::Unified => short(device, index, 1, [0; 3]),
            Step::NameKind => short(device, index, 2, [0; 3]),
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
        let frame = Frame::new(Family::Logitech, Self::question(asked)).ok()?;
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
        let question = Self::question(asked);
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
