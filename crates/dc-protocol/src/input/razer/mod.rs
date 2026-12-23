//! Razer mice and keyboards: one 90-byte feature report for every question and answer.
//!
//! Layout, facts only (`docs/input-id-audit.md`): status, transaction id, packets left (2), protocol, length of
//! the arguments, class, id, 80 arguments, checksum (bytes 2 to 87, exclusive or), 0. An id with its top bit
//! clear changes the device: of those only the ones in [`SENT`] are sent, each by the module that builds it.

use std::time::Duration;

use super::guard::{Frame, NeverSent, Proof, Purpose, Sent};
use super::{Conversation, Exchange, Family, Found, Model, Presence};

pub mod buttons;
pub mod keyboards;
pub mod mice;

/// Razer's USB vendor id.
pub const VENDOR: u16 = 0x1532;
/// The length of the report.
pub const REPORT: usize = 90;

const BATTERY: u16 = 0x0780;
const CHARGING: u16 = 0x0784;

/// Where the parts of a report are.
const STATUS: usize = 0;
const TRANSACTION: usize = 1;
const LENGTH: usize = 5;
const CLASS: usize = 6;
const ID: usize = 7;
const VALUE: usize = 9;
const CHECKSUM: usize = 88;

/// How often an answer is read again while the device is busy.
const READS: u8 = 6;
/// The pause before it is read again.
const AGAIN: Duration = Duration::from_millis(10);
/// How often a question is asked: a receiver whose mouse just woke up answers the second one.
const QUESTIONS: u8 = 2;

macro_rules! openrazer {
    ($at:literal) => {
        concat!(
            "https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/",
            $at
        )
    };
}
macro_rules! opensnek {
    ($at:literal) => {
        concat!(
            "https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/",
            $at
        )
    };
}

macro_rules! profiler {
    ($at:literal) => {
        concat!(
            "https://github.com/freddirty/basilisk-profiler/blob/3257c3ef68a580d80436da17bde7eb6b2c59ea0d/",
            $at
        )
    };
}
macro_rules! phase3 {
    ($at:literal) => {
        concat!(
            "https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE3.md",
            $at
        )
    };
}

/// Every command we send.
pub static SENT: &[Sent] = &[
    Sent {
        command: BATTERY,
        name: "battery level",
        purpose: Purpose::Ask,
        proofs: [
            Proof {
                url: opensnek!("USB_PROTOCOL.md#L468-L475"),
                real: true,
            },
            Proof {
                url: openrazer!("razerchromacommon.c#L1057-L1060"),
                real: false,
            },
        ],
    },
    Sent {
        command: CHARGING,
        name: "charging",
        purpose: Purpose::Ask,
        proofs: [
            Proof {
                url: opensnek!("USB_PROTOCOL.md#L477-L488"),
                real: true,
            },
            Proof {
                url: openrazer!("razerchromacommon.c#L1067-L1070"),
                real: false,
            },
        ],
    },
    Sent {
        command: buttons::PROFILE,
        name: "stored profile in use",
        purpose: Purpose::Ask,
        proofs: [
            Proof {
                url: opensnek!("USB_PROTOCOL.md#L630-L641"),
                real: true,
            },
            Proof {
                url: profiler!("docs/basilisk-v3-pro-protocol.md#L131-L132"),
                real: true,
            },
        ],
    },
    Sent {
        command: buttons::GET,
        name: "what a button does",
        purpose: Purpose::Ask,
        proofs: [
            Proof {
                url: opensnek!("USB_PROTOCOL.md#L195-L208"),
                real: true,
            },
            Proof {
                url: phase3!("#L42-L68"),
                real: true,
            },
        ],
    },
    Sent {
        command: buttons::SET,
        name: "set what a button does",
        purpose: Purpose::Change {
            read_back: buttons::GET,
        },
        proofs: [
            Proof {
                url: phase3!("#L81-L95"),
                real: true,
            },
            Proof {
                url: profiler!("data/session2/session2_cmds.txt#L106-L191"),
                real: true,
            },
        ],
    },
];

/// Commands next to ours that must never be sent.
pub static NEVER_SENT: &[NeverSent] = &[
    NeverSent {
        command: 0x0004,
        name: "device mode",
        why: "in driver mode the buttons stop working by themselves",
    },
    NeverSent {
        command: 0x0701,
        name: "low battery threshold",
        why: "changes the device",
    },
    NeverSent {
        command: 0x0703,
        name: "idle time",
        why: "changes the device",
    },
    NeverSent {
        command: 0x0502,
        name: "create a profile",
        why: "overwrites a stored profile",
    },
    NeverSent {
        command: 0x0503,
        name: "delete a profile",
        why: "deletes a stored profile",
    },
    NeverSent {
        command: 0x0508,
        name: "profile name",
        why: "a write that was not complete damaged a profile",
    },
    NeverSent {
        command: 0x060A,
        name: "erase the macros",
        why: "erases everything stored for macros",
    },
];

fn checksum(report: &[u8]) -> u8 {
    report
        .iter()
        .take(CHECKSUM)
        .skip(2)
        .fold(0, |sum, b| sum ^ b)
}

