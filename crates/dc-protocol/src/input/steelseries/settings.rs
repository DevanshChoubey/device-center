//! What a mouse or keyboard is set to.
//!
//! Every setting has one command: with bit 7 it asks, without it it changes. A receiver takes both with `40` added, and
//! passes them on to the mouse. Shown is what follows the command, in the answer and in the change alike.
//!
//! | Device | Asks | What follows |
//! | --- | --- | --- |
//! | Rival 3 Gen 2 | `AB` | the report rate: 1 to 4 are 1000, 500, 250 and 125 Hz |
//! | the same | `B4` | count, active, then five times the sensor value left-right and the one forward-back |
//! | the same | `A3` | the brightness in percent |
//! | Prime Mini, Rival 5 | `AB` | the same report rate |
//! | Aerox 3 Wireless Gen 2 | `ED`, `AD` by cable | count, active, then five times left-right, forward-back (16 bits each), lift |
//! | the same | `EB`, `AB` by cable | the report rate by radio, the one by cable: 0 to 5 are 4000 to 125 Hz |
//! | Aerox 9 Wireless | `ED`, `AD` by cable | count, active, then five sensor values |
//! | the same | `EB`, `AB` by cable | the report rate: 0 to 3 are 1000 to 125 Hz |
//! | the same | `E3`, `A3` by cable | brightness (0 to 15), brightness when idle, smart, 0, milliseconds until idle (32 bits) |
//! | the same, by receiver only | `E9` | milliseconds until it sleeps (32 bits); 0 is never |
//! | Rival Pro | `B4` | count, active, then five times left-right, forward-back, lift, landing |
//! | the same | `AD` | count, active, then five times the rate of the sensor and of the radio: 0 to 6 are 8000 to 125 Hz |
//! | the same | `A9` | milliseconds until it sleeps (32 bits) |
//! | the same | `9C` | the click response in milliseconds (32 bits) |
//! | Rival 3 Wireless | `A0` | count, active from 1, then five sensor values of 16 bits |
//! | the same, and its Gen 2 | `97` | the report rate: 0 to 3 are 1000 to 125 Hz |
//! | the same two | `AB` | two power savings, seconds until the light dims, seconds until it sleeps (16 bits each) |
//! | Apex 3 TKL | `A3`, a feature report | the brightness: 0 to 16. The change is an output report |
//!
//! An answer starts with the question, those of a Rival Pro then with a 0. Those of a Rival 3 Wireless start with
//! neither.
//!
//! The answer to a change only says that it arrived, so the setting is asked for after every change. The command that
//! saves is sent only when the person asks for it (`super::unread`), so what a device does not keep by itself is lost when it is unplugged ([`Offer::kept`]).

use std::collections::VecDeque;
use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::{Dpi, DpiStages, InputField, InputSetting, LightZone, Limits, Offer};

use super::{
    AIR_LIGHT, ASKS, BRIGHTNESS, CLICK, LEVELS, PLAIN_RATE, PLAIN_STAGES, POWER, RADIO_RATE,
    RADIO_SLEEP, RADIO_STAGES, RATE, READS, SENDS, SETTLE, SLEEP, STAGES, STAGES_PRO, body, packet,
    question,
};
use crate::input::settings::{Dialog, Settings};
use crate::input::{Channel, Exchange, Family, Frame, Model};

/// The rates of the codes 1 to 4 of a Rival 3 Gen 2 and a Prime Mini, and 0 to 3 of a Rival 3 Wireless, in Hz.
const RATES: [u16; 4] = [1000, 500, 250, 125];
/// The rates of the codes 0 to 5 of an Aerox 3 Wireless Gen 2.
const RADIO_RATES: [u16; 6] = [4000, 2000, 1000, 500, 250, 125];
/// The code of the highest rate it has by cable, 1000 Hz.
const HIGHEST_BY_CABLE: u8 = 2;
/// The rates of the codes 0 to 6 of a Rival Pro.
const PRO_RATES: [u16; 7] = [8000, 4000, 2000, 1000, 500, 250, 125];
/// The most stages a mouse has.
const MOST: u8 = 5;
/// The Rival 3 Gen 2.
const CORE_PRODUCT: u16 = 0x1870;
/// The length of a stage of it.
const CORE_STAGE: usize = 2;
/// The length of a stage of an Aerox 3 Wireless Gen 2.
const STAGE: usize = 5;
/// That of a Rival Pro.
const PRO_STAGE: usize = 6;
/// Its lowest and highest DPI, and the distance between two.
const GEN2_DPI: (u16, u16, u16) = (50, 26_000, 50);
/// Those of a Rival Pro.
const PRO_DPI: (u16, u16, u16) = (1, 65_000, 1);
/// Those of the mice with sensor values.
const SENSOR_DPI: (u16, u16, u16) = (100, 18_000, 100);
/// Those of a Rival 3 Gen 2.
const CORE_DPI: (u16, u16, u16) = (200, 8500, 100);
/// The highest lift and landing of a stage of a Rival Pro.
const PRO_LIFT: u8 = 10;
/// The seconds until it sleeps that a mouse takes: 1 to 20 minutes.
const SLEEPS: (u16, u16, u16) = (60, 1200, 60);
/// The same for an Aerox 9 Wireless, where 0 is never.
const AIR_SLEEPS: (u16, u16, u16) = (0, 1200, 60);
/// The most milliseconds of its click response.
const MOST_CLICK: u8 = 20;
/// The highest brightness of an Aerox 9 Wireless.
const AIR_LEVELS: u8 = 15;
/// The longest time until it is idle, in milliseconds.
const MOST_IDLE: u32 = 1_200_000;
/// How long it needs after a change before it tells the new value.
const AFTER_CHANGE: Duration = Duration::from_millis(300);
/// The same for the report rate of an Aerox 9 Wireless: it finds its receiver again first.
const AFTER_RADIO: Duration = Duration::from_millis(1500);

