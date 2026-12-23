//! What a mouse is set to.
//!
//! | Mouse | Sent | Answer |
//! | --- | --- | --- |
//! | Rival 3 Gen 2 | `AB` | `AB code`, the report rate: 1 to 4 are 1000, 500, 250 and 125 Hz |
//! | Rival 3 Gen 2 | `2B code` | `2B 00`: received, which does not say that it took it, so `AB` is asked after it |
//! | Aerox 3 Wireless Gen 2 | `AD` | `AD count active`, then five times left-right, forward-back (16 bits each), lift |
//! | Rival Pro | `B4` | `B4 status count active`, then the same with one more byte for the landing |
//!
//! The Rival 3 Gen 2 forgets a changed rate when it is unplugged. The command that saves it is never sent.

use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::{Dpi, DpiStages, InputField, InputSetting, Limits, Offer};

use super::{RATE, READS, SENDS, SET_RATE, SETTLE, STAGES, STAGES_PRO, body, packet, question};
use crate::input::settings::{Dialog, Settings};
use crate::input::{Exchange, Family, Frame, Model};

/// The rates of the codes 1 to 4, in Hz.
const RATES: [u16; 4] = [1000, 500, 250, 125];
/// The most stages a mouse has.
const MOST: u8 = 5;

const GEN2_READ_ONLY: &str = "Only one independent source shows how the DPI of this mouse is changed. Device \
                              Center needs two before it changes a mouse";
const PRO_READ_ONLY: &str = "Only one independent source shows how the DPI of this mouse is changed. Device \
                             Center needs two before it changes a mouse";

/// The rate of `code`, in Hz.
pub(super) fn hertz(code: u8) -> Option<u16> {
    let at = usize::from(code).checked_sub(1)?;
    RATES.get(at).copied()
}

/// The report that sets the rate of `code`. `None` when there is no such rate.
pub(super) fn set_rate(code: u8) -> Option<Vec<u8>> {
    hertz(code).map(|_| packet(&[SET_RATE, code]))
}

/// The one setting a mouse is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Has {
    Rate,
    Gen2Stages,
    ProStages,
}

fn has(model: &Model) -> Option<Has> {
    match model.product {
        0x1870 => Some(Has::Rate),
        0x1890 | 0x1892 => Some(Has::Gen2Stages),
        0x1880 => Some(Has::ProStages),
        _ => None,
    }
}

fn invalid(what: &'static str, raw: u16) -> ReadError {
    ReadError::InvalidValue {
        what,
        raw: u32::from(raw),
    }
}

impl Has {
    fn ask(self) -> u8 {
        match self {
            Self::Rate => RATE,
            Self::Gen2Stages => STAGES,
            Self::ProStages => STAGES_PRO,
        }
    }

    /// The highest DPI the maker's settings allow.
    fn highest(self) -> u16 {
        match self {
            Self::Rate => 0,
            Self::Gen2Stages => 26_000,
            Self::ProStages => 65_000,
        }
    }

    fn offer(self) -> Offer {
        let stages = |min, step, reason: &str| Offer {
            field: InputField::DpiStages,
            limits: Limits::Dpi {
                min,
                max: self.highest(),
                step,
                stages: MOST,
            },
            read_only: Some(reason.to_owned()),
        };
        match self {
            Self::Rate => Offer {
                field: InputField::PollingRate,
                limits: Limits::Choices(RATES.iter().rev().copied().collect()),
                read_only: None,
            },
            Self::Gen2Stages => stages(50, 50, GEN2_READ_ONLY),
            Self::ProStages => stages(1, 1, PRO_READ_ONLY),
        }
    }

    /// The setting in an answer; `None` when it answers something else.
    fn value(self, body: &[u8]) -> Option<Result<InputSetting, ReadError>> {
        let rest = body
            .split_first()
            .filter(|(c, _)| **c == self.ask())
            .map(|(_, rest)| rest)?;
        Some(match (self, rest) {
            (Self::Rate, [code, ..]) => hertz(*code)
                .map(InputSetting::PollingRate)
                .ok_or_else(|| invalid("report rate", u16::from(*code))),
            (Self::Gen2Stages, [count, active, rest @ ..]) => {
                self.stages(*count, *active, rest.chunks(5))
            }
            (Self::ProStages, [0, count, active, rest @ ..]) => {
                self.stages(*count, *active, rest.chunks(6))
            }
            // Another status than 0: it did not tell.
            (Self::ProStages, [_, ..]) => Err(ReadError::NotReported),
            (Self::Rate | Self::Gen2Stages | Self::ProStages, _) => return None,
        })
    }

