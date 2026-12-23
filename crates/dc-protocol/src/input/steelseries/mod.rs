//! `SteelSeries` mice and keyboards: batteries, and what a few are set to.
//!
//! Every command is output report 0 of 64 bytes on the interface with usage page FFC0; an Apex 3 TKL takes its
//! questions as a feature report of 256 bytes. Which question a model takes
//! and how its answer reads is in [`models`]; what a mouse is set to is in [`settings`]. Nothing is ever saved to a
//! mouse's memory from here.
//!
//! A receiver whose device sleeps sends `40 FF` instead of an answer, and may do so just before the answer, so
//! both are waited for.
//!
//! Layouts and sources: `docs/input-id-audit.md`.

use std::time::Duration;

use super::guard::{Frame, NeverSent, Proof, Purpose, Sent};
use super::{Channel, Conversation, Exchange, Family, Found, Model, Presence};

pub mod models;
pub mod settings;

pub use models::MODELS;
use models::{Layout, Way};

/// The length of the report, without its number.
pub const REPORT: usize = 64;

/// The battery, by a receiver.
const BATTERY: u8 = 0xD2;
/// The battery, by cable, and through the base station of the Rival Pro.
const BATTERY_CABLE: u8 = 0x92;
/// The battery of a Rival 3 Wireless. It takes the argument 1, and its answer has no echo.
const BATTERY_PLAIN: u8 = 0xAA;
/// Whether the receiver reaches its device.
const LINK: u8 = 0xBC;
/// The report rate of a Rival 3 Gen 2, and of an Aerox 3 Wireless Gen 2 by cable.
const RATE: u8 = 0xAB;
/// Changes that of a Rival 3 Gen 2.
const SET_RATE: u8 = 0x2B;
/// The DPI stages of an Aerox 3 Wireless Gen 2 by cable. For a Rival Pro, its report rates.
const STAGES: u8 = 0xAD;
/// The DPI stages of a Rival Pro.
const STAGES_PRO: u8 = 0xB4;
/// The report rate of an Aerox 3 Wireless Gen 2 by its receiver, and the change of it.
const RADIO_RATE: u8 = 0xEB;
const SET_RADIO_RATE: u8 = 0x6B;
/// Its DPI stages, and the change of them.
const RADIO_STAGES: u8 = 0xED;
const SET_RADIO_STAGES: u8 = 0x6D;
/// The DPI stages, report rate and power settings of a Rival 3 Wireless. The answers have no echo.
const PLAIN_STAGES: u8 = 0xA0;
const PLAIN_RATE: u8 = 0x97;
const POWER: u8 = 0xAB;
/// The brightness of an Apex 3 TKL, asked for with a feature report.
const BRIGHTNESS: u8 = 0xA3;
/// Changes it, with an output report.
const SET_BRIGHTNESS: u8 = 0x23;
/// Its highest level.
const LEVELS: u8 = 16;
/// The length of its feature report.
pub const FEATURE: usize = 256;

/// The first two bytes of what a receiver says while its device is not listening.
const ASLEEP: [u8; 2] = [0x40, 0xFF];
/// Bit 7 of the level byte: charging.
const CHARGING: u8 = 0x80;
/// The highest step, 100 percent.
const FULL: u8 = 21;
/// How often a question is asked; each further time only after a silence.
const SENDS: u8 = 3;
/// The most reports read after one question: the maker's app shares the interface.
const READS: u8 = 8;
/// How long after a command its answer is read. A mouse that gets commands faster than this can hang.
const SETTLE: Duration = Duration::from_millis(50);
/// The longest wait for one report. It is also the pause before the next question.
const LIMIT: Duration = Duration::from_millis(500);

const fn proof(url: &'static str, real: bool) -> Proof {
    Proof { url, real }
}

const fn asks(command: u8, name: &'static str, proofs: [Proof; 2]) -> Sent {
    Sent {
        command: command as u16,
        name,
        purpose: Purpose::Ask,
        proofs,
    }
}

const fn changes(command: u8, name: &'static str, read_back: u8, proofs: [Proof; 2]) -> Sent {
    Sent {
        purpose: Purpose::Change {
            read_back: read_back as u16,
        },
        ..asks(command, name, proofs)
    }
}

