//! Keyboards and mice on `RongYuan` hardware (`MonsGeek`, Akko and others), by their wireless receiver, and
//! keyboards by their cable.
//!
//! Every report is 64 bytes: a command, its argument, zeros, and in byte 7 the value that makes the first eight
//! bytes add up to FF. A receiver answers `F7` itself, with the levels of its keyboard (slot 0) and its mouse
//! (slot 1). The model id of the keyboard is asked through the receiver: `F6` picks the keyboard as the one
//! the next command goes to, `8F` asks, `F7` says when the answer is there, `FC` fetches it.
//!
//! No battery command for a keyboard on its cable has two sources, so by cable it is only asked its model.
//! Its settings are in [`settings`], what its keys do in [`keymap`] and [`magnetic`]; the settings of a mouse in `mouse`.
//! Layout and sources: `docs/input-id-audit.md`.

use std::borrow::Cow;
use std::time::Duration;

use super::guard::{Frame, Proof, Purpose, Sent};
use super::{Conversation, Exchange, Family, Found, Kind, Model, Plug, Presence};

mod boards;
pub mod keymap;
mod line;
pub mod magnetic;
mod mice;
mod models;
mod mouse;
mod names;
mod never;
mod parse;
mod seen;
pub mod settings;
mod wire;

pub use models::{BOOTLOADERS, MODELS};
pub use names::name_of;
pub use never::NEVER_SENT;
pub use wire::command_of;

use wire::{FETCH, INFO, KEYBOARD, SELECT, STATUS, packet};

/// The length of the report.
pub const REPORT: usize = 64;

/// Why a keyboard on its cable has no battery level here.
pub const NO_BATTERY_BY_CABLE: &str = "Device Center cannot read the battery of this keyboard while it is \
                                       on its cable";

/// How often the status is asked for before the receiver is given up.
const TRIES: u8 = 3;
/// How often it is asked while the receiver is busy, or the keyboard has not answered.
const POLLS: u8 = 5;
/// The pause between two of those.
const POLL: Duration = Duration::from_millis(100);
/// The pause the receiver needs before it takes the next report.
const NEXT: Duration = Duration::from_millis(70);

macro_rules! sharkfin {
    ($at:literal) => {
        concat!(
            "https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/",
            $at
        )
    };
}
macro_rules! monsgeek {
    ($at:literal) => {
        concat!(
            "https://github.com/echtzeit-solutions/monsgeek-akko-linux/blob/b9bce32ba9aaeb8e8c4703946f7c5bc980b3deaa/",
            $at
        )
    };
}
macro_rules! openfun60 {
    ($at:literal) => {
        concat!(
            "https://github.com/inarisound/OpenFun60/blob/2da31a06067833f379e3e4be3b84286beb98ab3c/",
            $at
        )
    };
}
macro_rules! keydous {
    ($at:literal) => {
        concat!(
            "https://github.com/alkaiyali/keydous-nj81-linux/blob/9853de72eefb011eb94c3391425211ab17c172ac/",
            $at
        )
    };
}
macro_rules! byakko {
    ($at:literal) => {
        concat!(
            "https://github.com/STACKSKB/byakko/blob/b5dfb924c3676df01be88721a5012ac04ad65536/",
            $at
        )
    };
}
macro_rules! openmouse {
    ($at:literal) => {
        concat!(
            "https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/",
            $at
        )
    };
}
macro_rules! innox2 {
    ($at:literal) => {
        concat!(
            "https://github.com/codewithwan/innox2-mac/blob/50500d136ed50e371b9f9cde30e9779eaeab93aa/",
            $at
        )
    };
}
macro_rules! wdbm {
    ($at:literal) => {
        concat!(
            "https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/c745b8f81357fd368a506d3080117f50b14d82f7/",
            $at
        )
    };
}

const fn sent(command: u8, name: &'static str, real: &'static str, second: &'static str) -> Sent {
    Sent {
        command: command as u16,
        name,
        purpose: Purpose::Ask,
        proofs: [
            Proof {
                url: real,
                real: true,
            },
            Proof {
                url: second,
                real: false,
            },
        ],
    }
}

/// As [`sent`], for a command that changes what `read_back` then reads.
const fn changes(
    command: u8,
    read_back: u8,
    name: &'static str,
    real: &'static str,
    second: &'static str,
) -> Sent {
    let mut change = sent(command, name, real, second);
    change.purpose = Purpose::Change {
        read_back: read_back as u16,
    };
    change
}

