//! The reports of both protocols, and one question at a time.

use std::time::Duration;

use super::{
    AT_ACTIVE, AT_BUTTONS, AT_COLOURS, AT_COUNT, AT_DEBOUNCE, AT_LIFT, AT_LIGHT, AT_MOTION,
    AT_PULSAR_SLEEP, AT_RADIO_SLEEP, AT_RATE, AT_RIPPLE, AT_ROTATION, AT_SENSOR_SLEEP,
    AT_SHORTCUTS, AT_SLEEP, AT_STAGES, AT_STRAIGHT, AT_WIDE_STAGES, BATTERY_V1, BATTERY_V2,
    CHARGING, CONFIG, FIRMWARE_V1, HANDSHAKE, IDENTITY_V1, IDENTITY_V2, LINK, MEMORY, ONLINE,
    PROFILE_V1, PROFILES, RANGE, READ, REPORT, SET_BUTTON, SET_DEBOUNCE, SET_LIFT, SET_MOTION,
    SET_PROFILE, SET_RANGE, SET_RATE, SET_RIPPLE, SET_SLEEP, SET_STAGE, SET_STRAIGHT, STAGES, V1,
    V1_LENGTH, V1_SUM, V2, V2_BUTTONS, V2_CLASS, V2_LENGTH, V2_PIECE, V2_TABLE, V2_TABLE_LENGTH,
    WRITE, number,
};
use crate::input::guard::Frame;
use crate::input::{Exchange, Family};

/// How often a question is asked; each further time only after a silence.
const SENDS: u8 = 3;
/// The most reports read after one question: a mouse also says things nobody asked for.
const READS: u8 = 8;
/// How long a mouse gets to take a change before the next report.
pub(super) const SETTLE: Duration = Duration::from_millis(150);
/// How long it gets to use another profile: `atk-control` waits 180 and 220 ms (`atk_control/controller.py` L1324-L1339).
const TURN: Duration = Duration::from_millis(250);

/// Four bytes that the mouse answers with four others, and four that are 0. Any will do; these were sent to a real one
/// (`OpenMouse-Project/mouse-protocol` `ef29e64d`, `captures/lamzu-maya/receiver-4k-handshake.json`).
const KEY: [u8; 8] = [0x4F, 0x4D, 0x53, 0x01, 0, 0, 0, 0];

/// The places of the buttons that may be written. The first two are the left and right button.
pub(super) const WRITABLE_BUTTONS: std::ops::Range<u8> = 2..6;
/// How many bytes of a shortcut are read and written, in how many pieces.
pub(super) const SHORTCUT: u8 = 20;
const SHORTCUT_PIECE: u16 = 10;

/// Where the bytes of the keys that button `position` presses are.
pub(super) fn shortcut_at(position: u8) -> u16 {
    AT_SHORTCUTS.saturating_add(u16::from(position).saturating_mul(32))
}

