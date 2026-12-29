//! What the answers mean. Every reader takes an answer whose first byte is known to be its command.
//!
//! Sources of each layout: beside its command in [`super::SENT`].

use dc_core::ReadError;
use dc_core::input::{Colour, InputField, InputSetting, Light, LightEffect, LightZone, SleepTimer};

use super::boards::{Board, Commands, Lights};
use super::wire::{self, BRIGHTEST, LONGEST, RawLight, WHITE};

/// A setting as it was read.
pub(super) type Read = (InputField, Result<InputSetting, ReadError>);

/// The timers in the order of the report.
pub(super) const TIMERS: [SleepTimer; 4] = [
    SleepTimer::LightsBluetooth,
    SleepTimer::LightsReceiver,
    SleepTimer::DeepBluetooth,
    SleepTimer::DeepReceiver,
];

/// The most profiles of an older board: the NJ81 has six (keydous-nj81-linux, `keydous/protocol.py` line 127).
const PROFILES_OLD: u8 = 6;
/// The longest debounce a source takes (monsgeek-akko-linux, `monsgeek-keyboard/src/lib.rs` line 2106).
const DEBOUNCE_MAX: u8 = 50;

fn invalid(what: &'static str, raw: u8) -> ReadError {
    ReadError::InvalidValue {
        what,
        raw: u32::from(raw),
    }
}

/// What the answer to `command` says; empty when `board` is not asked it.
pub(super) fn read(board: Board, command: u8, report: &[u8]) -> Vec<Read> {
    let byte = |at: usize| report.get(at).copied().ok_or(ReadError::NotReported);
    match (board.commands, command) {
        (Commands::New, wire::GET_PROFILE) => vec![profile(byte(1), wire::PROFILES)],
        (Commands::Old, wire::GET_PROFILE_OLD) => vec![profile(byte(1), PROFILES_OLD)],
        (Commands::New, wire::GET_DEBOUNCE) => vec![debounce(byte(1))],
        (Commands::Old, wire::GET_SLEEP) => vec![debounce(byte(2))],
        (Commands::New, wire::GET_RATE) => vec![(InputField::PollingRate, byte(2).and_then(rate))],
        (Commands::New, wire::GET_OPTIONS) => {
            vec![(InputField::ArrowSwap, byte(5).and_then(swap))]
        }
        (Commands::New, wire::GET_SLEEP) => timers(report, 8),
        (Commands::Old, wire::GET_SLEEP_OLD) => timers(report, 1),
        (_, wire::GET_LIGHT) => light(board, wire::raw_light(report)),
        (Commands::New, wire::GET_SIDES) => {
            let bright = wire::raw_light(report).and_then(|l| percent(l.brightness));
            let value = bright.ok_or(ReadError::NotReported);
            let zone = LightZone::Sides;
            let value = value.map(|percent| InputSetting::Brightness(zone, percent));
            vec![(InputField::Brightness(zone), value)]
        }
        (Commands::New | Commands::Old, _) => Vec::new(),
    }
}

fn profile(raw: Result<u8, ReadError>, count: u8) -> Read {
    let value = raw.and_then(|p| {
        if p < count {
            Ok(InputSetting::Profile(p))
        } else {
            Err(invalid("profile", p))
        }
    });
    (InputField::Profile, value)
}

fn debounce(raw: Result<u8, ReadError>) -> Read {
    let value = raw.and_then(|ms| {
        if ms <= DEBOUNCE_MAX {
            Ok(InputSetting::Debounce(ms))
        } else {
            Err(invalid("debounce", ms))
        }
    });
    (InputField::Debounce, value)
}

fn rate(code: u8) -> Result<InputSetting, ReadError> {
    let hz = match code {
        0 => 8000,
        1 => 4000,
        2 => 2000,
        3 => 1000,
        4 => 500,
        5 => 250,
        6 => 125,
        _ => return Err(invalid("report rate", code)),
    };
    Ok(InputSetting::PollingRate(hz))
}

fn swap(raw: u8) -> Result<InputSetting, ReadError> {
    match raw {
        0 => Ok(InputSetting::ArrowSwap(false)),
        1 => Ok(InputSetting::ArrowSwap(true)),
        _ => Err(invalid("arrow key swap", raw)),
    }
}

fn timers(report: &[u8], from: usize) -> Vec<Read> {
    let values = wire::timers(report, from);
    TIMERS
        .iter()
        .enumerate()
        .map(|(at, timer)| {
            let value = match values.as_ref().and_then(|v| v.get(at)) {
                None => Err(ReadError::NotReported),
                Some(s) if *s <= LONGEST => Ok(InputSetting::Sleep(*timer, *s)),
                Some(s) => Err(ReadError::InvalidValue {
                    what: "sleep time",
                    raw: u32::from(*s),
                }),
            };
            (InputField::Sleep(*timer), value)
        })
        .collect()
}

/// The highest speed we show, on both sets.
pub(super) const SPEEDS: u8 = 4;

