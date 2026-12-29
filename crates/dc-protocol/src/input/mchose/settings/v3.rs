//! The settings of a V3 mouse: two blocks, one with the resolutions.

use dc_core::input::{Dpi, InputField, InputSetting, LiftOff, Limits, Offer, SensorMode};

use super::super::v3::{
    DPI, MOST_DEBOUNCE, MOST_SLEEP, RATES, RESOLUTIONS, SET_DPI, SET_SETTINGS, SETTINGS, SETTLE,
    STAGES, report,
};
use super::{
    ANGLES, Ask, Got, Lift, Mouse, at, from_minutes, heights, offer, put, range, sensor, stages,
    to_minutes, word,
};

/// Where a value is in the settings: the links (cable, then receiver; the rate in the high half, the stage in the low), the
/// sleep time and whether it is off, the sensor, the delays of the left and the right button.
const AT_LINKS: usize = 1;
const AT_SLEEP: usize = 3;
const AT_AWAKE: usize = 4;
const AT_SENSOR: usize = 5;
const AT_ANGLE: usize = 6;
const AT_DEBOUNCE: usize = 7;
/// In the sensor's byte: how hard it works (0 to 2; 3 is none), its switches, and the height with how far it is moved up.
const MODE: u8 = 0x03;
const RIPPLE: u8 = 0x04;
const STRAIGHT: u8 = 0x08;
const SYNC: u8 = 0x10;
const HEIGHT: u8 = 0x60;
const HEIGHT_AT: u8 = 5;
/// Where a value is in the resolutions as they are read: how many, which one, whether the vertical ones differ, all six.
const AT_COUNT: usize = 2;
const AT_ACTIVE: usize = 3;
const AT_SEPARATE: usize = 4;
const AT_STAGES: usize = 5;

const HEIGHTS: [LiftOff; 3] = [LiftOff::Low, LiftOff::Medium, LiftOff::High];
/// Why a value is only shown.
const SEPARATE: &str = "this mouse has other resolutions up and down, which are not read";
const UNKNOWN: &str = "this mouse has a number for its sensor that the maker's app does not have, and it is written together with this";
const UNEVEN: &str =
    "the left and the right button have different delays, which this app cannot put back";

pub(super) fn question(got: &Got) -> Option<Ask> {
    let ask = |command, data: &[u8]| Some(Ask::question(command, report(command, data)));
    let Some(settings) = got.get(&SETTINGS) else {
        return ask(SETTINGS, &[]);
    };
    if got.contains_key(&DPI) {
        return None;
    }
    ask(DPI, &[*settings.first()?, 0])
}

pub(super) fn offers(mouse: Mouse, got: &Got) -> Vec<Offer> {
    // V7 and G3 V3 are 1K mice. Of the receivers only 1018 is the 8K one in every source.
    let slow = matches!(
        mouse.model.product,
        0x4029 | 0x402A | 0x1014 | 0x1016 | 0x101C | 0x101D
    );
    let most = if slow { 1000 } else { 8000 };
    let rates = RATES.iter().map(|(_, hz)| *hz).filter(|hz| *hz <= most);
    let mut dpi = mouse.stages(RESOLUTIONS.0, 50);
    let one = got
        .get(&DPI)
        .is_some_and(|b| b.get(AT_SEPARATE) == Some(&0));
    if !one && dpi.read_only.is_none() {
        dpi.read_only = Some(SEPARATE.to_owned());
    }
    let mut offers = vec![
        dpi,
        offer(InputField::PollingRate, Limits::Choices(rates.collect())),
    ];
    if mouse.lift() == Lift::Three {
        offers.push(heights(&HEIGHTS));
    }
    let mut debounce = offer(InputField::Debounce, range(0, MOST_DEBOUNCE.into(), 1));
    if value(mouse, got, InputField::Debounce).is_none() {
        debounce.read_only = Some(UNEVEN.to_owned());
    }
    let most = u16::from(MOST_SLEEP).saturating_mul(60);
    offers.extend([
        offer(InputField::SleepAfter, range(0, most, 60)),
        debounce,
        offer(InputField::StraightLines, Limits::Fixed),
        offer(InputField::MotionSync, Limits::Fixed),
        offer(InputField::RippleControl, Limits::Fixed),
    ]);
    if let Some(block) = got.get(&SETTINGS)
        && let (Some(angle), Some(bits)) = (block.get(AT_ANGLE), block.get(AT_SENSOR))
    {
        let (angle, bits) = (angle.cast_signed(), bits & MODE);
        let both = sensor(angle, of_bits(bits), bits);
        // All of these are written in one block. With a number in it that nobody knows, none of it is.
        let unknown = both.iter().find_map(|o| o.read_only.clone());
        offers.extend(both);
        if unknown.is_some() {
            let same_block = offers
                .iter_mut()
                .filter(|o| o.field != InputField::DpiStages);
            for offer in same_block {
                offer.read_only.get_or_insert_with(|| UNKNOWN.to_owned());
            }
        }
    }
    offers
}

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
    let block = got.get(&SETTINGS)?;
    let byte = |at: usize| block.get(at).copied();
    Some(match field {
        InputField::DpiStages => {
            let table = got.get(&DPI)?;
            let stage = |i: usize| word(table, at(AT_STAGES, i, 2)).map(|d| Dpi { x: d, y: d });
            let used = 0..usize::from(*table.get(AT_COUNT)?).min(STAGES);
            stages(used.map(stage).collect(), *table.get(AT_ACTIVE)?)?
        }
        InputField::PollingRate => {
            let code = byte(link(mouse))? >> 4;
            InputSetting::PollingRate(RATES.iter().find(|(c, _)| *c == code)?.1)
        }
        InputField::LiftOff => {
            let index = (byte(AT_SENSOR)? & HEIGHT) >> HEIGHT_AT;
            InputSetting::LiftOff(*HEIGHTS.get(usize::from(index))?)
        }
        InputField::SleepAfter => {
            let asleep = byte(AT_AWAKE)? & 1 == 0;
            from_minutes(if asleep { byte(AT_SLEEP)? } else { 0 })
        }
        InputField::Debounce => {
            let (left, right) = (byte(AT_DEBOUNCE)?, byte(AT_DEBOUNCE + 1)?);
            InputSetting::Debounce(Some(left).filter(|l| *l == right)?)
        }
        InputField::StraightLines => InputSetting::StraightLines(byte(AT_SENSOR)? & STRAIGHT != 0),
        InputField::Rotation => {
            let angle = byte(AT_ANGLE)?.cast_signed();
            InputSetting::Rotation(ANGLES.contains(&angle).then_some(angle)?)
        }
        InputField::SensorMode => {
            let bits = byte(AT_SENSOR)? & MODE;
            InputSetting::SensorMode(of_bits(bits)?)
        }
        InputField::MotionSync => InputSetting::MotionSync(byte(AT_SENSOR)? & SYNC != 0),
        InputField::RippleControl => InputSetting::RippleControl(byte(AT_SENSOR)? & RIPPLE != 0),
        _ => return None,
    })
}

