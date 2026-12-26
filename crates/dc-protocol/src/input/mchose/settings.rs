//! The settings of an L7 or A7 V2 mouse, and of a G3 V2 by its cable. The whole configuration is read, one value
//! is changed in it, all the rest goes back as it came, and it is read again.

use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::{Dpi, DpiStages, InputField, InputSetting, LiftOff, Limits, Offer};

use super::super::settings::{Dialog, Settings};
use super::super::{Conversation, Exchange, Family, Frame, Model, Plug};
use super::{Battery, G3, HUB, g3, hub, models};

/// How often a question is sent before the device counts as silent.
const SENDS: u8 = 4;
/// The most reports read for one question.
const READS: u8 = 16;

const ULTRA: &str =
    "the maker's driver writes this model's resolutions another way, which is not built";

/// Where the dialog is.
#[derive(Debug)]
enum At {
    /// Asking which mouse is there, through a receiver too.
    Mouse(Box<Battery>),
    /// Reading the configuration; `after` once it was written.
    Read {
        after: bool,
    },
    /// Writing it.
    Write(Vec<u8>),
    Done,
}

#[derive(Debug)]
struct Talk {
    model: &'static Model,
    wanted: Option<InputSetting>,
    at: At,
    sends: u8,
    reads: u8,
    waiting: bool,
    /// The mouse's own product id.
    product: u16,
    offers: Vec<Offer>,
    values: Vec<(InputField, Result<InputSetting, ReadError>)>,
}

/// Whether the configuration of `model` can be read: not of the V3 family, and of a G3 only by its cable.
fn readable(model: &Model) -> bool {
    match model.variant {
        HUB => true,
        G3 => model.plug == Plug::Cable,
        _ => false,
    }
}

fn talk(model: &'static Model, wanted: Option<InputSetting>) -> Option<Box<dyn Dialog>> {
    if !readable(model) {
        return None;
    }
    let at = if model.variant == HUB {
        At::Mouse(Box::new(Battery::new(model)))
    } else {
        At::Read { after: false }
    };
    Some(Box::new(Talk {
        model,
        wanted,
        at,
        sends: 0,
        reads: 0,
        waiting: false,
        product: model.product,
        offers: Vec::new(),
        values: Vec::new(),
    }))
}

/// Asks for every setting.
#[must_use]
pub fn read(model: &'static Model) -> Option<Box<dyn Dialog>> {
    talk(model, None)
}

/// Changes one setting; `None` for a value the device cannot hold.
#[must_use]
pub fn change(model: &'static Model, wanted: &InputSetting) -> Option<Box<dyn Dialog>> {
    if let (G3, InputSetting::DpiStages(stages)) = (model.variant, wanted) {
        // It has one resolution for both directions.
        if stages.stages.iter().any(|d| d.x != d.y) {
            return None;
        }
    }
    talk(model, Some(wanted.clone()))
}

fn offer(field: InputField, limits: Limits) -> Offer {
    Offer {
        field,
        limits,
        read_only: None,
        kept: true,
    }
}

fn range(min: u16, max: u16, step: u16) -> Limits {
    Limits::Range { min, max, step }
}

fn resolutions(min: u16, max: u16) -> Limits {
    Limits::Dpi {
        min,
        max,
        step: 50,
        stages: 6,
    }
}

/// What both protocols have: seconds until it sleeps, of at most `minutes`, the key delay and straight lines.
fn shared(rates: &[u16], minutes: u16, debounce: u16) -> [Offer; 4] {
    [
        offer(InputField::PollingRate, Limits::Choices(rates.to_vec())),
        offer(
            InputField::SleepAfter,
            range(0, minutes.saturating_mul(60), 60),
        ),
        offer(InputField::Debounce, range(0, debounce, 1)),
        offer(InputField::StraightLines, Limits::Fixed),
    ]
}

