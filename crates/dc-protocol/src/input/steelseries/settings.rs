//! What a mouse or keyboard is set to.
//!
//! | Device | Sent | Answer |
//! | --- | --- | --- |
//! | Rival 3 Gen 2 | `AB` | `AB code`, the report rate: 1 to 4 are 1000, 500, 250 and 125 Hz |
//! | Rival 3 Gen 2 | `2B code` | `2B 00` |
//! | Aerox 3 Wireless Gen 2 | `ED`, `AD` by cable | the command, count, active, then five times left-right, forward-back (16 bits each), lift |
//! | the same, receiver | `6D` and the rest of that answer, changed | `6D 00` |
//! | Aerox 3 Wireless Gen 2 | `EB`, `AB` by cable | the command, the report rate by radio, the one by cable: 0 to 5 are 4000 to 125 Hz |
//! | the same, receiver | `6B radio cable` | `6B 00` |
//! | Rival Pro | `B4` | `B4 status count active`, then as above with one more byte for the landing |
//! | Rival Pro | `AD` | `AD status count active`, then five times the rate of the sensor and of the radio: 0 to 6 are 8000 to 125 Hz |
//! | Rival 3 Wireless | `A0` | count, active from 1, then five sensor values of 16 bits |
//! | Rival 3 Wireless | `97` | the report rate: 0 to 3 are 1000 to 125 Hz |
//! | Rival 3 Wireless | `AB` | two power savings, seconds until the light dims, seconds until it sleeps (16 bits each) |
//! | Apex 3 TKL, feature report | `A3` | `A3 level`, the brightness: 0 to 16 |
//! | Apex 3 TKL, output report | `23 level` | none |
//!
//! The answer to a change only says that it arrived, so the setting is asked for after every change. The command that
//! saves is never sent, so what a device does not keep by itself is lost when it is unplugged ([`Offer::kept`]).

use std::collections::VecDeque;
use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::{Dpi, DpiStages, InputField, InputSetting, LightZone, Limits, Offer};

use super::{
    BRIGHTNESS, LEVELS, PLAIN_RATE, PLAIN_STAGES, POWER, RADIO_RATE, RADIO_STAGES, RATE, READS,
    SENDS, SET_BRIGHTNESS, SET_RADIO_RATE, SET_RADIO_STAGES, SET_RATE, SETTLE, STAGES, STAGES_PRO,
    body, packet, question,
};
use crate::input::settings::{Dialog, Settings};
use crate::input::{Channel, Exchange, Family, Frame, Model};

/// The rates of the codes 1 to 4 of a Rival 3 Gen 2, and 0 to 3 of a Rival 3 Wireless, in Hz.
const RATES: [u16; 4] = [1000, 500, 250, 125];
/// The rates of the codes 0 to 5 of an Aerox 3 Wireless Gen 2.
const RADIO_RATES: [u16; 6] = [4000, 2000, 1000, 500, 250, 125];
/// The code of the highest rate it has by cable, 1000 Hz.
const HIGHEST_BY_CABLE: u8 = 2;
/// The rates of the codes 0 to 6 of a Rival Pro.
const PRO_RATES: [u16; 7] = [8000, 4000, 2000, 1000, 500, 250, 125];
/// The most stages a mouse has.
const MOST: u8 = 5;
/// The length of a stage of an Aerox 3 Wireless Gen 2.
const STAGE: usize = 5;
/// Its lowest and highest DPI, and the distance between two.
const GEN2_DPI: (u16, u16, u16) = (50, 26_000, 50);
/// How long it needs after a change before it tells the new value.
const AFTER_CHANGE: Duration = Duration::from_millis(300);

