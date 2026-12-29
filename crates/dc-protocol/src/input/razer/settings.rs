//! The questions and changes of the settings: what their reports hold, and what the answers mean.
//!
//! Facts only, with their sources in `docs/input-id-audit.md`, "Razer settings". Many settings are kept once per
//! profile of the mouse, and the first argument says which: 0 is what the mouse does now, 1 to 5 are the stored
//! profiles. A change is written to the stored profile in use, and only where that was seen to work: always to profile 1,
//! to the others by [`super::offers::Banks`].

use dc_core::ReadError;
use dc_core::input::{Dpi, DpiStages, InputField, InputSetting, WheelMode};

use super::lighting;
use super::offers::{Polling, Ways};
use super::plain::{self, Plain};
use super::{ARGUMENTS, CLASS, ID, LENGTH, TRANSACTION, report};

pub(super) const FIRMWARE: u16 = 0x0081;
pub(super) const PROFILE: u16 = 0x0584;
pub(super) const PROFILES: u16 = 0x0581;
pub(super) const SET_PROFILE: u16 = 0x0504;
pub(super) const DPI: u16 = 0x0485;
pub(super) const SET_DPI: u16 = 0x0405;
pub(super) const STAGES: u16 = 0x0486;
pub(super) const SET_STAGES: u16 = 0x0406;
pub(super) const POLLING: u16 = 0x0085;
pub(super) const SET_POLLING: u16 = 0x0005;
pub(super) const HIGH_POLLING: u16 = 0x00C0;
pub(super) const SET_HIGH_POLLING: u16 = 0x0040;
pub(super) const PROFILE_POLLING: u16 = 0x008E;
pub(super) const SET_PROFILE_POLLING: u16 = 0x000E;
pub(super) const SLEEP: u16 = 0x0783;
pub(super) const SET_SLEEP: u16 = 0x0703;
/// Whether a keyboard sleeps at all. Its change is not sent.
pub(super) const SLEEPS: u16 = 0x0788;
pub(super) const WHEEL: u16 = 0x0294;
pub(super) const SET_WHEEL: u16 = 0x0214;
pub(super) const ACCELERATION: u16 = 0x0296;
pub(super) const SET_ACCELERATION: u16 = 0x0216;
pub(super) const SMART_REEL: u16 = 0x0297;
pub(super) const SET_SMART_REEL: u16 = 0x0217;
/// Which of its numbered stages the wheel of a Naga V2 Pro is at.
pub(super) const WHEEL_STAGE: u16 = 0x1580;
pub(super) const SET_WHEEL_STAGE: u16 = 0x1500;
/// Whether rapid trigger goes on until a key is let go all the way, for all keys of a Huntsman V3 with analog ones.
pub(super) const RAPID_ALL: u16 = 0x02A0;
pub(super) const SET_RAPID_ALL: u16 = 0x0220;
pub(super) const BRIGHTNESS: u16 = 0x0F84;
pub(super) const SET_BRIGHTNESS: u16 = 0x0F04;
pub(super) const LIGHT: u16 = 0x0F82;
pub(super) const SET_LIGHT: u16 = 0x0F02;

/// The profile number that stands for what the mouse does now.
pub(super) const LIVE: u8 = 0;
/// The first stored profile. A mouse with one has this.
pub(super) const FIRST: u8 = 1;
/// The highest profile number.
pub(super) const LAST_PROFILE: u8 = 5;

/// The lowest resolution that is sent.
pub(super) const DPI_MIN: u16 = 100;
/// The highest resolution of any model; each model has its own below it.
pub(super) const DPI_MAX: u16 = 50_000;
/// The most stages a mouse holds.
pub(super) const STAGES_MAX: u8 = 5;
/// The stages such a wheel can have. Those that are switched off in the maker's app do not count, and what each number is
/// depends on the order chosen there.
pub(super) const WHEEL_STAGES: u8 = 6;
/// Seconds until it sleeps: the lowest, the highest, and the step.
pub(super) const SLEEP_RANGE: (u16, u16, u16) = (60, 900, 60);
/// The same for a keyboard that can be told not to sleep.
pub(super) const LONG_SLEEP_RANGE: (u16, u16, u16) = (900, 3600, 60);