/// The sensor values of a Rival 3 Wireless and an Aerox 9 Wireless for 100, 200, and so on up to 18000 DPI.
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

/// The sensor values of a Rival 3 Gen 2 for 200, 300, and so on up to 8500 DPI. Official: GG 121.0.0, `rival-3-v2.lisp`, as
/// `OpenMouse` mouse-protocol da38edb5 has it (`src/steelseries/rival-3-v2.ts` L62-L77). `rivalcfg` 189ff05f has the same.
#[rustfmt::skip]
const CORE: [u8; 84] = [
    0x04, 0x06, 0x08, 0x0B, 0x0D, 0x0F, 0x12, 0x14, 0x16, 0x19, 0x1B, 0x1D, 0x20, 0x22, 0x24, 0x27, 0x29, 0x2B,
    0x2E, 0x30, 0x32, 0x34, 0x37, 0x39, 0x3B, 0x3E, 0x40, 0x42, 0x45, 0x47, 0x49, 0x4C, 0x4E, 0x50, 0x53, 0x55,
    0x57, 0x5A, 0x5C, 0x5E, 0x61, 0x63, 0x65, 0x68, 0x6A, 0x6C, 0x6F, 0x71, 0x73, 0x76, 0x78, 0x7A, 0x7D, 0x7F,
    0x81, 0x84, 0x86, 0x88, 0x8B, 0x8D, 0x8F, 0x92, 0x94, 0x96, 0x99, 0x9B, 0x9D, 0xA0, 0xA2, 0xA4, 0xA7, 0xA9,
    0xAB, 0xAD, 0xB0, 0xB2, 0xB4, 0xB7, 0xB9, 0xBC, 0xBE, 0xC0, 0xC3, 0xC5,
];

fn code(rates: &[u16], hertz: u16) -> Option<u8> {
    u8::try_from(rates.iter().position(|r| *r == hertz)?).ok()
}

/// The rate of `code` of a Rival 3 Gen 2, in Hz.
fn hertz(code: u8) -> Option<u16> {
    let at = usize::from(code).checked_sub(1)?;
    RATES.get(at).copied()
}

/// A brightness in percent; `None` above the highest level.
fn percent(level: u8, highest: u8) -> Option<u8> {
    let half = u16::from(highest).checked_div(2)?;
    let parts = u16::from(level).checked_mul(100)?.checked_add(half)?;
    let percent = parts.checked_div(u16::from(highest))?;
    u8::try_from(percent).ok().filter(|_| level <= highest)
}

/// The level of a brightness that [`percent`] gives.
fn level(wanted: u8, highest: u8) -> Option<u8> {
    (0..=highest).find(|l| percent(*l, highest) == Some(wanted))
}

fn levels(highest: u8) -> Limits {
    let all = (0..=highest).filter_map(|l| percent(l, highest));
    Limits::Choices(all.map(u16::from).collect())
}

/// Whether `code` is one that `command` answers with. Only for a device without a battery.
pub(super) fn says(command: u8, code: u8) -> bool {
    match command {
        RATE => hertz(code).is_some(),
        BRIGHTNESS => code <= LEVELS,
        _ => false,
    }
}

/// Whether `value` is one of `limits`: the lowest, the highest and the distance between two.
fn within(value: u16, (min, max, step): (u16, u16, u16)) -> bool {
    let steps = value.checked_sub(min).and_then(|v| v.checked_rem(step));
    value <= max && steps == Some(0)
}

