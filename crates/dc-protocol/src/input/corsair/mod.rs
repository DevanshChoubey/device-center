//! Corsair's Bragi mice and keyboards: by their receiver the battery and settings, read only; and two mice on their
//! cable ([`ironclaw`], [`scimitar`]).
//!
//! Corsair's "Bragi" protocol: output report 0 of 64 bytes, `TT 02 PP`, where `02` reads property `PP` of
//! target `TT` (`08` the receiver, `09` the device in its first place). The answer is `SS 02 ST value`: who
//! answers, `02`, a status (0 is a value) and the value, low byte first. It does not name the property, and
//! another program can share the interface, so the level is read until two readings agree.
//!
//! A receiver can hold any device, so the device is asked for its own product id before it is named. Only the
//! first place is read. The mode is never switched. Charging was not seen through these receivers, so it is
//! not asked.
//!
//! Layout and sources: `docs/input-id-audit.md`.

use std::time::Duration;

use dc_core::input::InputSetting;

use super::guard::{Frame, Proof, Purpose, Sent};
use super::settings::Dialog;
use super::{Channel, Conversation, Exchange, Family, Found, Kind, Model, Plug, Presence};

mod dialog;
pub mod ironclaw;
mod never;
pub mod nxp;
mod products;
pub mod scimitar;

pub use dialog::Read;
pub use never::NEVER_SENT;
pub use products::product;

/// The length of the report, without its number.
pub const REPORT: usize = 64;

/// The command that reads a property.
const GET: u8 = 0x02;
/// The level, in tenths of a percent.
const LEVEL: u8 = 0x0F;
/// The product id of a device.
const PRODUCT: u8 = 0x12;
/// Which places of a receiver have a device now, one bit each.
const LINKS: u8 = 0x36;
/// The receiver itself.
const RECEIVER: u8 = 0x08;
/// The device in the receiver's first place.
const FIRST: u8 = 0x09;
/// The bit of the first place in [`LINKS`].
const FIRST_LINKED: u16 = 0b10;

/// How often the level is read at most.
const LEVELS: u8 = 3;
/// Two readings agree when they are this close, in tenths of a percent.
const AGREE: u16 = 10;
/// The most reports read after one question: a receiver sends notices of its own.
const READS: u8 = 8;
/// How long after a question its answer is read.
const SETTLE: Duration = Duration::from_millis(20);
/// The pause between two questions.
const PAUSE: Duration = Duration::from_millis(50);
/// The longest wait for one report.
const LIMIT: Duration = Duration::from_millis(500);

/// A device that did not say which it is, or one that is not listed.
const UNKNOWN: &str = "Corsair wireless device";

const fn receiver(product: u16, kind: Kind) -> Model {
    Model {
        vendor: 0x1B1C,
        product,
        maker: "Corsair",
        // Never the name of one mouse or keyboard: the receiver can be paired with another.
        name: "wireless device",
        kind,
        plug: Plug::Receiver,
        family: Family::Corsair,
        interface: 1,
        usage: (0xFF42, 0x0001),
        channel: Channel::Interrupt {
            reports: &[(0, REPORT)],
            limit: LIMIT,
        },
        variant: 0,
        charging: false,
        wait: SETTLE,
    }
}

/// The receivers that are known. The kind is what each was sold with, until a device says what it is.
pub static MODELS: &[Model] = &[
    // Sold with the Dark Core RGB Pro SE.
    receiver(0x1B7F, Kind::Mouse),
    // Sold with the M65 RGB Ultra Wireless, among others.
    receiver(0x1BA6, Kind::Mouse),
    // Sold with the Scimitar Elite Wireless SE.
    receiver(0x2B00, Kind::Mouse),
    // Sold with the K57 RGB Wireless.
    receiver(0x1B62, Kind::Keyboard),
    // Sold with the Harpoon RGB Wireless: ckb-next e22eaf2f, `usb.h` L176; OpenLinkHub 4bf0a06, `devices.go` L918 (7013).
    receiver(0x1B65, Kind::Mouse),
    // Sold with the Dark Core RGB Pro: ckb-next e22eaf2f, `usb.h` L170; OpenLinkHub 4bf0a06, `devices.go` L922 (7041).
    receiver(0x1B81, Kind::Mouse),
    // Sold with the M75 Wireless, among others: OpenLinkHub 4bf0a06, `devices.go` L912 (7132); read on real ones,
    // HaloBattery ee15d11b, `docs/protocols.md` L610, and OpenMouse da38edb5, with an Ironclaw behind it.
    receiver(0x1BDC, Kind::Mouse),
    ironclaw::MODEL,
    scimitar::MODEL,
];

macro_rules! ckb {
    ($at:literal) => {
        concat!(
            "https://github.com/ckb-next/ckb-next/blob/e22eaf2fba7f93764b4c6d4413bb83eeca75d10a/",
            $at
        )
    };
}

