//! The settings of a keyboard: reading them by its cable or its receiver, and changing a few by its cable.
//!
//! The order is always the same. The keyboard says which model it is (`8F`). Only a model whose command set is
//! certain is asked more. It then has to answer one command as only a keyboard of that set does, before anything
//! else is believed or sent.
//!
//! A change sends one report that writes the keyboard's memory, never a second, and none when the value is
//! already there. It is quiet before and after it: fast writes can stall a keyboard until it is plugged in again
//! (`OpenRGB` a4d6ce27, `RoyuanKeyboardController.cpp` lines 18 to 24).
//!
//! A keyboard that is saving sends the question back instead of an answer (`OpenFun60` 2da31a06, `docs/PROTOCOL.md`
//! line 18). That looks like a value of 0. So it counts as one only when the same came twice, and the keyboard
//! gave its model id right after each.

use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::{InputField, InputSetting, LightZone, Limits, Offer, SleepTimer};

use super::boards::{Board, Commands, board};
use super::line::{Heard, Line};
use super::model_id;
use super::mouse;
use super::parse::{self, SPEEDS, TIMERS};
use super::wire::{self, INFO, packet};
use crate::input::guard::Frame;
use crate::input::settings::{Dialog, Glance, InUse, LightBytes, Settings};
use crate::input::trial::{Opened, Trial};
use crate::input::{Exchange, Family, Kind, Model, Plug};

pub(in crate::input) mod trial;

/// How often a question is asked before it is given up.
const TRIES: u8 = 4;
/// How often a question must come back unchanged to be an answer.
const SAME: u8 = 2;
/// The pause before a change.
const BEFORE: Duration = Duration::from_millis(500);
/// The pause after it.
const AFTER: Duration = Duration::from_millis(1500);

const ONE_SOURCE: &str =
    "Device Center cannot change this on this model: it is not known well enough how";
const BY_CABLE: &str = "Connect the keyboard by its cable to change this";
const RATE: &str = "This is the rate stored in the keyboard. Some keyboards do not use it";

/// Lights-off times real keyboards of the newer set held (sharkfin 5402ec28, `devices.extra.json`: 3163, 3288 and
/// 3488).
const LIGHTS_AFTER: [u16; 3] = [120, 180, 600];
/// The same for deep sleep (3163, 3488, 3599 and 4258).
const DEEP_AFTER: [u16; 4] = [600, 1200, 1680, 1800];

/// How far the answer to the question for the light goes into a report: the seven bytes that are known. No source says
/// what the ones behind them hold.
const LIGHT_TOLD: usize = 8;

/// Starts reading every setting.
pub(crate) fn read(model: &'static Model, slot: u8) -> Option<Box<dyn Dialog>> {
    if model.kind == Kind::Mouse {
        return mouse::read(model, slot);
    }
    talk(model, slot, Goal::Read)
}

/// Starts one change of the keyboard that said `known`. The keyboard says again which model it is: nothing is written
/// to one that has other settings than those.
pub(crate) fn change(
    model: &'static Model,
    slot: u8,
    known: &Settings,
    setting: &InputSetting,
) -> Option<Box<dyn Dialog>> {
    if model.kind == Kind::Mouse {
        return mouse::change(model, slot, known, setting);
    }
    let mut talk = new_talk(model, slot, Goal::Change(setting.clone()))?;
    talk.known = Some(known.offers.clone());
    Some(Box::new(talk))
}

/// Asks which profile the keyboard in `slot` of `model` uses now. It is asked for its model first, as always: the
/// commands differ.
pub(in crate::input) fn glance(model: &'static Model, slot: u8) -> Option<Box<dyn Glance>> {
    Some(Box::new(Profile(new_talk(model, slot, Goal::Profile)?)))
}

/// The conversation of [`glance`].
struct Profile(Talk);

impl Glance for Profile {
    fn next(&mut self) -> Option<Exchange> {
        self.0.next()
    }

    fn answer(&mut self, report: &[u8]) {
        self.0.answer(report);
    }

    fn in_use(&self) -> Option<InUse> {
        let settings = self.0.settings();
        let (_, value) = settings.values.into_iter().next()?;
        match value {
            Ok(InputSetting::Profile(profile)) => Some(InUse {
                profile: Some(profile),
                values: Vec::new(),
            }),
            Ok(_) | Err(_) => None,
        }
    }
}

