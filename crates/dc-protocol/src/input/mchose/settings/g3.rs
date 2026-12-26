//! The settings of a G3 V2 by its cable: one block, which has no buttons in it.

use dc_core::input::{Dpi, InputField, InputSetting, Limits, Offer};

use super::super::g3::{
    Block, CONFIG, DPI, MOST_DEBOUNCE, MOST_SLEEP, RATES, SETTLE, WRITE, question as report, write,
};
use super::{Ask, Got, Mouse, at, from_minutes, offer, put, range, stages, to_minutes, word};

/// Where a value is in the block.
const AT_RATE: usize = 10;
const AT_COUNT: usize = 11;
const AT_ACTIVE: usize = 12;
const AT_STAGES: usize = 13;
const AT_SCROLL: usize = 48;
const AT_SENSOR: usize = 50;
const AT_DEBOUNCE: usize = 51;
const AT_SLEEP: usize = 52;

pub(super) fn question(got: &Got) -> Option<Ask> {
    let known = got.contains_key(&CONFIG);
    (!known).then(|| Ask::question(CONFIG, report(CONFIG)))
}

pub(super) fn offers(mouse: Mouse) -> Vec<Offer> {
    let most = u16::from(MOST_SLEEP).saturating_mul(60);
    vec![
        // `M-RustHub` has steps of 100 from the maker's program.
        mouse.stages(DPI.0, 100),
        offer(InputField::PollingRate, Limits::Choices(RATES.to_vec())),
        offer(InputField::SleepAfter, range(0, most, 60)),
        offer(InputField::Debounce, range(0, MOST_DEBOUNCE.into(), 1)),
        offer(InputField::StraightLines, Limits::Fixed),
        offer(InputField::ScrollReversed, Limits::Fixed),
    ]
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "a setting these mice do not have has no bytes"
)]
pub(super) fn value(got: &Got, field: InputField) -> Option<InputSetting> {
    let block = got.get(&CONFIG)?;
    let byte = |at: usize| block.get(at).copied();
    Some(match field {
        InputField::DpiStages => {
            let stage = |i: usize| word(block, at(AT_STAGES, i, 2)).map(|d| Dpi { x: d, y: d });
            let used = 0..usize::from(byte(AT_COUNT)?);
            stages(used.map(stage).collect(), byte(AT_ACTIVE)?.checked_sub(1)?)?
        }
        InputField::PollingRate => {
            let index = byte(AT_RATE)?.checked_sub(1)?;
            InputSetting::PollingRate(*RATES.get(usize::from(index))?)
        }
        InputField::SleepAfter => {
            from_minutes(byte(AT_SLEEP).filter(|minutes| *minutes <= MOST_SLEEP)?)
        }
        InputField::Debounce => {
            InputSetting::Debounce(byte(AT_DEBOUNCE).filter(|ms| *ms <= MOST_DEBOUNCE)?)
        }
        InputField::StraightLines => InputSetting::StraightLines(byte(AT_SENSOR)? & 1 != 0),
        // FF was never set.
        InputField::ScrollReversed => {
            InputSetting::ScrollReversed(byte(AT_SCROLL).filter(|b| *b <= 1)? == 1)
        }
        _ => return None,
    })
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "a setting these mice do not have has no bytes"
)]
pub(super) fn writes(got: &Got, wanted: &InputSetting) -> Option<Vec<Ask>> {
    let mut block: Block = got.get(&CONFIG)?.as_slice().try_into().ok()?;
    let (place, value) = match wanted {
        InputSetting::DpiStages(wanted) => {
            for (i, dpi) in wanted.stages.iter().enumerate() {
                // It has one resolution for both directions.
                if dpi.x != dpi.y {
                    return None;
                }
                put(&mut block, at(AT_STAGES, i, 2), dpi.x)?;
            }
            block[AT_COUNT] = u8::try_from(wanted.stages.len()).ok()?;
            (AT_ACTIVE, wanted.active.checked_add(1)?)
        }
        InputSetting::PollingRate(rate) => {
            let index = RATES.iter().position(|r| r == rate)?;
            (AT_RATE, u8::try_from(index).ok()?.checked_add(1)?)
        }
        InputSetting::SleepAfter(seconds) => (AT_SLEEP, to_minutes(*seconds)?),
        InputSetting::Debounce(ms) => (AT_DEBOUNCE, *ms),
        InputSetting::StraightLines(on) => (AT_SENSOR, block[AT_SENSOR] & !1 | u8::from(*on)),
        InputSetting::ScrollReversed(on) => (AT_SCROLL, u8::from(*on)),
        _ => return None,
    };
    *block.get_mut(place)? = value;
    Some(vec![Ask::change(WRITE, write(&block), SETTLE)])
}
