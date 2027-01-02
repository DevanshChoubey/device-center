//! AULA mice of the V9 and X9 series (Evision), by their cable or their receiver: the battery, the settings (`settings.rs`), and by
//! the cable the buttons.
//!
//! Report 4 of 63 bytes out and in, on usage page FF1C; the answer repeats the command. The interface also sends keys, so the app does not open it where
//! the system hands over all of it: on Linux the helper program asks.
//!
//! derived-upstream, facts only: `shDavlatbek/aulaar` `564ad4e8` (GPL-2.0), `docs/PROTOCOL.md`, which reads AULA HUB (`hub.aulacn.com`), the module
//! `vision` of its SDK; and that a relative of these mice repeats the command in that place: `OpenMouse-Project/mouse-protocol` `ef29e64d` (AGPL-3.0),
//! `src/wallhack/index.ts`. What is open and what is not: `docs/input-id-audit.md`, "AULA".

pub(super) mod buttons;
pub mod settings;

use std::time::Duration;

use super::guard::{NeverSent, Proof, Purpose, Sent};
use super::{
    ANY_INTERFACE, Channel, Conversation, Exchange, Family, Found, Frame, Kind, Model, Plug,
    Presence,
};

/// The number of the report, and its length with it.
const VISION: u8 = 4;
const VISION_LENGTH: usize = 64;

const VENDOR: u16 = 0x320F;

/// Whether the receiver reaches its mouse.
pub const ONLINE: u16 = 0xAA;
/// The battery in percent.
pub const BATTERY: u16 = 0x1A;
/// The beginning and the end of a transfer of a table.
pub const BEGIN: u16 = 0x01;
/// See [`BEGIN`].
pub const END: u16 = 0x02;
/// Which model it is.
pub const INFO: u16 = 0x03;
/// The block of settings.
pub const READ_SETTINGS: u16 = 0x05;
/// Writing the block of settings, whole.
pub const SET_SETTINGS: u16 = 0x06;
/// The buttons as they were when the mouse was new.
pub const BUTTONS_NEW: u16 = 0x07;
/// The buttons as they are now.
pub const BUTTONS_NOW: u16 = 0x08;
/// Writing the buttons.
pub const SET_BUTTONS: u16 = 0x09;
/// How often a question is sent; each further time only after a silence.
const SENDS: u8 = 3;
/// The most reports read after one question: a mouse also says things nobody asked for.
const READS: u8 = 6;

const fn vision(product: u16, plug: Plug, name: &'static str) -> Model {
    Model {
        vendor: VENDOR,
        product,
        maker: "AULA",
        name,
        kind: Kind::Mouse,
        plug,
        family: Family::Aula,
        // The source says to look for the collection and not for the number.
        interface: ANY_INTERFACE,
        usage: (0xFF1C, 0x92),
        channel: Channel::Interrupt {
            reports: &[(VISION, VISION_LENGTH - 1)],
            limit: Duration::from_millis(700),
        },
        variant: 0,
        charging: false,
        wait: Duration::ZERO,
    }
}

/// Several mice have the same id, and only a longer conversation says which one it is.
pub const MODELS: &[Model] = &[
    vision(0x22B7, Plug::Cable, "V9+ series"),
    vision(0x22B8, Plug::Cable, "V9 series"),
    vision(0x22B6, Plug::Cable, "X9 series"),
    vision(0x22A0, Plug::Receiver, "V9 or X9 receiver"),
    vision(0x22BA, Plug::Receiver, "V9 or X9 receiver"),
];

/// Each receiver, and what shows that it is a mouse's own and not one that keyboards use, too (`dc-mouse-helper`).
pub const RECEIVERS: &[(u16, u16, &str)] = &[
    (
        VENDOR,
        0x22A0,
        "the maker's app lists it as the receiver of these mice: `shDavlatbek/aulaar` `564ad4e8`, `docs/PROTOCOL.md`, \"Devices\"",
    ),
    (
        VENDOR,
        0x22BA,
        "the maker's app lists it as the receiver of these mice: `shDavlatbek/aulaar` `564ad4e8`, `docs/PROTOCOL.md`, \"Devices\"",
    ),
];