/// Whether `data` at `address` of the first protocol's memory may be written: each setting in its own form, with
/// its check byte, and nothing else.
fn writable(address: u16, data: &[u8]) -> bool {
    let pairs = data.chunks(2).all(|p| p.len() == 2 && sums(p));
    let first = data.first().copied().unwrap_or(0);
    let slot = |start: u16, length: u16| {
        let offset = address.checked_sub(start)?;
        let whole = offset.checked_rem(length)? == 0;
        u8::try_from(offset.checked_div(length)?)
            .ok()
            .filter(|_| whole)
    };
    match (address, data.len()) {
        (AT_RATE, 2) => pairs && RATE_CODES.contains(&first),
        (AT_ACTIVE, 2) => pairs && first < STAGES,
        // How many stages, and which one is used: in one report, so that the second is always one of them.
        (AT_COUNT, 4) => {
            let active = data.get(2).copied().unwrap_or(u8::MAX);
            pairs && (1..=STAGES).contains(&first) && active < first
        }
        // Up to 3, or 11 on a sensor with a scale: `settings::view::heights`.
        (AT_LIFT, 2) => pairs && (1..=11).contains(&first),
        (AT_DEBOUNCE, 2) => pairs && first <= 20,
        (AT_SLEEP | AT_RADIO_SLEEP | AT_PULSAR_SLEEP, 2) => pairs && first > 0,
        (AT_STRAIGHT | AT_MOTION | AT_RIPPLE, 2) => pairs && first <= 1,
        (AT_SENSOR_SLEEP, 4) => pairs && first == 1 && data.get(2) != Some(&0),
        // The same two with the mode behind them, of which 3 is only known by its number.
        (AT_SENSOR_SLEEP, 6) => pairs && first <= 1 && data.get(4).is_some_and(|m| *m <= 2),
        // Turned by some degrees and on, or by none and off.
        (AT_ROTATION, 4) => {
            let degrees = first.cast_signed();
            let on = u8::from(degrees != 0);
            pairs && ANGLES.contains(&degrees) && data.get(2) == Some(&on)
        }
        // Off, as the maker's app writes it: no effect, and perhaps no brightness, both without a check byte.
        (AT_LIGHT, 8) => {
            let empty = |p: &[u8]| p == [0, 0];
            let off = data.starts_with(&[0, 0]) && data.ends_with(&pair(0));
            pairs || (off && data.chunks(2).all(|p| sums(p) || empty(p)))
        }
        // Two colours at once, as the maker's app writes them.
        (_, 8) if slot(AT_COLOURS, 8).is_some_and(|n| n < STAGES / 2) => data.chunks(4).all(sums),
        (_, 4) if slot(AT_STAGES, 4).is_some_and(|n| n < STAGES) => sums(data),
        (_, 4) if slot(AT_BUTTONS, 4).is_some_and(|n| WRITABLE_BUTTONS.contains(&n)) => {
            sums(data) && first <= 0x0C
        }
        (_, 6) if slot(AT_WIDE_STAGES, 6).is_some_and(|n| n < STAGES) => sums(data),
        (_, 1..=10) => WRITABLE_BUTTONS.into_iter().any(|n| {
            let start = shortcut_at(n);
            address == start && (1..=6).contains(&first)
                || address == start.saturating_add(SHORTCUT_PIECE)
        }),
        _ => false,
    }
}

/// How far the sensor can be turned: ATK HUB (`Konzumik/vxe-ctl` a3aeeb6d, `ref/PROTOCOL.md`, byte 189).
pub(super) const ANGLES: std::ops::RangeInclusive<i8> = -30..=30;

/// The codes of the polling rates in the first protocol.
const RATE_CODES: [u8; 7] = [0x08, 0x04, 0x02, 0x01, 0x10, 0x20, 0x40];

/// Whether the bytes, with the check byte at their end, add up as the memory wants them.
pub(super) fn sums(bytes: &[u8]) -> bool {
    bytes.iter().fold(0_u8, |a, b| a.wrapping_add(*b)) == V1_SUM
}

/// The byte that makes `bytes` add up.
pub(super) fn check(bytes: &[u8]) -> u8 {
    let sum = bytes.iter().fold(0_u8, |a, b| a.wrapping_add(*b));
    V1_SUM.wrapping_sub(sum)
}

/// `value` and its check byte.
pub(super) fn pair(value: u8) -> [u8; 2] {
    [value, check(&[value])]
}

/// The value at `at`, when its check byte is right: a setting the mouse does not have is `FF FF` there.
pub(super) fn unpair(bytes: &[u8], at: usize) -> Option<u8> {
    let both = bytes.get(at..at.checked_add(2)?)?;
    sums(both).then(|| both.first().copied()).flatten()
}

