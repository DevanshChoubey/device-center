//! The settings of a mouse, through its receiver: polling rate, debounce, sleep, lift-off distance, straight lines
//! and the DPI stages.
//!
//! They lie in two blocks of 64 bytes. A change reads the whole block, puts one value into it and writes it back.
//! Two projects found the blocks apart from each other, each on a real mouse: `OpenMouse-Project/mouse-protocol` da38edb5
//! (`src/gearhub/index.ts`, `src/drivers/gearhub/hid.ts`) and `codewithwan/innox2-mac` 50500d13
//! (`Sources/InnoX2/Protocol.swift`). ravileal/epomaker-linux 792cf516 read the same out of the maker's app
//! (`crates/pan1080-codec/src/options.rs`), without a mouse.
//!
//! The lift-off distance (byte 52) is a place in the list of the sensor. `OpenMouse` has it from the maker's web page and wrote it to
//! 1755, 1851 and 1893; d3m3nk0/attack-shark-r2-r3-linux a9e1841 (`r2-linux/docs/pan1080-protocol.md` lines 167 to 180) from the
//! maker's program for Windows, and wrote it to an 1893. Straight lines (byte 53): `OpenMouse`, innox2-mac.
//!
//! Bit 2 of byte 12 is not offered: the projects agree on the bit and not on what it does (ripple control, or motion sync).
//!
//! Bytes 17 and 18 of the options: `OpenMouse` and the maker's app write FF and 08 there whatever was read, innox2-mac
//! writes back what it read. `OpenMouse` did it on the models of [`mice::SEEN`], so it is done that way.
//!
//! What the buttons do: [`super::buttons`].

use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::{
    Dpi, DpiStages, InputField, InputSetting, LiftOff, Limits, Offer, SleepTimer,
};

use super::line::{Heard, Line};
use super::mice::{self, Mouse};
use super::wire::{INFO, check, packet};
use super::{REPORT, model_id};
use crate::input::guard::Frame;
use crate::input::settings::{Dialog, Settings};
use crate::input::{Exchange, Family, Kind, Model, Plug};

/// Reads the options.
pub(super) const GET_OPTIONS: u8 = 0xD3;
/// Reads the DPI stages.
pub(super) const GET_DPI: u8 = 0xD4;
/// Writes the options.
pub(super) const SET_OPTIONS: u8 = 0x53;
/// Writes the DPI stages.
pub(super) const SET_DPI: u8 = 0x54;

type Block = [u8; REPORT];

/// Places in the options.
const PROFILE: usize = 8;
const RATE: usize = 9;
const DEBOUNCE: usize = 10;
const SLEEP_BLUETOOTH: usize = 40;
const SLEEP_RECEIVER: usize = 44;
const LIFT_OFF: usize = 52;
const STRAIGHT: usize = 53;
/// The two bytes the maker's app always writes.
const STAMP: (usize, [u8; 2]) = (17, [0xFF, 0x08]);

/// Places in the stages: which one is used, how many there are, the values for left and right and for forward and back.
const ACTIVE: usize = 2;
const COUNT: usize = 3;
const X: usize = 8;
const Y: usize = 24;
/// The most stages a block holds.
const STAGES: u8 = 8;

/// The rates and their bytes.
const RATES: [(u16, u8); 7] = [
    (125, 0x08),
    (250, 0x04),
    (500, 0x02),
    (1000, 0x01),
    (2000, 0x84),
    (4000, 0x82),
    (8000, 0x81),
];
/// `OpenMouse` and the makers' slider end here.
const DEBOUNCE_MAX: u8 = 10;
/// The times both projects offer, in seconds; 0 is never.
const SLEEP: [u16; 5] = [0, 30, 60, 120, 300];
const DPI_MIN: u16 = 50;
/// The highest resolution of any of them.
const DPI_MAX: u16 = 42_000;
const DPI_STEP: u16 = 50;

/// How often a question is asked before it is given up.
pub(super) const TRIES: u8 = 4;
/// The pause before a change.
pub(super) const BEFORE: Duration = Duration::from_millis(200);
/// The pause after it.
pub(super) const AFTER: Duration = Duration::from_millis(500);

const ONE_SOURCE: &str =
    "Device Center cannot change this on this model: it is not known well enough how";