/// Whether `bytes`, a report with its number, is exactly a change of a setting, with values that a device takes. That it
/// is one of the device in hand is checked where the dialog is made.
pub(super) fn is_change(bytes: &[u8]) -> bool {
    let [0, command, data @ ..] = bytes else {
        return false;
    };
    if packet(&[]).len() != bytes.len() || command & ASKS != 0 {
        return false;
    }
    let one = |most: u8| matches!(alone(data, 1), Some([code]) if *code <= most);
    match command | ASKS {
        // Two wired kinds, and the power settings of a Rival 3 Wireless.
        RATE => one(4) || radio_rate(data) || power(data),
        RADIO_RATE => one(3) || radio_rate(data),
        STAGES => gen2_stages(data) || air_stages(data) || pro_rates(data),
        RADIO_STAGES => gen2_stages(data) || air_stages(data),
        // Those of a Rival 3 Gen 2 have another layout, and pass for that mouse alone: `own_of`.
        STAGES_PRO => pro_stages(data),
        PLAIN_STAGES => matches!(alone(data, 12).and_then(plain_stages), Some(Ok(_))),
        PLAIN_RATE => one(3),
        SLEEP => alone(data, 4)
            .and_then(seconds)
            .is_some_and(|s| within(s, SLEEPS)),
        RADIO_SLEEP => alone(data, 4)
            .and_then(seconds)
            .is_some_and(|s| within(s, AIR_SLEEPS)),
        CLICK => matches!(alone(data, 4), Some([0..=MOST_CLICK, 0, 0, 0])),
        BRIGHTNESS => one(LEVELS) || light(data),
        AIR_LIGHT => light(data),
        _ => false,
    }
}

/// The count, the one in use and the five slots of `length` bytes of a change of stages.
fn slots(data: &[u8], length: usize) -> Option<(usize, std::slice::Chunks<'_, u8>)> {
    let all = length.checked_mul(usize::from(MOST))?.checked_add(2)?;
    let [count @ 1..=MOST, active, slots @ ..] = alone(data, all)? else {
        return None;
    };
    (active < count).then(|| (usize::from(*count), slots.chunks(length)))
}

/// Whether the first four bytes of a slot are two resolutions.
fn is_dpi(slot: &[u8], limits: (u16, u16, u16)) -> bool {
    let mut two = slot.chunks(2).take(2);
    two.all(|v| matches!(v, [a, b] if within(u16::from_le_bytes([*a, *b]), limits)))
}

fn gen2_stages(data: &[u8]) -> bool {
    slots(data, STAGE)
        .is_some_and(|(used, mut all)| all.by_ref().take(used).all(|s| is_dpi(s, GEN2_DPI)))
}

fn air_stages(data: &[u8]) -> bool {
    let used = slots(data, 1);
    used.is_some_and(|(used, mut all)| {
        all.by_ref()
            .take(used)
            .all(|s| s.iter().all(|v| SENSOR.contains(v)))
    })
}

/// The stages of a Rival 3 Gen 2.
fn core_stages(data: &[u8]) -> bool {
    slots(data, CORE_STAGE).is_some_and(|(used, mut all)| {
        all.by_ref()
            .take(used)
            .all(|s| s.iter().all(|v| CORE.contains(v)))
    })
}

/// The command of `bytes`, a report with its number, when it is a change that only `product` takes: the brightness of a Rival 3
/// Gen 2, which has more levels than others, or its stages.
pub(super) fn own_of(product: u16, bytes: &[u8]) -> Option<u8> {
    let [0, command, data @ ..] = bytes else {
        return None;
    };
    let fits = match command | ASKS {
        BRIGHTNESS => matches!(alone(data, 1), Some([0..=100])),
        STAGES_PRO => core_stages(data),
        _ => false,
    };
    let changes = command & ASKS == 0 && bytes.len() == packet(&[]).len();
    (product == CORE_PRODUCT && changes && fits).then_some(*command)
}

fn pro_stages(data: &[u8]) -> bool {
    let lifts = |s: &[u8]| s.iter().skip(4).all(|l| *l <= PRO_LIFT);
    slots(data, PRO_STAGE).is_some_and(|(used, all)| {
        all.enumerate()
            .all(|(at, s)| lifts(s) && (at >= used || is_dpi(s, PRO_DPI)))
    })
}

/// The sensor is never faster than the radio.
fn pro_rates(data: &[u8]) -> bool {
    slots(data, 2).is_some_and(|(used, all)| {
        all.enumerate().all(|(at, s)| match s {
            [sensor @ 0..=6, radio @ 0..=6] => at >= used || sensor >= radio,
            _ => false,
        })
    })
}

/// The rate by cable goes along, as the maker's app sends it: the same, or its highest.
fn radio_rate(data: &[u8]) -> bool {
    matches!(alone(data, 2), Some([radio @ 0..=5, cable]) if *cable == (*radio).max(HIGHEST_BY_CABLE))
}

fn power(data: &[u8]) -> bool {
    matches!(alone(data, 6), Some([0 | 1, 0..=100, _, _, low, high])
        if within(u16::from_le_bytes([*low, *high]), SLEEPS))
}

/// The light settings of an Aerox 9 Wireless.
fn light(data: &[u8]) -> bool {
    match alone(data, 8) {
        Some([0..=AIR_LEVELS, 0..=AIR_LEVELS, 0 | 1, 0, a, b, c, d]) => {
            u32::from_le_bytes([*a, *b, *c, *d]) <= MOST_IDLE
        }
        _ => false,
    }
}

