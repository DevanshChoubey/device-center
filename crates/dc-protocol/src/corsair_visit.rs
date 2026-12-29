//! A short visit in Corsair's "software mode", for one change on two devices.
//!
//! These two refuse a change in their own mode (mode 1). The visit asks for the mode and the old value, switches to mode 2, makes the one
//! change, switches back to mode 1, and only then reads the value again. **The owner allowed it for these two and nothing else**: "Allow for
//! these two" (2026-12-29, asked and told by the coordinator). Every other Corsair id refuses mode 2, here and in the guards of
//! [`crate::input`] and [`crate::headsets`].
//!
//! | Device | Settings | Seen on a real one |
//! |---|---|---|
//! | Ironclaw RGB Wireless by its cable, 1B4C | brightness, stage in use | `OpenMouse` mouse-protocol ef29e64 |
//! | Virtuoso RGB Wireless XT, its receiver 0A64 | sidetone, timer, brightness | `HeadsetControl` 17fc34f |
//!
//! [`Visit`] says what to do next and does nothing by itself. Before mode 2 it wants a note on disk ([`Step::Note`]); it lets go of the note
//! ([`Step::Forget`]) only when the device itself says mode 1. Whatever goes wrong after mode 2 leads to the way back.
//!
//! **Not on the mouse:** the polling rate, because a change makes it leave USB in the middle of the visit, and lift-off, whose numbers nobody
//! has explained on this model (the same README).

use std::time::Duration;

use crate::wire::{Basis, Source};

/// Corsair's vendor id.
const CORSAIR: u16 = 0x1B1C;
/// The length of a report without its number.
const REPORT: usize = 64;
const SET: u8 = 0x01;
const GET: u8 = 0x02;
const MODE: u8 = 0x03;
/// Its own mode.
const OWN: u32 = 1;
/// The mode in which a program has it.
const TAKEN: u32 = 2;

/// The two devices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Device {
    /// The Ironclaw RGB Wireless by its cable.
    Ironclaw,
    /// The Virtuoso RGB Wireless XT, through its receiver.
    VirtuosoXt,
}

/// Which of the two has these USB ids; `None` for every other device.
#[must_use]
pub const fn device(vendor: u16, product: u16) -> Option<Device> {
    match (vendor, product) {
        (CORSAIR, 0x1B4C) => Some(Device::Ironclaw),
        (CORSAIR, 0x0A64) => Some(Device::VirtuosoXt),
        _ => None,
    }
}

/// One change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Change {
    /// How bright its lights are, in percent.
    Brightness(u8),
    /// The stage in use, counted from 0; one of those the mouse says are on.
    Stage(u8),
    /// How loud you hear your own voice, 0 to 100; 0 is off.
    Sidetone(u8),
    /// Minutes until the headset switches itself off, up to 90; 0 is never.
    PowerOff(u8),
}

/// A number the device keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Property {
    /// In tenths of a percent.
    Brightness,
    /// Counted from 0.
    Stage,
    /// Which stages are on, one bit each.
    Stages,
    /// Whether sidetone is on.
    SidetoneOn,
    /// Its level, 0 to 1000.
    SidetoneLevel,
    /// Whether the timer is on.
    TimerOn,
    /// Its time in milliseconds.
    Timer,
}

impl Property {
    const fn number(self) -> u8 {
        match self {
            Self::Brightness => 0x02,
            Self::Stage => 0x4F,
            Self::Stages => 0x1F,
            Self::SidetoneOn => 0x46,
            Self::SidetoneLevel => 0x47,
            Self::TimerOn => 0x0D,
            Self::Timer => 0x0E,
        }
    }
}

/// One entry of the list of what is sent.
#[derive(Debug, Clone, Copy)]
pub struct Sent {
    /// The device.
    pub device: Device,
    /// The number; `None` is the mode.
    pub property: Option<Property>,
    /// Whether it is also changed.
    pub changes: bool,
    /// What it rests on.
    pub basis: Basis,
}