const OTHER_PROFILE: &str =
    "Device Center knows the stages of the first profile only, and the mouse uses another one";

fn byte(block: &Block, at: usize) -> u8 {
    block.get(at).copied().unwrap_or_default()
}

fn word(block: &Block, at: usize) -> u16 {
    u16::from_le_bytes([byte(block, at), byte(block, at.saturating_add(1))])
}

fn put(block: &mut Block, at: usize, bytes: &[u8]) {
    for (place, value) in block.iter_mut().skip(at).zip(bytes) {
        *place = *value;
    }
}

/// Puts the check of the first seven bytes in its place.
fn sealed(mut block: Block) -> Block {
    let sum = check(block.first_chunk::<7>().map_or(&[], |b| b.as_slice()));
    put(&mut block, 7, &[sum]);
    block
}

fn of_rate(code: u8) -> Option<u16> {
    RATES.iter().find(|r| r.1 == code).map(|r| r.0)
}

/// Whether what lies behind the head can be the options of a mouse. A question that came back has no rate in it.
fn are_options(block: &Block) -> bool {
    let head = block.get(1..7).is_some_and(|h| h.iter().all(|b| *b == 0));
    head && byte(block, PROFILE) < 8
        && of_rate(byte(block, RATE)).is_some()
        && byte(block, LIFT_OFF) <= 2
        && byte(block, STRAIGHT) <= 1
}

/// The stages that are on, each with its place. One with 0 for both axes is off.
fn stages(block: &Block) -> Vec<(u8, Dpi)> {
    let at = |start: usize, n: u8| word(block, start.saturating_add(usize::from(n) * 2));
    (0..byte(block, COUNT).min(STAGES))
        .map(|n| {
            let dpi = Dpi {
                x: at(X, n),
                y: at(Y, n),
            };
            (n, dpi)
        })
        .filter(|(_, dpi)| (dpi.x, dpi.y) != (0, 0))
        .collect()
}

/// Whether it can be the stages of the first profile: every one is a resolution, and the one in use is on.
fn are_stages(block: &Block) -> bool {
    let fits = |v: u16| (DPI_MIN..=DPI_MAX).contains(&v) && v.is_multiple_of(DPI_STEP);
    let rest = [1, 4, 5, 6].iter().all(|at| byte(block, *at) == 0);
    let on = stages(block);
    rest && (1..=STAGES).contains(&byte(block, COUNT))
        && on.iter().any(|(n, _)| *n == byte(block, ACTIVE))
        && on.iter().all(|(_, dpi)| fits(dpi.x) && fits(dpi.y))
}

/// Whether `bytes` is a report that writes one of the two blocks, with nothing in it that no mouse holds.
pub(super) fn is_ours(bytes: &[u8]) -> bool {
    let Ok(block) = Block::try_from(bytes) else {
        return false;
    };
    let (stamp, stamped) = STAMP;
    let sound = match byte(&block, 0) {
        GET_OPTIONS | GET_DPI => return bytes == packet(byte(&block, 0), 0),
        SET_OPTIONS => {
            are_options(&block)
                && byte(&block, DEBOUNCE) <= DEBOUNCE_MAX
                && block.get(stamp..).is_some_and(|b| b.starts_with(&stamped))
        }
        SET_DPI => are_stages(&block),
        _ => false,
    };
    sound && sealed(block) == block
}

