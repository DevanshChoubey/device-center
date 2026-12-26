//! The settings of the first A5 and AX5: a question and a command for each.

use dc_core::input::{Dpi, InputField, InputSetting, LiftOff, Limits, Offer};

use super::super::a5::{
    ACTIVE, DEBOUNCE, DPI, LIFT, MOST_DEBOUNCE, PROFILE, RATE, RATES, RESOLUTIONS, SET_ACTIVE,
    SET_DEBOUNCE, SET_DPI, SET_LIFT, SET_RATE, SET_SLEEP, SET_STRAIGHT, SETTLE, SLEEP, SLEEPS,
    STAGES, STRAIGHT, report,
};
use super::{Ask, Got, Mouse, at, heights, offer, range, stages};

/// The profile in use, from 1.
fn profile(got: &Got) -> Option<u8> {
    got.get(&PROFILE)?
        .first()
        .copied()
        .filter(|p| (1..=5).contains(p))
}

pub(super) fn question(got: &Got) -> Option<Ask> {
    let ask = |command, data: &[u8]| Some(Ask::question(command, report(command, data)));
    if !got.contains_key(&PROFILE) {
        return ask(PROFILE, &[]);
    }
    let open = |c: &u16| !got.contains_key(c);
    // What belongs to a profile is not asked without knowing which.
    if let Some(profile) = profile(got) {
        match [DPI, ACTIVE, DEBOUNCE].into_iter().find(open) {
            Some(DPI) => return ask(DPI, &[profile, 6]),
            Some(command) => return ask(command, &[profile]),
            None => {}
        }
    }
    ask([RATE, SLEEP, LIFT, STRAIGHT].into_iter().find(open)?, &[])
}

/// The rates by the maker's table of models: those of the mouse, and with the 4K receiver of an A5 two more.
fn rates(mouse: Mouse) -> Vec<u16> {
    let product = mouse.traits.map_or(0, |t| t.product);
    let mut rates = match (product, mouse.by_cable()) {
        (0xF022, _) => vec![125, 500, 1000, 2000, 4000, 8000],
        (0xF026, false) => vec![125, 500, 1000, 2000, 4000],
        (0xF017 | 0xF019, false) => vec![125, 250, 500, 1000],
        _ => vec![125, 500, 1000],
    };
    if mouse.model.product == 0xF015 {
        rates.extend([2000, 4000]);
    }
    rates
}

pub(super) fn offers(mouse: Mouse) -> Vec<Offer> {
    vec![
        mouse.stages(RESOLUTIONS.0, 50),
        offer(InputField::PollingRate, Limits::Choices(rates(mouse))),
        heights(&[LiftOff::Low, LiftOff::High]),
        offer(InputField::SleepAfter, range(SLEEPS.0, SLEEPS.1, 60)),
        offer(InputField::Debounce, range(0, MOST_DEBOUNCE.into(), 1)),
        offer(InputField::StraightLines, Limits::Fixed),
    ]
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "a setting these mice do not have has no bytes"
)]
pub(super) fn value(got: &Got, field: InputField) -> Option<InputSetting> {
    let byte = |command: u16, at: usize| got.get(&command)?.get(at).copied();
    Some(match field {
        InputField::DpiStages => {
            let table = got.get(&DPI)?;
            let stage = |i: usize| {
                let bytes = table.get(at(2, i, 4)..at(4, i, 4))?;
                let dpi = u16::from_be_bytes([*bytes.first()?, *bytes.get(1)?]);
                (dpi != 0).then_some(Dpi { x: dpi, y: dpi })
            };
            let used = 0..usize::from(byte(DPI, 1)?).min(STAGES);
            stages(used.map(stage).collect(), byte(ACTIVE, 1)?.checked_sub(1)?)?
        }
        InputField::PollingRate => {
            let code = byte(RATE, 0)?;
            InputSetting::PollingRate(RATES.iter().find(|(c, _)| *c == code)?.1)
        }
        InputField::LiftOff => InputSetting::LiftOff(match byte(LIFT, 0)? {
            1 => LiftOff::Low,
            2 => LiftOff::High,
            _ => return None,
        }),
        InputField::SleepAfter => {
            let seconds = u16::from_be_bytes([byte(SLEEP, 0)?, byte(SLEEP, 1)?]);
            InputSetting::SleepAfter(Some(seconds).filter(|s| *s > 0)?)
        }
        InputField::Debounce => InputSetting::Debounce(byte(DEBOUNCE, 1)?),
        InputField::StraightLines => InputSetting::StraightLines(match byte(STRAIGHT, 0)? {
            0 => false,
            1 => true,
            _ => return None,
        }),
        _ => return None,
    })
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "a setting these mice do not have has no bytes"
)]
pub(super) fn writes(got: &Got, wanted: &InputSetting) -> Option<Vec<Ask>> {
    let write = |command, data: &[u8]| Ask::change(command, report(command, data), SETTLE);
    let one = |command, data: &[u8]| Some(vec![write(command, data)]);
    match wanted {
        InputSetting::DpiStages(wanted) => {
            let profile = profile(got)?;
            let mut data = vec![profile, u8::try_from(wanted.stages.len()).ok()?];
            for dpi in &wanted.stages {
                // The same number twice, not one for each direction as far as anyone says.
                if dpi.x != dpi.y {
                    return None;
                }
                data.extend(dpi.x.to_be_bytes().repeat(2));
            }
            let active = wanted.active.checked_add(1)?;
            Some(vec![
                write(SET_DPI, &data),
                write(SET_ACTIVE, &[profile, active]),
            ])
        }
        InputSetting::PollingRate(rate) => {
            one(SET_RATE, &[RATES.iter().find(|(_, hz)| hz == rate)?.0])
        }
        InputSetting::LiftOff(LiftOff::Low) => one(SET_LIFT, &[1]),
        InputSetting::LiftOff(LiftOff::High) => one(SET_LIFT, &[2]),
        InputSetting::SleepAfter(seconds) => one(SET_SLEEP, &seconds.to_be_bytes()),
        InputSetting::Debounce(ms) => one(SET_DEBOUNCE, &[profile(got)?, *ms]),
        InputSetting::StraightLines(on) => one(SET_STRAIGHT, &[u8::from(*on)]),
        _ => None,
    }
}