/// The byte of the sensor with one switch set.
fn switched(sensor: u8, bit: u8, on: bool) -> u8 {
    sensor & !bit | if on { bit } else { 0 }
}

/// The report with all stages. What is written has the count behind the mark for separate ones, what is read before it.
fn resolutions(table: &[u8], wanted: &dc_core::input::DpiStages) -> Option<Vec<u8>> {
    let mut all = table.get(AT_STAGES..)?.to_vec();
    for (i, dpi) in wanted.stages.iter().enumerate() {
        if dpi.x != dpi.y {
            return None;
        }
        put(&mut all, at(0, i, 2), dpi.x)?;
    }
    let count = u8::try_from(wanted.stages.len()).ok()?;
    let mut data = vec![
        *table.first()?,
        0,
        *table.get(AT_SEPARATE)?,
        count,
        wanted.active,
    ];
    data.extend(all);
    Some(data)
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "a setting these mice do not have has no bytes"
)]
pub(super) fn writes(mouse: Mouse, got: &Got, wanted: &InputSetting) -> Option<Vec<Ask>> {
    if let InputSetting::DpiStages(wanted) = wanted {
        let data = resolutions(got.get(&DPI)?, wanted)?;
        return Some(vec![Ask::change(SET_DPI, report(SET_DPI, &data), SETTLE)]);
    }
    let mut block = got.get(&SETTINGS)?.clone();
    let sensor = *block.get(AT_SENSOR)?;
    let (place, value) = match wanted {
        InputSetting::PollingRate(rate) => {
            let place = link(mouse);
            let code = RATES.iter().find(|(_, hz)| hz == rate)?.0;
            (place, block.get(place)? & 0x0F | code << 4)
        }
        InputSetting::LiftOff(height) => {
            let index = HEIGHTS.iter().position(|h| h == height)?;
            let index = u8::try_from(index).ok()?;
            (AT_SENSOR, sensor & !HEIGHT | index << HEIGHT_AT)
        }
        InputSetting::StraightLines(on) => (AT_SENSOR, switched(sensor, STRAIGHT, *on)),
        InputSetting::Rotation(degrees) => (AT_ANGLE, degrees.cast_unsigned()),
        InputSetting::SensorMode(mode) => {
            let bits = SensorMode::OF_MCHOSE.iter().position(|m| m == mode)?;
            let bits = u8::try_from(bits).ok()?;
            (AT_SENSOR, sensor & !MODE | bits)
        }
        InputSetting::MotionSync(on) => (AT_SENSOR, switched(sensor, SYNC, *on)),
        InputSetting::RippleControl(on) => (AT_SENSOR, switched(sensor, RIPPLE, *on)),
        InputSetting::SleepAfter(seconds) => {
            let minutes = to_minutes(*seconds)?;
            *block.get_mut(AT_AWAKE)? = block.get(AT_AWAKE)? & !1 | u8::from(minutes == 0);
            (AT_SLEEP, minutes)
        }
        InputSetting::Debounce(ms) => {
            *block.get_mut(AT_DEBOUNCE + 1)? = *ms;
            (AT_DEBOUNCE, *ms)
        }
        _ => return None,
    };
    *block.get_mut(place)? = value;
    let report = report(SET_SETTINGS, &block);
    Some(vec![Ask::change(SET_SETTINGS, report, SETTLE)])
}

/// The mode with these two bits; `None` for 3, which is none of the maker's app.
fn of_bits(bits: u8) -> Option<SensorMode> {
    SensorMode::OF_MCHOSE.get(usize::from(bits)).copied()
}
