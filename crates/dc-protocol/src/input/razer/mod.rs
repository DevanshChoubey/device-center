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
pub(super) mod for_now;
pub(super) mod glance;
pub(super) mod hall;
mod has;
pub mod keyboards;
mod lighting;
mod lists;
pub mod mice;
mod offers;
mod plain;
mod settings;
pub(super) mod trial;
pub mod wired;

pub(super) use buttons::macros;
pub use buttons::macros::MacroUse;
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

/// The colour of the light under a mouse while it uses the stored profile with this number, from 1. `None` when no two
/// sources tell it for this model.
#[must_use]
pub fn profile_light(model: &Model, profile: u8) -> Option<&'static str> {
    if model.vendor != VENDOR || !matches!(model.product, 0x0099 | 0x00AA | 0x00AB) {
        return None;
    }
    let place = usize::from(profile.checked_sub(1)?);
    let colours = ["white", "red", "green", "blue", "cyan"];
    colours.get(place).copied()
}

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

/// Whether no source shows what else the interface of the keyboard with this product id sends.
pub(super) fn interface_not_shown(product: u16) -> bool {
    wired::INTERFACE_NOT_SHOWN.contains(&product)
}

/// Whether a light of the model with this USB product id can be changed.
pub(super) fn is_lit(product: u16) -> bool {
    has::of(product).is_some_and(offers::Has::is_lit)
}

/// The change of a light that the mouse with this product id takes by the number 0 ([`super::guard::Frame::razer_light`]).
pub(super) fn light_of(product: u16, bytes: &[u8]) -> Option<u16> {
    has::of(product).filter(|h| h.by_zero)?;
    settings::command_by_zero(bytes)
}

/// The change of the sleep time of the keyboard with this product id, which takes longer times than the others
/// ([`super::guard::Frame::razer_sleep`]).
pub(super) fn long_sleep_of(product: u16, bytes: &[u8]) -> Option<u16> {
    has::of(product).filter(|h| h.sleep_switch)?;
    settings::command_by_long_sleep(bytes)
}

/// The write about a macro that `bytes` are, when `by` allows exactly them ([`super::guard::Frame::razer_macro`]).
pub(super) fn macro_command(bytes: &[u8], by: &MacroUse) -> Option<u16> {
    by.allows(bytes)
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
        .or_else(|| macros::asks(bytes))
        .or_else(|| hall::command_of(bytes))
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
    // An answer can announce fewer arguments than were asked for, and some of two when one was asked for. The
    // number of the profile can come with none announced.
    let least = u8::from(command.id != settings::PROFILE);
    let length = at(LENGTH).is_some_and(|l| (least..=command.length.max(2)).contains(&l));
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

/// Whether `model` has a battery that can be asked for.
#[must_use]
pub fn has_battery(model: &Model) -> bool {
    !wired::is(model)
}

/// Asks for the level, then whether it charges. One without a battery is only asked whether it is there.
#[derive(Debug)]
pub struct Battery {
    model: &'static Model,
    /// The question that is being asked; `None` when it is over.
    asking: Option<Command>,
    transaction: u8,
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
        // Any setting will do to hear whether one without a battery is there.
        let other = has::of(model.product)
            .filter(|_| !has_battery(model))
            .and_then(|has| {
                let field = *has.fields().first()?;
                let command = settings::ask(has.ways(), field, settings::FIRST)?;
                let id = has.id_for(&command);
                Some((command, id))
            });
        let (asking, transaction) = other.unwrap_or((question(BATTERY), model.variant));
        Self {
            model,
            asking: Some(asking),
            transaction,
            sent: false,
            questions: 0,
            reads: 0,
            presence: Presence::NoAnswer,
            percent: None,
            charging: None,
        }
    }

    fn go_on(&mut self, next: Option<Command>) {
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
        let command = self.asking.as_ref()?;
        if self.sent {
            return Some(Exchange {
                frame: None,
                wait: AGAIN,
                read: true,
            });
        }
        let frame = Frame::new(Family::Razer, report(self.transaction, command)).ok()?;
        self.sent = true;
        self.questions = self.questions.saturating_add(1);
        Some(Exchange {
            frame: Some(frame),
            wait: self.model.wait,
            read: true,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(command) = self.asking.as_ref() else {
            return;
        };
        let asked = command.id;
        match read(report, self.transaction, command) {
            Answer::Said(said) => {
                let value = said.get(1).copied().unwrap_or(0);
                self.presence = Presence::On;
                if asked == BATTERY {
                    self.percent = percent(value);
                    self.go_on(self.model.charging.then(|| question(CHARGING)));
                } else if asked == CHARGING {
                    // Only 0 and 1 were seen on a device; more is not guessed.
                    self.charging = match value {
                        0 => Some(false),
                        1 => Some(true),
                        _ => None,
                    };
                    self.go_on(None);
                } else {
                    self.go_on(None);
                }
            }
            Answer::Asleep => {
                if self.presence == Presence::NoAnswer {
                    self.presence = Presence::Off;
                }
                self.ask_again();
            }
            Answer::Refused | Answer::Unsupported => {
                if !has_battery(self.model) {
                    // It is there: it answered.
                    self.presence = Presence::On;
                }
                self.go_on(None);
            }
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
mod for_now_tests;
#[cfg(test)]
mod lighting_tests;
#[cfg(test)]
mod models_tests;
#[cfg(test)]
mod plain_tests;
#[cfg(test)]
mod profile_tests;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod tests;
