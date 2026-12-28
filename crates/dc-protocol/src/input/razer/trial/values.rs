//! One value of a mouse or keyboard that a person tries: what it is now, another one, and back. Each is a setting of its own, which the page of the
//! device has once the person said yes.
//!
//! The commands that are only on this list ([`listed`]) are sent for a trial, and for what a person opened by one, never else.

use std::sync::LazyLock;

use dc_core::ReadError;
use dc_core::input::{InputField, InputSetting, LampShows, LiftOff, WheelMode};
use dc_core::more::More;

use super::super::QUESTIONS;
use super::super::dialog::{Outcome, Turn, Used};
use super::super::has;
use super::super::offers::{Banks, Has};
use super::super::plain;
use super::super::settings::{self as wire, Command, FIRST};
use crate::input::guard::{Proof, Purpose, Sent};
use crate::input::trial::{Before, Heard, NotSent, Send, Talk, Trial, Tried, Value};
use crate::input::{Exchange, Family, Model};

/// How often the new value is asked for while the device still says another one.
const CHECKS: u8 = 2;
/// The length of the question for the profiles of a keyboard (rztray L402).
const PROFILES_OF_KEYBOARD: u8 = 0x50;

macro_rules! rztray {
    ($place:literal) => {
        concat!(
            "https://github.com/Couiz/rztray/blob/6518c4db9ba1f962c842188df966b8b1fae3b4a8/",
            $place
        )
    };
}
macro_rules! openrazer {
    ($lines:literal) => {
        concat!(
            "https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerchromacommon.c#",
            $lines
        )
    };
}
const FREENAPSE_LIFT: &str = "https://github.com/MatthewSaintBull/freenapse/blob/295771690dba4a7ab078297b9306d871a56f403c/src/sensor.rs#L1-L112";
const FREENAPSE_LAMP: &str = "https://github.com/MatthewSaintBull/freenapse/blob/295771690dba4a7ab078297b9306d871a56f403c/FEATURES.md?plain=1#L275";
const UNCOIL_DIAL: &str = "https://github.com/justinthevoid/uncoil/blob/46055f5e474ec2ab33c024f2aa760932bd495eb4/docs/PROTOCOL.md?plain=1#L341-L371";

const fn told(url: &'static str) -> Proof {
    Proof { url, real: false }
}

const fn seen(url: &'static str) -> Proof {
    Proof { url, real: true }
}

/// What can be tried on which ids.
static MODELS: &[(Trial, &[u16])] = &[
    // Basilisk V4 Pro: rztray alone has its wheel.
    (Trial::Value(Value::WheelModes), &[0x00E2, 0x00E3]),
    // The receivers of the Viper Mini Signature Edition and Viper V3 Pro.
    (Trial::Value(Value::ReceiverLamp), &[0x009F, 0x00C1]),
    // Viper V3 Pro and Viper V4 Pro.
    (
        Trial::Value(Value::LiftOff),
        &[0x00C0, 0x00C1, 0x00E5, 0x00E6],
    ),
    // BlackWidow V3 Pro (seen on a real one), V3 Mini HyperSpeed, V4 Mini HyperSpeed, V4 Low-profile HyperSpeed and its Tenkeyless, V4 Tenkeyless
    // HyperSpeed; DeathStalker V2 Pro and its Tenkeyless; Joro; BlackWidow V4 Pro 75%.
    (
        Trial::Value(Value::DimOnBattery),
        &[
            0x025A, 0x025C, 0x0258, 0x0271, 0x02B9, 0x02BA, 0x02C9, 0x02CC, 0x02D2, 0x02D4, 0x02D5,
            0x02D7, 0x0290, 0x0292, 0x0296, 0x0298, 0x02CD, 0x02B3,
        ],
    ),
    // Huntsman V2 and its Tenkeyless.
    (Trial::Value(Value::TunedPresses), &[0x026B, 0x026C]),
    (Trial::Value(Value::Dial), &[0x02B3]),
    // Every keyboard here that rztray gives more than one place for a profile, but those whose profile can be chosen without a trial.
    (
        Trial::KeyboardProfile,
        &[
            0x0226, 0x0227, 0x0228, 0x0241, 0x0243, 0x024E, 0x0257, 0x0258, 0x0271, 0x026B, 0x0282,
            0x0287, 0x028D, 0x0290, 0x0292, 0x0295, 0x0296, 0x0298, 0x02A5, 0x02A6, 0x02A7, 0x02B0,
            0x02B3, 0x02B9, 0x02BA, 0x02C9, 0x02CC, 0x02CD, 0x02CF, 0x02D0, 0x02D2, 0x02D4, 0x02D5,
            0x02D7, 0x02D8, 0x02E5, 0x02E6, 0x02EA,
        ],
    ),
];