/// The bytes of one stage: its number, X, Y, and two that are 0.
const ROW: usize = 7;
/// Where the first stage is, after profile, active stage and count.
const ROWS: usize = 3;

/// What a report asks or changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Command {
    /// Class and id.
    pub id: u16,
    /// The length it announces, which can be more than the arguments given.
    pub length: u8,
    /// The first arguments; the others are 0.
    pub arguments: Vec<u8>,
}

impl Command {
    pub(super) fn new(id: u16, length: u8, arguments: Vec<u8>) -> Self {
        Self {
            id,
            length,
            arguments,
        }
    }

    /// Whether `answer` (its arguments) is about the profile and light that were asked. The answers to the other
    /// questions repeat nothing.
    pub(super) fn repeated_in(&self, answer: &[u8]) -> bool {
        let same = |i: usize| self.arguments.get(i) == answer.get(i);
        match self.id {
            DPI | STAGES | WHEEL | ACCELERATION | SMART_REEL | WHEEL_STAGE | PROFILE_POLLING
            | RAPID_ALL => same(0),
            BRIGHTNESS => same(0) && same(1),
            // Its first byte is 0 whatever profile was asked.
            LIGHT => same(1),
            id if plain::repeats_profile(id) => same(0),
            // An open list: the other commands of the wire.
            _ => true,
        }
    }
}

/// The question for the version of the firmware.
pub(super) fn ask_firmware() -> Command {
    Command::new(FIRMWARE, 2, Vec::new())
}

/// The version of the firmware, the main number in the high byte.
pub(super) fn firmware(answer: &[u8]) -> Result<u16, ReadError> {
    match u16::from_be_bytes([byte(answer, 0)?, byte(answer, 1)?]) {
        0 => Err(invalid("firmware version", 0_u8)),
        version => Ok(version),
    }
}

/// The question for the profile the mouse uses.
pub(super) fn ask_profile() -> Command {
    Command::new(PROFILE, 1, Vec::new())
}

/// The question for the profiles the mouse has. `length` is the one that was tried on the model.
pub(super) fn ask_profiles(length: u8) -> Command {
    Command::new(PROFILES, length, Vec::new())
}

/// The command that makes the mouse use `profile`.
pub(super) fn use_profile(profile: u8) -> Command {
    Command::new(SET_PROFILE, 1, vec![profile])
}

/// The question for `field` of `profile`. `None` when Razer's devices have no such setting.
pub(super) fn ask(ways: impl Into<Ways>, field: InputField, profile: u8) -> Option<Command> {
    let ways = ways.into();
    let plain = |what| Some(plain::ask(what, profile));
    let of = |id, length| Some(Command::new(id, length, vec![profile]));
    match field {
        InputField::Dpi => of(DPI, 7),
        InputField::DpiStages => of(STAGES, 0x26),
        InputField::PollingRate => match ways.polling {
            Polling::Classic => Some(Command::new(POLLING, 1, Vec::new())),
            Polling::High => Some(Command::new(HIGH_POLLING, 1, Vec::new())),
            Polling::PerProfile => of(PROFILE_POLLING, 2),
        },
        InputField::SleepAfter => Some(Command::new(SLEEP, 2, Vec::new())),
        InputField::Wheel if ways.wheel_of_three => plain(Plain::Wheel),
        InputField::Wheel => of(WHEEL, 2),
        InputField::Rotation => plain(Plain::Rotation),
        InputField::DynamicSensitivity => plain(Plain::Dynamic),
        InputField::SensitivityCurve => plain(Plain::Curve),
        InputField::ReceiverLamp => plain(Plain::Lamp),
        InputField::ReceiverLamps => plain(Plain::Lamps),
        InputField::ScreenBrightness => plain(Plain::Screen),
        InputField::More(more) => plain::of_more(more).and_then(plain),
        InputField::WheelAcceleration => of(ACCELERATION, 2),
        InputField::SmartReel => of(SMART_REEL, 2),
        InputField::WheelStage => of(WHEEL_STAGE, 2),
        InputField::Brightness(zone) => {
            let led = lighting::led(zone)?;
            Some(Command::new(BRIGHTNESS, 3, vec![profile, led]))
        }
        InputField::Light(zone) => {
            let led = lighting::led(zone)?;
            Some(Command::new(LIGHT, 0x0C, vec![profile, led]))
        }
        // What it does now, as its other values for keys ([`super::hall`]).
        InputField::RapidAllTheWay => Some(Command::new(RAPID_ALL, 2, vec![LIVE])),
        InputField::Profile => Some(ask_profile()),
        InputField::Debounce
        | InputField::Sleep(_)
        | InputField::StageColours
        | InputField::ArrowSwap
        | InputField::StraightLines
        | InputField::MotionSync
        | InputField::RippleControl
        | InputField::SensorMode
        | InputField::DpiShift
        | InputField::DpiStart
        | InputField::DpiActive
        | InputField::LiftOff
        | InputField::OnboardProfiles
        | InputField::Layers
        | InputField::LitFor(_)
        | InputField::Haptics
        | InputField::WheelForce
        | InputField::WheelRelease
        | InputField::KeyLight
        | InputField::ScrollReversed
        | InputField::KeysLit
        | InputField::KeyOff(_)
        | InputField::PerformanceMode
        | InputField::ThumbWheelReversed
        | InputField::CrownSmooth
        | InputField::PointerSpeed
        | InputField::FnKeysFirst
        | InputField::KeySystem
        | InputField::LayoutOptions => None,
    }
}