/// The settings of the L7 or A7 V2 mouse `product`, by `model`.
fn hub_offers(model: &Model, product: u16) -> Vec<Offer> {
    let Some(most) = models::most_dpi(product) else {
        return Vec::new();
    };
    let mut dpi = offer(InputField::DpiStages, resolutions(50, most));
    if models::is_ultra(product) {
        dpi.read_only = Some(ULTRA.to_owned());
    }
    // The 2.4G receiver of 0x100B is not the 8K one.
    let rates = if model.product == 0x100B {
        &hub::RATES[..3]
    } else {
        &hub::RATES[..]
    };
    let mut offers = vec![dpi];
    offers.extend(shared(rates, 60, u16::from(hub::MOST_DEBOUNCE)));
    offers
}

fn g3_offers(block: &g3::Block) -> Vec<Offer> {
    let mut offers = vec![offer(
        InputField::DpiStages,
        resolutions(g3::DPI.0, g3::DPI.1),
    )];
    offers.extend(shared(&g3::RATES, 100, 30));
    // By cable it may say nothing of it.
    if matches!(block[49], 1 | 2) {
        let heights = [LiftOff::Low, LiftOff::High].map(LiftOff::number);
        offers.push(offer(
            InputField::LiftOff,
            Limits::Choices(heights.to_vec()),
        ));
    }
    offers.push(offer(InputField::ScrollReversed, Limits::Fixed));
    offers
}

fn word(block: &[u8], at: usize) -> Option<u16> {
    let bytes = block.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes([*bytes.first()?, *bytes.get(1)?]))
}

fn put(block: &mut [u8], at: usize, value: u16) -> Option<()> {
    let bytes = block.get_mut(at..at.checked_add(2)?)?;
    bytes.copy_from_slice(&value.to_le_bytes());
    Some(())
}

fn minutes(byte: u8) -> InputSetting {
    InputSetting::SleepAfter(u16::from(byte).saturating_mul(60))
}

fn whole_minutes(seconds: u16) -> Option<u8> {
    u8::try_from(seconds / 60).ok()
}

/// The byte with the rate and the stage of the link that is used.
fn link_byte(model: &Model) -> usize {
    if model.plug == Plug::Cable { 1 } else { 2 }
}

fn hub_value(model: &Model, block: &[u8], field: InputField) -> Option<InputSetting> {
    let link = *block.get(link_byte(model))?;
    Some(match field {
        InputField::DpiStages => {
            let stage = |i: usize| {
                let x = word(block, 4 + 2 * i)?;
                let y = word(block, 51 + 2 * i)?;
                Some(Dpi { x, y })
            };
            let count = usize::from(*block.get(16)?);
            InputSetting::DpiStages(DpiStages {
                stages: (0..count).map(stage).collect::<Option<_>>()?,
                active: link & 0x0F,
            })
        }
        InputField::PollingRate => {
            InputSetting::PollingRate(*hub::RATES.get(usize::from(link >> 4))?)
        }
        InputField::SleepAfter => minutes(*block.get(19)?),
        InputField::Debounce => InputSetting::Debounce(*block.get(18)?),
        InputField::StraightLines => InputSetting::StraightLines(block.get(17)? & 0x08 != 0),
        _ => return None,
    })
}

fn hub_set(model: &Model, block: &mut [u8], wanted: &InputSetting) -> Option<()> {
    let at = link_byte(model);
    match wanted {
        InputSetting::DpiStages(wanted) => {
            let count = u8::try_from(wanted.stages.len()).ok()?;
            for (i, dpi) in wanted.stages.iter().enumerate() {
                put(block, 4 + 2 * i, dpi.x)?;
                put(block, 51 + 2 * i, dpi.y)?;
            }
            *block.get_mut(16)? = count;
            // The other link's stage stays, unless there is no such stage any more.
            for byte in block.get_mut(1..3)? {
                let stage = (*byte & 0x0F).min(count.saturating_sub(1));
                *byte = *byte & 0xF0 | stage;
            }
            let byte = block.get_mut(at)?;
            *byte = *byte & 0xF0 | wanted.active;
        }
        InputSetting::PollingRate(rate) => {
            let index = hub::RATES.iter().position(|r| r == rate)?;
            let byte = block.get_mut(at)?;
            *byte = *byte & 0x0F | u8::try_from(index).ok()? << 4;
        }
        InputSetting::SleepAfter(seconds) => *block.get_mut(19)? = whole_minutes(*seconds)?,
        InputSetting::Debounce(ms) => *block.get_mut(18)? = *ms,
        InputSetting::StraightLines(on) => {
            let byte = block.get_mut(17)?;
            *byte = *byte & !0x08 | u8::from(*on) << 3;
        }
        _ => return None,
    }
    Some(())
}

