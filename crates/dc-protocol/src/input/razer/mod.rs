//! Razer mice and keyboards: one 90-byte feature report for every question and answer.
//!
//! Layout, facts only (`docs/input-id-audit.md`): status, transaction id, packets left (2), protocol, length of
//! the arguments, class, id, 80 arguments, checksum (bytes 2 to 87, exclusive or), 0. An id with its top bit
//! clear changes the device. The battery questions are here; settings are in `settings` and `lighting`, what the
//! buttons do in [`buttons`].

use std::time::Duration;

use super::guard::Frame;
use super::{Conversation, Exchange, Family, Found, Model, Presence};
use settings::Command;

pub mod buttons;
pub(super) mod dialog;
pub mod keyboards;
mod lighting;
mod lists;
pub mod mice;
mod offers;
mod settings;

pub use lists::{NEVER_SENT, SENT};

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
const ARGUMENTS: std::ops::Range<usize> = 8..CHECKSUM;
#[cfg(test)]
const VALUE: usize = 9;
const CHECKSUM: usize = 88;

/// How often an answer is read again while the device is busy.
const READS: u8 = 6;
/// The pause before it is read again.
const AGAIN: Duration = Duration::from_millis(10);
/// How often a question is asked: a receiver whose mouse just woke up answers the second one.
const QUESTIONS: u8 = 2;

fn checksum(report: &[u8]) -> u8 {
    report
        .iter()
        .take(CHECKSUM)
        .skip(2)
        .fold(0, |sum, b| sum ^ b)
}

/// The report that carries `command`.
fn report(transaction: u8, command: &Command) -> Vec<u8> {
    let [class, id] = command.id.to_be_bytes();
    let mut report = vec![0, transaction, 0, 0, 0, command.length, class, id];
    report.extend(&command.arguments);
    report.resize(CHECKSUM, 0);
    report.push(checksum(&report));
    report.push(0);
    report
}

/// The question `id` about the battery.
fn question(id: u16) -> Command {
    Command::new(id, 2, Vec::new())
}

/// The command of `bytes`, when it is exactly a report we build, with every value inside its limits.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    let transaction = *bytes.get(TRANSACTION)?;
    let battery = [BATTERY, CHARGING]
        .into_iter()
        .find(|id| bytes == report(transaction, &question(*id)));
    battery
        .or_else(|| settings::command_of(bytes))
        .or_else(|| buttons::command_of(bytes))
        .filter(|_| transaction != 0)
}

/// What an answer says.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Answer {
    /// Its arguments.
    Said(Vec<u8>),
    /// Not answered yet, or an answer to somebody else's question.
    NotYet,
    /// The receiver could not reach the device.
    Asleep,
    /// The device does not do this now.
    Refused,
    /// The device does not know the command.
    Unsupported,
}

fn read(bytes: &[u8], transaction: u8, command: &Command) -> Answer {
    let at = |i: usize| bytes.get(i).copied();
    let [class, id] = command.id.to_be_bytes();
    // A mouse can give the number of its profile and announce no arguments.
    let length = at(LENGTH) == Some(command.length)
        || (command.id == settings::PROFILE && at(LENGTH) == Some(0));
    let ours = bytes.len() == REPORT
        && at(TRANSACTION) == Some(transaction)
        && length
        && (at(CLASS), at(ID)) == (Some(class), Some(id));
    if !ours {
        return Answer::NotYet;
    }
    match at(STATUS) {
        Some(2) if at(CHECKSUM) == Some(checksum(bytes)) => match bytes.get(ARGUMENTS) {
            Some(said) if command.repeated_in(said) => Answer::Said(said.to_vec()),
            Some(_) | None => Answer::NotYet,
        },
        Some(3) => Answer::Refused,
        Some(4) => Answer::Asleep,
        Some(5) => Answer::Unsupported,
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
        let frame = Frame::new(
            Family::Razer,
            report(self.model.variant, &question(command)),
        )
        .ok()?;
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
        match read(report, self.model.variant, &question(command)) {
            Answer::Said(said) => {
                let value = said.get(1).copied().unwrap_or(0);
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
            Answer::Refused | Answer::Unsupported => self.go_on(None),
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
mod settings_tests;
#[cfg(test)]
mod tests;
