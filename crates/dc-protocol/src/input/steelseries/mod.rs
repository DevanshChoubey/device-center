//! `SteelSeries` wireless mice, by their receiver: the battery, read only.
//!
//! One command: `D2`, sent as output report 0 of 64 bytes. The mouse's answer starts with `D2`; the next byte
//! is the level, `(step - 1) * 5` percent for a step of 1 to 21, with bit 7 set while it charges. A receiver
//! whose mouse sleeps sends `40 FF` instead, and may do so just before the answer, so both are waited for.
//! Charging was not seen through these receivers, so it is not reported.
//!
//! Layout and sources: `docs/input-id-audit.md`.

use std::time::Duration;

use super::guard::{Frame, NeverSent, Proof, Purpose, Sent};
use super::{Channel, Conversation, Exchange, Family, Found, Kind, Model, Plug, Presence};

/// The length of the report, without its number.
pub const REPORT: usize = 64;

const BATTERY: u8 = 0xD2;
/// The first two bytes of what a receiver says while its mouse is not listening.
const ASLEEP: [u8; 2] = [0x40, 0xFF];
/// Bit 7 of the level byte: charging.
const CHARGING: u8 = 0x80;
/// The highest step, 100 percent.
const FULL: u8 = 21;
/// How often the battery is asked for; each further time only after a silence.
const SENDS: u8 = 3;
/// The most reports read after one question: the maker's app shares the interface.
const READS: u8 = 8;
/// How long after a question its answer is read.
const SETTLE: Duration = Duration::from_millis(50);
/// The longest wait for one report. It is also the pause before the next question.
const LIMIT: Duration = Duration::from_millis(500);

const fn receiver(product: u16, name: &'static str) -> Model {
    Model {
        vendor: 0x1038,
        product,
        maker: "SteelSeries",
        name,
        kind: Kind::Mouse,
        plug: Plug::Receiver,
        family: Family::SteelSeries,
        interface: 3,
        usage: (0xFFC0, 0x0001),
        channel: Channel::Interrupt {
            reports: &[(0, REPORT)],
            limit: LIMIT,
        },
        variant: 0,
        charging: false,
        wait: SETTLE,
    }
}

/// The receivers that are known.
pub static MODELS: &[Model] = &[
    receiver(0x1838, "Aerox 3 Wireless"),
    receiver(0x1858, "Aerox 9 Wireless"),
];

/// Every command we send.
pub static SENT: &[Sent] = &[Sent {
    command: BATTERY as u16,
    name: "battery",
    purpose: Purpose::Ask,
    proofs: [
        Proof {
            url: "https://github.com/gort818/aerox3-wireless/blob/aa1020d493bfcb451438a5cd5e00aed249d9bc29/aerox3-wireless.txt#L151",
            real: true,
        },
        Proof {
            url: "https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox3_wireless_wireless.py#L7-L34",
            real: false,
        },
    ],
}];

const fn never(command: u8, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent {
        command: command as u16,
        name,
        why,
    }
}

const SAVES: &str = "it writes the mouse's memory";
const PAIRS: &str = "it can cut the mouse off from its receiver";
const UNNEEDED: &str = "no battery needs it";

/// What must never be sent. Only [`SENT`] is let through; this names the commands that would do harm.
pub static NEVER_SENT: &[NeverSent] = &[
    never(0x09, "save, older mice", SAVES),
    never(0x11, "save, by cable", SAVES),
    never(0x51, "save, by receiver", SAVES),
    never(0x01, "pair again", PAIRS),
    never(0x71, "pairing", PAIRS),
    never(0x73, "pairing", PAIRS),
    never(0x1B, "factory reset", "it erases what the person set"),
    never(0x41, "restart the receiver", UNNEEDED),
    never(
        0x91,
        "restore defaults",
        "it wipes what the person set and writes the mouse's memory",
    ),
    never(
        0xD1,
        "restore defaults",
        "it wipes what the person set and writes the mouse's memory",
    ),
    never(0x90, "firmware version, by cable", UNNEEDED),
    never(0xD0, "firmware version, by receiver", UNNEEDED),
];