/// Offsets in the G3's answer, without the report's number.
fn g3_value(block: &[u8], field: InputField) -> Option<InputSetting> {
    let byte = |at: usize| block.get(at).copied();
    Some(match field {
        InputField::DpiStages => {
            let stage = |i: usize| word(block, 13 + 2 * i).map(|d| Dpi { x: d, y: d });
            InputSetting::DpiStages(DpiStages {
                stages: (0..usize::from(byte(11)?))
                    .map(stage)
                    .collect::<Option<_>>()?,
                active: byte(12)?.checked_sub(1)?,
            })
        }
        InputField::PollingRate => {
            InputSetting::PollingRate(*g3::RATES.get(usize::from(byte(10)?.checked_sub(1)?))?)
        }
        InputField::SleepAfter => minutes(byte(52)?),
        InputField::Debounce => InputSetting::Debounce(byte(51)?),
        InputField::StraightLines => InputSetting::StraightLines(byte(50)? & 1 != 0),
        InputField::LiftOff => InputSetting::LiftOff(match byte(49)? {
            1 => LiftOff::Low,
            2 => LiftOff::High,
            _ => return None,
        }),
        InputField::ScrollReversed => InputSetting::ScrollReversed(byte(48)? == 1),
        _ => return None,
    })
}

fn g3_set(block: &mut [u8], wanted: &InputSetting) -> Option<()> {
    let (at, value) = match wanted {
        InputSetting::DpiStages(wanted) => {
            for (i, dpi) in wanted.stages.iter().enumerate() {
                put(block, 13 + 2 * i, dpi.x)?;
            }
            *block.get_mut(11)? = u8::try_from(wanted.stages.len()).ok()?;
            (12, wanted.active.checked_add(1)?)
        }
        InputSetting::PollingRate(rate) => {
            let index = g3::RATES.iter().position(|r| r == rate)?;
            (10, u8::try_from(index).ok()?.checked_add(1)?)
        }
        InputSetting::SleepAfter(seconds) => (52, whole_minutes(*seconds)?),
        InputSetting::Debounce(ms) => (51, *ms),
        InputSetting::StraightLines(on) => (50, *block.get(50)? & !1 | u8::from(*on)),
        InputSetting::LiftOff(LiftOff::Low) => (49, 1),
        InputSetting::LiftOff(LiftOff::High) => (49, 2),
        InputSetting::ScrollReversed(on) => (48, u8::from(*on)),
        _ => return None,
    };
    *block.get_mut(at)? = value;
    Some(())
}

impl Talk {
    fn question(&self) -> Vec<u8> {
        if self.model.variant == HUB {
            hub::question(hub::CONFIG)
        } else {
            g3::question(g3::CONFIG)
        }
    }

    /// The configuration in `report`, when it is one.
    fn block(&self, report: &[u8]) -> Option<Vec<u8>> {
        if self.model.variant == HUB {
            let data = hub::answer(hub::CONFIG, report)?;
            hub::block(&data).map(|b| b.to_vec())
        } else {
            let body = g3::answer(g3::CONFIG, report)?;
            g3::block(body).map(|b| b.to_vec())
        }
    }

    /// The report that writes `block` with the wanted value in it.
    fn write(&self, mut block: Vec<u8>) -> Option<Vec<u8>> {
        let wanted = self.wanted.as_ref()?;
        if self.model.variant == HUB {
            hub_set(self.model, &mut block, wanted)?;
            Some(hub::write(&block.try_into().ok()?))
        } else {
            g3_set(&mut block, wanted)?;
            Some(g3::write(&block.try_into().ok()?))
        }
    }