/// Whole seconds, from milliseconds of 32 bits.
fn seconds(bytes: &[u8]) -> Option<u16> {
    let ms = u32::from_le_bytes(*bytes.first_chunk()?);
    let whole = ms.checked_rem(1000)? == 0;
    let seconds = u16::try_from(ms.checked_div(1000)?).ok()?;
    whole.then_some(seconds)
}

/// The settings of `all` that nobody was seen to change on `model`.
fn not_tried(model: &Model, all: &[Has]) -> Vec<InputField> {
    let new = |has: &Has| match model.product {
        // The mice of the same rows were changed: `docs/input-id-audit.md`.
        0x1872 | 0x1874 | 0x1876 | 0x184D | 0x183C | 0x183E => true,
        0x1892 => matches!(has, Has::Gen2Rate(_)),
        CORE_PRODUCT => matches!(has, Has::CoreBrightness),
        _ => false,
    };
    all.iter().filter(|h| new(h)).map(|h| h.field()).collect()
}

/// How a wireless mouse is connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    Receiver,
    Cable,
}

/// One setting of one model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Has {
    /// Rival 3 Gen 2, and Prime Mini.
    Rate,
    /// Rival 3 Gen 2.
    CoreStages,
    CoreBrightness,
    /// Aerox 3 Wireless Gen 2.
    Gen2Stages(By),
    Gen2Rate(By),
    /// Aerox 9 Wireless.
    AirStages(By),
    AirRate(By),
    AirBrightness(By),
    /// The same by its receiver alone, and not of the `WoW` Edition.
    AirSleep,
    /// Rival Pro.
    ProStages,
    ProRate,
    ProSleep,
    ProClick,
    /// Rival 3 Wireless, and the last two also its Gen 2.
    PlainStages,
    PlainRate,
    PlainSleep,
    /// Apex 3 TKL.
    Brightness,
}

