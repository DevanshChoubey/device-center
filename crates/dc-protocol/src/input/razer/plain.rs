//! Settings of one or few bytes, whose question and change have the same first arguments.
//!
//! - `0B/94`, `0B/90`, `0B/91` and the changes without the high bit: how far the sensor is turned, and how the pointer goes further when the mouse is moved
//!   faster. `MatthewSaintBull/freenapse` 29577169 `FEATURES.md` L253-L254 with a real Viper V3 Pro, `Couiz/rztray` 6518c4db `docs/protocol.md` L342-L349 with
//!   a real Viper V4 Pro. Other mice refuse them. A curve of one's own (`0B/13`) is left alone.
//! - `02/B0`, `02/30`: the wheel with three modes. `justinthevoid/uncoil` 46055f5e `docs/PROTOCOL.md` L128, written on a real Naga V3 Pro.
//! - `07/90`, `07/10`: the lamp of a receiver, which has a transaction id of its own. `openrazer` d2ef6275 `razerchromacommon.c` L1642-L1668, freenapse
//!   L275. `07/95`, `07/15`: a receiver with three lamps. `openrazer` L1711-L1734; rztray L480-L481 with a real Viper V4 Pro.
//! - `17/83`, `17/03`: the small screen of a keyboard. uncoil L379 and L391: the log of the maker's app, and a real `BlackWidow` V4 Pro 75%.
//!
//! Only tried by a person on their own device ([`super::trial`]), each from one source or from sources that differ:
//!
//! - `0B/8B`, `0B/0B`: at which height a lifted mouse stops, for the one distance that the maker's app calls smart tracking. freenapse `src/sensor.rs` L7-L12
//!   and rztray L337-L338 have the same bytes; before it one sends `0B/03` with 0 and the other with 1, so that is left as it is.
//! - `07/8B`, `07/0B`: when the light of a keyboard gets darker on its battery. rztray L287-L288, with a real `BlackWidow` V3 Pro.
//! - `02/82`, `02/02`: how the keyboard tells two presses apart. openrazer `razerchromacommon.c` L917-L978.
//! - `17/80`, `17/00`: what a dial does. uncoil L341-L371.

use dc_core::ReadError;
use dc_core::input::{
    InputSetting, LampShows, LiftOff, MOST_ROTATION, SensitivityCurve, WheelMode,
};
use dc_core::more::More;

use super::settings::{Command, FIRST};

pub(super) const ROTATION: u16 = 0x0B94;
pub(super) const SET_ROTATION: u16 = 0x0B14;
pub(super) const DYNAMIC: u16 = 0x0B90;
pub(super) const SET_DYNAMIC: u16 = 0x0B10;
pub(super) const CURVE: u16 = 0x0B91;
pub(super) const SET_CURVE: u16 = 0x0B11;
/// The wheel with three modes; the others have `settings::WHEEL`.
pub(super) const WHEEL_OF_THREE: u16 = 0x02B0;
pub(super) const SET_WHEEL_OF_THREE: u16 = 0x0230;
pub(super) const LAMP: u16 = 0x0790;
pub(super) const SET_LAMP: u16 = 0x0710;
pub(super) const LAMPS: u16 = 0x0795;
pub(super) const SET_LAMPS: u16 = 0x0715;
pub(super) const SCREEN: u16 = 0x1783;
pub(super) const SET_SCREEN: u16 = 0x1703;
pub(super) const LIFT: u16 = 0x0B8B;
pub(super) const SET_LIFT: u16 = 0x0B0B;
pub(super) const DIM: u16 = 0x078B;
pub(super) const SET_DIM: u16 = 0x070B;
pub(super) const PRESSES: u16 = 0x0282;
pub(super) const SET_PRESSES: u16 = 0x0202;
pub(super) const DIAL: u16 = 0x1780;
pub(super) const SET_DIAL: u16 = 0x1700;

/// The kind of calibration and the sensor, in front of everything about the sensor.
const SENSOR: [u8; 2] = [0, 4];
/// One distance for lifting and putting down.
const ONE_DISTANCE: u8 = 1;
/// How bright the light still is once it got darker, in percent: the only one that the maker's app has for these keyboards.
const DIMMED: u8 = 20;
/// A minute: what the maker's app sends together with "never", too.
const MINUTE: u16 = 60;
/// The longest time until then, in minutes.
const LONGEST: u16 = 15;
/// The two numbers for typing; both are 0 for games.
const TYPING: [u8; 4] = [0, 0x14, 0, 0x28];
/// How many things a dial can do.
pub(super) const DIAL_MODES: u8 = 9;