/// Reads of a Scimitar Elite Wireless SE through its receiver.
macro_rules! sweeps {
    ($at:literal) => {
        concat!(
            "https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/captures/corsair-scimitar-elite-wireless-se/sweeps.txt?plain=1",
            $at
        )
    };
}
/// An Ironclaw RGB Wireless: its resolutions read on the cable and written through a receiver.
macro_rules! ironclaw {
    () => {
        "https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/captures/corsair-ironclaw-rgb-wireless/README.md?plain=1#L13-L30"
    };
}

const fn sent(property: u8, name: &'static str, real: &'static str, second: &'static str) -> Sent {
    Sent {
        command: number(property),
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

/// The number of the command that reads `property`: command and property.
const fn number(property: u8) -> u16 {
    u16::from_be_bytes([GET, property])
}

/// Every command we send.
pub static SENT: &[Sent] = &[
    ironclaw::READ_MODE,
    ironclaw::READ_STAGE,
    scimitar::READ_SNAP,
    sent(
        LEVEL,
        "battery level",
        "https://github.com/HeyOkay/HaloBattery/blob/ee15d11bf5a360d84db7ef44b9a38930b18ec0fb/docs/protocols.md?plain=1#L610",
        ckb!("src/daemon/bragi_proto.h#L43"),
    ),
    sent(
        PRODUCT,
        "product id",
        "https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/captures/corsair-ironclaw-rgb-wireless/README.md?plain=1#L24-L30",
        ckb!("src/daemon/bragi_proto.h#L42"),
    ),
    sent(
        LINKS,
        "places of the receiver in use",
        "https://github.com/itayavra/batterywatch/blob/6defd151/contents/bin/tests/test_read_hid_devices.py#L374-L383",
        ckb!("src/daemon/bragi_proto.h#L57"),
    ),
    sent(
        dialog::POLLING,
        "report rate",
        sweeps!("#L27"),
        ckb!("src/daemon/bragi_proto.h#L17"),
    ),
    sent(
        dialog::BRIGHTNESS,
        "brightness",
        sweeps!("#L30"),
        ckb!("src/daemon/bragi_proto.h#L18"),
    ),
    sent(
        dialog::DPI_X,
        "resolution, left and right",
        ironclaw!(),
        ckb!("src/daemon/bragi_proto.h#L27"),
    ),
    sent(
        dialog::DPI_Y,
        "resolution, forward and back",
        ironclaw!(),
        ckb!("src/daemon/bragi_proto.h#L28"),
    ),
];

/// Asks the device in a receiver's first place for its settings.
#[must_use]
pub fn read_settings(model: &Model) -> Box<dyn Dialog> {
    Box::new(Read::new(model))
}

/// The change of `setting` through the general path; `None` for the settings and models it has none of.
#[must_use]
pub fn change(model: &'static Model, setting: &InputSetting) -> Option<Box<dyn Dialog>> {
    scimitar::change(model, setting)
}

/// Whether `model` is a mouse on its cable, which has no battery here.
#[must_use]
pub fn is_cabled(model: &Model) -> bool {
    ironclaw::is_wired(model) || scimitar::is_elite(model)
}

/// The question for `property` to the mouse on its cable.
fn cable_get(model: &Model, property: u8) -> Vec<u8> {
    if scimitar::is_elite(model) {
        scimitar::get(property)
    } else {
        ironclaw::get(property)
    }
}

/// The length of the reports of `model`, without their number.
fn report_of(model: &Model) -> usize {
    if scimitar::is_elite(model) {
        scimitar::REPORT
    } else {
        REPORT
    }
}

/// The report that reads `property`, with its number in front.
fn packet(property: u8) -> Vec<u8> {
    let target = if property == LINKS { RECEIVER } else { FIRST };
    let mut report = vec![0, target, GET, property];
    report.resize(REPORT + 1, 0);
    report
}

/// The command of `bytes`, when it is exactly a report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    if bytes.len() > REPORT + 1 {
        return scimitar::read_command(bytes);
    }
    if let Some(command) = ironclaw::read_command(bytes) {
        return Some(command);
    }
    let property = *bytes.get(3)?;
    if matches!(property, ironclaw::MODE | ironclaw::STAGE | scimitar::SNAP) {
        return None;
    }
    if !SENT.iter().any(|s| s.command == number(property)) {
        return None;
    }
    (bytes == packet(property)).then_some(number(property))
}

/// An answer from the target that was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reply {
    Value(u16),
    /// A status other than 0: there is no value.
    Refused,
}

/// Reads an input report, which starts with its number, 0. `None` when it is not an answer of `target`.
#[cfg(test)]
fn reply(report: &[u8], target: u8) -> Option<Reply> {
    reply_of(report, target, REPORT)
}

/// [`reply`], of a device whose reports have `length` bytes without their number.
fn reply_of(report: &[u8], target: u8, length: usize) -> Option<Reply> {
    let &[0, from, command, status, low, high] = report.first_chunk::<6>()? else {
        return None;
    };
    // A device behind a receiver answers with its place; some sources expect the address that was asked.
    if Some(report.len()) != length.checked_add(1)
        || command != GET
        || (from != target && from != target & 0x07)
    {
        return None;
    }
    Some(if status == 0 {
        Reply::Value(u16::from_le_bytes([low, high]))
    } else {
        Reply::Refused
    })
}