/// A question or a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Ask {
    Online,
    /// Which mouse of Lamzu or Pulsar it is.
    Handshake,
    Identity,
    Battery,
    /// Which of its stored profiles the mouse uses.
    Profile,
    /// Only to keep what was changed: `keep.rs`.
    SetProfile {
        to: u8,
    },
    Firmware,
    /// Whether its radio reaches further.
    Range,
    SetRange {
        on: bool,
    },
    Read {
        address: u16,
        length: u8,
    },
    Write {
        address: u16,
        data: Vec<u8>,
    },
    Link,
    IdentityAt {
        behind: bool,
    },
    BatteryAt {
        behind: bool,
    },
    Charging {
        behind: bool,
    },
    Config {
        behind: bool,
    },
    /// Ten bytes of the second protocol's memory: of the stages or the buttons.
    Memory {
        behind: bool,
        address: u16,
    },
    SetRate {
        behind: bool,
        code: u8,
    },
    SetStage {
        behind: bool,
        stage: [u8; 10],
    },
    /// The byte before the height, as it was read, and the height less one.
    SetLift {
        behind: bool,
        lift: [u8; 2],
    },
    SetStraight {
        behind: bool,
        on: bool,
    },
    SetMotion {
        behind: bool,
        on: bool,
    },
    SetRipple {
        behind: bool,
        on: bool,
    },
    SetSleep {
        behind: bool,
        seconds: u16,
    },
    SetDebounce {
        behind: bool,
        ms: u8,
    },
    /// Which button, what kind of thing it does, and three bytes about it.
    SetButton {
        behind: bool,
        button: [u8; 5],
    },
}

impl Ask {
    pub(super) fn is_change(&self) -> bool {
        match self {
            Self::Write { .. }
            | Self::SetProfile { .. }
            | Self::SetRange { .. }
            | Self::SetRate { .. }
            | Self::SetStage { .. }
            | Self::SetLift { .. }
            | Self::SetStraight { .. }
            | Self::SetMotion { .. }
            | Self::SetRipple { .. }
            | Self::SetSleep { .. }
            | Self::SetDebounce { .. }
            | Self::SetButton { .. } => true,
            Self::Online
            | Self::Handshake
            | Self::Identity
            | Self::Battery
            | Self::Profile
            | Self::Firmware
            | Self::Range
            | Self::Read { .. }
            | Self::Link
            | Self::IdentityAt { .. }
            | Self::BatteryAt { .. }
            | Self::Charging { .. }
            | Self::Config { .. }
            | Self::Memory { .. } => false,
        }
    }

    /// The report, with its number.
    pub(super) fn bytes(&self) -> Vec<u8> {
        match self {
            Self::Online => first(ONLINE, 0, 0, &[]),
            Self::Handshake => first(HANDSHAKE, 0, 8, &KEY),
            Self::Identity => first(IDENTITY_V1, 0, 0, &[]),
            Self::Battery => first(BATTERY_V1, 0, 0, &[]),
            Self::Profile => first(PROFILE_V1, 0, 0, &[]),
            Self::SetProfile { to } => first(SET_PROFILE, 0, 1, &[*to]),
            Self::Firmware => first(FIRMWARE_V1, 0, 0, &[]),
            Self::Range => first(RANGE, 0, 0, &[]),
            Self::SetRange { on } => first(SET_RANGE, 0, 10, &[u8::from(*on)]),
            Self::Read { address, length } => first(READ, *address, *length, &[]),
            Self::Write { address, data } => {
                let length = u8::try_from(data.len()).unwrap_or(0);
                first(WRITE, *address, length, data)
            }
            Self::Link => second(LINK, false, (3, 1), &[]),
            Self::IdentityAt { behind } => second(IDENTITY_V2, *behind, (8, 6), &[]),
            Self::BatteryAt { behind } => second(BATTERY_V2, *behind, (2, 1), &[]),
            Self::Charging { behind } => second(CHARGING, *behind, (2, 1), &[]),
            Self::Config { behind } => second(CONFIG, *behind, (19, 17), &[]),
            Self::Memory { behind, address } => {
                let [low, high] = address.to_le_bytes();
                second(MEMORY, *behind, (10, 13), &[low, high, V2_PIECE])
            }
            Self::SetRate { behind, code } => second(SET_RATE, *behind, (3, 1), &[*code]),
            Self::SetStage { behind, stage } => second(SET_STAGE, *behind, (12, 10), stage),
            Self::SetLift { behind, lift } => second(SET_LIFT, *behind, (4, 2), lift),
            Self::SetStraight { behind, on } => {
                second(SET_STRAIGHT, *behind, (3, 1), &[u8::from(*on)])
            }
            Self::SetMotion { behind, on } => second(SET_MOTION, *behind, (3, 1), &[u8::from(*on)]),
            Self::SetRipple { behind, on } => second(SET_RIPPLE, *behind, (3, 1), &[u8::from(*on)]),
            Self::SetSleep { behind, seconds } => {
                second(SET_SLEEP, *behind, (5, 2), &seconds.to_le_bytes())
            }
            Self::SetDebounce { behind, ms } => second(SET_DEBOUNCE, *behind, (3, 1), &[*ms]),
            Self::SetButton { behind, button } => second(SET_BUTTON, *behind, (8, 5), button),
        }
    }