/// Every command we send.
pub static SENT: &[Sent] = &[
    sent(
        STATUS,
        "receiver status",
        sharkfin!("docs/PROTOCOL.md#L73-L84"),
        monsgeek!("docs/PROTOCOL.md#L146-L150"),
    ),
    sent(
        SELECT,
        "send the next command to the keyboard",
        sharkfin!("docs/PROTOCOL.md#L86-L95"),
        wdbm!("src/drivers/rongyuan.cpp#L16-L23"),
    ),
    sent(
        INFO,
        "model id",
        sharkfin!("docs/PROTOCOL.md#L168-L170"),
        monsgeek!("docs/PROTOCOL.md#L152-L158"),
    ),
    sent(
        FETCH,
        "fetch the keyboard's answer",
        sharkfin!("docs/PROTOCOL.md#L86-L95"),
        monsgeek!("docs/PROTOCOL.md#L205-L209"),
    ),
    sent(
        wire::GET_RATE,
        "stored report rate (newer boards)",
        sharkfin!("docs/PROTOCOL.md#L526"),
        monsgeek!("iot_driver_linux/monsgeek-keyboard/src/lib.rs#L2047-L2065"),
    ),
    sent(
        wire::GET_PROFILE,
        "active profile (newer boards)",
        openfun60!("docs/PROTOCOL.md#L27"),
        sharkfin!("docs/PROTOCOL.md#L414-L422"),
    ),
    sent(
        wire::GET_PROFILE_OLD,
        "active profile (older boards)",
        sharkfin!("docs/PROTOCOL.md#L414-L421"),
        keydous!("keydous/protocol.py#L123-L136"),
    ),
    sent(
        wire::GET_DEBOUNCE,
        "debounce (newer boards)",
        openfun60!("docs/PROTOCOL.md#L30"),
        sharkfin!("docs/PROTOCOL.md#L429-L439"),
    ),
    sent(
        wire::GET_LIGHT,
        "main light",
        sharkfin!("docs/PROTOCOL.md#L246-L263"),
        keydous!("keydous/protocol.py#L320-L331"),
    ),
    sent(
        wire::GET_SIDES,
        "light at the sides (newer boards)",
        sharkfin!("docs/PROTOCOL.md#L404-L412"),
        monsgeek!("docs/PROTOCOL.md#L458"),
    ),
    // Older boards: the sources of `keymap::SET_OLD` below.
    sent(
        wire::GET_OPTIONS,
        "options (newer boards), what the keys do (older boards)",
        monsgeek!("docs/PROTOCOL.md#L476-L499"),
        sharkfin!("docs/PROTOCOL.md#L527"),
    ),
    // Older boards: sharkfin, docs/PROTOCOL.md lines 435 to 439, and byakko, docs/settings-protocol.md line 34.
    sent(
        wire::GET_SLEEP,
        "sleep timers (newer boards), debounce (older boards)",
        openfun60!("docs/PROTOCOL.md#L34"),
        sharkfin!("docs/PROTOCOL.md#L435-L450"),
    ),
    sent(
        wire::GET_SLEEP_OLD,
        "sleep timers (older boards)",
        byakko!("docs/settings-protocol.md#L33-L39"),
        sharkfin!("docs/PROTOCOL.md#L443-L464"),
    ),
    changes(
        wire::SET_PROFILE,
        wire::GET_PROFILE,
        "switch the profile (newer boards)",
        openfun60!("docs/PROTOCOL.md#L27"),
        sharkfin!("docs/PROTOCOL.md#L414-L422"),
    ),
    changes(
        wire::SET_PROFILE_OLD,
        wire::GET_PROFILE_OLD,
        "switch the profile (older boards)",
        sharkfin!("docs/PROTOCOL.md#L414-L421"),
        keydous!("keydous/protocol.py#L126-L136"),
    ),
    changes(
        wire::SET_LIGHT,
        wire::GET_LIGHT,
        "set the main light",
        sharkfin!("docs/PROTOCOL.md#L105-L111"),
        keydous!("keydous/protocol.py#L285-L318"),
    ),
    changes(
        wire::SET_DEBOUNCE,
        wire::GET_DEBOUNCE,
        "set the debounce (newer boards)",
        "https://github.com/PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux/commit/473586edbd1838d392051f777d6c9dcfd436b470",
        openfun60!("docs/PROTOCOL.md#L30"),
    ),
    // The driver of the first source is built on monsgeek-akko-linux, so that is not a second one. Its commit says that
    // options were changed, not which; the meaning of byte 5 is from the firmware of a 4211 (its ui/PROTOCOLLO.md).
    changes(
        wire::SET_OPTIONS,
        wire::GET_OPTIONS,
        "set the options (newer boards)",
        "https://github.com/PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux/commit/473586edbd1838d392051f777d6c9dcfd436b470",
        sharkfin!("app/src-tauri/src/protocol/mod.rs#L125"),
    ),
    // Older boards: sharkfin, docs/PROTOCOL.md lines 429 to 439, done on one; and keydous-nj81-linux,
    // keydous/protocol.py lines 144 to 152.
    changes(
        wire::SET_SLEEP,
        wire::GET_SLEEP,
        "set the sleep timers (newer boards), the debounce (older boards)",
        openfun60!("docs/PROTOCOL.md#L34"),
        monsgeek!("iot_driver_linux/monsgeek-keyboard/src/lib.rs#L2140-L2162"),
    ),
    sent(
        mouse::GET_OPTIONS,
        "options (mice)",
        openmouse!("docs/ajazz-aj159-apex.md?plain=1#L52-L56"),
        innox2!("README.md?plain=1#L77-L85"),
    ),
    sent(
        mouse::GET_DPI,
        "DPI stages (mice)",
        openmouse!("docs/ajazz-aj159-apex.md?plain=1#L52-L56"),
        innox2!("README.md?plain=1#L77-L85"),
    ),
    // Bytes 17 and 18: `mouse` says more.
    changes(
        mouse::SET_OPTIONS,
        mouse::GET_OPTIONS,
        "set the options (mice)",
        openmouse!("docs/ajazz-aj159-apex.md?plain=1#L52-L56"),
        innox2!("Sources/InnoX2/Protocol.swift#L45-L98"),
    ),
    changes(
        mouse::SET_DPI,
        mouse::GET_DPI,
        "set the DPI stages (mice)",
        openmouse!("docs/ajazz-aj159-apex.md?plain=1#L52-L56"),
        innox2!("Sources/InnoX2/Protocol.swift#L100-L135"),
    ),
    sent(
        keymap::KEYS,
        "what the keys do (newer boards)",
        openfun60!("docs/PROTOCOL.md?plain=1#L35"),
        sharkfin!("docs/PROTOCOL.md?plain=1#L213-L219"),
    ),
    sent(
        magnetic::TABLE,
        "how the magnetic keys react (newer boards)",
        openfun60!("docs/PROTOCOL.md?plain=1#L70-L80"),
        sharkfin!("docs/PROTOCOL.md?plain=1#L648"),
    ),
    Sent {
        command: keymap::SET as u16,
        name: "set what one key does (newer boards)",
        purpose: Purpose::Change {
            read_back: keymap::KEYS as u16,
        },
        proofs: [
            Proof {
                url: openfun60!("docs/PROTOCOL.md?plain=1#L35"),
                real: true,
            },
            Proof {
                url: "https://github.com/ravileal/epomaker-linux/blob/792cf51668ad912e98bd220182ddb86e8667d2f4/README.md?plain=1#L159",
                real: true,
            },
        ],
    },
    Sent {
        command: keymap::SET_OLD as u16,
        name: "set what one key does (older boards)",
        purpose: Purpose::Change {
            read_back: keymap::KEYS_OLD as u16,
        },
        proofs: [
            Proof {
                url: "https://github.com/kuaner/monsgeek-webdriver/blob/8f396ccf4410ffdfa643db2c0de7c31e005a0176/docs/protocol-notes.md?plain=1#L126-L151",
                real: true,
            },
            Proof {
                url: "https://github.com/sherlockholmese/monsgeek-linux/blob/ab98cd2c31f2c447781d465b6bb5759977262725/docs/PROTOCOL.md?plain=1#L99-L105",
                real: true,
            },
        ],
    },
    Sent {
        command: magnetic::SET as u16,
        name: "set how far one key is pressed (newer boards)",
        purpose: Purpose::Change {
            read_back: magnetic::TABLE as u16,
        },
        proofs: [
            Proof {
                url: openfun60!("docs/PROTOCOL.md?plain=1#L70-L74"),
                real: true,
            },
            Proof {
                url: "https://github.com/PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux/blob/1f28144eabf983a4cff4559aea52e68bb4fbb5d7/ui/PROTOCOLLO.md?plain=1#L95-L104",
                real: true,
            },
        ],
    },
];