/// The sensor values of a Rival 3 Wireless for 100, 200, and so on up to 18000 DPI.
#[rustfmt::skip]
const SENSOR: [u8; 180] = [
    0x00, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x10, 0x11, 0x12, 0x13, 0x14,
    0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x23, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A,
    0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x32, 0x33, 0x34, 0x35, 0x36, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3E, 0x3F, 0x40,
    0x41, 0x42, 0x44, 0x45, 0x46, 0x47, 0x48, 0x4A, 0x4B, 0x4C, 0x4D, 0x4E, 0x50, 0x51, 0x52, 0x53, 0x54, 0x56,
    0x57, 0x58, 0x59, 0x5A, 0x5C, 0x5D, 0x5E, 0x5F, 0x60, 0x62, 0x63, 0x64, 0x65, 0x66, 0x68, 0x69, 0x6A, 0x6B,
    0x6C, 0x6E, 0x6F, 0x70, 0x71, 0x72, 0x74, 0x75, 0x76, 0x77, 0x78, 0x7A, 0x7B, 0x7C, 0x7D, 0x7E, 0x80, 0x81,
    0x82, 0x83, 0x84, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x8C, 0x8D, 0x8E, 0x8F, 0x90, 0x92, 0x93, 0x94, 0x95, 0x96,
    0x98, 0x99, 0x9A, 0x9B, 0x9C, 0x9E, 0x9F, 0xA0, 0xA1, 0xA2, 0xA4, 0xA5, 0xA6, 0xA7, 0xA8, 0xAA, 0xAB, 0xAC,
    0xAD, 0xAE, 0xB0, 0xB1, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA, 0xBB, 0xBC, 0xBD, 0xBF, 0xC0,
    0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC9, 0xCA, 0xCB, 0xCC, 0xCD, 0xCF, 0xD0, 0xD1, 0xD2, 0xD3, 0xD5, 0xD6,
];

const ONE_SOURCE: &str = "Only one independent source shows this change and its answer on this mouse. Device Center \
                          needs two before it changes a mouse";
const NOT_SEEN: &str = "Nobody has recorded that this mouse gives a changed value back. Device Center does not \
                        change what it cannot confirm";
const BY_CABLE: &str =
    "This change was seen confirmed only through the receiver of this mouse, not by cable";

fn code(rates: &[u16], hertz: u16) -> Option<u8> {
    u8::try_from(rates.iter().position(|r| *r == hertz)?).ok()
}

/// The rate of `code` of a Rival 3 Gen 2, in Hz.
fn hertz(code: u8) -> Option<u16> {
    let at = usize::from(code).checked_sub(1)?;
    RATES.get(at).copied()
}

/// A brightness in percent.
fn percent(level: u8) -> Option<u8> {
    let half = u16::from(LEVELS).checked_div(2)?;
    let sixteenths = u16::from(level).checked_mul(100)?.checked_add(half)?;
    let percent = sixteenths.checked_div(u16::from(LEVELS))?;
    u8::try_from(percent).ok().filter(|_| level <= LEVELS)
}

/// Whether `code` is one that `command` answers with. Only for a device without a battery.
pub(super) fn says(command: u8, code: u8) -> bool {
    match command {
        RATE => hertz(code).is_some(),
        BRIGHTNESS => code <= LEVELS,
        _ => false,
    }
}

/// The change that `bytes` are, built again from its values; `None` when a value is not one a device takes.
pub(super) fn rebuilt(bytes: &[u8]) -> Option<Vec<u8>> {
    match bytes.get(1..)? {
        [SET_RATE, code, ..] => hertz(*code).map(|_| packet(&[SET_RATE, *code])),
        [SET_BRIGHTNESS, level, ..] => {
            (*level <= LEVELS).then(|| packet(&[SET_BRIGHTNESS, *level]))
        }
        [SET_RADIO_RATE, radio, ..] => radio_rate(*radio),
        [SET_RADIO_STAGES, count, active, rest @ ..] => {
            let slots = rest.get(..STAGE.checked_mul(usize::from(MOST))?)?;
            let fits = |slot: &[u8]| match slot {
                [a, b, c, d, _] => [[*a, *b], [*c, *d]].iter().all(|v| {
                    let (min, max, step) = GEN2_DPI;
                    let dpi = u16::from_le_bytes(*v);
                    (min..=max).contains(&dpi) && dpi.checked_rem(step) == Some(0)
                }),
                _ => false,
            };
            let good = (1..=MOST).contains(count)
                && active < count
                && slots.chunks(STAGE).take(usize::from(*count)).all(fits);
            good.then(|| radio_stages(*count, *active, slots))
        }
        _ => None,
    }
}