macro_rules! seen {
    ($number:literal, $name:literal, $url:expr) => {
        Basis::Seen(Source::Command {
            name: $name,
            id: $number,
            url: $url,
            date: "2026-12-29",
        })
    };
}
macro_rules! ironclaw {
    () => {
        "https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/captures/corsair-ironclaw-rgb-wireless/README.md?plain=1#L29-L45"
    };
}
macro_rules! virtuoso {
    ($at:literal) => {
        concat!(
            "https://github.com/Sapd/HeadsetControl/blob/17fc34ffe23904e6396646e036d8133670608d3e/lib/devices/corsair_virtuoso_xt.hpp",
            $at
        )
    };
}

const fn sent(device: Device, property: Option<Property>, changes: bool, basis: Basis) -> Sent {
    Sent {
        device,
        property,
        changes,
        basis,
    }
}
/// Everything that goes to the two.
#[rustfmt::skip]
pub static SENT: &[Sent] = &[
    sent(Device::Ironclaw, None, true, seen!(0x03, "mode", ironclaw!())),
    sent(Device::Ironclaw, Some(Property::Brightness), true, seen!(0x02, "brightness", ironclaw!())),
    sent(Device::Ironclaw, Some(Property::Stage), true, seen!(0x4F, "active DPI stage", ironclaw!())),
    // Only asked. Its bits: `src/corsair/bragi.ts` there, `dpiMask`; the number is in the settings that iCUE wrote to this mouse.
    sent(Device::Ironclaw, Some(Property::Stages), false, seen!(0x1F, "stages that are on", "https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/captures/corsair-ironclaw-rgb-wireless/wired-dpi-save.hex")),
    sent(Device::VirtuosoXt, None, true, seen!(0x03, "mode", virtuoso!("#L327-L361"))),
    sent(Device::VirtuosoXt, Some(Property::Brightness), true, seen!(0x02, "brightness", virtuoso!("#L235-L265"))),
    sent(Device::VirtuosoXt, Some(Property::SidetoneOn), true, seen!(0x46, "sidetone, on or off", virtuoso!("#L142-L190"))),
    sent(Device::VirtuosoXt, Some(Property::SidetoneLevel), true, seen!(0x47, "sidetone, level", virtuoso!("#L142-L190"))),
    sent(Device::VirtuosoXt, Some(Property::TimerOn), true, seen!(0x0D, "timer, on or off", virtuoso!("#L192-L233"))),
    sent(Device::VirtuosoXt, Some(Property::Timer), true, seen!(0x0E, "timer, milliseconds", virtuoso!("#L192-L233"))),
];

/// Why a report was not made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    /// The device does not have this setting here.
    #[error("this device does not take this change")]
    NotHere,
    /// It cannot have this value.
    #[error("this is no value for this setting")]
    Value,
}

/// A report, with its number first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame(Vec<u8>);