/// The commands that set `setting` of `profile`, in order. `first` is the number the mouse gives its first stage. `None` when the
/// value cannot be sent.
pub(super) fn set(
    ways: impl Into<Ways>,
    setting: &InputSetting,
    profile: u8,
    first: u8,
) -> Option<Vec<Command>> {
    let ways = ways.into();
    let commands = match setting {
        InputSetting::PollingRate(rate) => set_polling(ways.polling, *rate, profile)?,
        InputSetting::Wheel(mode) if ways.wheel_of_three => {
            vec![plain::set_wheel(*mode, profile)?]
        }
        InputSetting::Dpi(_)
        | InputSetting::DpiStages(_)
        | InputSetting::LitFor(..)
        | InputSetting::SleepAfter(_)
        | InputSetting::Sleep(..)
        | InputSetting::StageColours(_)
        | InputSetting::ArrowSwap(_)
        | InputSetting::StraightLines(_)
        | InputSetting::MotionSync(_)
        | InputSetting::RippleControl(_)
        | InputSetting::SensorMode(_)
        | InputSetting::DpiShift(_)
        | InputSetting::DpiStart(_)
        | InputSetting::DpiActive(_)
        | InputSetting::LiftOff(_)
        | InputSetting::OnboardProfiles(_)
        | InputSetting::Layers(_)
        | InputSetting::Haptics(_)
        | InputSetting::WheelForce(_)
        | InputSetting::WheelRelease(_)
        | InputSetting::KeyLight(_)
        | InputSetting::WheelStage(_)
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
        | InputSetting::KeySystem(_)
        | InputSetting::LayoutOptions(_)
        | InputSetting::Debounce(_)
        | InputSetting::Wheel(_)
        | InputSetting::WheelAcceleration(_)
        | InputSetting::SmartReel(_)
        | InputSetting::Profile(_)
        | InputSetting::Light(..)
        | InputSetting::Brightness(..) => vec![set_one(ways, setting, profile, first)?],
    };
    commands.iter().all(within).then_some(commands)
}

fn set_polling(polling: Polling, rate: u16, profile: u8) -> Option<Vec<Command>> {
    let code = polling.rates().iter().find(|r| r.0 == rate)?.1;
    Some(match polling {
        Polling::Classic => vec![Command::new(SET_POLLING, 1, vec![code])],
        // The makers' app and two other sources send some models both; which one counts is not known.
        Polling::High => [0, 1]
            .map(|which| Command::new(SET_HIGH_POLLING, 2, vec![which, code]))
            .into(),
        Polling::PerProfile => vec![Command::new(SET_PROFILE_POLLING, 2, vec![profile, code])],
    })
}