/// The rate by cable goes along, as the maker's app sends it: the same, or its highest.
fn radio_rate(radio: u8) -> Option<Vec<u8>> {
    RADIO_RATES.get(usize::from(radio))?;
    let cable = radio.max(HIGHEST_BY_CABLE);
    Some(packet(&[SET_RADIO_RATE, radio, cable]))
}

fn radio_stages(count: u8, active: u8, slots: &[u8]) -> Vec<u8> {
    let mut bytes = vec![SET_RADIO_STAGES, count, active];
    bytes.extend_from_slice(slots);
    packet(&bytes)
}

/// One setting of one model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Has {
    /// Rival 3 Gen 2.
    Rate,
    /// Aerox 3 Wireless Gen 2, by its receiver and by cable.
    RadioStages,
    RadioRate,
    CableStages,
    CableRate,
    /// Rival Pro.
    ProStages,
    ProRate,
    /// Rival 3 Wireless.
    PlainStages,
    PlainRate,
    PlainSleep,
    /// Apex 3 TKL.
    Brightness,
}

fn has(model: &Model) -> &'static [Has] {
    match model.product {
        0x1870 => &[Has::Rate],
        0x1890 => &[Has::RadioStages, Has::RadioRate],
        0x1892 => &[Has::CableStages, Has::CableRate],
        0x1880 => &[Has::ProStages, Has::ProRate],
        0x1830 => &[Has::PlainStages, Has::PlainRate, Has::PlainSleep],
        0x1622 => &[Has::Brightness],
        _ => &[],
    }
}

fn invalid(what: &'static str, raw: u16) -> ReadError {
    ReadError::InvalidValue {
        what,
        raw: u32::from(raw),
    }
}

fn rate(rates: &[u16], code: u8) -> Result<InputSetting, ReadError> {
    let rate = rates.get(usize::from(code)).copied();
    rate.map(InputSetting::PollingRate)
        .ok_or_else(|| invalid("report rate", u16::from(code)))
}

/// `fields` of an answer without an echo, when all after them is 0: nothing else says what it answers.
fn alone(body: &[u8], fields: usize) -> Option<&[u8]> {
    let (fields, rest) = body.split_at_checked(fields)?;
    rest.iter().all(|b| *b == 0).then_some(fields)
}

impl Has {
    fn ask(self) -> u8 {
        match self {
            Self::Rate | Self::CableRate => RATE,
            Self::RadioStages => RADIO_STAGES,
            Self::RadioRate => RADIO_RATE,
            // The Rival Pro has another setting under the same number.
            Self::CableStages | Self::ProRate => STAGES,
            Self::ProStages => STAGES_PRO,
            Self::PlainStages => PLAIN_STAGES,
            Self::PlainRate => PLAIN_RATE,
            Self::PlainSleep => POWER,
            Self::Brightness => BRIGHTNESS,
        }
    }

    /// Whether its answer starts with the question. If not, it counts only when it came twice.
    fn echoes(self) -> bool {
        !matches!(self, Self::PlainStages | Self::PlainRate | Self::PlainSleep)
    }

    fn offer(self) -> Offer {
        let rates = |all: &[u16]| Limits::Choices(all.iter().rev().copied().collect());
        let stages = |(min, max, step)| Limits::Dpi {
            min,
            max,
            step,
            stages: MOST,
        };
        let (limits, why) = match self {
            Self::Rate => (rates(&RATES), None),
            Self::RadioStages => (stages(GEN2_DPI), None),
            Self::RadioRate => (rates(&RADIO_RATES), None),
            Self::CableStages => (stages(GEN2_DPI), Some(BY_CABLE)),
            Self::CableRate => (rates(&RATES), Some(BY_CABLE)),
            Self::ProStages => (stages((1, 65_000, 1)), Some(ONE_SOURCE)),
            Self::ProRate => (rates(&PRO_RATES), Some(ONE_SOURCE)),
            Self::PlainStages => (stages((100, 18_000, 100)), Some(NOT_SEEN)),
            Self::PlainRate => (rates(&RATES), Some(NOT_SEEN)),
            Self::PlainSleep => {
                let limits = Limits::Range {
                    min: 60,
                    max: 1200,
                    step: 60,
                };
                (limits, Some(NOT_SEEN))
            }
            Self::Brightness => {
                let levels = (0..=LEVELS).filter_map(percent).map(u16::from);
                (Limits::Choices(levels.collect()), None)
            }
        };
        Offer {
            field: self.field(),
            limits,
            read_only: why.map(str::to_owned),
            kept: !matches!(
                self,
                Self::Rate | Self::RadioStages | Self::RadioRate | Self::Brightness
            ),
        }
    }