impl Frame {
    /// Its bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

fn frame(device: Device, command: u8, number: u8, value: u32) -> Frame {
    let head = match device {
        // Report 0; the device at the end of the cable.
        Device::Ironclaw => [0x00, 0x08],
        // Report 2; the headset behind the receiver.
        Device::VirtuosoXt => [0x02, 0x09],
    };
    let mut bytes = [&head[..], &[command, number, 0], &value.to_le_bytes()].concat();
    // The number of the second one is one of its 64 bytes.
    let length = match device {
        Device::Ironclaw => REPORT.saturating_add(1),
        Device::VirtuosoXt => REPORT,
    };
    bytes.resize(length, 0);
    Frame(bytes)
}

/// Asks for a number.
///
/// # Errors
/// [`Refused`] when it is not on [`SENT`] for this device.
pub fn question(device: Device, property: Property) -> Result<Frame, Refused> {
    let listed = |s: &&Sent| s.device == device && s.property == Some(property);
    SENT.iter().find(listed).ok_or(Refused::NotHere)?;
    Ok(frame(device, GET, property.number(), 0))
}

/// Asks for the mode. It changes nothing.
#[must_use]
pub fn ask_mode(device: Device) -> Frame {
    frame(device, GET, MODE, 0)
}

/// Switches the device back to its own mode. This alone may be sent without a visit: it is what is owed after one that was cut off.
#[must_use]
pub fn way_back(device: Device) -> Frame {
    frame(device, SET, MODE, OWN)
}

/// Every number a change sets, with its value. A level goes with "on"; nothing but "off" goes with 0.
fn parts(device: Device, change: Change) -> Result<Vec<(Property, u32)>, Refused> {
    let upto = |value: u8, most: u8| {
        (value <= most)
            .then_some(u32::from(value))
            .ok_or(Refused::Value)
    };
    let two = |on, level, value: u32, unit: u32| {
        let mut all = vec![(on, u32::from(value > 0))];
        if value > 0 {
            all.push((level, value.saturating_mul(unit)));
        }
        all
    };
    let all = match change {
        Change::Brightness(percent) => {
            vec![(Property::Brightness, upto(percent, 100)?.saturating_mul(10))]
        }
        Change::Stage(stage) => vec![(Property::Stage, upto(stage, 4)?)],
        Change::Sidetone(level) => two(
            Property::SidetoneOn,
            Property::SidetoneLevel,
            upto(level, 100)?,
            10,
        ),
        Change::PowerOff(minutes) => two(
            Property::TimerOn,
            Property::Timer,
            upto(minutes, 90)?,
            60_000,
        ),
    };
    let takes = |p: Property| {
        SENT.iter()
            .any(|s| s.device == device && s.property == Some(p) && s.changes)
    };
    if all.iter().all(|(p, _)| takes(*p)) {
        Ok(all)
    } else {
        Err(Refused::NotHere)
    }
}

/// What an input report says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    /// The value of a number.
    Value(u32),
    /// The change was taken.
    Taken,
    /// It refused, or does not have it.
    Refused,
}

/// Reads an input report. `None` for one that is not from the device itself, such as the volume wheel, or an answer of the receiver. An answer
/// does not name its number.
#[must_use]
pub fn reply(device: Device, report: &[u8]) -> Option<Reply> {
    let head = match device {
        Device::Ironclaw => [0x00, 0x00],
        Device::VirtuosoXt => [0x01, 0x01],
    };
    let [first, from, command, status, value @ ..] = report else {
        return None;
    };
    if [*first, *from] != head {
        return None;
    }
    match (*command, *status) {
        (GET, 0) => Some(Reply::Value(u32::from_le_bytes(*value.first_chunk()?))),
        (SET, 0) => Some(Reply::Taken),
        (GET | SET, _) => Some(Reply::Refused),
        _ => None,
    }
}

/// How a visit ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The device has the new value, read in its own mode.
    Confirmed,
    /// It is back in its own mode and has another value, or did not say.
    NotConfirmed,
    /// Nothing was sent: it did not say its mode or its old value.
    NoAnswer,
    /// Nothing was sent: another program has it.
    AnotherProgram,
    /// Nothing was sent: the note could not be saved.
    NoNote,
    /// Only the way back was asked for, and it is back in its own mode.
    Back,
    /// It never said that it is back in its own mode. The note stays.
    Owed,
}

/// What is to be done next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Send this and give back what comes, with [`Visit::heard`], or [`Visit::silence`] when nothing comes in time.
    Send(Frame),
    /// Write to disk that the way back is owed, and say with [`Visit::noted`] whether that worked.
    Note,
    /// The device said that it is in its own mode: the note can go. Then go on with [`Visit::forgotten`].
    Forget,
    /// It is over.
    End(End),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum At {
    Mode,
    Old(usize),
    Note,
    Take,
    Set(usize),
    Back,
    IsBack,
    Forget,
    Now(usize),
    Over(End),
}