/// The report that asks `command`.
fn question(transaction: u8, command: u16) -> Vec<u8> {
    report(transaction, command, &[0, 0])
}

/// The report of `command` with these arguments, of which there are at most 80.
fn report(transaction: u8, command: u16, args: &[u8]) -> Vec<u8> {
    let [class, id] = command.to_be_bytes();
    let length = u8::try_from(args.len()).unwrap_or(u8::MAX);
    let mut report = vec![0, transaction, 0, 0, 0, length, class, id];
    report.extend(args);
    report.resize(CHECKSUM, 0);
    report.push(checksum(&report));
    report.push(0);
    report
}

/// The command of `bytes`, when it is exactly a report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    let command = u16::from_be_bytes([*bytes.get(CLASS)?, *bytes.get(ID)?]);
    let transaction = *bytes.get(TRANSACTION)?;
    let ours = match command {
        buttons::GET | buttons::SET | buttons::PROFILE => buttons::is_ours(command, bytes),
        _ => transaction != 0 && bytes == question(transaction, command),
    };
    ours.then_some(command)
}

/// What an answer says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    Value(u8),
    /// Not answered yet, or an answer to somebody else's question.
    NotYet,
    /// The receiver could not reach the device.
    Asleep,
    /// The device refused, or does not know the question.
    Refused,
}

fn read(report: &[u8], transaction: u8, command: u16) -> Answer {
    let at = |i: usize| report.get(i).copied();
    let [class, id] = command.to_be_bytes();
    let ours = report.len() == REPORT
        && at(TRANSACTION) == Some(transaction)
        && at(LENGTH) == Some(2)
        && (at(CLASS), at(ID)) == (Some(class), Some(id));
    if !ours {
        return Answer::NotYet;
    }
    match (at(STATUS), at(VALUE)) {
        (Some(2), Some(value)) if at(CHECKSUM) == Some(checksum(report)) => Answer::Value(value),
        (Some(4), _) => Answer::Asleep,
        (Some(3 | 5), _) => Answer::Refused,
        // 0 is our own question, still unanswered; 1 is busy.
        _ => Answer::NotYet,
    }
}

/// 0 to 255 as 0 to 100. The device makes the number by rounding a whole percentage up, so rounding down here
/// gives that percentage back.
fn percent(raw: u8) -> Option<u8> {
    // 0 is what a device that did not measure sends: not known (rule A1).
    let percent = u16::from(raw).checked_mul(100)?.checked_div(255)?;
    u8::try_from(percent).ok().filter(|_| raw != 0)
}

/// Asks for the level, then whether it charges.
#[derive(Debug)]
pub struct Battery {
    model: &'static Model,
    /// The question that is being asked; `None` when it is over.
    asking: Option<u16>,
    /// Whether the question went out and only its answer is missing.
    sent: bool,
    questions: u8,
    reads: u8,
    presence: Presence,
    percent: Option<u8>,
    charging: Option<bool>,
}

impl Battery {
    pub(super) fn new(model: &'static Model) -> Self {
        Self {
            model,
            asking: Some(BATTERY),
            sent: false,
            questions: 0,
            reads: 0,
            presence: Presence::NoAnswer,
            percent: None,
            charging: None,
        }
    }

    fn go_on(&mut self, next: Option<u16>) {
        self.asking = next;
        self.sent = false;
        self.questions = 0;
        self.reads = 0;
    }

    /// Asks the same again, or gives the question up.
    fn ask_again(&mut self) {
        self.sent = false;
        self.reads = 0;
        if self.questions >= QUESTIONS {
            // Without a level there is no use in asking whether it charges.
            self.go_on(None);
        }
    }
}

impl Conversation for Battery {
    fn next(&mut self) -> Option<Exchange> {
        let command = self.asking?;
        if self.sent {
            return Some(Exchange {
                frame: None,
                wait: AGAIN,
                read: true,
            });
        }
        let frame = Frame::new(Family::Razer, question(self.model.variant, command)).ok()?;
        self.sent = true;
        self.questions = self.questions.saturating_add(1);
        Some(Exchange {
            frame: Some(frame),
            wait: self.model.wait,
            read: true,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(command) = self.asking else { return };
        match read(report, self.model.variant, command) {
            Answer::Value(value) => {
                self.presence = Presence::On;
                if command == BATTERY {
                    self.percent = percent(value);
                    self.go_on(self.model.charging.then_some(CHARGING));
                } else {
                    // Only 0 and 1 were seen on a device; more is not guessed.
                    self.charging = match value {
                        0 => Some(false),
                        1 => Some(true),
                        _ => None,
                    };
                    self.go_on(None);
                }
            }
            Answer::Asleep => {
                if self.presence == Presence::NoAnswer {
                    self.presence = Presence::Off;
                }
                self.ask_again();
            }
            Answer::Refused => self.go_on(None),
            Answer::NotYet => {
                self.reads = self.reads.saturating_add(1);
                if self.reads >= READS {
                    self.ask_again();
                }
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
            charging: self.charging,
        }]
    }
}

#[cfg(test)]
mod tests;