    fn field(self) -> InputField {
        match self {
            Self::Rate | Self::RadioRate | Self::CableRate | Self::ProRate | Self::PlainRate => {
                InputField::PollingRate
            }
            Self::RadioStages | Self::CableStages | Self::ProStages | Self::PlainStages => {
                InputField::DpiStages
            }
            Self::PlainSleep => InputField::SleepAfter,
            Self::Brightness => InputField::Brightness(LightZone::Keys),
        }
    }

    /// The setting in an answer; `None` when it answers something else.
    fn value(self, body: &[u8]) -> Option<Result<InputSetting, ReadError>> {
        let echoed = || {
            let (first, rest) = body.split_first()?;
            (*first == self.ask()).then_some(rest)
        };
        Some(match self {
            Self::Rate => {
                let code = *echoed()?.first()?;
                let hertz = hertz(code).map(InputSetting::PollingRate);
                hertz.ok_or_else(|| invalid("report rate", u16::from(code)))
            }
            Self::RadioRate => rate(&RADIO_RATES, *echoed()?.first()?),
            Self::CableRate => rate(&RADIO_RATES, *echoed()?.get(1)?),
            Self::RadioStages | Self::CableStages => {
                let [count, active, slots @ ..] = echoed()? else {
                    return None;
                };
                stages(*count, *active, slots.chunks(STAGE), GEN2_DPI.1)
            }
            Self::ProStages => match echoed()? {
                [0, count, active, slots @ ..] => stages(*count, *active, slots.chunks(6), 65_000),
                _ => Err(ReadError::NotReported),
            },
            Self::ProRate => match echoed()? {
                [0, count, active, slots @ ..] if (1..=MOST).contains(count) && active < count => {
                    let used = slots.chunks(2).nth(usize::from(*active))?;
                    rate(&PRO_RATES, *used.get(1)?)
                }
                _ => Err(ReadError::NotReported),
            },
            Self::PlainStages => plain_stages(alone(body, 12)?)?,
            Self::PlainRate => match alone(body, 1)? {
                [code @ 0..=3] => rate(&RATES, *code),
                _ => return None,
            },
            Self::PlainSleep => match alone(body, 6)? {
                [0 | 1, 0..=100, _, _, low, high] => {
                    let seconds = u16::from_le_bytes([*low, *high]);
                    if !(60..=3600).contains(&seconds) {
                        return None;
                    }
                    Ok(InputSetting::SleepAfter(seconds))
                }
                _ => return None,
            },
            Self::Brightness => {
                let level = *echoed()?.first()?;
                percent(level)
                    .map(|p| InputSetting::Brightness(LightZone::Keys, p))
                    .ok_or_else(|| invalid("brightness", u16::from(level)))
            }
        })
    }