fn talk(model: &'static Model, slot: u8, goal: Goal) -> Option<Box<dyn Dialog>> {
    Some(Box::new(new_talk(model, slot, goal)?))
}

fn new_talk(model: &'static Model, slot: u8, goal: Goal) -> Option<Talk> {
    // The second place of a receiver is its mouse ([`super::mouse`]).
    if slot != 0 || model.family != Family::RongYuan || model.kind != Kind::Keyboard {
        return None;
    }
    Some(Talk {
        line: Line::new(model),
        goal,
        stage: Stage::Identify,
        known: None,
        board: None,
        tries: 0,
        same: 0,
        checking: false,
        values: Vec::new(),
        light: Vec::new(),
        firmware: 0,
        opened: Vec::new(),
    })
}

/// The version in an answer to `8F` that has a model id. The highest digits come last
/// (`docs/research/input/rongyuan-settings.md`, "Identify").
fn firmware(report: &[u8]) -> u16 {
    match report.get(7..9) {
        Some(&[low, high]) => u16::from_le_bytes([low, high]),
        _ => 0,
    }
}

/// The brightness of `zone`, in the five steps every board has.
fn brightness(zone: LightZone, read_only: Option<String>) -> Offer {
    Offer {
        field: InputField::Brightness(zone),
        limits: Limits::Range {
            min: 0,
            max: 100,
            step: 25,
        },
        read_only,
        kept: true,
    }
}

/// The settings `board` has, by this way of connecting it.
fn offers(board: Board, plug: Plug) -> Vec<Offer> {
    let can = |known: bool| match (known, plug) {
        (false, _) => Some(ONE_SOURCE.to_owned()),
        (true, Plug::Receiver | Plug::Bluetooth) => Some(BY_CABLE.to_owned()),
        (true, Plug::Cable) => None,
    };
    let may = board.may;
    let effects = may.lights.effects.to_vec();
    let lit = !effects.is_empty();
    let speeds = may.lights.speeds.map_or(0, |_| SPEEDS);
    let mut offers = vec![
        Offer {
            field: InputField::Light(LightZone::Keys),
            limits: Limits::Light {
                speeds,
                timed: Vec::new(),
                effects,
                colours: may.lights.colours.is_some(),
            },
            read_only: can(lit),
            kept: true,
        },
        brightness(LightZone::Keys, can(may.lights.brightness)),
        Offer {
            field: InputField::Profile,
            limits: Limits::Choices((0..u16::from(may.profiles)).collect()),
            read_only: can(may.profiles > 0),
            kept: true,
        },
    ];
    if may.lights.sides {
        offers.push(brightness(LightZone::Sides, can(true)));
    }
    if board.wireless {
        offers.extend(TIMERS.iter().enumerate().map(|(at, timer)| Offer {
            field: InputField::Sleep(*timer),
            limits: Limits::Choices(if at < 2 {
                LIGHTS_AFTER.to_vec()
            } else {
                DEEP_AFTER.to_vec()
            }),
            read_only: can(may.sleep),
            kept: true,
        }));
    }
    offers.push(Offer {
        field: InputField::Debounce,
        limits: Limits::Range {
            min: u16::from(shortest_debounce(board.commands)),
            max: u16::from(wire::DEBOUNCE_MAX),
            step: 1,
        },
        read_only: can(may.debounce),
        kept: true,
    });
    if board.commands == Commands::New {
        offers.push(Offer {
            field: InputField::ArrowSwap,
            limits: Limits::Fixed,
            read_only: can(may.options),
            kept: true,
        });
        if board.rate {
            offers.push(Offer {
                field: InputField::PollingRate,
                limits: Limits::Choices(Vec::new()),
                read_only: Some(RATE.to_owned()),
                kept: true,
            });
        }
    }
    offers
}