    fn value(&self, block: &[u8], field: InputField) -> Result<InputSetting, ReadError> {
        let value = if self.model.variant == HUB {
            hub_value(self.model, block, field)
        } else {
            g3_value(block, field)
        };
        value.ok_or(ReadError::NotReported)
    }

    /// Takes in a configuration.
    fn take(&mut self, block: Vec<u8>, after: bool) {
        self.offers = if self.model.variant == HUB {
            hub_offers(self.model, self.product)
        } else {
            let whole = block.as_slice().try_into();
            whole.map(|b| g3_offers(&b)).unwrap_or_default()
        };
        self.at = At::Done;
        let Some(wanted) = &self.wanted else {
            self.values = self
                .offers
                .iter()
                .map(|o| (o.field, self.value(&block, o.field)))
                .collect();
            return;
        };
        let field = wanted.field();
        if after {
            self.values = vec![(field, self.value(&block, field))];
        } else if self.offers.iter().any(|o| o.takes(wanted)) {
            // The mouse that is there now may take less than the one that was read before.
            if let Some(report) = self.write(block) {
                self.at = At::Write(report);
            }
        }
    }

    /// The configuration did not come.
    fn silent(&mut self) {
        self.waiting = false;
        if self.sends < SENDS {
            return;
        }
        if let (At::Read { after: true }, Some(wanted)) = (&self.at, &self.wanted) {
            self.values = vec![(wanted.field(), Err(ReadError::NoReply))];
        }
        self.at = At::Done;
    }
}

impl Dialog for Talk {
    fn next(&mut self) -> Option<Exchange> {
        if let At::Mouse(battery) = &mut self.at {
            if let Some(next) = battery.next() {
                return Some(next);
            }
            let there = battery.is_there();
            self.product = battery.product().unwrap_or(self.model.product);
            let known = there && models::most_dpi(self.product).is_some();
            self.at = if known {
                At::Read { after: false }
            } else {
                At::Done
            };
        }
        match &self.at {
            At::Mouse(_) | At::Done => None,
            At::Write(report) => {
                let frame = Frame::new(Family::Mchose, report.clone()).ok()?;
                let wait = if self.model.variant == HUB {
                    hub::SETTLE
                } else {
                    g3::SETTLE
                };
                self.at = At::Read { after: true };
                (self.sends, self.waiting) = (0, false);
                Some(Exchange {
                    frame: Some(frame),
                    wait,
                    read: false,
                })
            }
            At::Read { .. } if self.waiting => Some(Exchange {
                frame: None,
                wait: Duration::ZERO,
                read: true,
            }),
            At::Read { .. } => {
                let frame = Frame::new(Family::Mchose, self.question()).ok()?;
                self.sends = self.sends.saturating_add(1);
                self.reads = 0;
                self.waiting = true;
                Some(Exchange {
                    frame: Some(frame),
                    wait: self.model.wait,
                    read: true,
                })
            }
        }
    }

    fn answer(&mut self, report: &[u8]) {
        if let At::Mouse(battery) = &mut self.at {
            return battery.answer(report);
        }
        let At::Read { after } = self.at else {
            return;
        };
        if let Some(block) = self.block(report) {
            return self.take(block, after);
        }
        self.reads = self.reads.saturating_add(1);
        // A feature report is read once per question; input reports may be others that the mouse sends by itself.
        if report.is_empty() || self.model.variant == HUB || self.reads >= READS {
            self.silent();
        }
    }

    fn settings(&self) -> Settings {
        // Writes were tried on an L7 Pro and an L7 Pro+, and on a G3 V2.
        let tried = self.model.variant == G3 || matches!(self.product, 0x00B0 | 0x4015);
        let changeable = self.offers.iter().filter(|o| o.read_only.is_none());
        Settings {
            offers: self.offers.clone(),
            values: self.values.clone(),
            not_tried: if tried {
                Vec::new()
            } else {
                changeable.map(|o| o.field).collect()
            },
            new_effects: Vec::new(),
            stored: None,
        }
    }
}