/// What the receiver says of one of its two places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Slot {
    online: bool,
    percent: Option<u8>,
}

/// An answer to `F7`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Status {
    /// The keyboard's answer waits to be fetched.
    waiting: bool,
    /// The receiver takes a command for the keyboard.
    ready: bool,
    /// `None` when the receiver has no keyboard.
    keyboard: Option<Slot>,
    /// `None` when it has no mouse.
    mouse: Option<Slot>,
}

/// Reads an answer to `F7`; `None` when it is not one.
fn status(report: &[u8]) -> Option<Status> {
    let &[waiting, keys, mouse, keys_off, mouse_off, ready, paired] = report.first_chunk::<7>()?;
    let flags = [waiting, keys_off, mouse_off, ready];
    // 1 has a keyboard, 2 a mouse, 3 both.
    if report.len() != REPORT || flags.iter().any(|f| *f > 1) || !(1..=3).contains(&paired) {
        return None;
    }
    let slot = |off: u8, level: u8| Slot {
        online: off == 0,
        // A level of one that is away is an old one, and 0 is not yet known (rules A1 and A2).
        percent: Some(level).filter(|l| off == 0 && (1..=100).contains(l)),
    };
    Some(Status {
        waiting: waiting == 1,
        ready: ready == 1,
        keyboard: (paired & 1 != 0).then(|| slot(keys_off, keys)),
        mouse: (paired & 2 != 0).then(|| slot(mouse_off, mouse)),
    })
}