/// How often the way back is sent within a visit.
const TRIES: u8 = 3;
/// The longest wait for one answer. Those of the mouse came within 10 ms (`OpenMouse` mouse-protocol ef29e64, `bragi-hid.ts` L28).
pub const ANSWER: Duration = Duration::from_millis(500);
/// How long a visit may take before [`Visit::hurry`] sends it on the way back. That one takes at most three times two waits more.
pub const LIMIT: Duration = Duration::from_secs(3);

/// One change, from the first question to the last.
#[derive(Debug)]
pub struct Visit {
    device: Device,
    parts: Vec<(Property, u32)>,
    old: Vec<(Property, u32)>,
    now: Vec<(Property, u32)>,
    at: At,
    last: Option<u32>,
    tries: u8,
}

impl Visit {
    /// A visit for this one change.
    ///
    /// # Errors
    /// [`Refused`] when the device does not take it.
    pub fn new(device: Device, change: Change) -> Result<Self, Refused> {
        Ok(Self {
            device,
            parts: parts(device, change)?,
            old: Vec::new(),
            now: Vec::new(),
            at: At::Mode,
            last: None,
            tries: 0,
        })
    }

    /// Only the way back, for a device that is still owed it. The mode is asked first: another device of the same model may be there, and one that is
    /// in its own mode is sent nothing. After silence the way back is sent all the same. It ends with [`End::Back`] or [`End::Owed`].
    #[must_use]
    pub const fn way_back(device: Device) -> Self {
        Self {
            device,
            parts: Vec::new(),
            old: Vec::new(),
            now: Vec::new(),
            at: At::IsBack,
            last: None,
            tries: 0,
        }
    }

    /// What each number was before the change.
    #[must_use]
    pub fn old(&self) -> &[(Property, u32)] {
        &self.old
    }

    /// What each number is after the change, as far as the device said it in its own mode.
    #[must_use]
    pub fn now(&self) -> &[(Property, u32)] {
        &self.now
    }

    /// Whether mode 2 may have reached the device and it has not said since that it is back.
    #[must_use]
    pub const fn owes(&self) -> bool {
        matches!(
            self.at,
            At::Take | At::Set(_) | At::Back | At::IsBack | At::Over(End::Owed)
        )
    }

    /// What is to be done now.
    #[must_use]
    pub fn step(&self) -> Step {
        let ask = |n: usize| {
            let part = self.parts.get(n);
            part.map_or(Step::End(End::NotConfirmed), |(p, _)| {
                Step::Send(frame(self.device, GET, p.number(), 0))
            })
        };
        match self.at {
            At::Mode | At::IsBack => Step::Send(ask_mode(self.device)),
            At::Old(n) | At::Now(n) => ask(n),
            At::Note => Step::Note,
            At::Take => Step::Send(frame(self.device, SET, MODE, TAKEN)),
            At::Set(n) => self.parts.get(n).map_or_else(
                || Step::Send(way_back(self.device)),
                |(p, value)| Step::Send(frame(self.device, SET, p.number(), *value)),
            ),
            At::Back => Step::Send(way_back(self.device)),
            At::Forget => Step::Forget,
            At::Over(end) => Step::End(end),
        }
    }

    fn go(&mut self, at: At) {
        (self.at, self.last) = (at, None);
    }

    /// The value, once it was said twice: an answer does not name its number, and a late one could be of another question.
    fn twice(&mut self, value: u32) -> Option<u32> {
        let same = self.last == Some(value);
        self.last = Some(value);
        same.then_some(value)
    }

    /// Takes in a report. Returns whether it was an answer to the last step; after any other one goes on waiting.
    pub fn heard(&mut self, report: &[u8]) -> bool {
        let Some(reply) = reply(self.device, report) else {
            return false;
        };
        let asks = matches!(self.at, At::Mode | At::Old(_) | At::IsBack | At::Now(_));
        let changes = matches!(self.at, At::Take | At::Set(_) | At::Back);
        match reply {
            Reply::Value(value) if asks => {
                if let Some(value) = self.twice(value) {
                    self.said(value);
                }
                true
            }
            Reply::Taken if changes => {
                self.took();
                true
            }
            Reply::Refused if asks || changes => {
                self.silence();
                true
            }
            Reply::Value(_) | Reply::Taken | Reply::Refused => false,
        }
    }

