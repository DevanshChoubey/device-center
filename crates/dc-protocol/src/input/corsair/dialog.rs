//! Reading the settings of a Corsair device behind a receiver.
//!
//! All of them are read only: every write that a source shows is made in software mode, where the buttons can
//! stop working, and one mouse refused a write in hardware mode. The mode is never switched. That one mouse, on its cable, is the exception: a
//! change of its brightness and of its stage goes through [`crate::corsair_visit`], and here they are only read, in its own mode.
//!
//! An answer does not name its property, so each is asked until two answers agree.

use std::collections::VecDeque;
use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::{Dpi, InputField, InputSetting, LightZone, Limits, Offer};
use dc_core::more::More;

use super::{FIRST, PAUSE, READS, Reply, SETTLE, cable, packet, reply};
use crate::corsair_visit::{Device, Property, question};
use crate::input::settings::{Dialog, Settings};
use crate::input::{Exchange, Family, Frame};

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

/// The stage in use, counted from 0, and which stages are on, one bit each. Asked of the mouse on its cable only.
pub(super) const STAGE: u8 = 0x4F;
pub(super) const STAGES: u8 = 0x1F;
/// The most stages.
const MOST: u16 = 5;

/// Why some settings of the mouse on its cable are only shown.
const LEAVES_USB: &str =
    "Only shown: a change makes this mouse leave the computer in the middle of the special mode";
const NOT_KEPT: &str = "Only shown: this mouse forgets a change of it when the special mode ends";
const NO_LIST: &str = "Only shown: the mouse does not say which stages are on";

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

/// Reads the settings, one property after the other.
#[derive(Debug)]
pub struct Read {
    /// Whether it is the mouse on its cable.
    cable: bool,
    open: VecDeque<u8>,
    asks: u8,
    reads: u8,
    waiting: bool,
    pause: bool,
    silences: u8,
    last: Option<u16>,
    dpi_x: Option<Result<u16, ReadError>>,
    stage: Option<Result<u16, ReadError>>,
    settings: Settings,
}

impl Read {
    pub(super) fn new(cable: bool) -> Self {
        let more: &[u8] = if cable { &[STAGE, STAGES] } else { &[] };
        let all = [POLLING, BRIGHTNESS, DPI_X, DPI_Y];
        Self {
            cable,
            open: all.iter().chain(more).copied().collect(),
            asks: 0,
            reads: 0,
            waiting: false,
            pause: false,
            silences: 0,
            last: None,
            dpi_x: None,
            stage: None,
            settings: Settings::default(),
        }
    }

    /// The report that asks for `property`.
    fn frame(&self, property: u8) -> Option<Frame> {
        let plain = |bytes| Frame::new(Family::Corsair, bytes).ok();
        if !self.cable {
            return plain(packet(property));
        }
        let of_visit = match property {
            BRIGHTNESS => Property::Brightness,
            STAGE => Property::Stage,
            STAGES => Property::Stages,
            _ => return plain(cable::packet(property)),
        };
        Frame::of_corsair_visit(&question(Device::Ironclaw, of_visit).ok()?).ok()
    }

    /// Why it is only shown.
    fn why(&self, field: InputField, limits: &Limits) -> Option<&'static str> {
        if !self.cable {
            return Some(READ_ONLY);
        }
        if field == InputField::PollingRate {
            return Some(LEAVES_USB);
        }
        if field == InputField::Dpi {
            return Some(NOT_KEPT);
        }
        // Without a list of its stages none can be chosen.
        (*limits == Limits::Choices(Vec::new())).then_some(NO_LIST)
    }

    fn put(&mut self, field: InputField, limits: Limits, value: Result<InputSetting, ReadError>) {
        let read_only = self.why(field, &limits).map(str::to_owned);
        self.settings.offers.push(Offer {
            field,
            limits,
            read_only,
            kept: true,
        });
        self.settings.values.push((field, value));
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
            (STAGE, value) => {
                if value.is_none() {
                    self.open.retain(|p| *p != STAGES);
                }
                self.stage = value;
            }
            (STAGES, on) => {
                if let Some(stage) = self.stage.clone() {
                    let stage = stage.and_then(|s| {
                        Some(s)
                            .filter(|s| *s < MOST)
                            .ok_or_else(|| invalid("DPI stage", s))
                    });
                    self.put(
                        InputField::More(More::StageInUse),
                        Limits::Choices(stages_on(on.as_ref(), stage.as_ref().ok())),
                        stage.map(|s| InputSetting::More(More::StageInUse, s)),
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

/// The stages that are on, counted from 0. None at all when the mouse did not say them, or when the one in use is not among them.
fn stages_on(said: Option<&Result<u16, ReadError>>, now: Option<&u16>) -> Vec<u16> {
    let Some(Ok(bits)) = said else {
        return Vec::new();
    };
    let all: Vec<u16> = (0..MOST).filter(|n| (bits >> n) & 1 == 1).collect();
    if now.is_some_and(|now| all.contains(now)) {
        all
    } else {
        Vec::new()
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
            (Some(self.frame(property)?), SETTLE)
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
        let said = if self.cable {
            cable::answer(report)
        } else {
            reply(report, FIRST)
        };
        match said {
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