/// Every command we send. Some have a second meaning on another model.
#[rustfmt::skip]
pub static SENT: &[Sent] = &[
    asks(BATTERY, "battery, by receiver", [
        proof("https://github.com/gort818/aerox3-wireless/blob/aa1020d493bfcb451438a5cd5e00aed249d9bc29/aerox3-wireless.txt#L151", true),
        proof("https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox3_wireless_wireless.py#L7-L34", false),
    ]),
    asks(BATTERY_CABLE, "battery, by cable", [
        proof("https://github.com/GUHPY/OpenGG/blob/620f4b3a5de4f16e48c31a0ee428a2683463df42/docs/protocol.md?plain=1#L25", true),
        proof("https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox3_wireless_wired.py#L165-L171", false),
    ]),
    asks(BATTERY_PLAIN, "battery, Rival 3 Wireless", [
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L239", true),
        proof("https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/rival3_wireless.py#L71-L77", false),
    ]),
    asks(LINK, "whether the receiver reaches its device", [
        proof("https://github.com/GUHPY/OpenGG/blob/620f4b3a5de4f16e48c31a0ee428a2683463df42/docs/protocol.md?plain=1#L11", true),
        proof("https://github.com/milescoviello/steelmc/blob/e957348f3b6a209224a01bd9a6acde4282f95bae/aerox/src/protocol.rs#L90", true),
    ]),
    asks(RATE, "report rate, Rival 3 Gen 2", [
        proof("https://github.com/Ven0m0/steelseriesgg-rs/blob/117e08f1ff758ba71a5423d2728b2e9e9db480e1/src/devices/hid_reports.rs#L2809-L2815", true),
        proof("https://github.com/MrMati/rival_re/blob/4f5a3e125b6cbfebe4e9a0d9196e0a24dca0b9f5/AGENTS.md?plain=1#L26", false),
    ]),
    changes(SET_RATE, "set the report rate, Rival 3 Gen 2", RATE, [
        proof("https://github.com/Ven0m0/steelseriesgg-rs/blob/117e08f1ff758ba71a5423d2728b2e9e9db480e1/src/devices/hid_reports.rs#L2728-L2733", true),
        proof("https://github.com/MrMati/rival_re/blob/4f5a3e125b6cbfebe4e9a0d9196e0a24dca0b9f5/input/decomp.c#L3336-L3342", false),
    ]),
    asks(STAGES, "DPI stages, Aerox 3 Wireless Gen 2 by cable", [
        proof("https://github.com/flozz/rivalcfg/issues/276#issuecomment-7663164931", true),
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L158-L163", false),
    ]),
    asks(STAGES, "report rates, Rival Pro", [
        proof("https://github.com/flozz/rivalcfg/pull/294#issue-6026146568", true),
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L205-L210", false),
    ]),
    asks(STAGES_PRO, "DPI stages, Rival Pro", [
        proof("https://github.com/flozz/rivalcfg/pull/294#issue-6026146568", true),
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L195-L202", false),
    ]),
    asks(RATE, "report rate, Aerox 3 Wireless Gen 2 by cable", [
        proof("https://github.com/ovurrsl/webGG/blob/13441a9aa3d15544cd59d216fbed2c9c90cb8e31/docs/05-PHASE0-WINDOWS-VERIFICATION-PLAN.md?plain=1#L41", true),
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L166-L168", false),
    ]),
    asks(RADIO_RATE, "report rate, Aerox 3 Wireless Gen 2 by receiver", [
        proof("https://github.com/ovurrsl/webGG/blob/13441a9aa3d15544cd59d216fbed2c9c90cb8e31/docs/05-PHASE0-WINDOWS-VERIFICATION-PLAN.md?plain=1#L45", true),
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L166-L168", false),
    ]),
    changes(SET_RADIO_RATE, "set the report rate, Aerox 3 Wireless Gen 2", RADIO_RATE, [
        proof("https://github.com/ovurrsl/webGG/blob/13441a9aa3d15544cd59d216fbed2c9c90cb8e31/docs/05-PHASE0-WINDOWS-VERIFICATION-PLAN.md?plain=1#L45", true),
        proof("https://github.com/milescoviello/steelmc/blob/e957348f3b6a209224a01bd9a6acde4282f95bae/devices/families/extras.json#L1676-L1715", false),
    ]),
    asks(RADIO_STAGES, "DPI stages, Aerox 3 Wireless Gen 2 by receiver", [
        proof("https://github.com/ovurrsl/webGG/blob/13441a9aa3d15544cd59d216fbed2c9c90cb8e31/docs/05-PHASE0-WINDOWS-VERIFICATION-PLAN.md?plain=1#L43", true),
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L158-L163", false),
    ]),
    changes(SET_RADIO_STAGES, "set the DPI stages, Aerox 3 Wireless Gen 2", RADIO_STAGES, [
        proof("https://github.com/ovurrsl/webGG/blob/13441a9aa3d15544cd59d216fbed2c9c90cb8e31/docs/05-PHASE0-WINDOWS-VERIFICATION-PLAN.md?plain=1#L43-L44", true),
        proof("https://github.com/flozz/rivalcfg/issues/276#issuecomment-7663164931", true),
    ]),
    asks(PLAIN_STAGES, "DPI stages, Rival 3 Wireless", [
        proof("https://github.com/ViktorPetrov0605/ssmouse/blob/c515a307ac26e309672bd1be02a3a7ad397653f8/src/protocol.rs#L526-L531", true),
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L240", false),
    ]),
    asks(PLAIN_RATE, "report rate, Rival 3 Wireless", [
        proof("https://github.com/ViktorPetrov0605/ssmouse/blob/c515a307ac26e309672bd1be02a3a7ad397653f8/src/protocol.rs#L532-L533", true),
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L242", false),
    ]),
    asks(POWER, "power settings, Rival 3 Wireless", [
        proof("https://github.com/ViktorPetrov0605/ssmouse/blob/c515a307ac26e309672bd1be02a3a7ad397653f8/src/protocol.rs#L537-L545", true),
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L243", false),
    ]),
    asks(BRIGHTNESS, "brightness, Apex 3 TKL", [
        proof("https://github.com/hex-dump/perihub/blob/b8d47ad7ea0039e21ac43eda7b99e9fbeb8206ed/crates/perihub-core/src/apex/mod.rs#L228-L234", true),
        proof("https://github.com/gorkemgun/apex-3-tkl/blob/2246f1c30e7ba0baf4ef399daff8637cabd432bb/apex3_tkl/updater.py#L53", true),
    ]),
    changes(SET_BRIGHTNESS, "set the brightness, Apex 3 TKL", BRIGHTNESS, [
        proof("https://github.com/hex-dump/perihub/blob/b8d47ad7ea0039e21ac43eda7b99e9fbeb8206ed/crates/perihub-core/src/apex/mod.rs#L154-L157", true),
        proof("https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/a4d6ce27d8c031390cefa133e18d0257e3b898f2/Controllers/SteelSeriesController/SteelSeriesApex8ZoneController/SteelSeriesApex8ZoneController.h#L81-L92", true),
    ]),
];