    /// What `report` says to this question.
    fn reply(&self, report: &[u8]) -> Reply {
        let asked = self.bytes();
        match asked.len() {
            V1_LENGTH => self.first_reply(&asked, report),
            _ => self.second_reply(&asked, report),
        }
        .unwrap_or(Reply::Other)
    }

    fn first_reply(&self, asked: &[u8], report: &[u8]) -> Option<Reply> {
        let ours = report.len() == V1_LENGTH && sums(report) && report.get(..2) == asked.get(..2);
        let reads = matches!(self, Self::Read { .. });
        if !ours || (reads && report.get(3..5) != asked.get(3..5)) {
            return None;
        }
        if report.get(2) != Some(&0) {
            return Some(Reply::Refused);
        }
        let length = usize::from(*report.get(5)?);
        let wanted = if let Self::Read { length, .. } = self {
            usize::from(*length)
        } else {
            1
        };
        if length > 10 || length < wanted {
            return None;
        }
        report.get(6..6 + length).map(|v| Reply::Value(v.to_vec()))
    }

    fn second_reply(&self, asked: &[u8], report: &[u8]) -> Option<Reply> {
        let ours = report.len() == V2_LENGTH
            && report.first() == Some(&REPORT)
            && report.get(1) == Some(&V2_CLASS)
            && report.get(5..7) == asked.get(6..8);
        if !ours {
            return None;
        }
        match report.get(2)? {
            0 => {}
            0xFF => return Some(Reply::Refused),
            _ => return None,
        }
        let value = report.get(7..)?;
        let Self::Memory { address, .. } = self else {
            return Some(Reply::Value(value.to_vec()));
        };
        // Its address and length come back before the bytes: a late answer about another place is not this one.
        let [low, high] = address.to_le_bytes();
        let bytes = value.strip_prefix(&[low, high, V2_PIECE])?;
        let bytes = bytes.get(..usize::from(V2_PIECE))?;
        Some(Reply::Value(bytes.to_vec()))
    }
}

/// What one report is to a question.
enum Reply {
    /// Its value.
    Value(Vec<u8>),
    /// The mouse does not have that, or not now.
    Refused,
    /// Something else.
    Other,
}

/// A report of the first protocol.
fn first(command: u8, address: u16, length: u8, data: &[u8]) -> Vec<u8> {
    let [high, low] = address.to_be_bytes();
    let mut report = vec![REPORT, command, 0, high, low, length];
    report.extend(data.iter().take(10));
    report.resize(V1_LENGTH - 1, 0);
    report.push(check(&report));
    report
}

/// A report of the second protocol, to the mouse behind a receiver when `behind`. `lengths` are the two that the
/// command has.
fn second(command: u8, behind: bool, lengths: (u8, u8), data: &[u8]) -> Vec<u8> {
    let (parameters, length) = lengths;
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

/// Whether `report` answers the question `asked`: the same command and place, the right length and checksum. For the program that
/// lets nothing else through (`dc-mouse-helper`).
#[must_use]
pub fn is_answer(asked: &[u8], report: &[u8]) -> bool {
    let ask = match asked.len() {
        V1_LENGTH => of_first(asked),
        V2_LENGTH => of_second(asked),
        _ => None,
    };
    ask.is_some_and(|ask| !matches!(ask.reply(report), Reply::Other))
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
        HANDSHAKE => Ask::Handshake,
        IDENTITY_V1 => Ask::Identity,
        BATTERY_V1 => Ask::Battery,
        PROFILE_V1 => Ask::Profile,
        SET_PROFILE => Ask::SetProfile {
            to: Some(*bytes.get(6)?).filter(|to| *to < PROFILES)?,
        },
        FIRMWARE_V1 => Ask::Firmware,
        RANGE => Ask::Range,
        SET_RANGE => Ask::SetRange {
            on: *bytes.get(6)? == 1,
        },
        READ => {
            let known = readable(address, length);
            known.then_some(Ask::Read { address, length })?
        }
        WRITE => {
            let data = bytes.get(6..6 + usize::from(length.min(10)))?.to_vec();
            writable(address, &data).then_some(Ask::Write { address, data })?
        }
        _ => return None,
    })
}