/// Those of [`dim_choices`] that are offered.
pub(super) const DIM_OFFERED: [u16; 7] = [0, 60, 120, 180, 300, 600, 900];

/// The times that the keyboards take for [`More::DimOnBattery`], in seconds; 0 is never.
pub(super) fn dim_choices() -> Vec<u16> {
    (0..=LONGEST).map(|m| m.saturating_mul(MINUTE)).collect()
}

/// The transaction id of a receiver itself, not of the mouse behind it.
pub(super) const RECEIVER: u8 = 0xFF;

/// What the numbers of `07/10` and `07/15` stand for.
const ONE_LAMP: [(LampShows, u8); 3] = [
    (LampShows::Connection, 1),
    (LampShows::Battery, 2),
    (LampShows::LowBattery, 3),
];
const THREE_LAMPS: [(LampShows, u8); 5] = [
    (LampShows::Nothing, 0),
    (LampShows::Battery, 1),
    (LampShows::Connection, 2),
    (LampShows::PollingRate, 3),
    (LampShows::DpiStage, 4),
];

/// What the lamp of a receiver can show, and the same where it has three.
pub(super) fn lamp_choices(lamps: usize) -> Vec<u16> {
    let all = if lamps == 1 {
        &ONE_LAMP[..]
    } else {
        &THREE_LAMPS
    };
    LampShows::ALL
        .iter()
        .filter(|l| all.iter().any(|(a, _)| a == *l))
        .map(|l| l.number())
        .collect()
}

fn number_of(shows: LampShows, all: &[(LampShows, u8)]) -> Option<u8> {
    all.iter().find(|(l, _)| *l == shows).map(|(_, n)| *n)
}

fn lamp_of(number: u8, all: &[(LampShows, u8)]) -> Result<LampShows, ReadError> {
    let known = all.iter().find(|(_, n)| *n == number).map(|(l, _)| *l);
    known.ok_or(ReadError::InvalidValue {
        what: "lamp of the receiver",
        raw: number.into(),
    })
}

/// One of these settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Plain {
    Rotation,
    Dynamic,
    Curve,
    /// The wheel with three modes.
    Wheel,
    Lamp,
    Lamps,
    Screen,
    Lift,
    Dim,
    Presses,
    Dial,
}

/// The question for one of them.
pub(super) fn ask(what: Plain, profile: u8) -> Command {
    match what {
        Plain::Rotation => Command::new(ROTATION, 3, vec![FIRST]),
        Plain::Dynamic => Command::new(DYNAMIC, 2, vec![FIRST]),
        Plain::Curve => Command::new(CURVE, 2, vec![FIRST]),
        Plain::Wheel => Command::new(WHEEL_OF_THREE, 2, vec![profile]),
        Plain::Lamp => Command::new(LAMP, 1, Vec::new()),
        Plain::Lamps => Command::new(LAMPS, 3, Vec::new()),
        Plain::Screen => Command::new(SCREEN, 1, Vec::new()),
        Plain::Lift => Command::new(LIFT, 4, SENSOR.to_vec()),
        Plain::Dim => Command::new(DIM, 5, Vec::new()),
        Plain::Presses => Command::new(PRESSES, 4, Vec::new()),
        Plain::Dial => Command::new(DIAL, 4, vec![FIRST]),
    }
}

pub(super) fn set_rotation(degrees: i8) -> Command {
    let [byte] = degrees.to_be_bytes();
    let arguments = vec![FIRST, u8::from(degrees != 0), byte];
    Command::new(SET_ROTATION, 3, arguments)
}

pub(super) fn set_dynamic(on: bool) -> Command {
    Command::new(SET_DYNAMIC, 2, vec![FIRST, u8::from(on)])
}

pub(super) fn set_curve(curve: SensitivityCurve) -> Option<Command> {
    let number = SensitivityCurve::ALL.iter().position(|c| *c == curve)?;
    let number = u8::try_from(number).ok()?;
    Some(Command::new(SET_CURVE, 2, vec![FIRST, number]))
}

pub(super) fn set_wheel(mode: WheelMode, profile: u8) -> Option<Command> {
    let number = u8::try_from(mode.number()).ok()?;
    Some(Command::new(SET_WHEEL_OF_THREE, 2, vec![profile, number]))
}

pub(super) fn set_lamp(shows: LampShows) -> Option<Command> {
    let number = number_of(shows, &ONE_LAMP)?;
    Some(Command::new(SET_LAMP, 1, vec![number]))
}