    /// The report that sets `wanted`. `before` is the answer with what is set now.
    fn change(self, wanted: &InputSetting, before: &[u8]) -> Option<Vec<u8>> {
        match (self, wanted) {
            (Self::Rate, InputSetting::PollingRate(rate)) => {
                let code = code(&RATES, *rate)?.checked_add(1)?;
                Some(packet(&[SET_RATE, code]))
            }
            (Self::RadioRate, InputSetting::PollingRate(rate)) => {
                radio_rate(code(&RADIO_RATES, *rate)?)
            }
            (Self::RadioStages, InputSetting::DpiStages(wanted)) => {
                // What is not ours to change, the lift of each stage and the unused stages, stays as it is.
                let end = STAGE.checked_mul(usize::from(MOST))?.checked_add(3)?;
                let mut slots = before.get(3..end)?.to_vec();
                for (slot, dpi) in slots.chunks_mut(STAGE).zip(&wanted.stages) {
                    let ([a, b], [c, d]) = (dpi.x.to_le_bytes(), dpi.y.to_le_bytes());
                    slot.get_mut(..4)?.copy_from_slice(&[a, b, c, d]);
                }
                let count = u8::try_from(wanted.stages.len()).ok()?;
                Some(radio_stages(count, wanted.active, &slots))
            }
            (Self::Brightness, InputSetting::Brightness(LightZone::Keys, wanted)) => {
                let level = (0..=LEVELS).find(|l| percent(*l) == Some(*wanted))?;
                Some(packet(&[SET_BRIGHTNESS, level]))
            }
            _ => None,
        }
    }
}

