//! Reading the settings of a Corsair device behind a receiver.
//!
//! All of them are read only: every write that a source shows is made in software mode, where the buttons can
//! stop working, and one mouse refused a write in hardware mode. The mode is never switched.
//!
//! An answer does not name its property, so each is asked until two answers agree.

use std::collections::VecDeque;
use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::{Dpi, InputField, InputSetting, LightZone, Limits, Offer};

use super::{
    FIRST, PAUSE, READS, RECEIVER, REPORT, Reply, SETTLE, ironclaw, packet, reply_of, scimitar,
};
use crate::input::settings::{Dialog, Settings};
use crate::input::{Exchange, Family, Frame, Model};

/// The report rate, as a code from 1.
pub(super) const POLLING: u8 = 0x01;
/// The brightness of the lights, in tenths of a percent.
pub(super) const BRIGHTNESS: u8 = 0x02;
/// The resolution left and right, in DPI.
pub(super) const DPI_X: u8 = 0x21;
/// The resolution forward and back, in DPI.
pub(super) const DPI_Y: u8 = 0x22;

/// The rates of the codes 1 to 6, in Hz. The sources disagree on what comes after.
const RATES: [u16; 6] = [125, 250, 500, 1000, 2000, 4000];
/// The resolutions an answer is believed to be.
const DPI_MIN: u16 = 100;
const DPI_MAX: u16 = 36_000;
/// How often one property is asked at most.
const ASKS: u8 = 3;
/// After this many properties in a row without an answer the others are not asked.
const SILENCES: u8 = 2;

const READ_ONLY: &str = "A Corsair device takes a change only while a program on the computer has taken it \
                         over, and its buttons can then stop working. Device Center does not do that";

/// How the question for one property ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Said(u16),
    /// The device does not have it.
    Without,
    /// It answered once and never the same again, or then stayed silent.
    Unsure,
    /// Nothing came.
    Silent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Connection {
    Receiver,
    Wired,
    WiredInHardwareMode,
    /// The Scimitar RGB Elite on its cable.
    Elite,
    EliteInHardwareMode,
}

/// Reads the settings, one property after the other.
#[derive(Debug)]
pub struct Read {
    /// Whether it is the mouse with reports of 128 bytes.
    elite: bool,
    open: VecDeque<u8>,
    asks: u8,
    reads: u8,
    waiting: bool,
    pause: bool,
    silences: u8,
    last: Option<u16>,
    dpi_x: Option<Result<u16, ReadError>>,
    settings: Settings,
    connection: Connection,
}

impl Read {
    pub(super) fn new(model: &Model) -> Self {
        let mut open = VecDeque::from([POLLING, BRIGHTNESS, DPI_X, DPI_Y]);
        let connection = if ironclaw::is_wired(model) {
            open.push_front(ironclaw::MODE);
            open.push_back(ironclaw::STAGE);
            Connection::Wired
        } else if scimitar::is_elite(model) {
            open.push_front(ironclaw::MODE);
            open.push_back(scimitar::SNAP);
            Connection::Elite
        } else {
            Connection::Receiver
        };
        Self {
            elite: scimitar::is_elite(model),
            open,
            asks: 0,
            reads: 0,
            waiting: false,
            pause: false,
            silences: 0,
            last: None,
            dpi_x: None,
            settings: Settings::default(),
            connection,
        }
    }

    fn put(&mut self, field: InputField, limits: Limits, value: Result<InputSetting, ReadError>) {
        let not_tried = self.connection == Connection::WiredInHardwareMode
            && value.is_ok()
            && matches!(
                field,
                InputField::Brightness(LightZone::Whole) | InputField::DpiActive
            );
        // Somebody changed this one on a real mouse of this model.
        let changeable = not_tried
            || (self.connection == Connection::EliteInHardwareMode
                && value.is_ok()
                && field == InputField::StraightLines);
        if not_tried {
            self.settings.not_tried.push(field);
        }
        self.settings.offers.push(Offer {
            field,
            limits,
            read_only: (!changeable).then(|| self.why_read_only(field).to_owned()),
            kept: true,
        });
        self.settings.values.push((field, value));
    }