pub(super) fn set_lamps(all: [LampShows; 3]) -> Option<Command> {
    let numbers = all.iter().map(|l| number_of(*l, &THREE_LAMPS));
    let numbers = numbers.collect::<Option<_>>()?;
    Some(Command::new(SET_LAMPS, 3, numbers))
}

pub(super) fn set_screen(percent: u8) -> Command {
    Command::new(SET_SCREEN, 1, vec![percent])
}

pub(super) fn set_lift(height: LiftOff) -> Option<Command> {
    let LiftOff::Height(tenths @ (10 | 20 | 30)) = height else {
        return None;
    };
    let number = tenths.div_euclid(10).saturating_sub(1);
    let arguments = [&SENSOR[..], &[ONE_DISTANCE, number]].concat();
    Some(Command::new(SET_LIFT, 4, arguments))
}

/// One of those that only a few models have.
pub(super) fn set_more(more: More, value: u16) -> Option<Command> {
    match more {
        More::DimOnBattery if dim_choices().contains(&value) => {
            let [high, low] = value.max(MINUTE).to_be_bytes();
            let arguments = vec![0, u8::from(value > 0), high, low, DIMMED];
            Some(Command::new(SET_DIM, 5, arguments))
        }
        More::TunedPresses if value <= 1 => {
            let numbers = if value == 1 { TYPING } else { [0; 4] };
            Some(Command::new(SET_PRESSES, 4, numbers.to_vec()))
        }
        More::Dial => {
            let job = u8::try_from(value).ok().filter(|m| *m < DIAL_MODES)?;
            // Its place among those that can be chosen on the keyboard, and how many these are: all of them. It does not keep either.
            let place = job.saturating_add(1);
            Some(Command::new(
                SET_DIAL,
                4,
                vec![FIRST, job, place, DIAL_MODES],
            ))
        }
        More::DimOnBattery | More::TunedPresses => None,
    }
}

/// The question about one of these.
pub(super) const fn of_more(more: More) -> Plain {
    match more {
        More::DimOnBattery => Plain::Dim,
        More::TunedPresses => Plain::Presses,
        More::Dial => Plain::Dial,
    }
}

/// Whether `command` is one of this module with every value inside its limits; `None` for a command of another.
pub(super) fn within(command: &Command) -> Option<bool> {
    let a = command.arguments.as_slice();
    let at = |i: usize| a.get(i).copied().unwrap_or(0);
    let end = |n: usize| a.iter().skip(n).all(|b| *b == 0);
    let first = at(0) == FIRST;
    Some(match (command.id, command.length) {
        (ROTATION, 3) | (DYNAMIC | CURVE | WHEEL_OF_THREE, 2) | (DIAL, 4) => first && end(1),
        (LAMP | SCREEN, 1) | (LAMPS, 3) | (DIM, 5) | (PRESSES, 4) => end(0),
        (SET_ROTATION, 3) => {
            let degrees = i8::from_be_bytes([at(2)]);
            let fits = (-MOST_ROTATION..=MOST_ROTATION).contains(&degrees);
            first && fits && at(1) == u8::from(degrees != 0) && end(3)
        }
        (SET_DYNAMIC, 2) => first && at(1) <= 1 && end(2),
        (SET_CURVE | SET_WHEEL_OF_THREE, 2) => first && at(1) <= 2 && end(2),
        (SET_LAMP, 1) => (1..=3).contains(&at(0)) && end(1),
        (SET_LAMPS, 3) => a.iter().take(3).all(|n| *n <= 4) && end(3),
        (SET_SCREEN, 1) => at(0) <= 100 && end(1),
        (LIFT, 4) => a.starts_with(&SENSOR) && end(2),
        (SET_LIFT, 4) => a.starts_with(&SENSOR) && at(2) == ONE_DISTANCE && at(3) <= 2 && end(4),
        (SET_DIM, 5) => {
            let time = u16::from_be_bytes([at(2), at(3)]);
            at(0) == 0
                && at(1) <= 1
                && time > 0
                && dim_choices().contains(&time)
                && at(4) == DIMMED
                && end(5)
        }
        (SET_PRESSES, 4) => (end(0) || a.starts_with(&TYPING)) && end(4),
        (SET_DIAL, 4) => {
            first && at(1) < DIAL_MODES && at(2) <= DIAL_MODES && at(3) <= DIAL_MODES && end(4)
        }
        (
            ROTATION | DYNAMIC | CURVE | WHEEL_OF_THREE | LAMP | SCREEN | LAMPS | SET_ROTATION
            | SET_DYNAMIC | SET_CURVE | SET_WHEEL_OF_THREE | SET_LAMP | SET_LAMPS | SET_SCREEN
            | LIFT | SET_LIFT | DIM | SET_DIM | PRESSES | SET_PRESSES | DIAL | SET_DIAL,
            _,
        ) => false,
        // An open list: the commands of the other modules.
        _ => return None,
    })
}