/// The model id in an answer to `8F`. A keyboard that is busy sends the question back, which has no id in it.
fn model_id(report: &[u8]) -> Option<u32> {
    match report.first_chunk::<5>()? {
        &[INFO, a, b, c, d] if report.len() == REPORT => {
            Some(u32::from_le_bytes([a, b, c, d])).filter(|id| *id != 0)
        }
        _ => None,
    }
}

/// What the family is called when the model is not known.
fn family_name(model: &Model, kind: Kind) -> &'static str {
    match (model.vendor, model.product, kind) {
        (0x046A, _, Kind::Keyboard) => "Cherry keyboard",
        (0x38EE, _, Kind::Keyboard) => "MonsGeek or Akko keyboard",
        (0x38EE, _, Kind::Mouse) => "MonsGeek or Akko mouse",
        (0x3151, 0x5038, Kind::Keyboard) => "MonsGeek keyboard",
        (_, _, Kind::Keyboard) => "RongYuan keyboard",
        (_, _, Kind::Mouse) => "RongYuan mouse",
        (_, _, Kind::Other) => "RongYuan device",
    }
}

/// Where the conversation stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Asking a keyboard on its cable which model it is.
    Cable,
    /// Asking for the levels.
    Levels,
    /// Waiting until the receiver takes a command.
    Ready,
    /// Picking the keyboard.
    Select,
    /// Asking the keyboard which model it is.
    Info,
    /// Waiting for its answer.
    Answer,
    /// Fetching it.
    Fetch,
    Done,
}

/// Asks a receiver for the batteries of its devices, then its keyboard for its model. A keyboard on its cable is
/// asked only for its model: it is listed by name, without a level.
#[derive(Debug)]
pub struct Battery {
    model: &'static Model,
    step: Step,
    /// How often the current step has sent its question.
    asked: u8,
    /// The last status that could be read.
    status: Option<Status>,
    /// What the keyboard said it is, the family's name for a model that is not listed; `None` when it did not say.
    name: Option<&'static str>,
}

impl Battery {
    pub(super) fn new(model: &'static Model) -> Self {
        Self {
            model,
            step: match model.plug {
                Plug::Cable => Step::Cable,
                // None of them is listed on Bluetooth.
                Plug::Receiver | Plug::Bluetooth => Step::Levels,
            },
            asked: 0,
            status: None,
            name: None,
        }
    }

    fn go_to(&mut self, step: Step) {
        self.step = step;
        self.asked = 0;
    }

    fn keyboard_is_there(&self) -> bool {
        self.status
            .and_then(|s| s.keyboard)
            .is_some_and(|k| k.online)
    }