/// Whether someone changed `field` on a real keyboard of this model, in every way it is offered.
fn was_seen(board: Board, field: InputField) -> bool {
    let (seen, may) = (board.seen, board.may);
    match field {
        InputField::Light(_) => {
            let all = may.lights.effects;
            let effects = all.iter().all(|e| seen.lights.effects.contains(e));
            effects && (may.lights.colours.is_none() || seen.lights.colours.is_some())
        }
        // The person saw it here.
        InputField::Brightness(LightZone::Sides) => may.lights.sides,
        InputField::Brightness(_) => seen.lights.brightness,
        InputField::Profile => seen.profiles >= may.profiles,
        InputField::Sleep(_) => seen.sleep,
        InputField::Debounce => seen.debounce,
        InputField::ArrowSwap => seen.options,
        InputField::PollingRate
        | InputField::Dpi
        | InputField::DpiStages
        | InputField::LitFor(_)
        | InputField::SleepAfter
        | InputField::Wheel
        | InputField::WheelAcceleration
        | InputField::Layers
        | InputField::DpiShift
        | InputField::DpiStart
        | InputField::DpiActive
        | InputField::LiftOff
        | InputField::OnboardProfiles
        | InputField::KeySystem
        | InputField::LayoutOptions
        | InputField::StraightLines
        | InputField::MotionSync
        | InputField::RippleControl
        | InputField::SensorMode
        | InputField::SmartReel
        | InputField::Haptics
        | InputField::WheelForce
        | InputField::WheelRelease
        | InputField::WheelStage
        | InputField::StageColours
        | InputField::KeyLight
        | InputField::ScrollReversed
        | InputField::KeysLit
        | InputField::KeyOff(_)
        | InputField::PerformanceMode
        | InputField::ThumbWheelReversed
        | InputField::Rotation
        | InputField::DynamicSensitivity
        | InputField::SensitivityCurve
        | InputField::ReceiverLamp
        | InputField::ReceiverLamps
        | InputField::ScreenBrightness
        | InputField::More(_)
        | InputField::CrownSmooth
        | InputField::PointerSpeed
        | InputField::RapidAllTheWay
        | InputField::FnKeysFirst => false,
    }
}

/// The older set is changed from 1 on: that is where sharkfin starts (`docs/PROTOCOL.md` line 431).
fn shortest_debounce(commands: Commands) -> u8 {
    match commands {
        Commands::New => 0,
        Commands::Old => 1,
    }
}

/// The command that reads `field`.
fn getter(commands: Commands, field: InputField) -> Option<u8> {
    let new = commands == Commands::New;
    match field {
        InputField::Light(LightZone::Keys) | InputField::Brightness(LightZone::Keys) => {
            Some(wire::GET_LIGHT)
        }
        InputField::Brightness(LightZone::Sides) => new.then_some(wire::GET_SIDES),
        InputField::Profile if new => Some(wire::GET_PROFILE),
        InputField::Profile => Some(wire::GET_PROFILE_OLD),
        InputField::Sleep(_) if new => Some(wire::GET_SLEEP),
        InputField::Sleep(_) => Some(wire::GET_SLEEP_OLD),
        InputField::Debounce if new => Some(wire::GET_DEBOUNCE),
        InputField::Debounce => Some(wire::GET_SLEEP),
        InputField::ArrowSwap => new.then_some(wire::GET_OPTIONS),
        InputField::PollingRate => new.then_some(wire::GET_RATE),
        InputField::Light(_)
        | InputField::Brightness(_)
        | InputField::Dpi
        | InputField::DpiStages
        | InputField::LitFor(_)
        | InputField::SleepAfter
        | InputField::Wheel
        | InputField::WheelAcceleration
        | InputField::DpiShift
        | InputField::DpiStart
        | InputField::DpiActive
        | InputField::LiftOff
        | InputField::OnboardProfiles
        | InputField::Layers
        | InputField::KeySystem
        | InputField::LayoutOptions
        | InputField::StraightLines
        | InputField::MotionSync
        | InputField::RippleControl
        | InputField::SensorMode
        | InputField::SmartReel
        | InputField::Haptics
        | InputField::WheelForce
        | InputField::WheelRelease
        | InputField::WheelStage
        | InputField::StageColours
        | InputField::KeyLight
        | InputField::ScrollReversed
        | InputField::KeysLit
        | InputField::KeyOff(_)
        | InputField::PerformanceMode
        | InputField::ThumbWheelReversed
        | InputField::Rotation
        | InputField::DynamicSensitivity
        | InputField::SensitivityCurve
        | InputField::ReceiverLamp
        | InputField::ReceiverLamps
        | InputField::ScreenBrightness
        | InputField::More(_)
        | InputField::CrownSmooth
        | InputField::PointerSpeed
        | InputField::RapidAllTheWay
        | InputField::FnKeysFirst => None,
    }
}

