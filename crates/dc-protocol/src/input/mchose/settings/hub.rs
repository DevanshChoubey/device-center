//! The settings of the L7, M7, A7, A7 V2 and K7 families.

use dc_core::input::{Dpi, InputField, InputSetting, LiftOff, Limits, Offer, SensorMode};

use super::super::hub::{
    ANGLES, AT_ANGLE, AT_COUNT, AT_DEBOUNCE, AT_LINKS, AT_OWN, AT_SENSOR, AT_SLEEP, AT_X, AT_Y,
    CONFIG, DEBOUNCE, DPI, MOST_DEBOUNCE, MOST_SLEEP, RATE, RATES, RESOLUTIONS, SENSOR, SETTLE,
    SLEEP, SLOW, STAGES, report,
};
use super::{
    Ask, Got, Lift, Mouse, at, from_minutes, heights, offer, put, range, sensor, stages,
    to_minutes, word,
};

/// The bits of the sensor's byte for its switches. The lowest two are the height.
const RIPPLE: u8 = 0x04;
const STRAIGHT: u8 = 0x08;
const SYNC: u8 = 0x10;
const HEIGHT: u8 = 0x03;
/// The upper two are how hard the sensor works: the number of the change, less one for the first.
const MODE_AT: u8 = 6;

/// The mode with these two bits. 1 is none.
fn mode_of(bits: u8) -> Option<SensorMode> {
    match bits {
        0 => Some(SensorMode::Performance),
        2 => Some(SensorMode::Esports),
        3 => Some(SensorMode::Ultra),
        _ => None,
    }
}

pub(super) fn question(got: &Got) -> Option<Ask> {
    let known = got.contains_key(&CONFIG);
    (!known).then(|| Ask::question(CONFIG, report(CONFIG, &[])))
}

/// The heights of a mouse, by their number.
fn numbers(lift: Lift) -> &'static [(u8, LiftOff)] {
    match lift {
        Lift::Two => &[(1, LiftOff::Low), (2, LiftOff::High)],
        Lift::Three => &[(0, LiftOff::Low), (1, LiftOff::Medium), (2, LiftOff::High)],
        Lift::Unknown => &[],
    }
}

pub(super) fn offers(mouse: Mouse, got: &Got) -> Vec<Offer> {
    // The 1K receivers. The one of the A7X and 100C are not described: only what every one takes.
    let slow = matches!(mouse.model.product, 0x1021 | 0x100A | 0x1009 | 0x100C);
    let rates = if slow { &RATES[..3] } else { &RATES[..] };
    let mut offers = vec![
        mouse.stages(RESOLUTIONS.0, 1),
        offer(InputField::PollingRate, Limits::Choices(rates.to_vec())),
    ];
    let lifts: Vec<LiftOff> = numbers(mouse.lift()).iter().map(|(_, h)| *h).collect();
    if !lifts.is_empty() {
        offers.push(heights(&lifts));
    }
    let most = u16::from(MOST_SLEEP).saturating_mul(60);
    offers.extend([
        offer(InputField::SleepAfter, range(0, most, 60)),
        offer(InputField::Debounce, range(0, MOST_DEBOUNCE.into(), 1)),
        offer(InputField::StraightLines, Limits::Fixed),
        offer(InputField::MotionSync, Limits::Fixed),
        offer(InputField::RippleControl, Limits::Fixed),
    ]);
    if let Some(block) = got.get(&CONFIG)
        && let (Some(angle), Some(bits)) = (block.get(AT_ANGLE), block.get(AT_SENSOR))
    {
        let bits = bits >> MODE_AT;
        offers.extend(sensor(angle.cast_signed(), mode_of(bits), bits));
    }
    offers
}

/// The byte with the rate and the stage of the link that is used.
fn link(mouse: Mouse) -> usize {
    if mouse.by_cable() {
        AT_LINKS
    } else {
        AT_LINKS + 1
    }
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "a setting these mice do not have has no bytes"
)]
pub(super) fn value(mouse: Mouse, got: &Got, field: InputField) -> Option<InputSetting> {
    let block = got.get(&CONFIG)?;
    let byte = |at: usize| block.get(at).copied();
    let link = byte(link(mouse))?;
    Some(match field {
        InputField::DpiStages => {
            let stage = |i: usize| {
                let x = word(block, at(AT_X, i, 2))?;
                let y = word(block, at(AT_Y, i, 2))?;
                Some(Dpi { x, y })
            };
            let used = 0..usize::from(byte(AT_COUNT)?);
            stages(used.map(stage).collect(), link & 0x0F)?
        }
        InputField::PollingRate => InputSetting::PollingRate(*RATES.get(usize::from(link >> 4))?),
        InputField::LiftOff => {
            let now = byte(AT_SENSOR)? & HEIGHT;
            let mut all = numbers(mouse.lift()).iter();
            InputSetting::LiftOff(all.find(|(n, _)| *n == now)?.1)
        }
        InputField::SleepAfter => from_minutes(byte(AT_SLEEP)?),
        InputField::Debounce => InputSetting::Debounce(byte(AT_DEBOUNCE)?),
        InputField::StraightLines => InputSetting::StraightLines(byte(AT_SENSOR)? & STRAIGHT != 0),
        InputField::MotionSync => InputSetting::MotionSync(byte(AT_SENSOR)? & SYNC != 0),
        InputField::RippleControl => InputSetting::RippleControl(byte(AT_SENSOR)? & RIPPLE != 0),
        InputField::Rotation => {
            let angle = byte(AT_ANGLE)?.cast_signed();
            InputSetting::Rotation(ANGLES.contains(&angle).then_some(angle)?)
        }
        InputField::SensorMode => InputSetting::SensorMode(mode_of(byte(AT_SENSOR)? >> MODE_AT)?),
        _ => return None,
    })
}