const fn never(command: u8, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent {
        command: command as u16,
        name,
        why,
    }
}

const SAVES: &str = "it writes the mouse's memory";
const PAIRS: &str = "it can cut the mouse off from its receiver";
const UNNEEDED: &str = "nothing here needs it";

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
    never(
        0xFD,
        "factory reset, Rival Pro",
        "it erases what the person set",
    ),
    never(0x90, "firmware version, by cable", UNNEEDED),
    never(0xD0, "firmware version, by receiver", UNNEEDED),
];

/// The report that starts with `bytes`, with its number in front.
fn packet(bytes: &[u8]) -> Vec<u8> {
    let mut report = vec![0];
    report.extend_from_slice(bytes);
    report.resize(REPORT + 1, 0);
    report
}

/// The question of `command`.
fn question(command: u8) -> Vec<u8> {
    match command {
        BATTERY_PLAIN => packet(&[command, 1]),
        BRIGHTNESS => {
            let mut report = vec![command];
            report.resize(FEATURE, 0);
            report
        }
        _ => packet(&[command]),
    }
}

/// The command of `bytes`, when it is exactly a report we build. Each command is one kind of report: only the
/// brightness is asked for with a feature report, which has no number in front.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    let command = match bytes {
        [BRIGHTNESS, ..] => BRIGHTNESS,
        [0, BRIGHTNESS, ..] => return None,
        [0, command, ..] => *command,
        _ => return None,
    };
    let built = match command {
        SET_RATE | SET_RADIO_RATE | SET_RADIO_STAGES | SET_BRIGHTNESS => settings::rebuilt(bytes)?,
        _ => question(command),
    };
    let listed = SENT.iter().any(|s| s.command == u16::from(command));
    (listed && bytes == built).then_some(u16::from(command))
}

/// Whether `model` has a battery.
#[must_use]
pub fn has_battery(model: &Model) -> bool {
    match models::way(model).layout {
        Layout::NoBattery => false,
        Layout::Steps { .. } | Layout::Status | Layout::Percent => true,
    }
}

/// An answer without its number, 0, when it has one; `None` when it is not one of ours.
fn body(channel: Channel, report: &[u8]) -> Option<&[u8]> {
    match channel {
        Channel::Feature(length)
        | Channel::Both {
            feature: length, ..
        } => (report.len() == length).then_some(report),
        Channel::Interrupt { .. } => match report.split_first() {
            Some((0, body)) if body.len() == REPORT => Some(body),
            Some(_) | None => None,
        },
    }
}

/// What a device said of its battery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Said {
    presence: Presence,
    percent: Option<u8>,
    charging: Option<bool>,
}

impl Said {
    const fn only(presence: Presence) -> Self {
        Self {
            presence,
            percent: None,
            charging: None,
        }
    }

    const fn level(percent: Option<u8>) -> Self {
        Self {
            presence: Presence::On,
            percent,
            charging: None,
        }
    }
}