    fn take_status(&mut self, report: &[u8]) {
        let read = status(report);
        if let Some(read) = read {
            self.status = Some(read);
        }
        match (self.step, read) {
            (Step::Levels, Some(s)) => match s.keyboard {
                Some(k) if k.online && s.ready => self.go_to(Step::Select),
                Some(k) if k.online => self.go_to(Step::Ready),
                Some(_) | None => self.go_to(Step::Done),
            },
            (Step::Levels, None) if self.asked >= TRIES => self.go_to(Step::Done),
            // It fell asleep in between: its model cannot be asked now.
            (Step::Ready | Step::Answer, Some(_)) if !self.keyboard_is_there() => {
                self.go_to(Step::Done);
            }
            (Step::Ready, Some(s)) if s.ready => self.go_to(Step::Select),
            (Step::Answer, Some(s)) if s.waiting => self.go_to(Step::Fetch),
            (Step::Ready | Step::Answer, _) if self.asked >= POLLS => self.go_to(Step::Done),
            (
                Step::Cable
                | Step::Levels
                | Step::Ready
                | Step::Answer
                | Step::Select
                | Step::Info
                | Step::Fetch
                | Step::Done,
                _,
            ) => {}
        }
    }

    fn found_in(&self, slot: u8, kind: Kind, state: Slot) -> Found {
        let family = family_name(self.model, kind);
        let name = match kind {
            Kind::Keyboard if state.online && self.name.is_some() => self.name,
            // Its own receiver: what it said of its model before stays, else it has the receiver's name.
            Kind::Keyboard if self.model.kind == Kind::Keyboard => None,
            Kind::Keyboard | Kind::Mouse | Kind::Other => Some(family),
        };
        Found {
            slot,
            kind,
            name: name.map(Cow::Borrowed),
            presence: if state.online {
                Presence::On
            } else {
                Presence::Off
            },
            percent: state.percent,
            charging: None,
        }
    }
}

impl Conversation for Battery {
    fn next(&mut self) -> Option<Exchange> {
        let (command, argument, wait, read) = match self.step {
            Step::Cable => (INFO, 0, self.model.wait, true),
            Step::Levels => (STATUS, 0, self.model.wait, true),
            Step::Ready | Step::Answer => (STATUS, 0, POLL, true),
            Step::Select => (SELECT, KEYBOARD, NEXT, false),
            Step::Info => (INFO, 0, POLL, false),
            Step::Fetch => (FETCH, 0, NEXT, true),
            Step::Done => return None,
        };
        let frame = Frame::new(Family::RongYuan, packet(command, argument)).ok()?;
        self.asked = self.asked.saturating_add(1);
        // What is not read is followed at once by the next step.
        match self.step {
            Step::Select => self.go_to(Step::Info),
            Step::Info => self.go_to(Step::Answer),
            Step::Cable | Step::Levels | Step::Ready | Step::Answer | Step::Fetch | Step::Done => {}
        }
        Some(Exchange {
            frame: Some(frame),
            wait,
            read,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        match self.step {
            Step::Cable => {
                let family = family_name(self.model, Kind::Keyboard);
                self.name = model_id(report).map(|id| name_of(id).unwrap_or(family));
                if self.name.is_some() || self.asked >= TRIES {
                    self.go_to(Step::Done);
                }
            }
            Step::Levels | Step::Ready | Step::Answer => self.take_status(report),
            Step::Fetch => {
                let family = family_name(self.model, Kind::Keyboard);
                self.name = model_id(report).map(|id| name_of(id).unwrap_or(family));
                self.go_to(Step::Done);
            }
            // Nothing is read in these.
            Step::Select | Step::Info | Step::Done => {}
        }
    }

    fn found(&self) -> Vec<Found> {
        if let (Plug::Cable, Some(_)) = (self.model.plug, self.name) {
            return vec![Found {
                slot: 0,
                kind: Kind::Keyboard,
                name: self.name.map(Into::into),
                presence: Presence::On,
                percent: None,
                charging: None,
            }];
        }
        let Some(status) = self.status else {
            // Nothing is known of what it carries: only that it gave no answer.
            return vec![Found {
                slot: u8::from(self.model.kind == Kind::Mouse),
                kind: self.model.kind,
                name: None,
                presence: Presence::NoAnswer,
                percent: None,
                charging: None,
            }];
        };
        let keyboard = status.keyboard.map(|s| self.found_in(0, Kind::Keyboard, s));
        let mouse = status.mouse.map(|s| self.found_in(1, Kind::Mouse, s));
        keyboard.into_iter().chain(mouse).collect()
    }
}

#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod tests;