fn has(model: &Model) -> &'static [Has] {
    match model.product {
        CORE_PRODUCT => &[Has::Rate, Has::CoreStages, Has::CoreBrightness],
        0x184D | 0x183C | 0x183E => &[Has::Rate],
        0x1890 => &[Has::Gen2Stages(By::Receiver), Has::Gen2Rate(By::Receiver)],
        0x1892 => &[Has::Gen2Stages(By::Cable), Has::Gen2Rate(By::Cable)],
        0x1858 => &[
            Has::AirStages(By::Receiver),
            Has::AirRate(By::Receiver),
            Has::AirBrightness(By::Receiver),
            Has::AirSleep,
        ],
        // Without the report rate: [`super::left_out`].
        0x1874 => &[
            Has::AirStages(By::Receiver),
            Has::AirBrightness(By::Receiver),
        ],
        0x1876 => &[Has::AirStages(By::Cable), Has::AirBrightness(By::Cable)],
        0x185A => &[
            Has::AirStages(By::Cable),
            Has::AirRate(By::Cable),
            Has::AirBrightness(By::Cable),
        ],
        0x1880 => &[Has::ProStages, Has::ProRate, Has::ProSleep, Has::ProClick],
        0x1830 => &[Has::PlainStages, Has::PlainRate, Has::PlainSleep],
        0x1872 => &[Has::PlainRate, Has::PlainSleep],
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
            // The Rival Pro has another setting under the number of the first ones by cable.
            Self::Gen2Stages(By::Cable) | Self::AirStages(By::Cable) | Self::ProRate => STAGES,
            Self::Gen2Stages(By::Receiver) | Self::AirStages(By::Receiver) => RADIO_STAGES,
            Self::Rate | Self::Gen2Rate(By::Cable) | Self::AirRate(By::Cable) => RATE,
            Self::Gen2Rate(By::Receiver) | Self::AirRate(By::Receiver) => RADIO_RATE,
            Self::AirBrightness(By::Receiver) => AIR_LIGHT,
            Self::ProStages | Self::CoreStages => STAGES_PRO,
            Self::ProSleep => SLEEP,
            Self::AirSleep => RADIO_SLEEP,
            Self::ProClick => CLICK,
            Self::PlainStages => PLAIN_STAGES,
            Self::PlainRate => PLAIN_RATE,
            Self::PlainSleep => POWER,
            Self::Brightness | Self::CoreBrightness | Self::AirBrightness(By::Cable) => BRIGHTNESS,
        }
    }

    /// The command that changes it.
    fn set(self) -> u8 {
        self.ask() & !ASKS
    }

    /// Whether its answer starts with the question. If not, it counts only when it came twice.
    fn echoes(self) -> bool {
        !matches!(self, Self::PlainStages | Self::PlainRate | Self::PlainSleep)
    }

    /// How long the device needs after a change.
    fn settles(self) -> Duration {
        match self {
            Self::AirRate(By::Receiver) => AFTER_RADIO,
            Self::AirRate(By::Cable)
            | Self::Rate
            | Self::CoreStages
            | Self::CoreBrightness
            | Self::Gen2Stages(_)
            | Self::Gen2Rate(_)
            | Self::AirStages(_)
            | Self::AirBrightness(_)
            | Self::AirSleep
            | Self::ProStages
            | Self::ProRate
            | Self::ProSleep
            | Self::ProClick
            | Self::PlainStages
            | Self::PlainRate
            | Self::PlainSleep
            | Self::Brightness => AFTER_CHANGE,
        }
    }

    fn offer(self) -> Offer {
        let rates = |all: &[u16]| Limits::Choices(all.iter().rev().copied().collect());
        let stages = |(min, max, step)| Limits::Dpi {
            fewest: 1,
            min,
            max,
            step,
            stages: MOST,
        };
        let limits = match self {
            // By cable the two highest of an Aerox 3 Wireless Gen 2 are missing: they are only for the radio.
            Self::Rate | Self::AirRate(_) | Self::PlainRate | Self::Gen2Rate(By::Cable) => {
                rates(&RATES)
            }
            Self::Gen2Rate(By::Receiver) => rates(&RADIO_RATES),
            Self::ProRate => rates(&PRO_RATES),
            Self::Gen2Stages(_) => stages(GEN2_DPI),
            Self::AirStages(_) | Self::PlainStages => stages(SENSOR_DPI),
            Self::ProStages => stages(PRO_DPI),
            Self::CoreStages => stages(CORE_DPI),
            Self::CoreBrightness => levels(100),
            Self::PlainSleep | Self::ProSleep => {
                let (min, max, step) = SLEEPS;
                Limits::Range { min, max, step }
            }
            Self::AirSleep => {
                let (min, max, step) = AIR_SLEEPS;
                Limits::Range { min, max, step }
            }
            Self::ProClick => Limits::Range {
                min: 0,
                max: MOST_CLICK.into(),
                step: 1,
            },
            Self::Brightness => levels(LEVELS),
            Self::AirBrightness(_) => levels(AIR_LEVELS),
        };
        Offer {
            field: self.field(),
            limits,
            read_only: None,
            // Without the command that saves. A real Rival 3 Gen 2 kept its DPI without it, not its report rate
            // (steelseriesgg-rs 7805ec17, `.claude/rules/experimental-protocol.md` L85, L93).
            kept: self == Self::CoreStages,
        }
    }

    fn field(self) -> InputField {
        match self {
            Self::Rate | Self::Gen2Rate(_) | Self::AirRate(_) | Self::ProRate | Self::PlainRate => {
                InputField::PollingRate
            }
            Self::Gen2Stages(_)
            | Self::AirStages(_)
            | Self::ProStages
            | Self::PlainStages
            | Self::CoreStages => InputField::DpiStages,
            Self::PlainSleep | Self::ProSleep | Self::AirSleep => InputField::SleepAfter,
            Self::ProClick => InputField::Debounce,
            Self::Brightness => InputField::Brightness(LightZone::Keys),
            Self::AirBrightness(_) | Self::CoreBrightness => {
                InputField::Brightness(LightZone::Whole)
            }
        }
    }

    /// What follows the question in an answer; `None` when it answers something else.
    fn data(self, body: &[u8]) -> Option<&[u8]> {
        if !self.echoes() {
            return Some(body);
        }
        let (first, rest) = body.split_first()?;
        (*first == self.ask()).then_some(rest)
    }

    /// The same without the status that a Rival Pro puts first.
    fn values(self, body: &[u8]) -> Option<&[u8]> {
        let data = self.data(body)?;
        match self {
            Self::ProStages | Self::ProRate | Self::ProSleep | Self::ProClick => data.get(1..),
            Self::Rate
            | Self::CoreStages
            | Self::CoreBrightness
            | Self::Gen2Stages(_)
            | Self::Gen2Rate(_)
            | Self::AirStages(_)
            | Self::AirRate(_)
            | Self::AirBrightness(_)
            | Self::AirSleep
            | Self::PlainStages
            | Self::PlainRate
            | Self::PlainSleep
            | Self::Brightness => Some(data),
        }
    }

    /// The setting in an answer; `None` when it answers something else.
    fn value(self, body: &[u8]) -> Option<Result<InputSetting, ReadError>> {
        let data = self.data(body)?;
        Some(match self {
            Self::Rate => {
                let code = *data.first()?;
                let hertz = hertz(code).map(InputSetting::PollingRate);
                hertz.ok_or_else(|| invalid("report rate", u16::from(code)))
            }
            Self::Gen2Rate(By::Receiver) => rate(&RADIO_RATES, *data.first()?),
            Self::Gen2Rate(By::Cable) => rate(&RADIO_RATES, *data.get(1)?),
            Self::AirRate(_) => rate(&RATES, *data.first()?),
            Self::Gen2Stages(_) => {
                let [count, active, slots @ ..] = data else {
                    return None;
                };
                stages(*count, *active, slots.chunks(STAGE), two(GEN2_DPI.1))
            }
            Self::AirStages(_) => {
                let [count, active, slots @ ..] = data else {
                    return None;
                };
                stages(*count, *active, slots.chunks(1), sensor)
            }
            Self::CoreStages => {
                let [count, active, slots @ ..] = data else {
                    return None;
                };
                stages(*count, *active, slots.chunks(CORE_STAGE), core)
            }
            Self::AirSleep => {
                let [low, high, _, _, ..] = data else {
                    return None;
                };
                seconds(data)
                    .map(InputSetting::SleepAfter)
                    .ok_or_else(|| invalid("sleep time", u16::from_le_bytes([*low, *high])))
            }
            Self::CoreBrightness => brightness(*data.first()?, 100, LightZone::Whole),
            Self::ProStages | Self::ProRate | Self::ProSleep | Self::ProClick => match data {
                [0, data @ ..] => self.pro(data)?,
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
            Self::Brightness => brightness(*data.first()?, LEVELS, LightZone::Keys),
            Self::AirBrightness(_) => brightness(*data.first()?, AIR_LEVELS, LightZone::Whole),
        })
    }

    /// The setting in an answer of a Rival Pro, after its status.
    fn pro(self, data: &[u8]) -> Option<Result<InputSetting, ReadError>> {
        Some(match (self, data) {
            (Self::ProStages, [count, active, slots @ ..]) => {
                stages(*count, *active, slots.chunks(PRO_STAGE), two(PRO_DPI.1))
            }
            (Self::ProRate, [count, active, slots @ ..])
                if (1..=MOST).contains(count) && active < count =>
            {
                let used = slots.chunks(2).nth(usize::from(*active))?;
                rate(&PRO_RATES, *used.get(1)?)
            }
            (Self::ProSleep, [_, low, high, _, ..]) => seconds(data)
                .map(InputSetting::SleepAfter)
                .ok_or_else(|| invalid("sleep time", u16::from_le_bytes([*low, *high]))),
            (Self::ProClick, [ms @ 0..=MOST_CLICK, 0, 0, 0, ..]) => Ok(InputSetting::Debounce(*ms)),
            (Self::ProClick, [ms, more, ..]) => {
                Err(invalid("click response", u16::from_le_bytes([*ms, *more])))
            }
            _ => Err(ReadError::NotReported),
        })
    }

    /// The report that sets `wanted`. `before` is the answer with what is set now: what is not ours to change goes
    /// back as it is.
    fn change(self, wanted: &InputSetting, before: &[u8]) -> Option<Vec<u8>> {
        let before = self.values(before)?;
        let data = match wanted {
            InputSetting::PollingRate(rate) => self.change_rate(*rate, before)?,
            InputSetting::DpiStages(wanted) => self.change_stages(wanted, before)?,
            InputSetting::SleepAfter(wanted) if matches!(self, Self::ProSleep | Self::AirSleep) => {
                u32::from(*wanted).checked_mul(1000)?.to_le_bytes().to_vec()
            }
            InputSetting::SleepAfter(wanted) => {
                let mut data = before.get(..4)?.to_vec();
                data.extend(wanted.to_le_bytes());
                data
            }
            InputSetting::Debounce(ms) => vec![*ms],
            InputSetting::Brightness(_, wanted) if self == Self::Brightness => {
                vec![level(*wanted, LEVELS)?]
            }
            InputSetting::Brightness(_, wanted) if self == Self::CoreBrightness => vec![*wanted],
            InputSetting::Brightness(_, wanted) => {
                let mut data = before.get(..8)?.to_vec();
                *data.first_mut()? = level(*wanted, AIR_LEVELS)?;
                data
            }
            InputSetting::Dpi(_)
            | InputSetting::Sleep(..)
            | InputSetting::Wheel(_)
            | InputSetting::WheelAcceleration(_)
            | InputSetting::SmartReel(_)
            | InputSetting::LitFor(..)
            | InputSetting::Haptics(_)
            | InputSetting::WheelForce(_)
            | InputSetting::WheelRelease(_)
            | InputSetting::WheelStage(_)
            | InputSetting::KeyLight(_)
            | InputSetting::ScrollReversed(_)
            | InputSetting::KeysLit(_)
            | InputSetting::KeyOff(..)
            | InputSetting::PerformanceMode(_)
            | InputSetting::ThumbWheelReversed(_)
            | InputSetting::Rotation(_)
            | InputSetting::DynamicSensitivity(_)
            | InputSetting::SensitivityCurve(_)
            | InputSetting::ReceiverLamp(_)
            | InputSetting::ReceiverLamps(_)
            | InputSetting::ScreenBrightness(_)
            | InputSetting::More(..)
            | InputSetting::CrownSmooth(_)
            | InputSetting::PointerSpeed(_)
            | InputSetting::RapidAllTheWay(_)
            | InputSetting::FnKeysFirst(_)
            | InputSetting::Profile(_)
            | InputSetting::StageColours(_)
            | InputSetting::ArrowSwap(_)
            | InputSetting::LiftOff(_)
            | InputSetting::StraightLines(_)
            | InputSetting::MotionSync(_)
            | InputSetting::RippleControl(_)
            | InputSetting::SensorMode(_)
            | InputSetting::Light(..)
            | InputSetting::Layers(_)
            | InputSetting::DpiShift(_)
            | InputSetting::DpiStart(_)
            | InputSetting::DpiActive(_)
            | InputSetting::OnboardProfiles(_)
            | InputSetting::KeySystem(_)
            | InputSetting::LayoutOptions(_) => return None,
        };
        let mut report = vec![self.set()];
        report.extend(data);
        Some(packet(&report))
    }

    fn change_rate(self, wanted: u16, before: &[u8]) -> Option<Vec<u8>> {
        match self {
            Self::Rate => Some(vec![code(&RATES, wanted)?.checked_add(1)?]),
            Self::AirRate(_) | Self::PlainRate => Some(vec![code(&RATES, wanted)?]),
            Self::Gen2Rate(By::Receiver) => {
                let radio = code(&RADIO_RATES, wanted)?;
                Some(vec![radio, radio.max(HIGHEST_BY_CABLE)])
            }
            Self::Gen2Rate(By::Cable) => {
                let cable = code(&RADIO_RATES, wanted)?;
                // The rate by radio stays, when the two are a pair that the maker's app sends.
                let radio = before.first().copied();
                let radio = radio.filter(|r| (*r).max(HIGHEST_BY_CABLE) == cable);
                Some(vec![radio.unwrap_or(cable), cable])
            }
            Self::ProRate => {
                let code = code(&PRO_RATES, wanted)?;
                let mut data = before.get(..12)?.to_vec();
                let at = usize::from(*data.get(1)?).checked_mul(2)?.checked_add(2)?;
                data.get_mut(at..)?.get_mut(..2)?.fill(code);
                Some(data)
            }
            Self::Gen2Stages(_)
            | Self::CoreStages
            | Self::CoreBrightness
            | Self::AirStages(_)
            | Self::AirBrightness(_)
            | Self::AirSleep
            | Self::ProStages
            | Self::ProSleep
            | Self::ProClick
            | Self::PlainStages
            | Self::PlainSleep
            | Self::Brightness => None,
        }
    }

    fn change_stages(self, wanted: &DpiStages, before: &[u8]) -> Option<Vec<u8>> {
        let length = match self {
            Self::Gen2Stages(_) => STAGE,
            Self::ProStages => PRO_STAGE,
            Self::AirStages(_) => 1,
            Self::PlainStages | Self::CoreStages => 2,
            Self::Rate
            | Self::CoreBrightness
            | Self::Gen2Rate(_)
            | Self::AirRate(_)
            | Self::AirBrightness(_)
            | Self::AirSleep
            | Self::ProRate
            | Self::ProSleep
            | Self::ProClick
            | Self::PlainRate
            | Self::PlainSleep
            | Self::Brightness => return None,
        };
        let count = u8::try_from(wanted.stages.len()).ok()?;
        let plain = self == Self::PlainStages;
        let mut data = vec![count, wanted.active.checked_add(u8::from(plain))?];
        let end = length.checked_mul(usize::from(MOST))?.checked_add(2)?;
        data.extend_from_slice(before.get(2..end)?);
        if plain {
            // This one has nothing in the unused ones.
            data.get_mut(2..)?.fill(0);
        }
        for (slot, dpi) in data.get_mut(2..)?.chunks_mut(length).zip(&wanted.stages) {
            if length > 2 {
                let ([a, b], [c, d]) = (dpi.x.to_le_bytes(), dpi.y.to_le_bytes());
                slot.get_mut(..4)?.copy_from_slice(&[a, b, c, d]);
            } else if self == Self::CoreStages {
                slot.copy_from_slice(&[core_value(dpi.x)?, core_value(dpi.y)?]);
            } else {
                *slot.first_mut()? = sensor_value(*dpi)?;
            }
        }
        Some(data)
    }

    /// Whether the device can hold `wanted` at all: one with sensor values has one resolution for both directions.
    fn can_hold(self, wanted: &InputSetting) -> bool {
        match (self, wanted) {
            (Self::AirStages(_) | Self::PlainStages, InputSetting::DpiStages(wanted)) => {
                wanted.stages.iter().all(|d| sensor_value(*d).is_some())
            }
            _ => true,
        }
    }
}