    fn why_read_only(&self, field: InputField) -> &'static str {
        match self.connection {
            Connection::Receiver => READ_ONLY,
            _ if field == InputField::PollingRate => {
                "Changing the polling rate reconnects this mouse."
            }
            Connection::EliteInHardwareMode => "Device Center only reads this on this mouse.",
            _ if field == InputField::Dpi => {
                "The current DPI depends on the profile and stage in use."
            }
            Connection::Wired | Connection::WiredInHardwareMode | Connection::Elite => {
                "Reconnect the mouse and close iCUE before changing this setting."
            }
        }
    }

    /// Takes in how `property` ended, and goes on to the next one.
    fn finish(&mut self, property: u8, outcome: Outcome) {
        self.open.pop_front();
        (self.asks, self.last, self.waiting) = (0, None, false);
        self.pause = true;
        self.silences = if outcome == Outcome::Silent {
            self.silences.saturating_add(1)
        } else {
            0
        };
        let value = match outcome {
            Outcome::Said(value) => Some(Ok(value)),
            Outcome::Unsure => Some(Err(ReadError::NoReply)),
            Outcome::Without | Outcome::Silent => None,
        };
        self.take(property, value);
        if self.silences >= SILENCES {
            self.open.clear();
        }
    }

    fn take(&mut self, property: u8, value: Option<Result<u16, ReadError>>) {
        match (property, value) {
            (ironclaw::MODE, Some(Ok(ironclaw::HARDWARE))) => {
                self.connection = if self.connection == Connection::Elite {
                    Connection::EliteInHardwareMode
                } else {
                    Connection::WiredInHardwareMode
                };
            }
            (scimitar::SNAP, Some(value)) => self.put(
                InputField::StraightLines,
                Limits::Fixed,
                value.and_then(snapping).map(InputSetting::StraightLines),
            ),
            (ironclaw::STAGE, Some(value)) => self.put(
                InputField::DpiActive,
                Limits::Choices(vec![0, 1, 2]),
                value.and_then(|slot| {
                    let stage = u8::try_from(slot)
                        .ok()
                        .filter(|stage| *stage < 3)
                        .ok_or_else(|| invalid("Profile 1 DPI stage", slot))?;
                    Ok(InputSetting::DpiActive(stage))
                }),
            ),
            (POLLING, Some(value)) => self.put(
                InputField::PollingRate,
                Limits::Choices(RATES.to_vec()),
                value.and_then(rate).map(InputSetting::PollingRate),
            ),
            (BRIGHTNESS, Some(value)) => {
                let zone = LightZone::Whole;
                self.put(
                    InputField::Brightness(zone),
                    Limits::Range {
                        min: 0,
                        max: 100,
                        step: 1,
                    },
                    value
                        .and_then(percent)
                        .map(|p| InputSetting::Brightness(zone, p)),
                );
            }
            (DPI_X, value) => {
                // Without one of the two directions there is no resolution to show.
                if value.is_none() {
                    self.open.retain(|p| *p != DPI_Y);
                }
                self.dpi_x = value;
            }
            (DPI_Y, value) => {
                if let Some(x) = self.dpi_x.clone() {
                    let y = value.unwrap_or(Err(ReadError::NoReply));
                    let both = x
                        .and_then(dpi)
                        .and_then(|x| y.and_then(dpi).map(|y| Dpi { x, y }));
                    self.put(
                        InputField::Dpi,
                        Limits::Dpi {
                            fewest: 1,
                            min: DPI_MIN,
                            max: DPI_MAX,
                            step: 1,
                            stages: 1,
                        },
                        both.map(InputSetting::Dpi),
                    );
                }
            }
            _ => {}
        }
    }

    fn silent(&mut self, property: u8) {
        let outcome = if self.last.is_some() {
            Outcome::Unsure
        } else {
            Outcome::Silent
        };
        self.finish(property, outcome);
    }

    fn said(&mut self, property: u8, value: u16) {
        if self.last == Some(value) {
            self.finish(property, Outcome::Said(value));
        } else if self.asks >= ASKS {
            self.finish(property, Outcome::Unsure);
        } else {
            (self.last, self.waiting, self.pause) = (Some(value), false, true);
        }
    }
}

fn invalid(what: &'static str, raw: u16) -> ReadError {
    ReadError::InvalidValue {
        what,
        raw: u32::from(raw),
    }
}

fn rate(code: u16) -> Result<u16, ReadError> {
    code.checked_sub(1)
        .and_then(|at| RATES.get(usize::from(at)))
        .copied()
        .ok_or_else(|| invalid("report rate", code))
}

fn snapping(value: u16) -> Result<bool, ReadError> {
    match value {
        0 => Ok(false),
        1 => Ok(true),
        other => Err(invalid("angle snapping", other)),
    }
}

fn percent(tenths: u16) -> Result<u8, ReadError> {
    Some(tenths)
        .filter(|t| *t <= 1000)
        .and_then(|t| u8::try_from(t.checked_add(5)?.checked_div(10)?).ok())
        .ok_or_else(|| invalid("brightness", tenths))
}

fn dpi(value: u16) -> Result<u16, ReadError> {
    Some(value)
        .filter(|v| (DPI_MIN..=DPI_MAX).contains(v))
        .ok_or_else(|| invalid("resolution", value))
}

impl Dialog for Read {
    fn next(&mut self) -> Option<Exchange> {
        let property = *self.open.front()?;
        if self.pause {
            self.pause = false;
            return Some(Exchange {
                frame: None,
                wait: PAUSE,
                read: false,
            });
        }
        let (frame, wait) = if self.waiting {
            (None, Duration::ZERO)
        } else {
            (self.asks, self.reads) = (self.asks.saturating_add(1), 0);
            self.waiting = true;
            let bytes = if self.connection == Connection::Receiver {
                packet(property)
            } else {
                if self.elite {
                    scimitar::get(property)
                } else {
                    ironclaw::get(property)
                }
            };
            let frame = Frame::new(Family::Corsair, bytes).ok()?;
            (Some(frame), SETTLE)
        };
        Some(Exchange {
            frame,
            wait,
            read: true,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(&property) = self.open.front().filter(|_| self.waiting) else {
            return;
        };
        if report.is_empty() {
            self.silent(property);
            return;
        }
        let target = if self.connection == Connection::Receiver {
            FIRST
        } else {
            RECEIVER
        };
        let length = if self.elite {
            scimitar::REPORT
        } else {
            REPORT
        };
        match reply_of(report, target, length) {
            Some(Reply::Value(value)) => self.said(property, value),
            Some(Reply::Refused) => self.finish(property, Outcome::Without),
            None => {
                self.reads = self.reads.saturating_add(1);
                if self.reads >= READS {
                    self.silent(property);
                }
            }
        }
    }

    fn settings(&self) -> Settings {
        self.settings.clone()
    }
}