/// The options of a mouse with these lift-off heights, with `setting` in them; `None` for one that is not among them.
fn with_option(now: &Block, setting: &InputSetting, heights: &[LiftOff]) -> Option<Block> {
    let mut new = *now;
    match setting {
        InputSetting::PollingRate(rate) => {
            let code = RATES.iter().find(|r| r.0 == *rate)?.1;
            put(&mut new, RATE, &[code]);
        }
        InputSetting::Debounce(ms) => put(&mut new, DEBOUNCE, &[*ms]),
        InputSetting::Sleep(SleepTimer::DeepReceiver, seconds) => {
            put(&mut new, SLEEP_RECEIVER, &seconds.to_le_bytes());
        }
        InputSetting::Sleep(SleepTimer::DeepBluetooth, seconds) => {
            put(&mut new, SLEEP_BLUETOOTH, &seconds.to_le_bytes());
        }
        InputSetting::LiftOff(height) => {
            let place = heights.iter().position(|h| h == height)?;
            put(&mut new, LIFT_OFF, &[u8::try_from(place).ok()?]);
        }
        InputSetting::StraightLines(on) => put(&mut new, STRAIGHT, &[u8::from(*on)]),
        InputSetting::Sleep(SleepTimer::LightsReceiver | SleepTimer::LightsBluetooth, _)
        | InputSetting::Dpi(_)
        | InputSetting::DpiStages(_)
        | InputSetting::LitFor(..)
        | InputSetting::SleepAfter(_)
        | InputSetting::Wheel(_)
        | InputSetting::WheelAcceleration(_)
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
        | InputSetting::FnKeysFirst(_)
        | InputSetting::Profile(_)
        | InputSetting::ArrowSwap(_)
        | InputSetting::Light(..)
        | InputSetting::Brightness(..)
        | InputSetting::Layers(_)
        | InputSetting::DpiShift(_)
        | InputSetting::DpiStart(_)
        | InputSetting::DpiActive(_)
        | InputSetting::OnboardProfiles(_)
        | InputSetting::MotionSync(_)
        | InputSetting::RippleControl(_)
        | InputSetting::SensorMode(_)
        | InputSetting::KeySystem(_)
        | InputSetting::LayoutOptions(_) => return None,
    }
    Some(new)
}

/// The block with these stages. As many as there are now keep their places, and with them their colours. Another number
/// goes to the first places, and the rest are off.
fn with_stages(now: &Block, wanted: &DpiStages) -> Option<Block> {
    let there = stages(now);
    let same = there.len() == wanted.stages.len();
    if !same && !can_be_fewer(now) {
        return None;
    }
    let mut new = *now;
    for n in 0..byte(now, COUNT).min(STAGES) {
        let which = if same {
            there.iter().position(|(place, _)| *place == n)
        } else {
            Some(usize::from(n))
        };
        let dpi = which.and_then(|w| wanted.stages.get(w));
        let dpi = dpi.copied().unwrap_or(Dpi { x: 0, y: 0 });
        let at = usize::from(n) * 2;
        put(&mut new, X.saturating_add(at), &dpi.x.to_le_bytes());
        put(&mut new, Y.saturating_add(at), &dpi.y.to_le_bytes());
    }
    let active = if same {
        there.get(usize::from(wanted.active))?.0
    } else {
        wanted.active
    };
    put(&mut new, ACTIVE, &[active]);
    Some(new)
}

/// Whether stages can be switched off and on: innox2-mac does that where the count is the whole of the block, and both
/// mice whose answers `OpenMouse` shows (`captures/`) hold stages of 0 so. What a smaller count then means is not known.
fn can_be_fewer(block: &Block) -> bool {
    byte(block, COUNT) == STAGES
}