fn stages<'a>(
    count: u8,
    active: u8,
    slots: impl Iterator<Item = &'a [u8]>,
    highest: u16,
) -> Result<InputSetting, ReadError> {
    if !(1..=MOST).contains(&count) {
        return Err(invalid("number of DPI stages", u16::from(count)));
    }
    if active >= count {
        return Err(invalid("active DPI stage", u16::from(active)));
    }
    let one = |low: u8, high: u8| {
        let dpi = u16::from_le_bytes([low, high]);
        if (1..=highest).contains(&dpi) {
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

/// The stages of a Rival 3 Wireless; `None` when it cannot be them.
fn plain_stages(fields: &[u8]) -> Option<Result<InputSetting, ReadError>> {
    let [count @ 1..=MOST, active, slots @ ..] = fields else {
        return None;
    };
    let active = active.checked_sub(1).filter(|a| a < count)?;
    let (used, unused) = slots.split_at_checked(usize::from(*count).checked_mul(2)?)?;
    if unused.iter().any(|b| *b != 0) {
        return None;
    }
    let stages = used
        .chunks(2)
        .map(|slot| {
            let [value, 0] = slot else { return None };
            let at = SENSOR.iter().position(|s| s == value)?;
            let dpi = u16::try_from(at.checked_add(1)?.checked_mul(100)?).ok()?;
            Some(Dpi { x: dpi, y: dpi })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Ok(InputSetting::DpiStages(DpiStages { stages, active })))
}

/// What the report that was sent last is waited for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// The answer to the question.
    Ask,
    /// The answer to the change, which is not believed.
    Changed,
}

/// Asks for settings one after the other. For a change it asks for the one setting, sends the change once and asks
/// again.
#[derive(Debug)]
struct Talk {
    channel: Channel,
    /// The settings it is about.
    all: Vec<Has>,
    left: VecDeque<Has>,
    /// What is to be set, until it was sent; and what was.
    change: Option<InputSetting>,
    changed: Option<InputSetting>,
    /// The report of the change, once it is known what is set now.
    frame: Option<Frame>,
    step: Step,
    sends: u8,
    reads: u8,
    waiting: bool,
    /// An answer without an echo, which the next one must repeat.
    once: Option<Vec<u8>>,
    values: Vec<(InputField, Result<InputSetting, ReadError>)>,
}

impl Talk {
    fn new(model: &Model, asked: &[Has], change: Option<InputSetting>) -> Self {
        Self {
            channel: model.channel,
            all: asked.to_vec(),
            left: asked.iter().copied().collect(),
            change,
            changed: None,
            frame: None,
            step: Step::Ask,
            sends: 0,
            reads: 0,
            waiting: false,
            once: None,
            values: Vec::new(),
        }
    }

    /// Whether the answers are input reports, of which others can come in between.
    fn listens(&self) -> bool {
        match self.channel {
            Channel::Interrupt { .. } => true,
            Channel::Feature(_) | Channel::Both { .. } => false,
        }
    }

    /// Ends the question for the first of those left with `value`.
    fn end(&mut self, value: Result<InputSetting, ReadError>) {
        let silent = value == Err(ReadError::NoReply);
        (self.waiting, self.sends, self.once) = (false, 0, None);
        if let Some(has) = self.left.pop_front() {
            self.values.push((has.field(), value));
        }
        // One that is asleep is not asked for the others.
        if silent {
            let rest = self.left.drain(..);
            let silent = rest.map(|h| (h.field(), Err(ReadError::NoReply)));
            self.values.extend(silent);
        }
    }

    /// Asks again, or ends with `value` when it was asked often enough.
    fn again_or(&mut self, value: Result<InputSetting, ReadError>) {
        self.waiting = false;
        if self.sends >= SENDS {
            self.end(value);
        }
    }

    fn take(&mut self, has: Has, body: &[u8], value: Result<InputSetting, ReadError>) {
        if !has.echoes() && self.once.as_deref() != Some(body) {
            self.once = Some(body.to_vec());
            self.again_or(Err(ReadError::NotReported));
            return;
        }
        if let Some(wanted) = self.change.take() {
            let known = value.is_ok();
            let bytes = has.change(&wanted, body).filter(|_| known);
            let frame = bytes.and_then(|b| Frame::new(Family::SteelSeries, b).ok());
            // Without knowing what is set, nothing is sent.
            if frame.is_none() {
                self.end(value);
                return;
            }
            (self.frame, self.changed) = (frame, Some(wanted));
            (self.waiting, self.sends) = (false, 0);
            return;
        }
        if self.changed.is_none() || value.as_ref().ok() == self.changed.as_ref() {
            self.end(value);
        } else {
            self.again_or(value);
        }
    }
}

/// Starts asking `model` for its settings. `None` when none are known.
pub(in crate::input) fn read(model: &'static Model) -> Option<Box<dyn Dialog>> {
    let all = has(model);
    (!all.is_empty()).then(|| Box::new(Talk::new(model, all, None)) as Box<dyn Dialog>)
}

/// Changes `setting` of `model`. `None` when that is not done.
pub(in crate::input) fn change(
    model: &'static Model,
    setting: &InputSetting,
) -> Option<Box<dyn Dialog>> {
    let has = has(model)
        .iter()
        .find(|h| h.field() == setting.field() && h.offer().takes(setting))?;
    let talk = Talk::new(model, std::slice::from_ref(has), Some(setting.clone()));
    Some(Box::new(talk))
}

impl Dialog for Talk {
    fn next(&mut self) -> Option<Exchange> {
        let has = *self.left.front()?;
        if self.waiting {
            return Some(Exchange {
                frame: None,
                wait: Duration::ZERO,
                read: true,
            });
        }
        self.reads = 0;
        if let Some(frame) = self.frame.take() {
            // A device that is not listened to does not answer a change.
            (self.step, self.waiting) = (Step::Changed, self.listens());
            return Some(Exchange {
                frame: Some(frame),
                wait: AFTER_CHANGE,
                read: self.waiting,
            });
        }
        (self.step, self.waiting) = (Step::Ask, true);
        self.sends = self.sends.saturating_add(1);
        Some(Exchange {
            frame: Some(Frame::new(Family::SteelSeries, question(has.ask())).ok()?),
            wait: if self.listens() { SETTLE } else { LATE },
            read: true,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(&has) = self.left.front().filter(|_| self.waiting) else {
            return;
        };
        self.reads = self.reads.saturating_add(1);
        let last = report.is_empty() || self.reads >= READS || !self.listens();
        let body = body(self.channel, report).unwrap_or_default();
        if self.step == Step::Changed {
            // With or without it the setting is asked for.
            let sent = [SET_RATE, SET_RADIO_RATE, SET_RADIO_STAGES];
            if last || body.first().is_some_and(|b| sent.contains(b)) {
                self.waiting = false;
            }
            return;
        }
        match has.value(body) {
            Some(value) => self.take(has, body, value),
            None if last => self.again_or(Err(ReadError::NoReply)),
            None => {}
        }
    }

    fn settings(&self) -> Settings {
        Settings {
            offers: self.all.iter().map(|h| h.offer()).collect(),
            values: self.values.clone(),
            not_tried: Vec::new(),
        }
    }
}

/// How long a keyboard takes to have the answer in its feature report.
pub(super) const LATE: Duration = Duration::from_millis(80);