/// The command of a setting that takes only one.
fn set_one(ways: Ways, setting: &InputSetting, profile: u8, first: u8) -> Option<Command> {
    let on = |id, value: u8| Some(Command::new(id, 2, vec![profile, value]));
    match setting {
        InputSetting::Dpi(dpi) => {
            let mut arguments = vec![profile];
            push_dpi(&mut arguments, *dpi);
            Some(Command::new(SET_DPI, 7, arguments))
        }
        InputSetting::DpiStages(stages) => set_stages(stages, profile, first),
        InputSetting::SleepAfter(seconds) => {
            Some(Command::new(SET_SLEEP, 2, seconds.to_be_bytes().to_vec()))
        }
        InputSetting::Wheel(mode) => on(
            SET_WHEEL,
            match mode {
                WheelMode::Steps => 0,
                WheelMode::Free => 1,
                WheelMode::FineSteps => return None,
            },
        ),
        InputSetting::Rotation(degrees) => Some(plain::set_rotation(*degrees)),
        InputSetting::DynamicSensitivity(value) => Some(plain::set_dynamic(*value)),
        InputSetting::SensitivityCurve(curve) => plain::set_curve(*curve),
        InputSetting::ReceiverLamp(shows) => plain::set_lamp(*shows),
        InputSetting::ReceiverLamps(all) => plain::set_lamps(*all),
        InputSetting::More(more, value) => plain::set_more(*more, *value),
        InputSetting::ScreenBrightness(percent) => Some(plain::set_screen(*percent)),
        InputSetting::WheelAcceleration(value) => on(SET_ACCELERATION, u8::from(*value)),
        InputSetting::SmartReel(value) => on(SET_SMART_REEL, u8::from(*value)),
        InputSetting::WheelStage(stage) => on(SET_WHEEL_STAGE, *stage),
        InputSetting::RapidAllTheWay(value) => {
            Some(Command::new(SET_RAPID_ALL, 2, vec![LIVE, u8::from(*value)]))
        }
        InputSetting::Brightness(zone, percent) => {
            lighting::set_brightness(profile, *zone, *percent)
        }
        InputSetting::Light(zone, light) => lighting::set_light(ways.glow, profile, *zone, *light),
        InputSetting::Profile(number) => number.checked_add(FIRST).map(use_profile),
        InputSetting::PollingRate(_)
        | InputSetting::Debounce(_)
        | InputSetting::Sleep(..)
        | InputSetting::StageColours(_)
        | InputSetting::ArrowSwap(_)
        | InputSetting::StraightLines(_)
        | InputSetting::MotionSync(_)
        | InputSetting::RippleControl(_)
        | InputSetting::SensorMode(_)
        | InputSetting::DpiShift(_)
        | InputSetting::DpiStart(_)
        | InputSetting::DpiActive(_)
        | InputSetting::LiftOff(_)
        | InputSetting::OnboardProfiles(_)
        | InputSetting::Layers(_)
        | InputSetting::LitFor(..)
        | InputSetting::Haptics(_)
        | InputSetting::WheelForce(_)
        | InputSetting::WheelRelease(_)
        | InputSetting::KeyLight(_)
        | InputSetting::ScrollReversed(_)
        | InputSetting::KeysLit(_)
        | InputSetting::KeyOff(..)
        | InputSetting::PerformanceMode(_)
        | InputSetting::ThumbWheelReversed(_)
        | InputSetting::CrownSmooth(_)
        | InputSetting::PointerSpeed(_)
        | InputSetting::FnKeysFirst(_)
        | InputSetting::KeySystem(_)
        | InputSetting::LayoutOptions(_) => None,
    }
}

fn push_dpi(arguments: &mut Vec<u8>, dpi: Dpi) {
    arguments.extend(dpi.x.to_be_bytes());
    arguments.extend(dpi.y.to_be_bytes());
}