macro_rules! hub {
    ($line:literal) => {
        concat!("https://github.com/shDavlatbek/aulaar/blob/564ad4e8ac18fd79427c65a040eae4e947f39c29/docs/PROTOCOL.md#", $line)
    };
}
const fn asks(command: u16, name: &'static str, first: &'static str, second: &'static str) -> Sent {
    // Nobody wrote down an answer of a real one.
    Sent {
        command,
        name,
        purpose: Purpose::Ask,
        proofs: [
            Proof {
                url: first,
                real: false,
            },
            Proof {
                url: second,
                real: false,
            },
        ],
    }
}

const fn part(command: u16, name: &'static str, line: &'static str) -> Sent {
    Sent {
        purpose: Purpose::Change {
            read_back: BUTTONS_NOW,
        },
        ..asks(command, name, line, hub!("L73"))
    }
}

/// What is sent: questions, the buttons, and the settings. Beside each are its place in the list of commands, and how one is built.
#[rustfmt::skip]
pub const SENT: &[Sent] = &[
    asks(ONLINE, "whether the receiver reaches its mouse", hub!("L98"), hub!("L73")),
    asks(BATTERY, "battery", hub!("L97"), hub!("L73")),
    asks(BUTTONS_NEW, "the buttons of when it was new", hub!("L93"), hub!("L141")),
    asks(BUTTONS_NOW, "the buttons", hub!("L93"), hub!("L141")),
    part(BEGIN, "begin a transfer", hub!("L92")),
    part(END, "end a transfer", hub!("L92")),
    part(SET_BUTTONS, "write the buttons", hub!("L94")),
    asks(INFO, "which model it is", hub!("L90"), hub!("L73")),
    asks(READ_SETTINGS, "the settings", hub!("L91"), hub!("L102")),
    Sent {
        purpose: Purpose::Change {
            read_back: READ_SETTINGS,
        },
        ..asks(SET_SETTINGS, "write the settings", hub!("L92"), hub!("L102"))
    },
];

const fn never(command: u16, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent { command, name, why }
}

/// What must never be sent. The numbers: `docs/PROTOCOL.md` of `aulaar`, "Commands".
pub const NEVER_SENT: &[NeverSent] = &[
    never(0x0D, "factory reset", "it erases what the person set"),
    never(0x15, "macros", "macros are left alone"),
    never(0xB2, "pair", "it can cut the mouse off from its receiver"),
];

/// The report that asks for `command`. By cable its fourth byte is 56, and through a receiver 24.
fn report(command: u16, by_cable: bool) -> Vec<u8> {
    let command = u8::try_from(command).unwrap_or(0);
    let piece = if by_cable { 56 } else { 24 };
    let mut report = vec![VISION, 0, 0, command, piece];
    report.resize(VISION_LENGTH, 0);
    report
}

/// The report of a part of a transfer of the buttons, by the cable. A table that is written goes behind the length, the place
/// and a zero.
fn table_report(command: u16, table: &[u8]) -> Vec<u8> {
    let number = u8::try_from(command).unwrap_or(0);
    let piece = if matches!(command, BEGIN | END) {
        56
    } else {
        u8::try_from(buttons::TABLE).unwrap_or(0)
    };
    let mut report = vec![VISION, 0, 0, number, piece, 0, 0, 0];
    report.extend_from_slice(table);
    report.resize(VISION_LENGTH, 0);
    report
}

/// Whether `bytes` is a piece of the block of settings as it is cut for a cable or a receiver, with nothing else in it.
fn is_piece(command: u16, bytes: &[u8]) -> bool {
    let (Some(&length), Some(&low), Some(&high)) = (bytes.get(4), bytes.get(5), bytes.get(6))
    else {
        return false;
    };
    let at = usize::from(u16::from_le_bytes([low, high]));
    let length = usize::from(length);
    let cut = [true, false]
        .iter()
        .any(|cable| settings::pieces(*cable).any(|p| p == (at, length)));
    let data = match command {
        SET_SETTINGS => bytes.get(8..8usize.saturating_add(length)),
        _ => Some(&[][..]),
    };
    cut && data.is_some_and(|data| {
        // What is written has every value in it in range.
        settings::fits(at, data) && settings::piece_report(command, at, length, data) == bytes
    })
}