/// Every model with every choice of what can be opened on it, the most first.
static WITH: LazyLock<Vec<(u16, Vec<Trial>, Has)>> = LazyLock::new(|| {
    let mut all = Vec::new();
    for (product, trials) in PRODUCTS.iter() {
        let Some(plain) = has::of(*product) else {
            continue;
        };
        let start = vec![(*product, Vec::new(), *plain)];
        let mut some = trials.iter().fold(start, |known, trial| {
            let with = known.iter().map(|(product, open, has)| {
                let open = [&open[..], &[*trial]].concat();
                (*product, open, with_one(*has, *trial))
            });
            with.chain(known.iter().cloned()).collect()
        });
        some.sort_by_key(|(_, open, _)| std::cmp::Reverse(open.len()));
        all.extend(some.into_iter().filter(|(_, open, _)| !open.is_empty()));
    }
    all
});

static PRODUCTS: LazyLock<Vec<(u16, Vec<Trial>)>> = LazyLock::new(|| {
    let mut products: Vec<u16> = MODELS.iter().flat_map(|(_, p)| *p).copied().collect();
    products.sort_unstable();
    products.dedup();
    let trials = |product: &u16| {
        let ours = MODELS.iter().filter(|(_, p)| p.contains(product));
        ours.map(|(trial, _)| *trial).collect()
    };
    products.iter().map(|p| (*p, trials(p))).collect()
});

fn with_one(has: Has, trial: Trial) -> Has {
    if let Trial::Value(value) = trial {
        has.opened(field(value))
    } else {
        has.choose(PROFILES_OF_KEYBOARD, Banks::First)
    }
}

/// What can be tried on this model.
pub(in crate::input::razer) fn of_product(product: u16) -> &'static [Trial] {
    let ours = PRODUCTS.iter().find(|(p, _)| *p == product);
    ours.map_or(&[], |(_, trials)| trials)
}

/// What this model has with everything that is `open`.
pub(super) fn with(product: u16, open: impl Fn(&Trial) -> bool) -> Option<&'static Has> {
    let mut ours = WITH.iter().filter(|(p, ..)| *p == product);
    ours.find(|(_, trials, _)| trials.iter().all(&open))
        .map(|(.., has)| has)
}

/// The setting it is about.
const fn field(value: Value) -> InputField {
    match value {
        Value::WheelModes => InputField::Wheel,
        Value::ReceiverLamp => InputField::ReceiverLamp,
        Value::LiftOff => InputField::LiftOff,
        Value::DimOnBattery => InputField::More(More::DimOnBattery),
        Value::TunedPresses => InputField::More(More::TunedPresses),
        Value::Dial => InputField::More(More::Dial),
    }
}

const fn entry(
    value: Value,
    [question, command]: [u16; 2],
    sources: &'static [Proof],
    unsure: &'static str,
) -> Tried {
    Tried {
        trial: Trial::Value(value),
        family: Family::Razer,
        command,
        question: Some(question),
        sources,
        unsure,
    }
}

pub(in crate::input) static WHEEL_MODES: Tried = entry(
    Value::WheelModes,
    [plain::WHEEL_OF_THREE, plain::SET_WHEEL_OF_THREE],
    &[told(rztray!("docs/protocol.md?plain=1#L486-L498"))],
    "One program has these ways for the wheel of this mouse, from data and not from a real one. They work on a Naga V3 Pro.",
);
pub(in crate::input) static RECEIVER_LAMP: Tried = entry(
    Value::ReceiverLamp,
    [plain::LAMP, plain::SET_LAMP],
    // The generated list of rztray gives the last two three lamps, with another command.
    &[
        told(openrazer!("L1642-L1668")),
        told(FREENAPSE_LAMP),
        told(rztray!("crates/rzproto/src/catalog/gen/mice.rs")),
    ],
    "Two programs say that the receiver of this mouse has one lamp, and a third says it has three. Nobody wrote down that the lamp changed.",
);
pub(in crate::input) static LIFT_OFF: Tried = entry(
    Value::LiftOff,
    [plain::LIFT, plain::SET_LIFT],
    &[
        seen(FREENAPSE_LIFT),
        seen(rztray!("docs/protocol.md?plain=1#L328-L349")),
    ],
    "Two programs change this, each with a real mouse, but they do not agree on what has to be sent before it. Device Center sends only what both have.",
);
pub(in crate::input) static DIM_ON_BATTERY: Tried = entry(
    Value::DimOnBattery,
    [plain::DIM, plain::SET_DIM],
    &[seen(rztray!("docs/protocol.md?plain=1#L271-L301"))],
    "Only one program changes this. Its author did it on a BlackWidow V3 Pro.",
);
pub(in crate::input) static TUNED_PRESSES: Tried = entry(
    Value::TunedPresses,
    [plain::PRESSES, plain::SET_PRESSES],
    &[told(openrazer!("L917-L978"))],
    "Only one program changes this, and it does not say what the two numbers mean.",
);
pub(in crate::input) static DIAL: Tried = entry(
    Value::Dial,
    [plain::DIAL, plain::SET_DIAL],
    &[seen(UNCOIL_DIAL)],
    "The maker's app was seen to send this. Whether the dial then does it without that app is not known.",
);