/// The command only a keyboard of this set answers in the way we check ([`proves`]).
fn proof(commands: Commands) -> u8 {
    match commands {
        Commands::New => wire::GET_OPTIONS,
        Commands::Old => wire::GET_SLEEP_OLD,
    }
}

/// Whether `report`, an answer that starts with [`proof`], is one of this set. On an older board `89` reads keys, and
/// its answer does not start with 89 at all. A newer board answers `92` with nothing behind it (sharkfin 5402ec28,
/// `devices.extra.json`, 3163 and others).
fn proves(commands: Commands, report: &[u8]) -> bool {
    match commands {
        Commands::New => true,
        Commands::Old => wire::timers(report, 1).is_some_and(|t| t != [0; 4]),
    }
}

/// Whether the question sent back can be the answer: everything it holds is then 0. Not when a value lies on the
/// byte that carries the check.
fn can_be_zero(commands: Commands, command: u8) -> bool {
    match (commands, command) {
        (_, wire::GET_LIGHT | wire::GET_SIDES | INFO) | (Commands::Old, wire::GET_SLEEP_OLD) => {
            false
        }
        (Commands::New | Commands::Old, _) => true,
    }
}

/// `report`, or nothing when it is so already.
fn unless(so_already: bool, report: Option<Vec<u8>>) -> Result<Option<Vec<u8>>, ()> {
    if so_already {
        Ok(None)
    } else {
        report.map(Some).ok_or(())
    }
}

/// The same for the brightness of the light at the sides; nothing else of it changes.
fn set_sides(old: wire::RawLight, percent: u8) -> Result<Option<Vec<u8>>, ()> {
    let new = parse::with_brightness(old, percent).ok_or(())?;
    unless(new == old, wire::set_sides(new))
}

/// The report that makes `setting` so; `now` is the answer of its getter. `Ok(None)` when it is so already.
fn write(board: Board, setting: &InputSetting, now: &[u8]) -> Result<Option<Vec<u8>>, ()> {
    if let InputSetting::Brightness(LightZone::Sides, percent) = setting {
        let old = wire::raw_light(now).filter(|_| board.may.lights.sides);
        return set_sides(old.ok_or(())?, *percent);
    }
    write_main(board, setting, now)
}

/// The same for one of its times: the others stay.
fn write_sleep(timer: SleepTimer, seconds: u16, now: &[u8]) -> Result<Option<Vec<u8>>, ()> {
    let old = wire::timers(now, 8).ok_or(())?;
    let mut new = old;
    for (value, name) in new.iter_mut().zip(TIMERS) {
        if name == timer {
            *value = seconds;
        }
    }
    let head = wire::sleep_head(now).ok_or(());
    if new == old {
        Ok(None)
    } else {
        wire::set_sleep(head?, new).map(Some).ok_or(())
    }
}

fn write_swap(on: bool, now: &[u8]) -> Result<Option<Vec<u8>>, ()> {
    let old = wire::options(now).ok_or(())?;
    let [system, layer, slip, steady, _] = old;
    let new = [system, layer, slip, steady, u8::from(on)];
    unless(new == old, wire::set_options(new))
}