fn set_stages(stages: &DpiStages, profile: u8, first: u8) -> Option<Command> {
    let count = u8::try_from(stages.stages.len()).ok()?;
    let active = first.checked_add(stages.active)?;
    let mut arguments = vec![profile, active, count];
    for (number, dpi) in (first..=u8::MAX).zip(&stages.stages) {
        arguments.push(number);
        push_dpi(&mut arguments, *dpi);
        arguments.extend([0, 0]);
    }
    Some(Command::new(SET_STAGES, 0x26, arguments))
}

pub(super) fn ask_whether_it_sleeps() -> Command {
    Command::new(SLEEPS, 2, Vec::new())
}

/// The answer to [`ask_whether_it_sleeps`].
pub(super) fn sleeps(answer: &[u8]) -> Result<bool, ReadError> {
    match byte(answer, 1)? {
        0 => Ok(false),
        1 => Ok(true),
        other => Err(invalid("sleep switch", other)),
    }
}

/// Whether `command` is one of ours with every value inside its limits. The guard asks this of every report.
pub(super) fn within(command: &Command) -> bool {
    if let Some(fits) = plain::within(command) {
        return fits;
    }
    let a = command.arguments.as_slice();
    let at = |i: usize| a.get(i).copied().unwrap_or(0);
    let end = |n: usize| a.iter().skip(n).all(|b| *b == 0);
    let stored = (FIRST..=LAST_PROFILE).contains(&at(0));
    let any = at(0) <= LAST_PROFILE;
    let rate = |polling: Polling, code| polling.rates().iter().any(|r| r.1 == code);
    match (command.id, command.length) {
        (PROFILE | POLLING | HIGH_POLLING, 1)
        | (SLEEP | SLEEPS | FIRMWARE, 2)
        | (PROFILES, 6 | 0x10 | 0x50) => end(0),
        (DPI, 7) | (STAGES, 0x26) => any && end(1),
        (SET_PROFILE, 1)
        | (WHEEL | ACCELERATION | SMART_REEL | WHEEL_STAGE | PROFILE_POLLING, 2) => {
            stored && end(1)
        }
        (BRIGHTNESS, 3) | (LIGHT, 0x0C) => any && lighting::is_led(at(1)) && end(2),
        (SET_DPI, 7) => stored && dpi_at(a, 1).is_some_and(may_be_sent) && end(5),
        (SET_STAGES, 0x26) => stored && takes_stages(at(0), at(2).into()) && stages_may_be_sent(a),
        (SET_POLLING, 1) => rate(Polling::Classic, at(0)) && end(1),
        (SET_HIGH_POLLING, 2) => at(0) <= 1 && rate(Polling::High, at(1)) && end(2),
        (SET_PROFILE_POLLING, 2) => at(0) == FIRST && rate(Polling::PerProfile, at(1)) && end(2),
        (SET_SLEEP, 2) => sleeps_within(SLEEP_RANGE, u16::from_be_bytes([at(0), at(1)])) && end(2),
        (SET_WHEEL | SET_ACCELERATION | SET_SMART_REEL, 2) => stored && at(1) <= 1 && end(2),
        (RAPID_ALL, 2) => at(0) == LIVE && end(1),
        (SET_RAPID_ALL, 2) => at(0) == LIVE && at(1) <= 1 && end(2),
        (SET_WHEEL_STAGE, 2) => at(0) == FIRST && is_wheel_stage(at(1)) && end(2),
        (SET_BRIGHTNESS, 3) => {
            stored && lighting::is_led(at(1)) && lighting::is_level(at(2)) && end(3)
        }
        (SET_LIGHT, length) => stored && lighting::may_be_sent(length, a),
        // An open list: every other command is not ours.
        _ => false,
    }
}

fn is_wheel_stage(stage: u8) -> bool {
    (FIRST..=WHEEL_STAGES).contains(&stage)
}

fn sleeps_within((min, max, step): (u16, u16, u16), seconds: u16) -> bool {
    (min..=max).contains(&seconds) && seconds.checked_rem(step) == Some(0)
}

fn may_be_sent(dpi: Dpi) -> bool {
    [dpi.x, dpi.y]
        .iter()
        .all(|v| (DPI_MIN..=DPI_MAX).contains(v))
}