    fn stages<'a>(
        self,
        count: u8,
        active: u8,
        slots: impl Iterator<Item = &'a [u8]>,
    ) -> Result<InputSetting, ReadError> {
        if !(1..=MOST).contains(&count) {
            return Err(invalid("number of DPI stages", u16::from(count)));
        }
        if active >= count {
            return Err(invalid("active DPI stage", u16::from(active)));
        }
        let one = |low: u8, high: u8| {
            let dpi = u16::from_le_bytes([low, high]);
            if (1..=self.highest()).contains(&dpi) {
                Ok(dpi)
            } else {
                Err(invalid("resolution", dpi))
            }
        };
        let stages = slots
            .take(usize::from(count))
            .map(|slot| match slot {
                [a, b, c, d, ..] => Ok(Dpi {
                    x: one(*a, *b)?,
                    y: one(*c, *d)?,
                }),
                _ => Err(ReadError::NotReported),
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(InputSetting::DpiStages(DpiStages { stages, active }))
    }
}

/// Asks for the setting; to change it, sends the change once before that.
#[derive(Debug)]
struct Talk {
    has: Has,
    /// The change, until it is sent, and what it sets.
    change: Option<Frame>,
    wanted: Option<InputSetting>,
    /// Whether the answer that is waited for is the one to the change.
    sent_change: bool,
    sends: u8,
    reads: u8,
    waiting: bool,
    value: Result<InputSetting, ReadError>,
    over: bool,
}

impl Talk {
    fn new(has: Has, change: Option<(Frame, InputSetting)>) -> Self {
        let (change, wanted) = change.unzip();
        Self {
            has,
            change,
            wanted,
            sent_change: false,
            sends: 0,
            reads: 0,
            waiting: false,
            value: Err(ReadError::NoReply),
            over: false,
        }
    }

    /// Asks again, unless it was asked often enough.
    fn again(&mut self) {
        self.waiting = false;
        self.over = self.sends >= SENDS;
    }
}

/// Starts asking `model` for its setting. `None` when none is known.
pub(in crate::input) fn read(model: &'static Model) -> Option<Box<dyn Dialog>> {
    Some(Box::new(Talk::new(has(model)?, None)))
}

/// Changes `setting` of `model`. `None` when that is not done.
pub(in crate::input) fn change(
    model: &'static Model,
    setting: &InputSetting,
) -> Option<Box<dyn Dialog>> {
    let has = has(model)?;
    let (Has::Rate, InputSetting::PollingRate(rate)) = (has, setting) else {
        return None;
    };
    let code = (1..=4).find(|c| hertz(*c) == Some(*rate))?;
    let frame = Frame::new(Family::SteelSeries, set_rate(code)?).ok()?;
    Some(Box::new(Talk::new(has, Some((frame, setting.clone())))))
}

impl Dialog for Talk {
    fn next(&mut self) -> Option<Exchange> {
        if self.over {
            return None;
        }
        if self.waiting {
            return Some(Exchange {
                frame: None,
                wait: Duration::ZERO,
                read: true,
            });
        }
        (self.waiting, self.reads) = (true, 0);
        let frame = if let Some(change) = self.change.take() {
            self.sent_change = true;
            change
        } else {
            self.sent_change = false;
            self.sends = self.sends.saturating_add(1);
            Frame::new(Family::SteelSeries, question(self.has.ask())).ok()?
        };
        Some(Exchange {
            frame: Some(frame),
            wait: SETTLE,
            read: true,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        if self.over {
            return;
        }
        self.reads = self.reads.saturating_add(1);
        let last = report.is_empty() || self.reads >= READS;
        let body = body(report).unwrap_or_default();
        if self.sent_change {
            // The echo only says that the change arrived. With or without it the setting is asked for.
            if last || body.first() == Some(&SET_RATE) {
                self.waiting = false;
            }
            return;
        }
        match self.has.value(body) {
            Some(value) => {
                let done = self.wanted.is_none() || value.as_ref().ok() == self.wanted.as_ref();
                self.value = value;
                if done {
                    self.over = true;
                } else {
                    self.again();
                }
            }
            None if last => self.again(),
            None => {}
        }
    }

    fn settings(&self) -> Settings {
        let offer = self.has.offer();
        Settings {
            values: vec![(offer.field, self.value.clone())],
            offers: vec![offer],
        }
    }
}