    fn said(&mut self, value: u32) {
        match self.at {
            At::Mode if value == OWN => self.go(At::Old(0)),
            At::Mode => self.go(At::Over(if value == TAKEN {
                End::AnotherProgram
            } else {
                End::NoAnswer
            })),
            At::Old(n) => {
                if let Some((property, _)) = self.parts.get(n) {
                    self.old.push((*property, value));
                }
                let next = n.saturating_add(1);
                self.go(if next < self.parts.len() {
                    At::Old(next)
                } else {
                    At::Note
                });
            }
            At::IsBack if value == OWN => self.go(At::Forget),
            At::IsBack => self.again(),
            At::Now(n) => {
                if let Some((property, _)) = self.parts.get(n) {
                    self.now.push((*property, value));
                }
                let as_asked = self.parts.get(n).is_some_and(|(_, v)| *v == value);
                let next = n.saturating_add(1);
                self.go(match (as_asked, next < self.parts.len()) {
                    (true, true) => At::Now(next),
                    (true, false) => At::Over(End::Confirmed),
                    (false, _) => At::Over(End::NotConfirmed),
                });
            }
            At::Note | At::Take | At::Set(_) | At::Back | At::Forget | At::Over(_) => {}
        }
    }

    fn took(&mut self) {
        match self.at {
            At::Take => self.go(At::Set(0)),
            At::Set(n) => {
                let next = n.saturating_add(1);
                self.go(if next < self.parts.len() {
                    At::Set(next)
                } else {
                    At::Back
                });
            }
            At::Back => self.look(),
            At::Mode
            | At::Old(_)
            | At::Note
            | At::IsBack
            | At::Forget
            | At::Now(_)
            | At::Over(_) => {}
        }
    }

    /// The way back was sent: is it back?
    fn look(&mut self) {
        self.tries = self.tries.saturating_add(1);
        self.go(At::IsBack);
    }

    /// It is not known to be back.
    fn again(&mut self) {
        self.go(if self.tries < TRIES {
            At::Back
        } else {
            At::Over(End::Owed)
        });
    }

    /// Nothing came in time, or the device refused.
    pub fn silence(&mut self) {
        match self.at {
            At::Mode | At::Old(_) => self.go(At::Over(End::NoAnswer)),
            // It may have reached the device all the same.
            At::Take | At::Set(_) => self.go(At::Back),
            // Whether it is back is asked in any case.
            At::Back => self.look(),
            At::IsBack => self.again(),
            At::Now(_) => self.go(At::Over(End::NotConfirmed)),
            At::Note | At::Forget | At::Over(_) => {}
        }
    }

    /// The visit takes too long, or the app closes: straight to the way back, or to the end when nothing is owed.
    pub fn hurry(&mut self) {
        match self.at {
            At::Mode | At::Old(_) | At::Note => self.go(At::Over(End::NoAnswer)),
            At::Take | At::Set(_) => self.go(At::Back),
            At::Now(_) => self.go(At::Over(End::NotConfirmed)),
            At::Back | At::IsBack | At::Forget | At::Over(_) => {}
        }
    }

    /// Whether the note is on disk. Without it nothing is changed.
    pub fn noted(&mut self, saved: bool) {
        if self.at == At::Note {
            self.go(if saved {
                At::Take
            } else {
                At::Over(End::NoNote)
            });
        }
    }

    /// The note is gone.
    pub fn forgotten(&mut self) {
        if self.at == At::Forget {
            self.go(if self.parts.is_empty() {
                At::Over(End::Back)
            } else {
                At::Now(0)
            });
        }
    }
}

#[cfg(test)]
mod tests;