/// Whether `profile` takes a table of `count` stages. All but the first keep exactly [`STAGES_MAX`].
pub(super) fn takes_stages(profile: u8, count: usize) -> bool {
    profile == FIRST || count == usize::from(STAGES_MAX)
}

fn stages_may_be_sent(arguments: &[u8]) -> bool {
    let Ok((table, first)) = stages(arguments) else {
        return false;
    };
    let end = ROW
        .checked_mul(table.stages.len())
        .and_then(|n| n.checked_add(ROWS))
        .unwrap_or(usize::MAX);
    let rows = arguments.iter().skip(ROWS).take(end.saturating_sub(ROWS));
    let zeros = rows.enumerate().all(|(i, b)| {
        let in_row = i.checked_rem(ROW).unwrap_or(0);
        in_row < 5 || *b == 0
    });
    first <= 1
        && zeros
        && table.stages.iter().all(|d| may_be_sent(*d))
        && arguments.iter().skip(end).all(|b| *b == 0)
}

/// Whether `bytes` is, byte for byte, a report of one of the commands here; if so, which.
pub(super) fn command_of(bytes: &[u8]) -> Option<u16> {
    let id = u16::from_be_bytes([*bytes.get(CLASS)?, *bytes.get(ID)?]);
    let arguments = bytes.get(ARGUMENTS)?.to_vec();
    let command = Command::new(id, *bytes.get(LENGTH)?, arguments);
    let whole = bytes == report(*bytes.get(TRANSACTION)?, &command);
    (whole && within(&command)).then_some(id)
}

/// Whether `bytes` is, byte for byte, a report that is on the list with the first stored profile in place of [`LIVE`].
pub(super) fn live_command_of(bytes: &[u8]) -> bool {
    let whole = || {
        let id = u16::from_be_bytes([*bytes.get(CLASS)?, *bytes.get(ID)?]);
        let mut command = Command::new(id, *bytes.get(LENGTH)?, bytes.get(ARGUMENTS)?.to_vec());
        let whole = bytes == report(*bytes.get(TRANSACTION)?, &command);
        let profile = command.arguments.first_mut()?;
        let live = *profile == LIVE;
        *profile = FIRST;
        Some(whole && live && within(&command))
    };
    whole().unwrap_or(false)
}

/// Whether `bytes` is, byte for byte, a change of a light that is right but for the number of the light, which is
/// [`lighting::ANY_LED`]; if so, which.
pub(super) fn command_by_zero(bytes: &[u8]) -> Option<u16> {
    let id = u16::from_be_bytes([*bytes.get(CLASS)?, *bytes.get(ID)?]);
    let mut command = Command::new(id, *bytes.get(LENGTH)?, bytes.get(ARGUMENTS)?.to_vec());
    let whole = bytes == report(*bytes.get(TRANSACTION)?, &command);
    let led = command.arguments.get_mut(1)?;
    let by_zero = *led == lighting::ANY_LED;
    *led = lighting::led(dc_core::input::LightZone::Strip)?;
    let light = [SET_BRIGHTNESS, SET_LIGHT].contains(&id);
    (whole && by_zero && light && within(&command)).then_some(id)
}

/// Whether `bytes` is, byte for byte, a change of the sleep time inside [`LONG_SLEEP_RANGE`]; if so, which command.
pub(super) fn command_by_long_sleep(bytes: &[u8]) -> Option<u16> {
    let command = Command::new(SET_SLEEP, 2, bytes.get(ARGUMENTS)?.get(..2)?.to_vec());
    let whole = bytes == report(*bytes.get(TRANSACTION)?, &command);
    (whole && is_long_sleep(&command)).then_some(SET_SLEEP)
}

/// The command that sets the sleep time of a keyboard that takes longer ones. `None` when it cannot be sent.
pub(super) fn set_long_sleep(seconds: u16) -> Option<Command> {
    let command = Command::new(SET_SLEEP, 2, seconds.to_be_bytes().to_vec());
    is_long_sleep(&command).then_some(command)
}