/// The report of `command`, which takes no argument, with its number in front.
fn packet(command: u8) -> Vec<u8> {
    let mut report = vec![0, command];
    report.resize(REPORT + 1, 0);
    report
}

/// The command of `bytes`, when it is exactly a report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    (bytes == packet(BATTERY)).then_some(u16::from(BATTERY))
}

/// What one input report is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Report {
    /// The answer, with its level byte.
    Level(u8),
    /// The receiver says that the mouse is not listening.
    Asleep,
    /// Something else, or an answer to somebody else's question.
    Other,
}

/// Reads an input report, which starts with its number, 0.
fn read(report: &[u8]) -> Report {
    match report.first_chunk::<3>() {
        Some(_) if report.len() != REPORT + 1 => Report::Other,
        Some(&[0, BATTERY, level]) => Report::Level(level),
        Some(&[0, a, b]) if [a, b] == ASLEEP => Report::Asleep,
        Some(_) | None => Report::Other,
    }
}

/// What a level byte says: whether the mouse is there, and its percent.
fn level(byte: u8) -> (Presence, Option<u8>) {
    match byte & !CHARGING {
        // Said to mean off or asleep, so it is not an empty battery.
        0 => (Presence::NoAnswer, None),
        step @ 1..=FULL => (
            Presence::On,
            step.checked_sub(1).and_then(|s| s.checked_mul(5)),
        ),
        // Outside the steps: it answered, and its level is not known.
        _ => (Presence::On, None),
    }
}

/// Asks a receiver for the battery of its mouse.
#[derive(Debug)]
pub struct Battery {
    model: &'static Model,
    sends: u8,
    reads: u8,
    /// Whether the last question is still waited for.
    waiting: bool,
    asleep: bool,
    /// Set when the conversation is over.
    end: Option<(Presence, Option<u8>)>,
}

impl Battery {
    pub(super) fn new(model: &'static Model) -> Self {
        Self {
            model,
            sends: 0,
            reads: 0,
            waiting: false,
            asleep: false,
            end: None,
        }
    }

    /// What is known when no answer comes any more.
    fn without_answer(&self) -> (Presence, Option<u8>) {
        if self.asleep {
            (Presence::Off, None)
        } else {
            (Presence::NoAnswer, None)
        }
    }
}

impl Conversation for Battery {
    fn next(&mut self) -> Option<Exchange> {
        if self.end.is_some() {
            return None;
        }
        if self.waiting {
            return Some(Exchange {
                frame: None,
                wait: Duration::ZERO,
                read: true,
            });
        }
        let frame = Frame::new(Family::SteelSeries, packet(BATTERY)).ok()?;
        self.sends = self.sends.saturating_add(1);
        self.reads = 0;
        self.waiting = true;
        Some(Exchange {
            frame: Some(frame),
            wait: self.model.wait,
            read: true,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        if self.end.is_some() {
            return;
        }
        if report.is_empty() {
            self.waiting = false;
            if self.sends >= SENDS {
                self.end = Some(self.without_answer());
            }
            return;
        }
        self.reads = self.reads.saturating_add(1);
        match read(report) {
            Report::Level(byte) => {
                self.end = Some(level(byte));
                return;
            }
            Report::Asleep => self.asleep = true,
            Report::Other => {}
        }
        // Reports that never stop: asking again at once would not leave the mouse a pause.
        if self.reads >= READS {
            self.end = Some(self.without_answer());
        }
    }

    fn found(&self) -> Vec<Found> {
        let (presence, percent) = self.end.unwrap_or((Presence::NoAnswer, None));
        vec![Found {
            slot: 0,
            kind: self.model.kind,
            name: None,
            presence,
            percent,
            charging: None,
        }]
    }
}

#[cfg(test)]
mod tests;
