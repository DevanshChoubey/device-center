//! The reports of both protocols, and one question at a time.

use std::time::Duration;

use super::{
    BATTERY_V1, BATTERY_V2, CHARGING, CONFIG, IDENTITY_V1, IDENTITY_V2, LINK, MEMORY, ONLINE, READ,
    REPORT, SET_DEBOUNCE, SET_RATE, SET_SLEEP, SET_STAGE, V1, V1_LENGTH, V1_SUM, V2, V2_CLASS,
    V2_LENGTH, V2_PIECE, V2_TABLE, V2_TABLE_LENGTH, WRITE, number,
};
use crate::input::guard::Frame;
use crate::input::{Exchange, Family};

/// How often a question is asked; each further time only after a silence.
const SENDS: u8 = 3;
/// The most reports read after one question: a mouse also says things nobody asked for.
const READS: u8 = 8;
/// How long a mouse gets to take a change before the next report.
const SETTLE: Duration = Duration::from_millis(40);

/// The addresses of the first protocol that may be written, each with its length.
pub(super) fn writable(address: u16, length: usize) -> bool {
    let stage = (0..u16::from(super::STAGES)).any(|i| address == super::AT_STAGES + 4 * i);
    let pair = matches!(
        address,
        super::AT_RATE | super::AT_ACTIVE | super::AT_DEBOUNCE | super::AT_SLEEP
    );
    (stage && length == 4) || (pair && length == 2)
}

/// Whether the bytes, with the check byte at their end, add up as the memory wants them.
pub(super) fn sums(bytes: &[u8]) -> bool {
    bytes.iter().fold(0_u8, |a, b| a.wrapping_add(*b)) == V1_SUM
}

/// `value` and the byte that makes their sum what the memory wants.
pub(super) fn pair(value: u8) -> [u8; 2] {
    [value, V1_SUM.wrapping_sub(value)]
}

/// A question or a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Ask {
    Online,
    Identity,
    Battery,
    Read { address: u16, length: u8 },
    Write { address: u16, data: Vec<u8> },
    Link,
    IdentityAt { behind: bool },
    BatteryAt { behind: bool },
    Charging { behind: bool },
    Config { behind: bool },
    Table { behind: bool, offset: u16 },
    SetRate { behind: bool, code: u8 },
    SetStage { behind: bool, stage: [u8; 10] },
    SetSleep { behind: bool, seconds: u16 },
    SetDebounce { behind: bool, ms: u8 },
}

impl Ask {
    pub(super) fn is_change(&self) -> bool {
        matches!(
            self,
            Self::Write { .. }
                | Self::SetRate { .. }
                | Self::SetStage { .. }
                | Self::SetSleep { .. }
                | Self::SetDebounce { .. }
        )
    }

    /// The report, with its number.
    pub(super) fn bytes(&self) -> Vec<u8> {
        match self {
            Self::Online => first(ONLINE, 0, 0, &[]),
            Self::Identity => first(IDENTITY_V1, 0, 0, &[]),
            Self::Battery => first(BATTERY_V1, 0, 0, &[]),
            Self::Read { address, length } => first(READ, *address, *length, &[]),
            Self::Write { address, data } => {
                let length = u8::try_from(data.len()).unwrap_or(0);
                first(WRITE, *address, length, data)
            }
            Self::Link => second(LINK, false, 3, 1, &[]),
            Self::IdentityAt { behind } => second(IDENTITY_V2, *behind, 8, 6, &[]),
            Self::BatteryAt { behind } => second(BATTERY_V2, *behind, 2, 1, &[]),
            Self::Charging { behind } => second(CHARGING, *behind, 2, 1, &[]),
            Self::Config { behind } => second(CONFIG, *behind, 19, 17, &[]),
            Self::Table { behind, offset } => {
                let [low, high] = (V2_TABLE + offset).to_le_bytes();
                second(MEMORY, *behind, 10, 13, &[low, high, V2_PIECE])
            }
            Self::SetRate { behind, code } => second(SET_RATE, *behind, 3, 1, &[*code]),
            Self::SetStage { behind, stage } => second(SET_STAGE, *behind, 12, 10, stage),
            Self::SetSleep { behind, seconds } => {
                second(SET_SLEEP, *behind, 5, 2, &seconds.to_le_bytes())
            }
            Self::SetDebounce { behind, ms } => second(SET_DEBOUNCE, *behind, 3, 1, &[*ms]),
        }
    }