/// The entry of `value`.
pub(in crate::input) const fn tried(value: Value) -> &'static Tried {
    match value {
        Value::WheelModes => &WHEEL_MODES,
        Value::ReceiverLamp => &RECEIVER_LAMP,
        Value::LiftOff => &LIFT_OFF,
        Value::DimOnBattery => &DIM_ON_BATTERY,
        Value::TunedPresses => &TUNED_PRESSES,
        Value::Dial => &DIAL,
    }
}

const fn only(command: u16, name: &'static str, purpose: Purpose, proofs: [Proof; 2]) -> Sent {
    Sent {
        command,
        name,
        purpose,
        proofs,
    }
}

/// The commands that are sent only for what is tried here. Beside the one source of some of them stands the place in the code of the same project.
static ONLY_HERE: &[Sent] = {
    const LAMP: [Proof; 2] = [told(openrazer!("L1642-L1668")), told(FREENAPSE_LAMP)];
    const LIFT: [Proof; 2] = [
        seen(FREENAPSE_LIFT),
        seen(rztray!("docs/protocol.md?plain=1#L328-L349")),
    ];
    const DIM: [Proof; 2] = [
        seen(rztray!("docs/protocol.md?plain=1#L271-L301")),
        told(rztray!("crates/rzproto/src/cap/power.rs")),
    ];
    const PRESSES: [Proof; 2] = [
        told(openrazer!("L917-L978")),
        told(
            "https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razerkbd_driver.c#L1162",
        ),
    ];
    const DIAL: [Proof; 2] = [seen(UNCOIL_DIAL), told(UNCOIL_DIAL)];
    &[
        only(plain::LAMP, "lamp of the receiver", Purpose::Ask, LAMP),
        only(
            plain::SET_LAMP,
            "set the lamp of the receiver",
            Purpose::Change {
                read_back: plain::LAMP,
            },
            LAMP,
        ),
        only(plain::LIFT, "lift-off distance", Purpose::Ask, LIFT),
        only(
            plain::SET_LIFT,
            "set the lift-off distance",
            Purpose::Change {
                read_back: plain::LIFT,
            },
            LIFT,
        ),
        only(plain::DIM, "when the light gets darker", Purpose::Ask, DIM),
        only(
            plain::SET_DIM,
            "set when the light gets darker",
            Purpose::Change {
                read_back: plain::DIM,
            },
            DIM,
        ),
        only(
            plain::PRESSES,
            "how presses are told apart",
            Purpose::Ask,
            PRESSES,
        ),
        only(
            plain::SET_PRESSES,
            "set how presses are told apart",
            Purpose::Change {
                read_back: plain::PRESSES,
            },
            PRESSES,
        ),
        only(plain::DIAL, "what the dial does", Purpose::Ask, DIAL),
        only(
            plain::SET_DIAL,
            "set what the dial does",
            Purpose::Change {
                read_back: plain::DIAL,
            },
            DIAL,
        ),
    ]
};

/// The entry of a report that is only for what is tried here, for [`crate::input::guard::Frame::trial`].
pub(in crate::input) fn listed(bytes: &[u8]) -> Option<&'static Sent> {
    let command = super::super::command_of(bytes)?;
    ONLY_HERE.iter().find(|s| s.command == command)
}