/// A switch of the sensor as it is sent; 0 would leave it as it is.
fn switch(on: bool) -> u8 {
    if on { 1 } else { 2 }
}

/// The report with all stages. Those that are not used stay as they are, and so does the stage of the other link, unless
/// there is no such stage any more.
fn resolutions(mouse: Mouse, block: &[u8], wanted: &dc_core::input::DpiStages) -> Option<Vec<u8>> {
    let table = |start: usize| block.get(start..at(start, STAGES, 2)).map(<[u8]>::to_vec);
    let (mut x, mut y) = (table(AT_X)?, table(AT_Y)?);
    for (i, dpi) in wanted.stages.iter().enumerate() {
        put(&mut x, at(0, i, 2), dpi.x)?;
        put(&mut y, at(0, i, 2), dpi.y)?;
    }
    let count = u8::try_from(wanted.stages.len()).ok()?;
    let stage = |place: usize| {
        let now = *block.get(place)? & 0x0F;
        Some(if place == link(mouse) {
            wanted.active
        } else {
            now.min(count.checked_sub(1)?)
        })
    };
    let mut data = vec![stage(AT_LINKS)?, stage(AT_LINKS + 1)?, *block.get(AT_OWN)?];
    data.extend(x);
    data.extend([count, 0xFF]);
    data.extend(y);
    Some(data)
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "a setting these mice do not have has no bytes"
)]
pub(super) fn writes(mouse: Mouse, got: &Got, wanted: &InputSetting) -> Option<Vec<Ask>> {
    let block = got.get(&CONFIG)?;
    let height = block.get(AT_SENSOR)? & HEIGHT;
    let (command, data) = match wanted {
        InputSetting::DpiStages(wanted) => (DPI, resolutions(mouse, block, wanted)?),
        InputSetting::PollingRate(rate) => {
            let index = RATES.iter().position(|r| r == rate)?;
            let index = u8::try_from(index).ok()?;
            let both = if mouse.by_cable() {
                vec![index, 0]
            } else {
                vec![0, index]
            };
            (RATE, both)
        }
        InputSetting::LiftOff(wanted) => {
            let mut all = numbers(mouse.lift()).iter();
            (SENSOR, vec![all.find(|(_, h)| h == wanted)?.0])
        }
        // The height goes along each time: 0 is one, too.
        InputSetting::RippleControl(on) => (SENSOR, vec![height, switch(*on)]),
        InputSetting::StraightLines(on) => (SENSOR, vec![height, 0, switch(*on)]),
        InputSetting::MotionSync(on) => (SENSOR, vec![height, 0, 0, switch(*on)]),
        InputSetting::SensorMode(mode) => {
            let number = match mode {
                SensorMode::Performance => 1,
                SensorMode::Esports => 2,
                SensorMode::Ultra => 3,
                SensorMode::Basic | SensorMode::Competitive | SensorMode::CompetitiveMax => {
                    return None;
                }
            };
            let data = [height, 0, 0, 0, 0, 0, number];
            return Some(vec![Ask::change(SENSOR, report(SENSOR, &data), SLOW)]);
        }
        InputSetting::Rotation(degrees) => {
            let data = [height, 0, 0, 0, 0, 0, 0, 1, degrees.cast_unsigned()];
            return Some(vec![Ask::change(SENSOR, report(SENSOR, &data), SLOW)]);
        }
        InputSetting::SleepAfter(seconds) => {
            let minutes = to_minutes(*seconds)?;
            (SLEEP, vec![u8::from(minutes > 0), minutes])
        }
        InputSetting::Debounce(ms) => (DEBOUNCE, vec![*ms]),
        _ => return None,
    };
    Some(vec![Ask::change(command, report(command, &data), SETTLE)])
}