fn brightness(value: u8, highest: u8, zone: LightZone) -> Result<InputSetting, ReadError> {
    percent(value, highest)
        .map(|p| InputSetting::Brightness(zone, p))
        .ok_or_else(|| invalid("brightness", u16::from(value)))
}

/// The sensor value of a resolution that is the same in both directions.
pub(super) fn sensor_value(dpi: Dpi) -> Option<u8> {
    let at = dpi.x.checked_div(100)?.checked_sub(1)?;
    let value = SENSOR.get(usize::from(at)).copied();
    value.filter(|_| dpi.x == dpi.y && within(dpi.x, SENSOR_DPI))
}

/// The resolution of a sensor value.
fn sensor(slot: &[u8]) -> Result<Dpi, ReadError> {
    let value = *slot.first().ok_or(ReadError::NotReported)?;
    let at = SENSOR.iter().position(|s| *s == value);
    let dpi = at.and_then(|at| u16::try_from(at.checked_add(1)?.checked_mul(100)?).ok());
    let dpi = dpi.ok_or_else(|| invalid("resolution", u16::from(value)))?;
    Ok(Dpi { x: dpi, y: dpi })
}

/// The sensor value of a Rival 3 Gen 2 for a resolution, and of a Rival 3 and an Aerox 3.
pub(super) fn core_value(dpi: u16) -> Option<u8> {
    let (lowest, _, step) = CORE_DPI;
    let at = dpi.checked_sub(lowest)?.checked_div(step)?;
    let value = CORE.get(usize::from(at)).copied();
    value.filter(|_| within(dpi, CORE_DPI))
}