/// The percent of a level. Under 1 percent is not taken: a late answer of another question looks like it.
fn percent(level: u16) -> Option<u8> {
    let tenths = Some(level).filter(|l| (10..=1000).contains(l))?;
    u8::try_from(tenths.checked_add(5)?.checked_div(10)?).ok()
}

/// Where the conversation stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Product,
    Level,
    /// The device is silent: the receiver is asked whether it has one.
    Links,
    Done,
}

/// Asks a receiver's first device which it is, then for its battery.
#[derive(Debug)]
pub struct Battery {
    model: &'static Model,
    step: Step,
    reads: u8,
    /// Whether the last question is still waited for.
    waiting: bool,
    /// Whether a pause comes before the next question.
    pause: bool,
    product: Option<u16>,
    levels: u8,
    last: Option<u16>,
    presence: Presence,
    percent: Option<u8>,
}

impl Battery {
    pub(super) fn new(model: &'static Model) -> Self {
        Self {
            model,
            step: Step::Product,
            reads: 0,
            waiting: false,
            pause: false,
            product: None,
            levels: 0,
            last: None,
            presence: Presence::NoAnswer,
            percent: None,
        }
    }

    fn go_to(&mut self, step: Step) {
        self.step = step;
        self.waiting = false;
        self.pause = step != Step::Done;
    }

    fn end(&mut self, presence: Presence, percent: Option<u8>) {
        self.presence = presence;
        self.percent = percent;
        self.go_to(Step::Done);
    }

    fn silent(&mut self) {
        match self.step {
            Step::Product if is_cabled(self.model) => self.end(Presence::NoAnswer, None),
            Step::Product => self.go_to(Step::Links),
            Step::Level | Step::Links => self.end(Presence::NoAnswer, None),
            Step::Done => {}
        }
    }

    fn take(&mut self, reply: Reply) {
        match (self.step, reply) {
            (Step::Product, Reply::Value(id)) => {
                self.product = Some(id);
                if is_cabled(self.model) {
                    let presence = if id == self.model.product {
                        Presence::On
                    } else {
                        Presence::NoAnswer
                    };
                    self.end(presence, None);
                } else {
                    self.go_to(Step::Level);
                }
            }
            (Step::Product, Reply::Refused) => self.silent(),
            (Step::Level, Reply::Value(level)) => self.take_level(level),
            (Step::Level, Reply::Refused) => self.end(Presence::On, None),
            (Step::Links, Reply::Value(links)) if links & FIRST_LINKED == 0 => {
                self.end(Presence::Off, None);
            }
            (Step::Links, Reply::Value(_) | Reply::Refused) => self.end(Presence::NoAnswer, None),
            (Step::Done, Reply::Value(_) | Reply::Refused) => {}
        }
    }

    fn take_level(&mut self, level: u16) {
        self.levels = self.levels.saturating_add(1);
        if self.last.is_some_and(|last| last.abs_diff(level) <= AGREE) {
            self.end(Presence::On, percent(level));
        } else if self.levels >= LEVELS {
            self.end(Presence::NoAnswer, None);
        } else {
            self.last = Some(level);
            self.go_to(Step::Level);
        }
    }
}

impl Conversation for Battery {
    fn next(&mut self) -> Option<Exchange> {
        let property = match self.step {
            Step::Product => PRODUCT,
            Step::Level => LEVEL,
            Step::Links => LINKS,
            Step::Done => return None,
        };
        if self.pause {
            self.pause = false;
            return Some(Exchange {
                frame: None,
                wait: PAUSE,
                read: false,
            });
        }
        let (frame, wait) = if self.waiting {
            (None, Duration::ZERO)
        } else {
            self.reads = 0;
            self.waiting = true;
            let bytes = if is_cabled(self.model) {
                cable_get(self.model, property)
            } else {
                packet(property)
            };
            let frame = Frame::new(Family::Corsair, bytes).ok()?;
            (Some(frame), self.model.wait)
        };
        Some(Exchange {
            frame,
            wait,
            read: true,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        if !self.waiting {
            return;
        }
        if report.is_empty() {
            self.silent();
            return;
        }
        let target = if is_cabled(self.model) || self.step == Step::Links {
            RECEIVER
        } else {
            FIRST
        };
        if let Some(reply) = reply_of(report, target, report_of(self.model)) {
            self.take(reply);
            return;
        }
        self.reads = self.reads.saturating_add(1);
        if self.reads >= READS {
            self.silent();
        }
    }

    fn found(&self) -> Vec<Found> {
        let listed = self.product.and_then(product);
        let on = self.presence == Presence::On;
        vec![Found {
            slot: 0,
            kind: listed.map_or(self.model.kind, |(_, kind)| kind),
            // A device that is away did not say which it is: the name it had stays.
            name: on.then(|| listed.map_or(UNKNOWN, |(name, _)| name).into()),
            presence: self.presence,
            percent: self.percent,
            charging: None,
        }]
    }
}

#[cfg(test)]
mod tests;