    /// The bytes of the value in `report`, when it answers this question.
    pub(super) fn value(&self, report: &[u8]) -> Option<Vec<u8>> {
        let asked = self.bytes();
        match asked.len() {
            V1_LENGTH => self.first_value(&asked, report),
            _ => self.second_value(&asked, report),
        }
    }

    fn first_value(&self, asked: &[u8], report: &[u8]) -> Option<Vec<u8>> {
        let whole = report.len() == V1_LENGTH && sums(report);
        let ours = whole && report.get(..2) == asked.get(..2) && report.get(2) == Some(&0);
        let length = usize::from(*report.get(5)?);
        if !ours || length > 10 {
            return None;
        }
        if let Self::Read { length: wanted, .. } = self
            && (report.get(3..5) != asked.get(3..5) || length < usize::from(*wanted))
        {
            return None;
        }
        report.get(6..6 + length).map(<[u8]>::to_vec)
    }

    fn second_value(&self, asked: &[u8], report: &[u8]) -> Option<Vec<u8>> {
        let ours = report.len() == V2_LENGTH
            && report.first() == Some(&REPORT)
            && report.get(1) == Some(&V2_CLASS)
            && report.get(2) == Some(&0)
            && report.get(5..7) == asked.get(6..8);
        if !ours {
            return None;
        }
        let value = report.get(7..)?;
        let Self::Table { offset, .. } = self else {
            return Some(value.to_vec());
        };
        // Its address and length come back before the bytes.
        let [low, high] = (V2_TABLE + offset).to_le_bytes();
        let echo = value.get(..3) == Some(&[low, high, V2_PIECE]);
        (echo && *offset < V2_TABLE_LENGTH)
            .then(|| value.get(3..3 + usize::from(V2_PIECE)).map(<[u8]>::to_vec))
            .flatten()
    }
}

/// A report of the first protocol.
fn first(command: u8, address: u16, length: u8, data: &[u8]) -> Vec<u8> {
    let [high, low] = address.to_be_bytes();
    let mut report = vec![REPORT, command, 0, high, low, length];
    report.extend(data.iter().take(10));
    report.resize(V1_LENGTH - 1, 0);
    let sum = report.iter().fold(0_u8, |a, b| a.wrapping_add(*b));
    report.push(V1_SUM.wrapping_sub(sum));
    report
}

/// A report of the second protocol, to the mouse behind a receiver when `behind`.
fn second(command: u8, behind: bool, parameters: u8, length: u8, data: &[u8]) -> Vec<u8> {
    let mut report = vec![
        REPORT,
        0,
        V2_CLASS,
        parameters,
        0,
        u8::from(behind),
        command,
        length,
    ];
    report.extend_from_slice(data);
    report.resize(V2_LENGTH, 0);
    let sum = report.iter().skip(2).fold(0_u8, |a, b| a.wrapping_add(*b));
    if let Some(checksum) = report.get_mut(1) {
        *checksum = sum;
    }
    report
}

/// The number of the command of `bytes`, when it is exactly a report built here.
pub(crate) fn command_of(bytes: &[u8]) -> Option<u16> {
    let (command, ask) = match bytes.len() {
        V1_LENGTH => (number(V1, *bytes.get(1)?), of_first(bytes)?),
        V2_LENGTH => (number(V2, *bytes.get(6)?), of_second(bytes)?),
        _ => return None,
    };
    (ask.bytes() == bytes).then_some(command)
}