/// Whether an answer to `id` begins with the profile that was asked.
pub(super) fn repeats_profile(id: u16) -> bool {
    [ROTATION, DYNAMIC, CURVE, WHEEL_OF_THREE, DIAL].contains(&id)
}

/// What `answer` (its arguments) says of one of them.
pub(super) fn value(what: Plain, answer: &[u8]) -> Result<InputSetting, ReadError> {
    let at = |i: usize| answer.get(i).copied().ok_or(ReadError::NoReply);
    let invalid = |what, raw: u8| ReadError::InvalidValue {
        what,
        raw: raw.into(),
    };
    let switch = |what| match at(1)? {
        0 => Ok(false),
        1 => Ok(true),
        other => Err(invalid(what, other)),
    };
    match what {
        Plain::Rotation => {
            let raw = at(2)?;
            // What it was turned by before that was switched off is of no use to anybody.
            let degrees = if switch("rotation")? {
                i8::from_be_bytes([raw])
            } else {
                0
            };
            let fits = (-MOST_ROTATION..=MOST_ROTATION).contains(&degrees);
            let turned = fits.then_some(InputSetting::Rotation(degrees));
            turned.ok_or_else(|| invalid("rotation", raw))
        }
        Plain::Dynamic => switch("dynamic sensitivity").map(InputSetting::DynamicSensitivity),
        Plain::Curve => {
            let raw = at(1)?;
            let curve = SensitivityCurve::ALL.get(usize::from(raw)).copied();
            let curve = curve.map(InputSetting::SensitivityCurve);
            curve.ok_or_else(|| invalid("curve of the sensitivity", raw))
        }
        Plain::Wheel => {
            let raw = at(1)?;
            let mode = WheelMode::ALL.get(usize::from(raw)).copied();
            let mode = mode.map(InputSetting::Wheel);
            mode.ok_or_else(|| invalid("scroll wheel mode", raw))
        }
        Plain::Lamp => lamp_of(at(0)?, &ONE_LAMP).map(InputSetting::ReceiverLamp),
        Plain::Lamps => {
            let lamp = |i| lamp_of(at(i)?, &THREE_LAMPS);
            Ok(InputSetting::ReceiverLamps([lamp(0)?, lamp(1)?, lamp(2)?]))
        }
        Plain::Screen => match at(0)? {
            percent @ 0..=100 => Ok(InputSetting::ScreenBrightness(percent)),
            other => Err(invalid("brightness of the screen", other)),
        },
        // With two distances, or a calibration, another command has the height.
        Plain::Lift => match (at(2)?, at(3)?) {
            (ONE_DISTANCE, n @ 0..=2) => {
                let tenths = n.saturating_add(1).saturating_mul(10);
                Ok(InputSetting::LiftOff(LiftOff::Height(tenths)))
            }
            (ONE_DISTANCE, n) => Err(invalid("lift-off distance", n)),
            (mode, _) => Err(invalid("way of tracking", mode)),
        },
        Plain::Dim => {
            let time = u16::from_be_bytes([at(2)?, at(3)?]);
            let value = if switch("dimming")? { time } else { 0 };
            let known = dim_choices().contains(&value) && at(4)? == DIMMED;
            if known {
                Ok(InputSetting::More(More::DimOnBattery, value))
            } else {
                Err(invalid("time until the light gets darker", at(3)?))
            }
        }
        Plain::Presses => {
            let all = answer.get(..4).ok_or(ReadError::NoReply)?;
            let typing = all == TYPING;
            let known = typing || all == [0; 4];
            let value = known.then_some(InputSetting::More(More::TunedPresses, typing.into()));
            value.ok_or_else(|| invalid("way of the key presses", all.get(1).copied().unwrap_or(0)))
        }
        Plain::Dial => match at(1)? {
            mode if mode < DIAL_MODES => Ok(InputSetting::More(More::Dial, mode.into())),
            other => Err(invalid("what the dial does", other)),
        },
    }
}