/// Whether these bytes of the first protocol's memory are asked for: the settings, the shortcuts and the stages.
fn readable(address: u16, length: u8) -> bool {
    let end = address.saturating_add(length.into());
    let within = |start: u16, bytes: u16| address >= start && end <= start.saturating_add(bytes);
    let shortcut = WRITABLE_BUTTONS
        .into_iter()
        .any(|n| within(shortcut_at(n), SHORTCUT.into()));
    (1..=10).contains(&length) && (within(0, 0xC1) || shortcut || within(AT_WIDE_STAGES, 48))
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
            let of_stages = |a: u16| a.checked_sub(V2_TABLE).is_some_and(|o| o < V2_TABLE_LENGTH);
            let known = of_stages(address) || (V2_BUTTONS..V2_BUTTONS + 30).contains(&address);
            known.then_some(Ask::Memory { behind, address })?
        }
        SET_RATE => Ask::SetRate {
            behind,
            code: at(8).filter(|c| *c <= 6)?,
        },
        SET_STAGE => {
            let stage: [u8; 10] = bytes.get(8..18)?.try_into().ok()?;
            (stage[0] < STAGES && stage[9] <= 1).then_some(Ask::SetStage { behind, stage })?
        }
        SET_LIFT => Ask::SetLift {
            behind,
            lift: [at(8)?, at(9).filter(|h| *h <= 10)?],
        },
        SET_STRAIGHT => Ask::SetStraight {
            behind,
            on: at(8)? == 1,
        },
        SET_MOTION => Ask::SetMotion {
            behind,
            on: at(8)? == 1,
        },
        SET_RIPPLE => Ask::SetRipple {
            behind,
            on: at(8)? == 1,
        },
        SET_SLEEP => Ask::SetSleep {
            behind,
            seconds: Some(u16::from_le_bytes([at(8)?, at(9)?])).filter(|s| *s > 0)?,
        },
        SET_DEBOUNCE => Ask::SetDebounce {
            behind,
            ms: at(8).filter(|ms| *ms <= 20)?,
        },
        SET_BUTTON => {
            let button: [u8; 5] = bytes.get(8..13)?.try_into().ok()?;
            let kind = matches!(button[1], 1..=5 | 10..=21 | 255);
            let ours = WRITABLE_BUTTONS.contains(&button[0]) && kind;
            ours.then_some(Ask::SetButton { behind, button })?
        }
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
    /// The mouse answered that it does not have this.
    Refused,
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
            self.sends = self.sends.saturating_add(1);
            self.reads = 0;
            self.sent = true;
            Some(Frame::new(Family::Atk, self.ask.bytes()).ok()?)
        };
        // Nothing counts but what is read back afterwards, so the answer to a change is not waited for.
        self.done = change;
        Some(Exchange {
            frame,
            wait: if matches!(self.ask, Ask::SetProfile { .. }) {
                TURN
            } else if change {
                SETTLE
            } else {
                Duration::ZERO
            },
            read: !change,
        })
    }

    pub(super) fn answer(&mut self, report: &[u8]) -> Heard {
        match self.ask.reply(report) {
            Reply::Value(value) => {
                self.done = true;
                return Heard::Value(value);
            }
            Reply::Refused => {
                self.done = true;
                return Heard::Refused;
            }
            Reply::Other => {}
        }
        self.reads = self.reads.saturating_add(1);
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