/// The resolutions of a stage of a Rival 3 Gen 2.
fn core(slot: &[u8]) -> Result<Dpi, ReadError> {
    let [x, y] = slot else {
        return Err(ReadError::NotReported);
    };
    let one = |value: u8| {
        let (lowest, _, step) = CORE_DPI;
        let at = CORE.iter().position(|v| *v == value);
        let at = at.and_then(|at| u16::try_from(at).ok());
        let dpi = at.and_then(|at| at.checked_mul(step)?.checked_add(lowest));
        dpi.ok_or_else(|| invalid("resolution", u16::from(value)))
    };
    Ok(Dpi {
        x: one(*x)?,
        y: one(*y)?,
    })
}

/// Reads the two resolutions of a stage, neither above `highest`.
fn two(highest: u16) -> impl Fn(&[u8]) -> Result<Dpi, ReadError> {
    let one = move |low: u8, high: u8| {
        let dpi = u16::from_le_bytes([low, high]);
        if (1..=highest).contains(&dpi) {
            Ok(dpi)
        } else {
            Err(invalid("resolution", dpi))
        }
    };
    move |slot| match slot {
        [a, b, c, d, ..] => Ok(Dpi {
            x: one(*a, *b)?,
            y: one(*c, *d)?,
        }),
        _ => Err(ReadError::NotReported),
    }
}