/// The report that makes `setting` so; `None` when that cannot be made.
fn write(now: &Block, setting: &InputSetting, heights: &[LiftOff]) -> Option<Vec<u8>> {
    let (command, mut new) = if let InputSetting::DpiStages(wanted) = setting {
        (SET_DPI, with_stages(now, wanted)?)
    } else {
        (SET_OPTIONS, with_option(now, setting, heights)?)
    };
    put(&mut new, 0, &[command]);
    if command == SET_OPTIONS {
        put(&mut new, STAMP.0, &STAMP.1);
    }
    let new = sealed(new).to_vec();
    is_ours(&new).then_some(new)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Goal {
    Read,
    /// This change, of a mouse that made this offer.
    Change(InputSetting, Offer),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Stage {
    /// Asking for the model id.
    Identify,
    Options,
    Dpi,
    /// Resting before this report.
    Rest(Vec<u8>),
    /// Sending it.
    Write(Vec<u8>),
    /// Asking for something else first: the receiver may still hold the block as it was before.
    Clear,
    /// Reading the block again.
    After,
    Done,
}

/// A conversation about the settings of one mouse.
#[derive(Debug)]
struct Talk {
    line: Line,
    goal: Goal,
    stage: Stage,
    mouse: Option<Mouse>,
    /// How often the question of this stage got no usable answer.
    tries: u8,
    options: Option<Block>,
    dpi: Option<Block>,
    /// The change was sent and the mouse has not said since what it holds.
    open: bool,
}

/// Starts reading every setting of the mouse of this receiver.
pub(super) fn read(model: &'static Model, slot: u8) -> Option<Box<dyn Dialog>> {
    Some(Box::new(new_talk(model, slot, Goal::Read)?))
}

/// Starts one change of the mouse that said `known`.
pub(super) fn change(
    model: &'static Model,
    slot: u8,
    known: &Settings,
    setting: &InputSetting,
) -> Option<Box<dyn Dialog>> {
    let offer = known.offers.iter().find(|o| o.takes(setting))?;
    let had = known.values.iter().find_map(|(_, value)| match value {
        Ok(InputSetting::DpiStages(had)) => Some(had.stages.len()),
        Ok(_) | Err(_) => None,
    });
    if let (InputSetting::DpiStages(wanted), Limits::Dpi { stages, .. }) = (setting, &offer.limits)
        && *stages < STAGES
        && had != Some(wanted.stages.len())
    {
        return None;
    }
    let goal = Goal::Change(setting.clone(), offer.clone());
    Some(Box::new(new_talk(model, slot, goal)?))
}

fn new_talk(model: &'static Model, slot: u8, goal: Goal) -> Option<Talk> {
    let ours =
        (model.family, model.kind, model.plug) == (Family::RongYuan, Kind::Mouse, Plug::Receiver);
    // The first place of a receiver is its keyboard.
    (ours && slot == 1).then(|| Talk {
        line: Line::new(model),
        goal,
        stage: Stage::Identify,
        mouse: None,
        tries: 0,
        options: None,
        dpi: None,
        open: false,
    })
}

impl Talk {
    fn go_to(&mut self, stage: Stage) {
        self.stage = stage;
        self.tries = 0;
        self.line.restart();
    }

    fn command(&self) -> Option<u8> {
        match &self.stage {
            Stage::Identify | Stage::Clear => Some(INFO),
            Stage::Dpi => Some(GET_DPI),
            Stage::After if self.is_about_dpi() => Some(GET_DPI),
            Stage::Options | Stage::After => Some(GET_OPTIONS),
            Stage::Rest(_) | Stage::Write(_) | Stage::Done => None,
        }
    }

    fn is_about_dpi(&self) -> bool {
        matches!(&self.goal, Goal::Change(setting, _) if setting.field() == InputField::DpiStages)
    }

    /// Nothing usable came. After a few times the question is given up.
    fn again(&mut self) {
        self.tries = self.tries.saturating_add(1);
        if self.tries < TRIES {
            return;
        }
        match self.stage {
            Stage::Dpi => self.blocks_read(),
            Stage::Identify
            | Stage::Options
            | Stage::Rest(_)
            | Stage::Write(_)
            | Stage::Clear
            | Stage::After
            | Stage::Done => self.go_to(Stage::Done),
        }
    }

    fn weigh(&mut self, report: &[u8]) {
        let Ok(block) = Block::try_from(report) else {
            return self.again();
        };
        if self.command() != report.first().copied() {
            return self.again();
        }
        match self.stage {
            Stage::Identify => match model_id(report) {
                Some(id) => {
                    self.mouse = mice::find(id);
                    self.go_to(self.mouse.map_or(Stage::Done, |_| Stage::Options));
                }
                None => self.again(),
            },
            Stage::Options if are_options(&block) => {
                self.options = Some(block);
                // `OpenMouse` asks for the stages of profile 0, innox2-mac for those of the profile in the options.
                // They are the same as long as that is 0.
                let wants = self.goal == Goal::Read || self.is_about_dpi();
                if wants && byte(&block, PROFILE) == 0 {
                    self.go_to(Stage::Dpi);
                } else {
                    self.blocks_read();
                }
            }
            Stage::Dpi if are_stages(&block) => {
                self.dpi = Some(block);
                self.blocks_read();
            }
            // It says again which mouse it is: the one that is there now may be another.
            Stage::Clear if model_id(report) == self.mouse.map(|m| m.id) => {
                let tries = self.tries;
                self.go_to(Stage::After);
                self.tries = tries;
            }
            Stage::After => self.read_back(block),
            Stage::Options
            | Stage::Dpi
            | Stage::Clear
            | Stage::Rest(_)
            | Stage::Write(_)
            | Stage::Done => self.again(),
        }
    }

    /// Both blocks are there, or as much of them as came.
    fn blocks_read(&mut self) {
        let next = match &self.goal {
            Goal::Read => None,
            Goal::Change(setting, offer) => {
                let same = self.offers().contains(offer);
                let is_so = self.value(setting.field()).as_ref() == Ok(setting);
                self.block()
                    .filter(|_| same && !is_so)
                    .and_then(|now| write(&now, setting, self.mouse.map_or(&[], |m| m.heights)))
            }
        };
        self.go_to(next.map_or(Stage::Done, Stage::Rest));
    }

    /// The block the change is in.
    fn block(&self) -> Option<Block> {
        if self.is_about_dpi() {
            self.dpi
        } else {
            self.options
        }
    }

    fn read_back(&mut self, block: Block) {
        if self.is_about_dpi() {
            if are_stages(&block) {
                self.dpi = Some(block);
            } else {
                return self.again();
            }
        } else if are_options(&block) {
            self.options = Some(block);
        } else {
            return self.again();
        }
        self.open = false;
        let taken = match &self.goal {
            Goal::Change(setting, _) => self.value(setting.field()).as_ref() == Ok(setting),
            Goal::Read => true,
        };
        if taken {
            self.go_to(Stage::Done);
            return;
        }
        // It may be the answer from before. After a few times it is what the mouse holds.
        let tries = self.tries.saturating_add(1);
        self.go_to(if tries < TRIES {
            Stage::Clear
        } else {
            Stage::Done
        });
        self.tries = tries;
    }

    fn offers(&self) -> Vec<Offer> {
        let (Some(mouse), Some(options)) = (self.mouse, self.options) else {
            return Vec::new();
        };
        let offer = |field, limits, known: bool| Offer {
            field,
            limits,
            read_only: (!known).then(|| ONE_SOURCE.to_owned()),
            // It was still there after the mouse was switched off (`OpenMouse`, `docs/ajazz-aj179-pro.md`).
            kept: true,
        };
        let rates = RATES.iter().map(|r| r.0).filter(|r| *r <= mouse.rate);
        let mut offers = Vec::new();
        if mouse.dpi > 0 || self.dpi.is_some() {
            let limits = Limits::Dpi {
                fewest: 1,
                min: DPI_MIN,
                max: if mouse.dpi > 0 { mouse.dpi } else { DPI_MAX },
                step: DPI_STEP,
                stages: self.dpi.map_or(STAGES, |b| {
                    if can_be_fewer(&b) {
                        STAGES
                    } else {
                        u8::try_from(stages(&b).len()).unwrap_or(STAGES)
                    }
                }),
            };
            let mut stages = offer(InputField::DpiStages, limits, mouse.dpi > 0);
            if byte(&options, PROFILE) != 0 {
                stages.read_only = Some(OTHER_PROFILE.to_owned());
            }
            offers.push(stages);
        }
        offers.push(offer(
            InputField::PollingRate,
            Limits::Choices(rates.collect()),
            true,
        ));
        for timer in [SleepTimer::DeepReceiver, SleepTimer::DeepBluetooth] {
            let times = Limits::Choices(SLEEP.to_vec());
            offers.push(offer(InputField::Sleep(timer), times, true));
        }
        if mouse.debounce {
            let limits = Limits::Range {
                min: 0,
                max: u16::from(DEBOUNCE_MAX),
                step: 1,
            };
            offers.push(offer(InputField::Debounce, limits, true));
        }
        if !mouse.heights.is_empty() {
            let heights = mouse.heights.iter().map(|h| h.number()).collect();
            offers.push(offer(InputField::LiftOff, Limits::Choices(heights), true));
        }
        offers.push(offer(InputField::StraightLines, Limits::Fixed, true));
        offers
    }

    fn stages(&self) -> Result<InputSetting, ReadError> {
        let block = self.dpi.as_ref().ok_or(ReadError::NoReply)?;
        let on = stages(block);
        let used = on.iter().position(|(n, _)| *n == byte(block, ACTIVE));
        let active = used.and_then(|u| u8::try_from(u).ok());
        Ok(InputSetting::DpiStages(DpiStages {
            stages: on.into_iter().map(|(_, dpi)| dpi).collect(),
            active: active.ok_or(ReadError::NotReported)?,
        }))
    }

    fn height(&self, raw: u8) -> Result<InputSetting, ReadError> {
        let heights = self.mouse.map_or(&[][..], |m| m.heights);
        let height = heights.get(usize::from(raw)).copied();
        let height = height.ok_or(ReadError::InvalidValue {
            what: "lift-off distance",
            raw: raw.into(),
        })?;
        Ok(InputSetting::LiftOff(height))
    }

    fn value(&self, field: InputField) -> Result<InputSetting, ReadError> {
        if self.open {
            return Err(ReadError::NoReply);
        }
        let options = self.options.as_ref().ok_or(ReadError::NoReply);
        match field {
            InputField::PollingRate => {
                let code = byte(options?, RATE);
                of_rate(code)
                    .map(InputSetting::PollingRate)
                    .ok_or(ReadError::InvalidValue {
                        what: "polling rate",
                        raw: code.into(),
                    })
            }
            InputField::Debounce => Ok(InputSetting::Debounce(byte(options?, DEBOUNCE))),
            InputField::Sleep(timer) => {
                let at = match timer {
                    SleepTimer::DeepReceiver => SLEEP_RECEIVER,
                    SleepTimer::DeepBluetooth => SLEEP_BLUETOOTH,
                    SleepTimer::LightsReceiver | SleepTimer::LightsBluetooth => {
                        return Err(ReadError::FeatureNotOnModel);
                    }
                };
                Ok(InputSetting::Sleep(timer, word(options?, at)))
            }
            InputField::LiftOff => self.height(byte(options?, LIFT_OFF)),
            InputField::StraightLines => {
                Ok(InputSetting::StraightLines(byte(options?, STRAIGHT) == 1))
            }
            InputField::DpiStages => self.stages(),
            InputField::Dpi
            | InputField::LitFor(_)
            | InputField::SleepAfter
            | InputField::Wheel
            | InputField::WheelAcceleration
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
            | InputField::FnKeysFirst
            | InputField::Profile
            | InputField::ArrowSwap
            | InputField::Light(_)
            | InputField::Brightness(_)
            | InputField::Layers
            | InputField::DpiShift
            | InputField::DpiStart
            | InputField::DpiActive
            | InputField::OnboardProfiles
            | InputField::MotionSync
            | InputField::RippleControl
            | InputField::SensorMode
            | InputField::KeySystem
            | InputField::LayoutOptions => Err(ReadError::FeatureNotOnModel),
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
                let last = self.line.is_due();
                let (report, wait, read) = self.line.next(report, false);
                if last {
                    self.open = true;
                    self.go_to(Stage::Clear);
                }
                (report, if last { AFTER } else { wait }, read)
            }
            Stage::Identify
            | Stage::Options
            | Stage::Dpi
            | Stage::Clear
            | Stage::After
            | Stage::Done => {
                let question = packet(self.command()?, 0);
                self.line.next(question, self.tries > 0)
            }
        };
        let frame = Frame::new(Family::RongYuan, report).ok()?;
        Some(Exchange {
            frame: Some(frame),
            wait,
            read,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        if matches!(self.stage, Stage::Rest(_) | Stage::Done) {
            return;
        }
        match self.line.hear(report) {
            Heard::Nothing => {}
            // The receiver never became ready for the change: it is not sent.
            Heard::Answer(_) if matches!(self.stage, Stage::Write(_)) => self.go_to(Stage::Done),
            Heard::Answer(report) => self.weigh(&report),
            Heard::Away => self.go_to(Stage::Done),
        }
    }

    fn settings(&self) -> Settings {
        let offers = self.offers();
        let due: Vec<InputField> = match &self.goal {
            Goal::Read => offers.iter().map(|o| o.field).collect(),
            Goal::Change(setting, _) => offers
                .iter()
                .map(|o| o.field)
                .filter(|f| *f == setting.field())
                .collect(),
        };
        let seen = self.mouse.is_some_and(|m| mice::SEEN.contains(&m.id));
        let new = |o: &&Offer| o.read_only.is_none() && !seen && self.goal == Goal::Read;
        Settings {
            new_effects: Vec::new(),
            values: due.into_iter().map(|f| (f, self.value(f))).collect(),
            not_tried: offers.iter().filter(new).map(|o| o.field).collect(),
            offers,
            stored: None,
            unstored: Vec::new(),
            stage_by_button: false,
            by_hand_only: false,
        }
    }
}

#[cfg(test)]
mod tests;