fn of_first(bytes: &[u8]) -> Option<Ask> {
    let address = u16::from_be_bytes([*bytes.get(3)?, *bytes.get(4)?]);
    let length = *bytes.get(5)?;
    Some(match *bytes.get(1)? {
        ONLINE => Ask::Online,
        IDENTITY_V1 => Ask::Identity,
        BATTERY_V1 => Ask::Battery,
        READ => {
            let known = address < 0x100 && (1..=10).contains(&length);
            known.then_some(Ask::Read { address, length })?
        }
        WRITE => {
            let data = bytes.get(6..6 + usize::from(length))?.to_vec();
            let allowed = writable(address, data.len()) && sums(&data);
            allowed.then_some(Ask::Write { address, data })?
        }
        _ => return None,
    })
}

fn of_second(bytes: &[u8]) -> Option<Ask> {
    let behind = match *bytes.get(5)? {
        0 => false,
        1 => true,
        _ => return None,
    };
    let at = |i: usize| bytes.get(i).copied();
    Some(match at(6)? {
        LINK => Ask::Link,
        IDENTITY_V2 => Ask::IdentityAt { behind },
        BATTERY_V2 => Ask::BatteryAt { behind },
        CHARGING => Ask::Charging { behind },
        CONFIG => Ask::Config { behind },
        MEMORY => {
            let address = u16::from_le_bytes([at(8)?, at(9)?]);
            let offset = address.checked_sub(V2_TABLE)?;
            (offset < V2_TABLE_LENGTH).then_some(Ask::Table { behind, offset })?
        }
        SET_RATE => Ask::SetRate {
            behind,
            code: at(8).filter(|c| *c <= 6)?,
        },
        SET_STAGE => {
            let stage: [u8; 10] = bytes.get(8..18)?.try_into().ok()?;
            (stage[0] < super::STAGES).then_some(Ask::SetStage { behind, stage })?
        }
        SET_SLEEP => Ask::SetSleep {
            behind,
            seconds: u16::from_le_bytes([at(8)?, at(9)?]),
        },
        SET_DEBOUNCE => Ask::SetDebounce { behind, ms: at(8)? },
        _ => return None,
    })
}

/// One question or change in progress. It ends by itself.
#[derive(Debug)]
pub(super) struct Pending {
    ask: Ask,
    sends: u8,
    reads: u8,
    sent: bool,
    done: bool,
}

/// What an answer did.
pub(super) enum Heard {
    /// Not the answer: ask `next` again.
    NotYet,
    /// The value.
    Value(Vec<u8>),
    /// No usable answer came.
    Silence,
}

impl Pending {
    pub(super) fn new(ask: Ask) -> Self {
        Self {
            ask,
            sends: 0,
            reads: 0,
            sent: false,
            done: false,
        }
    }

    pub(super) fn ask(&self) -> &Ask {
        &self.ask
    }

    /// `None` when there is nothing more to do, also for a report the guard does not take.
    pub(super) fn next(&mut self) -> Option<Exchange> {
        if self.done {
            return None;
        }
        let change = self.ask.is_change();
        let frame = if self.sent {
            None
        } else {
            self.sends += 1;
            self.reads = 0;
            self.sent = true;
            Some(Frame::new(Family::Atk, self.ask.bytes()).ok()?)
        };
        // A change gets no answer: it is read back afterwards.
        self.done = change;
        Some(Exchange {
            frame,
            wait: if change { SETTLE } else { Duration::ZERO },
            read: !change,
        })
    }

    pub(super) fn answer(&mut self, report: &[u8]) -> Heard {
        if let Some(value) = self.ask.value(report) {
            self.done = true;
            return Heard::Value(value);
        }
        self.reads += 1;
        if report.is_empty() || self.reads >= READS {
            self.sent = false;
            if self.sends >= SENDS {
                self.done = true;
                return Heard::Silence;
            }
        }
        Heard::NotYet
    }
}