/// The trial by which a person opened `command` on a device that has it only so.
pub(in crate::input::razer) fn opened(has: &Has, command: u16) -> Option<Trial> {
    ONLY_HERE.iter().find(|s| s.command == command)?;
    let of = |v: &Value| {
        let entry = tried(*v);
        entry.command == command || entry.question == Some(command)
    };
    let value = Value::ALL.into_iter().find(of)?;
    has.is_opened(field(value)).then_some(Trial::Value(value))
}

/// An old value: the bytes of an answer about it.
pub(super) fn setting(value: Value, old: &[u8]) -> Option<InputSetting> {
    let ours = |t: &Trial| *t == Trial::Value(value);
    let product = MODELS.iter().find(|(t, _)| ours(t))?.1.first()?;
    wire::value(with(*product, ours)?.ways(), field(value), old).ok()
}

/// Another value than `now`, one that a person notices.
fn other(now: &InputSetting) -> Option<InputSetting> {
    if let InputSetting::Wheel(mode) = now {
        let fine = *mode == WheelMode::FineSteps;
        Some(InputSetting::Wheel(if fine {
            WheelMode::Steps
        } else {
            WheelMode::FineSteps
        }))
    } else if let InputSetting::ReceiverLamp(shows) = now {
        let battery = *shows == LampShows::Battery;
        Some(InputSetting::ReceiverLamp(if battery {
            LampShows::Connection
        } else {
            LampShows::Battery
        }))
    } else if let InputSetting::LiftOff(height) = now {
        let high = *height == LiftOff::Height(30);
        Some(InputSetting::LiftOff(LiftOff::Height(if high {
            10
        } else {
            30
        })))
    } else if let InputSetting::More(more, value) = now {
        let value = match more {
            More::DimOnBattery if *value == 60 => 120,
            More::DimOnBattery => 60,
            More::TunedPresses | More::Dial if *value == 1 => 0,
            More::TunedPresses | More::Dial => 1,
        };
        Some(InputSetting::More(*more, value))
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Firmware,
    Profile,
    Before,
    Write,
    Check(u8),
    /// Whether it still uses the same profile.
    Still,
    Over,
}

/// What the device has to say after a change.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Awaited {
    /// This value, whatever else is beside it.
    Value(InputSetting),
    /// These bytes.
    Bytes(Vec<u8>),
}

struct Tryout {
    model: &'static Model,
    has: &'static Has,
    value: Value,
    /// What is sent, and for which old value. `None` only looks.
    wanted: Option<(Before, Send)>,
    stage: Stage,
    turn: Option<Turn>,
    firmware: u16,
    profile: u8,
    /// What is sent, and what the device then has to say.
    change: Option<(Command, Awaited)>,
    heard: Heard,
}

pub(super) fn start(
    model: &'static Model,
    value: Value,
    wanted: Option<(Before, Send)>,
) -> Option<Box<dyn Talk>> {
    Some(Box::new(Tryout {
        model,
        has: with(model.product, |t| *t == Trial::Value(value))?,
        value,
        wanted,
        stage: Stage::Firmware,
        turn: None,
        firmware: 0,
        profile: FIRST,
        change: None,
        heard: Heard::default(),
    }))
}

impl Tryout {
    fn field(&self) -> InputField {
        field(self.value)
    }

    fn command(&self) -> Option<Command> {
        match self.stage {
            Stage::Firmware => Some(wire::ask_firmware()),
            Stage::Profile | Stage::Still => Some(wire::ask_profile()),
            Stage::Before | Stage::Check(_) => {
                wire::ask(self.has.ways(), self.field(), self.profile)
            }
            Stage::Write => self.change.as_ref().map(|c| c.0.clone()),
            Stage::Over => None,
        }
    }

    /// What an answer says, and the bytes of it that count.
    fn said(&self, outcome: Outcome) -> Result<(Vec<u8>, InputSetting), ReadError> {
        let said = outcome.arguments()?;
        let setting = wire::value(self.has.ways(), self.field(), &said)?;
        let command = wire::ask(self.has.ways(), self.field(), self.profile);
        let length = command.map_or(0, |c| usize::from(c.length));
        Ok((said.into_iter().take(length).collect(), setting))
    }

    /// The command that sets `setting`.
    fn set(&self, setting: &InputSetting) -> Option<Command> {
        let commands = self.has.set(setting, self.profile, FIRST)?;
        commands.into_iter().next()
    }

    /// The command that puts back what the device said: byte for byte the same.
    fn back(&self, old: &[u8]) -> Option<Command> {
        let id = tried(self.value).command;
        let command = Command::new(id, u8::try_from(old.len()).ok()?, old.to_vec());
        wire::within(&command).then_some(command)
    }