/// Whether `command` sets a sleep time inside [`LONG_SLEEP_RANGE`]. [`super::super::guard::Frame::razer_sleep`] decides which
/// keyboard gets it.
fn is_long_sleep(command: &Command) -> bool {
    let time = |a: [u8; 2]| sleeps_within(LONG_SLEEP_RANGE, u16::from_be_bytes(a));
    let seconds = command.arguments.as_slice().try_into().ok();
    (command.id, command.length) == (SET_SLEEP, 2) && seconds.is_some_and(time)
}

fn invalid(what: &'static str, raw: impl Into<u32>) -> ReadError {
    ReadError::InvalidValue {
        what,
        raw: raw.into(),
    }
}

fn byte(answer: &[u8], at: usize) -> Result<u8, ReadError> {
    answer.get(at).copied().ok_or(ReadError::NoReply)
}

fn dpi_at(answer: &[u8], at: usize) -> Option<Dpi> {
    let mut bytes = answer.iter().skip(at).copied();
    let mut next = || Some(u16::from_be_bytes([bytes.next()?, bytes.next()?]));
    Some(Dpi {
        x: next()?,
        y: next()?,
    })
}

fn dpi(answer: &[u8], at: usize) -> Result<Dpi, ReadError> {
    let dpi = dpi_at(answer, at).ok_or(ReadError::NoReply)?;
    if dpi.x == 0 || dpi.y == 0 {
        return Err(invalid("resolution", 0_u8));
    }
    Ok(dpi)
}

/// The profile the mouse says it uses.
pub(super) fn profile(answer: &[u8]) -> Result<u8, ReadError> {
    match byte(answer, 0)? {
        number @ FIRST..=LAST_PROFILE => Ok(number),
        other => Err(invalid("profile number", other)),
    }
}

/// The profiles the mouse has: how many there can be, and the number of each.
pub(super) fn profiles(answer: &[u8]) -> Result<Vec<u8>, ReadError> {
    let most = byte(answer, 0)?;
    if !(FIRST..=LAST_PROFILE).contains(&most) {
        return Err(invalid("number of profiles", most));
    }
    let numbers = answer.iter().skip(1).take(most.into()).copied();
    let mut all: Vec<u8> = numbers.take_while(|n| *n != 0).collect();
    let said = all.len();
    all.sort_unstable();
    all.dedup();
    match all.last() {
        // Of a keyboard the first number is how many there are, and not how many there can be: they can be 1 and 3.
        Some(last)
            if all.len() == said
                && (*last <= most || (said == usize::from(most) && *last <= LAST_PROFILE)) =>
        {
            Ok(all)
        }
        Some(last) => Err(invalid("list of profiles", *last)),
        None => Err(invalid("list of profiles", 0_u8)),
    }
}

/// The stages, and the number the mouse gives the first one. Its other numbers must follow on that one, and the
/// active one must be among them: a table that is read wrong would also be written wrong.
pub(super) fn stages(answer: &[u8]) -> Result<(DpiStages, u8), ReadError> {
    let (used, count) = (byte(answer, 1)?, byte(answer, 2)?);
    if !(1..=STAGES_MAX).contains(&count) {
        return Err(invalid("number of DPI stages", count));
    }
    let first = byte(answer, ROWS)?;
    let mut all = Vec::new();
    for (row, number) in (0..count).zip(first..=u8::MAX) {
        let at = usize::from(row)
            .checked_mul(ROW)
            .and_then(|n| n.checked_add(ROWS))
            .ok_or(ReadError::NoReply)?;
        let own = byte(answer, at)?;
        if own != number {
            return Err(invalid("DPI stage", own));
        }
        all.push(dpi(answer, at.saturating_add(1))?);
    }
    let active = used
        .checked_sub(first)
        .filter(|a| *a < count)
        .ok_or_else(|| invalid("active DPI stage", used))?;
    let stages = DpiStages {
        stages: all,
        active,
    };
    Ok((stages, first))
}

fn switch(what: &'static str, answer: &[u8]) -> Result<bool, ReadError> {
    match byte(answer, 1)? {
        0 => Ok(false),
        1 => Ok(true),
        other => Err(invalid(what, other)),
    }
}