/// The byte for the slowest speed and the one for the fastest. For the older set the sources differ.
fn speeds(board: Board) -> Option<(u8, u8)> {
    match board.commands {
        Commands::New => Some((4, 0)),
        Commands::Old => board.may.lights.speeds,
    }
}

/// Our speed for the byte `raw`; `None` when it is out of range.
fn speed_of(board: Board, raw: u8) -> Option<u8> {
    let (slowest, fastest) = speeds(board)?;
    slowest.checked_sub(raw).filter(|_| raw >= fastest)
}

/// The byte for our `speed`.
fn speed_byte(board: Board, speed: u8) -> Option<u8> {
    let (slowest, _) = board.may.lights.speeds?;
    slowest.checked_sub(speed).filter(|_| speed <= SPEEDS)
}

fn effect(raw: u8) -> LightEffect {
    match raw {
        0 => LightEffect::Off,
        1 => LightEffect::Static,
        2 => LightEffect::Breathing,
        3 => LightEffect::Spectrum,
        4 => LightEffect::Wave,
        8 => LightEffect::Reactive,
        _ => LightEffect::Other,
    }
}

/// The colour, when the board is known to mean one fixed colour.
fn colour(lights: Lights, raw: RawLight) -> Option<Colour> {
    let fixed = lights.colours?.0 == raw.kind & 0x0F;
    let [r, g, b] = if raw.rgb == WHITE { [0xFF; 3] } else { raw.rgb };
    fixed.then_some(Colour { r, g, b })
}

fn light(board: Board, raw: Option<RawLight>) -> Vec<Read> {
    let zone = LightZone::Keys;
    let shown = raw.ok_or(ReadError::NotReported).map(|raw| {
        let effect = effect(raw.effect);
        let still = matches!(effect, LightEffect::Off | LightEffect::Static);
        let lights = board.may.lights;
        let speed_counts = lights.effects.is_empty() || lights.speeds.is_some();
        let light = Light {
            effect,
            colour: colour(board.may.lights, raw).filter(|_| effect != LightEffect::Off),
            second: None,
            // A speed that cannot be chosen is not part of what a change asks for, nor of what confirms it.
            speed: speed_of(board, raw.speed).filter(|_| !still && speed_counts),
        };
        InputSetting::Light(zone, light)
    });
    let brightness = raw.ok_or(ReadError::NotReported).and_then(|raw| {
        percent(raw.brightness)
            .map(|p| InputSetting::Brightness(zone, p))
            .ok_or_else(|| invalid("brightness", raw.brightness))
    });
    vec![
        (InputField::Light(zone), shown),
        (InputField::Brightness(zone), brightness),
    ]
}

/// A brightness step in percent.
pub(super) fn percent(step: u8) -> Option<u8> {
    (step <= BRIGHTEST).then(|| step.checked_mul(25)).flatten()
}

/// `now` with the brightness `percent`.
pub(super) fn with_brightness(now: RawLight, percent: u8) -> Option<RawLight> {
    let brightness = (0..=BRIGHTEST).find(|step| self::percent(*step) == Some(percent))?;
    Some(RawLight { brightness, ..now })
}

/// `now` with the effect, colour and speed of `light`; the brightness stays. `None` when it is not one that was
/// changed on `board`.
pub(super) fn with_light(board: Board, now: RawLight, light: Light) -> Option<RawLight> {
    let lights = board.may.lights;
    if !lights.effects.contains(&light.effect) {
        return None;
    }
    let effect = match light.effect {
        LightEffect::Static => 1,
        LightEffect::Breathing => 2,
        LightEffect::Spectrum => 3,
        LightEffect::Wave => 4,
        LightEffect::Reactive => 8,
        LightEffect::Off
        | LightEffect::BreathingTwo
        | LightEffect::BreathingRandom
        | LightEffect::WaveBack
        | LightEffect::Starlight
        | LightEffect::Ripple
        | LightEffect::Other
        | LightEffect::Unknown(_) => return None,
    };
    let speed = match light.speed {
        Some(speed) => speed_byte(board, speed)?,
        // It was not asked to change; one that is out of range gives way to the middle.
        None if (1..=4).contains(&now.speed) || speed_of(board, now.speed).is_some() => now.speed,
        None => 2,
    };
    // A direction belongs to its effect.
    let style = if now.effect == effect {
        now.kind & 0xF0
    } else {
        0
    };
    let (fixed, rainbow) = match (lights.colours, light.colour) {
        (Some(both), _) => both,
        // Which byte is one fixed colour is not known: none can be chosen, and the present one stays.
        (None, Some(_)) => return None,
        (None, None) => (now.kind & 0x0F, now.kind & 0x0F),
    };
    let (colours, rgb) = match light.colour {
        Some(Colour {
            r: 0xFF,
            g: 0xFF,
            b: 0xFF,
        }) => (fixed, WHITE),
        Some(c) => (fixed, [c.r, c.g, c.b]),
        None if now.rgb == [0xFF; 3] => (rainbow, WHITE),
        None => (rainbow, now.rgb),
    };
    Some(RawLight {
        effect,
        speed,
        brightness: now.brightness,
        kind: style | colours,
        rgb,
    })
}