/// A percentage. 0 is also what an empty answer says, so it is no level.
fn percent(byte: u8) -> Option<u8> {
    (1..=100).contains(&byte).then_some(byte)
}

/// What a level byte in steps of 5 percent says.
fn steps(byte: u8, charging: bool) -> Said {
    let mut said = match byte & !CHARGING {
        // Said to mean off or asleep, so it is not an empty battery.
        0 => return Said::only(Presence::NoAnswer),
        step @ 1..=FULL => Said::level(step.checked_sub(1).and_then(|s| s.checked_mul(5))),
        // Outside the steps: it answered, and its level is not known.
        _ => Said::level(None),
    };
    if charging && said.percent.is_some() {
        said.charging = Some(byte & CHARGING != 0);
    }
    said
}

/// The battery in the answer to `way`; `None` when it is something else.
fn battery(way: &Way, body: &[u8]) -> Option<Said> {
    let echo = body.first() == Some(&way.ask);
    match (way.layout, body) {
        (Layout::Steps { charging }, [_, level, ..]) if echo => Some(steps(*level, charging)),
        (Layout::Status, [_, status, level, ..]) if echo => Some(Said::level(
            percent(*level).filter(|_| *status <= way.highest_status),
        )),
        // Without an echo, only an answer that is nothing but a level is taken for one.
        (Layout::Percent, [level, 0, 0 | 1, rest @ ..]) if rest.iter().all(|b| *b == 0) => {
            percent(*level).map(|p| Said::level(Some(p)))
        }
        (Layout::NoBattery, [_, code, ..]) if echo => {
            settings::says(way.ask, *code).then_some(Said::level(None))
        }
        (Layout::Steps { .. } | Layout::Status | Layout::Percent | Layout::NoBattery, _) => None,
    }
}

/// Asks for the battery; of a mouse without one, whether it is there.
#[derive(Debug)]
pub struct Battery {
    model: &'static Model,
    way: &'static Way,
    /// Whether the receiver must first say that it reaches its device: it may answer for one that is off.
    link: bool,
    sends: u8,
    reads: u8,
    /// Whether the last question is still waited for.
    waiting: bool,
    asleep: bool,
    /// A level without an echo, which a second answer must repeat.
    once: Option<Said>,
    /// Set when the conversation is over.
    end: Option<Said>,
}

impl Battery {
    pub(super) fn new(model: &'static Model) -> Self {
        let way = models::way(model);
        Self {
            model,
            way,
            link: way.link,
            sends: 0,
            reads: 0,
            waiting: false,
            asleep: false,
            once: None,
            end: None,
        }
    }

    /// What is known when no answer comes any more.
    fn without_answer(&self) -> Said {
        Said::only(if self.asleep {
            Presence::Off
        } else {
            Presence::NoAnswer
        })
    }

    /// Takes in one report, when it is an answer.
    fn take(&mut self, body: &[u8]) -> bool {
        if body.starts_with(&ASLEEP) {
            self.asleep = true;
            return false;
        }
        if self.link {
            match body {
                [LINK, 0, ..] => self.end = Some(Said::only(Presence::Off)),
                [LINK, 1, ..] => {
                    (self.link, self.sends, self.waiting) = (false, 0, false);
                }
                _ => return false,
            }
            return true;
        }
        let Some(said) = battery(self.way, body) else {
            return false;
        };
        if self.way.layout == Layout::Percent && self.once != Some(said) && self.sends < SENDS {
            (self.once, self.waiting) = (Some(said), false);
        } else if self.way.layout == Layout::Percent && self.once != Some(said) {
            // No two answers in a row were the same: another program's may be among them.
            self.end = Some(Said::level(None));
        } else {
            self.end = Some(said);
        }
        true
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
        let command = if self.link { LINK } else { self.way.ask };
        let frame = Frame::new(Family::SteelSeries, question(command)).ok()?;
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
        if body(self.model.channel, report).is_some_and(|b| self.take(b)) {
            return;
        }
        if let Channel::Feature(_) | Channel::Both { .. } = self.model.channel {
            // The answer may just not be there yet, and no other report comes: it is asked again.
            self.waiting = false;
            if self.sends >= SENDS {
                self.end = Some(self.without_answer());
            }
            return;
        }
        // Reports that never stop: asking again at once would not leave the mouse a pause.
        if self.reads >= READS {
            self.end = Some(self.without_answer());
        }
    }

    fn found(&self) -> Vec<Found> {
        let said = self.end.unwrap_or(Said::only(Presence::NoAnswer));
        vec![Found {
            slot: 0,
            kind: self.model.kind,
            name: None,
            presence: said.presence,
            percent: said.percent,
            charging: said.charging,
        }]
    }
}

#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod tests;