fn rate(polling: Polling, answer: &[u8]) -> Result<u16, ReadError> {
    let at = match polling {
        Polling::Classic => 0,
        Polling::High | Polling::PerProfile => 1,
    };
    let code = byte(answer, at)?;
    let known = polling.rates().iter().find(|r| r.1 == code);
    known
        .map(|r| r.0)
        .ok_or_else(|| invalid("polling rate", code))
}

/// What `answer` (its arguments) says of `field`.
pub(super) fn value(
    ways: impl Into<Ways>,
    field: InputField,
    answer: &[u8],
) -> Result<InputSetting, ReadError> {
    let ways = ways.into();
    let plain = |what| plain::value(what, answer);
    match field {
        InputField::Dpi => dpi(answer, 1).map(InputSetting::Dpi),
        InputField::DpiStages => stages(answer).map(|s| InputSetting::DpiStages(s.0)),
        InputField::PollingRate => rate(ways.polling, answer).map(InputSetting::PollingRate),
        InputField::SleepAfter => {
            match u16::from_be_bytes([byte(answer, 0)?, byte(answer, 1)?]) {
                // No source says what 0 does, so it is not shown as "never".
                0 => Err(invalid("sleep time", 0_u8)),
                seconds => Ok(InputSetting::SleepAfter(seconds)),
            }
        }
        InputField::Rotation => plain(Plain::Rotation),
        InputField::DynamicSensitivity => plain(Plain::Dynamic),
        InputField::SensitivityCurve => plain(Plain::Curve),
        InputField::ReceiverLamp => plain(Plain::Lamp),
        InputField::ReceiverLamps => plain(Plain::Lamps),
        InputField::ScreenBrightness => plain(Plain::Screen),
        InputField::More(more) => {
            plain::of_more(more).map_or(Err(ReadError::FeatureNotOnModel), plain)
        }
        InputField::Wheel if ways.wheel_of_three => plain(Plain::Wheel),
        InputField::Wheel => switch("scroll wheel mode", answer).map(|free| {
            InputSetting::Wheel(if free {
                WheelMode::Free
            } else {
                WheelMode::Steps
            })
        }),
        InputField::WheelAcceleration => {
            switch("wheel acceleration", answer).map(InputSetting::WheelAcceleration)
        }
        InputField::SmartReel => switch("smart reel", answer).map(InputSetting::SmartReel),
        InputField::RapidAllTheWay => {
            switch("rapid trigger all the way", answer).map(InputSetting::RapidAllTheWay)
        }
        InputField::WheelStage => match byte(answer, 1)? {
            stage if is_wheel_stage(stage) => Ok(InputSetting::WheelStage(stage)),
            other => Err(invalid("wheel stage", other)),
        },
        InputField::Brightness(zone) => {
            let percent = lighting::percent(byte(answer, 2)?);
            Ok(InputSetting::Brightness(zone, percent))
        }
        InputField::Light(zone) => {
            lighting::light(ways.glow, answer).map(|light| InputSetting::Light(zone, light))
        }
        InputField::Profile => {
            profile(answer).map(|p| InputSetting::Profile(p.saturating_sub(FIRST)))
        }
        InputField::Debounce
        | InputField::Sleep(_)
        | InputField::StageColours
        | InputField::ArrowSwap
        | InputField::StraightLines
        | InputField::MotionSync
        | InputField::RippleControl
        | InputField::SensorMode
        | InputField::DpiShift
        | InputField::DpiStart
        | InputField::DpiActive
        | InputField::LiftOff
        | InputField::OnboardProfiles
        | InputField::Layers
        | InputField::LitFor(_)
        | InputField::Haptics
        | InputField::WheelForce
        | InputField::WheelRelease
        | InputField::KeyLight
        | InputField::ScrollReversed
        | InputField::KeysLit
        | InputField::KeyOff(_)
        | InputField::PerformanceMode
        | InputField::ThumbWheelReversed
        | InputField::CrownSmooth
        | InputField::PointerSpeed
        | InputField::FnKeysFirst
        | InputField::KeySystem
        | InputField::LayoutOptions => Err(ReadError::FeatureNotOnModel),
    }
}