    /// The value is known: what is sent, if anything.
    fn decide(&mut self, old: Vec<u8>, is: &InputSetting) -> Stage {
        let now = Before {
            trial: Trial::Value(self.value),
            model: u32::from(self.model.product),
            firmware: self.firmware,
            profile: self.profile.saturating_sub(FIRST),
            old,
        };
        if self.set(is).is_none() || self.back(&now.old).is_none() {
            return Stage::Over;
        }
        self.heard.before = Some(now.clone());
        let Some((before, what)) = self.wanted.clone() else {
            return Stage::Over;
        };
        self.heard.refused = if (before.model, before.firmware) != (now.model, now.firmware) {
            Some(NotSent::AnotherDevice)
        } else if before.profile != now.profile {
            Some(NotSent::AnotherProfile)
        } else if what != Send::Back && before.old != now.old {
            Some(NotSent::Changed)
        } else {
            None
        };
        if self.heard.refused.is_some() {
            return Stage::Over;
        }
        if what == Send::Back && before.old == now.old {
            self.heard.has_it = true;
            return Stage::Over;
        }
        self.change = match what {
            Send::Back => self
                .back(&before.old)
                .map(|c| (c, Awaited::Bytes(before.old))),
            Send::Try(_) => other(is).and_then(|to| Some((self.set(&to)?, Awaited::Value(to)))),
        };
        if self.change.is_some() {
            Stage::Write
        } else {
            Stage::Over
        }
    }

    fn check(&mut self, checks: u8, outcome: Outcome) -> Stage {
        let said = self.said(outcome).ok();
        let answered = said.is_some();
        self.heard.has_it = match (&said, &self.change) {
            (Some((_, is)), Some((_, Awaited::Value(to)))) => is == to,
            (Some((bytes, _)), Some((_, Awaited::Bytes(old)))) => bytes == old,
            (None, _) | (_, None) => false,
        };
        self.heard.after = said.map(|s| s.0);
        let checks = checks.saturating_add(1);
        if !self.heard.has_it && answered && checks < CHECKS {
            Stage::Check(checks)
        } else if self.has.per_profile(self.field()) {
            Stage::Still
        } else {
            Stage::Over
        }
    }

    fn after(&mut self, stage: Stage, outcome: Outcome) -> Stage {
        match stage {
            Stage::Firmware => match outcome.arguments().and_then(|a| wire::firmware(&a)) {
                Ok(firmware) => {
                    self.firmware = firmware;
                    if self.has.per_profile(self.field()) {
                        Stage::Profile
                    } else {
                        Stage::Before
                    }
                }
                Err(_) => Stage::Over,
            },
            Stage::Profile => match Used::said(self.has, outcome).number() {
                Some(used) if self.has.writes(self.field(), used) => {
                    self.profile = used;
                    Stage::Before
                }
                Some(_) => {
                    self.heard.refused = Some(NotSent::NotInThisProfile);
                    Stage::Over
                }
                None => Stage::Over,
            },
            Stage::Before => match self.said(outcome) {
                Ok((old, is)) => self.decide(old, &is),
                Err(_) => Stage::Over,
            },
            // Its own answer says only that it came.
            Stage::Write => Stage::Check(0),
            Stage::Check(checks) => self.check(checks, outcome),
            Stage::Still => {
                // The value counts only for the profile it was sent to.
                if Used::said(self.has, outcome).number() != Some(self.profile) {
                    self.heard.has_it = false;
                    self.heard.after = None;
                }
                Stage::Over
            }
            Stage::Over => Stage::Over,
        }
    }
}

impl Talk for Tryout {
    fn next(&mut self) -> Option<Exchange> {
        if self.turn.is_none() {
            let command = self.command()?;
            let writes = self.stage == Stage::Write;
            let turn = if writes {
                Turn::tried(self.has, command, Trial::Value(self.value))?
            } else {
                Turn::new(self.has, command, QUESTIONS)?
            };
            if writes {
                self.heard.sent = Some(turn.bytes().to_vec());
            }
            self.turn = Some(turn);
        }
        Some(self.turn.as_mut()?.next(self.model.wait))
    }

    fn answer(&mut self, report: &[u8]) {
        let outcome = self.turn.as_mut().and_then(|t| t.answer(report));
        if let Some(outcome) = outcome {
            self.turn = None;
            self.stage = self.after(self.stage, outcome);
        }
    }

    fn heard(&self) -> Heard {
        self.heard.clone()
    }
}

#[cfg(test)]
mod tests;