/// The command of `bytes`, when it is exactly a report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    let command = u16::from(*bytes.get(3)?);
    let known = SENT.iter().any(|s| s.command == command);
    let asks = matches!(command, ONLINE | BATTERY);
    let ours = match command {
        // The whole table, and one that keeps a left and a right click.
        SET_BUTTONS => {
            let table = bytes.get(8..8 + buttons::TABLE)?;
            buttons::may_write(table) && table_report(command, table) == bytes
        }
        BEGIN | END => table_report(command, &[]) == bytes || report(command, false) == bytes,
        BUTTONS_NEW | BUTTONS_NOW => table_report(command, &[]) == bytes,
        READ_SETTINGS | SET_SETTINGS => is_piece(command, bytes),
        INFO => [settings::INFO_MODEL, settings::INFO_FIRMWARE]
            .iter()
            .any(|length| settings::piece_report(command, 0, *length, &[]) == bytes),
        _ => asks && [true, false].iter().any(|c| report(command, *c) == bytes),
    };
    (known && ours).then_some(command)
}

/// What `said` answers to `asked`. `None` for the answer to something else, and for the question itself: one that says 0 cannot be told from it, and a
/// level of 0 is none.
fn reply<'a>(asked: &[u8], said: &'a [u8]) -> Option<&'a [u8]> {
    let whole = said.len() == VISION_LENGTH && said.first() == Some(&VISION);
    let same = said.get(3) == asked.get(3) && said != asked;
    said.get(8..).filter(|_| whole && same)
}

/// Whether `report` answers the question `asked`. For the program that lets nothing else through (`dc-mouse-helper`).
#[must_use]
pub fn is_answer(asked: &[u8], report: &[u8]) -> bool {
    let Some(command) = command_of(asked) else {
        return false;
    };
    // The ends of a transfer and a write are answered with the question itself, and so is a question whose answer is zeros:
    // of the settings, what the model is and whether the mouse is there.
    let echo = matches!(
        command,
        BEGIN | END | SET_SETTINGS | READ_SETTINGS | INFO | ONLINE
    ) && report.len() == VISION_LENGTH
        && report.get(..4) == asked.get(..4);
    echo || reply(asked, report).is_some()
}

/// Asks whether the mouse is there, and for its battery.
#[derive(Debug)]
pub struct Battery {
    model: &'static Model,
    command: Option<u16>,
    sends: u8,
    reads: u8,
    send: bool,
    presence: Presence,
    percent: Option<u8>,
}

impl Battery {
    /// For `model`.
    #[must_use]
    pub fn new(model: &'static Model) -> Self {
        let first = match model.plug {
            Plug::Receiver => ONLINE,
            Plug::Cable | Plug::Bluetooth => BATTERY,
        };
        let mut talk = Self {
            model,
            command: None,
            sends: 0,
            reads: 0,
            send: false,
            presence: Presence::NoAnswer,
            percent: None,
        };
        talk.ask(Some(first));
        talk
    }

    fn ask(&mut self, command: Option<u16>) {
        self.command = command;
        (self.sends, self.send) = (0, true);
    }

    fn take(&mut self, command: u16, value: &[u8]) {
        let first = value.first().copied().unwrap_or(0);
        if command == ONLINE {
            return self.ask(Some(BATTERY));
        }
        self.presence = Presence::On;
        self.percent = (1..=100).contains(&first).then_some(first);
        self.command = None;
    }
}

impl Conversation for Battery {
    fn next(&mut self) -> Option<Exchange> {
        let command = self.command?;
        let frame = if std::mem::take(&mut self.send) {
            self.sends = self.sends.saturating_add(1);
            self.reads = 0;
            let by_cable = self.model.plug == Plug::Cable;
            Some(Frame::new(Family::Aula, report(command, by_cable)).ok()?)
        } else {
            None
        };
        Some(Exchange {
            frame,
            wait: Duration::ZERO,
            read: true,
        })
    }

    fn answer(&mut self, said: &[u8]) {
        let Some(command) = self.command else {
            return;
        };
        let asked = report(command, self.model.plug == Plug::Cable);
        if let Some(value) = reply(&asked, said) {
            return self.take(command, value);
        }
        self.reads = self.reads.saturating_add(1);
        if said.is_empty() || self.reads >= READS {
            self.send = true;
            if self.sends >= SENDS {
                self.command = None;
            }
        }
    }

    fn found(&self) -> Vec<Found> {
        vec![Found {
            slot: 0,
            kind: self.model.kind,
            name: None,
            presence: self.presence,
            percent: self.percent,
            charging: None,
        }]
    }
}

#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod tests;