/// The same for all but the light at the sides.
fn write_main(board: Board, setting: &InputSetting, now: &[u8]) -> Result<Option<Vec<u8>>, ()> {
    let light = || wire::raw_light(now).ok_or(());
    let (old, new) = match setting {
        InputSetting::Profile(p) if *p < board.may.profiles => {
            let change = match board.commands {
                Commands::New => wire::set_profile_new(*p),
                Commands::Old => wire::set_profile_old(*p),
            };
            return unless(now.get(1) == Some(p), change);
        }
        InputSetting::Sleep(timer, seconds) if board.may.sleep => {
            return write_sleep(*timer, *seconds, now);
        }
        InputSetting::Debounce(ms) if board.may.debounce => {
            let (at, change) = match board.commands {
                Commands::New => (1, wire::set_debounce(*ms)),
                Commands::Old => (2, wire::set_debounce_old(*ms)),
            };
            return unless(now.get(at) == Some(ms), change);
        }
        InputSetting::ArrowSwap(on) if board.may.options => return write_swap(*on, now),
        InputSetting::Light(LightZone::Keys, wanted) => {
            let old = light()?;
            (old, parse::with_light(board, old, *wanted).ok_or(())?)
        }
        InputSetting::Brightness(LightZone::Keys, percent) if board.may.lights.brightness => {
            let old = light()?;
            (old, parse::with_brightness(old, *percent).ok_or(())?)
        }
        InputSetting::Light(..)
        | InputSetting::Brightness(..)
        | InputSetting::Profile(_)
        | InputSetting::Sleep(..)
        | InputSetting::LitFor(..)
        | InputSetting::SleepAfter(_)
        | InputSetting::Debounce(_)
        | InputSetting::PollingRate(_)
        | InputSetting::ArrowSwap(_)
        | InputSetting::DpiShift(_)
        | InputSetting::DpiStart(_)
        | InputSetting::DpiActive(_)
        | InputSetting::LiftOff(_)
        | InputSetting::OnboardProfiles(_)
        | InputSetting::Dpi(_)
        | InputSetting::DpiStages(_)
        | InputSetting::Wheel(_)
        | InputSetting::WheelAcceleration(_)
        | InputSetting::Layers(_)
        | InputSetting::KeySystem(_)
        | InputSetting::LayoutOptions(_)
        | InputSetting::StraightLines(_)
        | InputSetting::MotionSync(_)
        | InputSetting::RippleControl(_)
        | InputSetting::SensorMode(_)
        | InputSetting::SmartReel(_)
        | InputSetting::Haptics(_)
        | InputSetting::WheelForce(_)
        | InputSetting::WheelRelease(_)
        | InputSetting::WheelStage(_)
        | InputSetting::StageColours(_)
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
        | InputSetting::FnKeysFirst(_) => return Err(()),
    };
    unless(new == old, wire::set_light(new))
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Goal {
    Read,
    /// Only which profile is in use.
    Profile,
    Change(InputSetting),
    /// Something that is only tried on this one device.
    Trial(trial::Step),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Stage {
    /// Asking for the model id.
    Identify,
    /// Having it prove its command set.
    Prove,
    /// Reading: the commands still to send, the next one last.
    Read(Vec<u8>),
    /// Reading what is there before a change.
    Before(u8),
    /// Resting before this report.
    Rest(Vec<u8>),
    /// Sending it.
    Write(Vec<u8>),
    /// Reading the setting again.
    After(u8),
    Done,
}

/// A conversation about the settings of one keyboard.
#[derive(Debug)]
struct Talk {
    line: Line,
    goal: Goal,
    /// For a change: the settings of the keyboard it is for.
    known: Option<Vec<Offer>>,
    stage: Stage,
    /// The keyboard, once it has proved its command set.
    board: Option<Board>,
    /// How often the question of this stage got no usable answer.
    tries: u8,
    /// How often it came back unchanged.
    same: u8,
    /// Whether the model id is asked in between, to see that it is not busy.
    checking: bool,
    values: Vec<parse::Read>,
    /// What it answered to the question for its light, without the command.
    light: Vec<u8>,
    /// The version of its firmware, once it said it.
    firmware: u16,
    /// What the person found out on this device.
    opened: Vec<Opened>,
}

impl Talk {
    fn go_to(&mut self, stage: Stage) {
        self.stage = stage;
        self.tries = 0;
        self.same = 0;
        self.checking = false;
        self.line.restart();
    }

    fn command(&self) -> Option<u8> {
        if self.checking {
            return Some(INFO);
        }
        match &self.stage {
            Stage::Identify => Some(INFO),
            Stage::Prove => self.board.map(|b| proof(b.commands)),
            Stage::Read(left) => left.last().copied(),
            Stage::Before(command) | Stage::After(command) => Some(*command),
            Stage::Rest(_) | Stage::Write(_) | Stage::Done => None,
        }
    }

    /// Nothing usable came. After a few times the question is given up.
    fn again(&mut self) {
        self.tries = self.tries.saturating_add(1);
        self.same = 0;
        self.checking = false;
        if self.tries >= TRIES {
            self.take(None);
        }
    }

    fn weigh(&mut self, report: &[u8]) {
        let (Some(command), true) = (self.command(), report.len() == super::REPORT) else {
            return self.again();
        };
        if self.stage == Stage::Identify {
            return match model_id(report) {
                Some(id) => {
                    self.firmware = firmware(report);
                    self.identified(id);
                }
                None => self.again(),
            };
        }
        let Some(board) = self.board else {
            return self.go_to(Stage::Done);
        };
        if self.checking {
            if model_id(report) != Some(board.id) {
                return self.again();
            }
            self.checking = false;
            if self.same >= SAME
                && let Some(asked) = self.command()
            {
                self.take(Some(&packet(asked, 0)));
            }
        } else if report.first() != Some(&command) {
            // The answer of another command, or of another command set.
            self.again();
        } else if report == packet(command, 0) {
            if can_be_zero(board.commands, command) {
                self.same = self.same.saturating_add(1);
                self.checking = true;
            } else {
                self.again();
            }
        } else {
            self.take(Some(report));
        }
    }

    fn identified(&mut self, id: u32) {
        self.board = board(id).map(|b| trial::with_opened(b, self.firmware, &self.opened));
        self.go_to(if self.board.is_some() {
            Stage::Prove
        } else {
            Stage::Done
        });
    }

    /// The question of this stage has its answer, or none (`None`).
    fn take(&mut self, report: Option<&[u8]>) {
        let Some(board) = self.board else {
            return self.go_to(Stage::Done);
        };
        match std::mem::replace(&mut self.stage, Stage::Done) {
            Stage::Prove if !report.is_some_and(|r| proves(board.commands, r)) => {
                self.board = None;
                self.go_to(Stage::Done);
            }
            Stage::Prove => self.proved(board),
            Stage::Read(mut left) => {
                let command = left.pop();
                if let (Goal::Trial(step), Some(command)) = (&mut self.goal, command) {
                    step.hear(board, command, report);
                } else if let (Some(report), Some(command)) = (report, command) {
                    if command == wire::GET_LIGHT {
                        self.light = report.get(1..LIGHT_TOLD).unwrap_or_default().to_vec();
                    }
                    self.values.extend(parse::read(board, command, report));
                }
                let next = if left.is_empty() {
                    self.after_reading(board)
                } else {
                    Stage::Read(left)
                };
                self.go_to(next);
            }
            Stage::Before(command) => self.before(board, command, report),
            Stage::After(command) => {
                if let Goal::Trial(step) = &mut self.goal {
                    step.hear_again(report);
                }
                self.keep_changed(board, command, report);
                self.go_to(Stage::Done);
            }
            Stage::Identify | Stage::Rest(_) | Stage::Write(_) | Stage::Done => {
                self.go_to(Stage::Done);
            }
        }
    }

    fn proved(&mut self, board: Board) {
        let offers = offers(board, self.line.model.plug);
        let stage = match &self.goal {
            Goal::Read => {
                let mut left: Vec<u8> = Vec::new();
                for command in offers
                    .iter()
                    .filter_map(|o| getter(board.commands, o.field))
                {
                    if !left.contains(&command) {
                        left.push(command);
                    }
                }
                left.reverse();
                Stage::Read(left)
            }
            Goal::Profile => Stage::Read(
                getter(board.commands, InputField::Profile)
                    .into_iter()
                    .collect(),
            ),
            Goal::Trial(step) => Stage::Read(step.questions(board)),
            Goal::Change(setting) => {
                let same = self.known.as_ref().is_none_or(|known| *known == offers);
                let takes = same && offers.iter().any(|o| o.takes(setting));
                match getter(board.commands, setting.field()).filter(|_| takes) {
                    Some(command) => Stage::Before(command),
                    None => Stage::Done,
                }
            }
        };
        self.go_to(stage);
    }

    fn before(&mut self, board: Board, command: u8, report: Option<&[u8]>) {
        let Goal::Change(setting) = &self.goal else {
            return self.go_to(Stage::Done);
        };
        let Some(now) = report else {
            return self.go_to(Stage::Done);
        };
        if let Ok(Some(report)) = write(board, setting, now) {
            self.go_to(Stage::Rest(report));
        } else {
            // It is so already; or it holds something this change must not be mixed with. Then nothing is
            // written, and what it says it has now is told.
            self.keep_changed(board, command, Some(now));
            self.go_to(Stage::Done);
        }
    }

    /// Keeps the value of the setting that is changed, and no other.
    fn keep_changed(&mut self, board: Board, command: u8, report: Option<&[u8]>) {
        if let (Goal::Change(setting), Some(report)) = (&self.goal, report) {
            let field = setting.field();
            let read = parse::read(board, command, report);
            self.values
                .extend(read.into_iter().filter(|v| v.0 == field));
        }
    }

    /// The settings a value is due for.
    fn due(&self, offers: &[Offer]) -> Vec<InputField> {
        match &self.goal {
            Goal::Read => offers.iter().map(|o| o.field).collect(),
            Goal::Profile => vec![InputField::Profile],
            Goal::Change(setting) => vec![setting.field()],
            Goal::Trial(_) => Vec::new(),
        }
    }
}

impl Dialog for Talk {
    fn next(&mut self) -> Option<Exchange> {
        let (report, wait, read) = match &self.stage {
            Stage::Rest(report) => {
                let report = report.clone();
                self.go_to(Stage::Write(report));
                return Some(Exchange {
                    frame: None,
                    wait: BEFORE,
                    read: false,
                });
            }
            Stage::Write(report) => {
                let report = report.clone();
                let command = match &self.goal {
                    Goal::Change(setting) => {
                        self.board.and_then(|b| getter(b.commands, setting.field()))
                    }
                    Goal::Trial(step) => Some(step.getter()),
                    Goal::Read | Goal::Profile => None,
                };
                self.go_to(command.map_or(Stage::Done, Stage::After));
                (report, AFTER, false)
            }
            Stage::Identify
            | Stage::Prove
            | Stage::Read(_)
            | Stage::Before(_)
            | Stage::After(_)
            | Stage::Done => {
                let command = self.command()?;
                self.line.next(packet(command, 0), self.tries > 0)
            }
        };
        let frame = match &self.goal {
            Goal::Trial(step) if step.is_change(&report) => step.frame()?,
            // Only a board on which the person found out that it works has this one.
            Goal::Change(_) if wire::is_set_sides(&report) => trial::opened_frame(report)?,
            Goal::Trial(_) | Goal::Read | Goal::Profile | Goal::Change(_) => {
                Frame::new(Family::RongYuan, report).ok()?
            }
        };
        Some(Exchange {
            frame: Some(frame),
            wait,
            read,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        if self.command().is_none() {
            return;
        }
        match self.line.hear(report) {
            Heard::Nothing => {}
            Heard::Answer(report) => self.weigh(&report),
            Heard::Away => self.go_to(Stage::Done),
        }
    }

    fn open(&mut self, opened: &[Opened]) {
        self.opened = opened.to_vec();
    }

    fn trials(&self) -> Vec<Trial> {
        let read = self.goal == Goal::Read && self.stage != Stage::Prove;
        let board = self.board.filter(|_| read);
        let plug = self.line.model.plug;
        board.map_or_else(Vec::new, |b| trial::can_try(b, self.firmware, plug))
    }

    fn opened_here(&self) -> Vec<Opened> {
        let id = self.board.map(|b| b.id);
        let all = id.map(|id| trial::all_found(id, self.firmware, &self.opened));
        all.unwrap_or_default()
    }

    fn light_bytes(&self) -> Option<LightBytes> {
        let board = self.board.filter(|_| !self.light.is_empty())?;
        Some(LightBytes {
            model: board.id,
            bytes: self.light.clone(),
            settled: board.may.lights.colours.is_some(),
        })
    }

    fn settings(&self) -> Settings {
        let Some(board) = self.board.filter(|_| self.stage != Stage::Prove) else {
            return Settings::default();
        };
        let offers = offers(board, self.line.model.plug);
        let values = self
            .due(&offers)
            .into_iter()
            .map(|field| {
                let read = self.values.iter().find(|v| v.0 == field);
                read.cloned().unwrap_or((field, Err(ReadError::NoReply)))
            })
            .collect();
        let new = |o: &&Offer| o.read_only.is_none() && !was_seen(board, o.field);
        let not_tried = if self.goal == Goal::Read {
            offers.iter().filter(new).map(|o| o.field).collect()
        } else {
            Vec::new()
        };
        Settings {
            new_effects: Vec::new(),
            offers,
            values,
            not_tried,
            stored: None,
            unstored: Vec::new(),
            stage_by_button: false,
            by_hand_only: false,
        }
    }
}