fn stages<'a>(
    count: u8,
    active: u8,
    slots: impl Iterator<Item = &'a [u8]>,
    dpi: impl Fn(&[u8]) -> Result<Dpi, ReadError>,
) -> Result<InputSetting, ReadError> {
    if !(1..=MOST).contains(&count) {
        return Err(invalid("number of DPI stages", u16::from(count)));
    }
    if active >= count {
        return Err(invalid("active DPI stage", u16::from(active)));
    }
    let used = slots.take(usize::from(count)).map(dpi);
    let stages = used.collect::<Result<Vec<_>, _>>()?;
    if stages.len() < usize::from(count) {
        return Err(ReadError::NotReported);
    }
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
            let [_, 0] = slot else { return None };
            sensor(slot).ok()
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
    model: &'static Model,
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
    fn new(model: &'static Model, asked: &[Has], change: Option<InputSetting>) -> Self {
        Self {
            model,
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
        match self.model.channel {
            Channel::Interrupt { .. } | Channel::Commands { .. } => true,
            Channel::Feature(_)
            | Channel::Both { .. }
            | Channel::Numbered(_)
            | Channel::Fetched { .. } => false,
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
            let frame = bytes.and_then(|b| {
                if matches!(has, Has::CoreBrightness | Has::CoreStages) {
                    Frame::steelseries_own(self.model.product, b).ok()
                } else {
                    Frame::new(Family::SteelSeries, b).ok()
                }
            });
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

/// Whether the brightness of `model` can be changed.
pub(in crate::input) fn is_lit(model: &Model) -> bool {
    let light = |h: &Has| {
        matches!(
            h,
            Has::Brightness | Has::AirBrightness(_) | Has::CoreBrightness
        )
    };
    has(model).iter().any(light)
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
        .find(|h| h.offer().takes(setting) && h.can_hold(setting))?;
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
                wait: has.settles(),
                read: self.waiting,
            });
        }
        (self.step, self.waiting) = (Step::Ask, true);
        self.sends = self.sends.saturating_add(1);
        Some(Exchange {
            frame: Some(
                Frame::new(Family::SteelSeries, question(self.model.channel, has.ask())).ok()?,
            ),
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
        let body = body(self.model.channel, report).unwrap_or_default();
        if self.step == Step::Changed {
            // With or without it the setting is asked for.
            if last || body.first() == Some(&has.set()) {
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
            new_effects: Vec::new(),
            offers: self.all.iter().map(|h| h.offer()).collect(),
            values: self.values.clone(),
            not_tried: not_tried(self.model, &self.all),
            stored: None,
            unstored: Vec::new(),
            stage_by_button: false,
            by_hand_only: false,
        }
    }
}

/// How long a keyboard takes to have the answer in its feature report.
pub(super) const LATE: Duration = Duration::from_millis(80);
