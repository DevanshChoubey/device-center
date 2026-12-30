//! The Scimitar RGB Elite on its cable (`1B1C:1BE3`), a Bragi mouse that takes changes in hardware mode.
//!
//! Its reports have 128 bytes. The mode is read and never switched: a mouse that another program holds is not written to.
//! One setting is changed, angle snapping (property `07`). iCUE sends the command to this model, `OpenLinkHub` has it for
//! it, and `OpenMouse` changed it on a real one in hardware mode. Its report rate, brightness and resolution also take
//! changes there, but those commands are on `NEVER_SENT`.
//!
//! Layout and sources: `docs/input-id-audit.md`.

use dc_core::ReadError;
use dc_core::input::{InputField, InputSetting, Limits, Offer};

use super::{GET, PAUSE, READS, RECEIVER, Reply, SETTLE, ironclaw, reply_of, sent};
use crate::input::guard::{Frame, Proof, Purpose, Refused, Sent};
use crate::input::settings::{Dialog, Settings};
use crate::input::{Channel, Exchange, Family, Kind, Model, Plug};

/// The length of its report, without the number.
pub(super) const REPORT: usize = 128;
/// Angle snapping, 0 or 1.
pub(super) const SNAP: u8 = 0x07;
const SET: u8 = 0x01;
/// How often a property is read at most.
const ASKS: u8 = 3;

pub(super) const MODEL: Model = Model {
    vendor: 0x1B1C,
    product: 0x1BE3,
    maker: "Corsair",
    name: "Scimitar RGB Elite",
    kind: Kind::Mouse,
    plug: Plug::Cable,
    family: Family::Corsair,
    // Its descriptor has nothing but the maker's own page on interface 1, so no key comes with it: OpenMouse 76b1b26,
    // `captures/corsair-scimitar-rgb-elite/usb-descriptors.txt`.
    interface: 1,
    usage: (0xFF42, 0x0001),
    channel: Channel::Interrupt {
        reports: &[(0, REPORT)],
        limit: super::LIMIT,
    },
    variant: 0,
    charging: false,
    wait: SETTLE,
};

/// Whether `model` is this mouse.
pub(super) fn is_elite(model: &Model) -> bool {
    model.family == Family::Corsair
        && (model.vendor, model.product) == (MODEL.vendor, MODEL.product)
}

macro_rules! openmouse {
    ($at:literal) => {
        concat!(
            "https://github.com/OpenMouse-Project/mouse-protocol/blob/76b1b2629728c3ba5368e35231133aa1ac1b6153/captures/corsair-scimitar-rgb-elite/",
            $at
        )
    };
}

/// iCUE asking for it, and `OpenLinkHub`'s command for this model.
pub(super) const READ_SNAP: Sent = sent(
    SNAP,
    "angle snapping",
    openmouse!("properties.hex#L47"),
    "https://github.com/jurkovic-nikola/OpenLinkHub/blob/4bf0a064de6a4540d3480e85c2b7d1e39951d601/src/devices/scimitar/scimitar.go#L139",
);

/// Only [`write_command`] gives it out, and only for this mouse.
static CHANGE: Sent = Sent {
    command: u16::from_be_bytes([SET, SNAP]),
    name: "angle snapping",
    purpose: Purpose::Change {
        read_back: u16::from_be_bytes([GET, SNAP]),
    },
    proofs: [
        Proof {
            url: openmouse!("properties.hex#L305"),
            real: true,
        },
        Proof {
            url: "https://github.com/jurkovic-nikola/OpenLinkHub/blob/4bf0a064de6a4540d3480e85c2b7d1e39951d601/src/devices/scimitar/scimitar.go#L139",
            real: false,
        },
    ],
};

pub(super) fn get(property: u8) -> Vec<u8> {
    let mut bytes = vec![0, RECEIVER, GET, property];
    bytes.resize(REPORT + 1, 0);
    bytes
}

pub(super) fn read_command(bytes: &[u8]) -> Option<u16> {
    let property = *bytes.get(3)?;
    super::SENT
        .iter()
        .any(|s| s.command == u16::from_be_bytes([GET, property]))
        .then_some(())?;
    (bytes == get(property)).then_some(u16::from_be_bytes([GET, property]))
}

fn set(value: u8) -> Vec<u8> {
    let mut bytes = vec![0, RECEIVER, SET, SNAP, 0, value];
    bytes.resize(REPORT + 1, 0);
    bytes
}

/// The one write of this mouse; `None` for anything else.
pub(crate) fn write_command(model: &Model, bytes: &[u8]) -> Option<&'static Sent> {
    (is_elite(model) && [0, 1].into_iter().any(|v| bytes == set(v))).then_some(&CHANGE)
}

fn write(model: &Model, value: u8) -> Result<Frame, Refused> {
    Frame::scimitar(model, set(value))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Mode,
    Write,
    ReadBack,
    Done,
}

/// Changes angle snapping and reads it until two answers agree.
#[derive(Debug)]
struct Change {
    model: &'static Model,
    on: bool,
    step: Step,
    waiting: bool,
    reads: u8,
    asks: u8,
    last: Option<u16>,
    /// What the mouse then says; `None` when nothing was written.
    said: Option<Result<bool, ReadError>>,
}

/// The change of `setting`, for this mouse and angle snapping only.
pub(super) fn change(model: &'static Model, setting: &InputSetting) -> Option<Box<dyn Dialog>> {
    let InputSetting::StraightLines(on) = setting else {
        return None;
    };
    is_elite(model).then(|| {
        Box::new(Change {
            model,
            on: *on,
            step: Step::Mode,
            waiting: false,
            reads: 0,
            asks: 0,
            last: None,
            said: None,
        }) as Box<dyn Dialog>
    })
}

impl Change {
    fn go_to(&mut self, step: Step) {
        (self.step, self.waiting, self.reads) = (step, false, 0);
    }

    fn take(&mut self, value: u16) {
        match self.step {
            // Another program holds it: nothing is written.
            Step::Mode if value != ironclaw::HARDWARE => self.go_to(Step::Done),
            Step::Mode => self.go_to(Step::Write),
            Step::ReadBack if self.last == Some(value) => {
                self.said = Some(match value {
                    0 => Ok(false),
                    1 => Ok(true),
                    other => Err(ReadError::InvalidValue {
                        what: "angle snapping",
                        raw: u32::from(other),
                    }),
                });
                self.go_to(Step::Done);
            }
            Step::ReadBack if self.asks >= ASKS => self.go_to(Step::Done),
            Step::ReadBack => {
                self.last = Some(value);
                self.go_to(Step::ReadBack);
            }
            Step::Write | Step::Done => {}
        }
    }

    fn frame(&mut self) -> Result<Frame, Refused> {
        match self.step {
            Step::Mode => Frame::new(Family::Corsair, get(ironclaw::MODE)),
            Step::Write => {
                // From here on only what the mouse says counts.
                self.said = Some(Err(ReadError::NoReply));
                write(self.model, u8::from(self.on))
            }
            Step::ReadBack => {
                self.asks = self.asks.saturating_add(1);
                Frame::new(Family::Corsair, get(SNAP))
            }
            Step::Done => Err(Refused),
        }
    }
}

impl Dialog for Change {
    fn next(&mut self) -> Option<Exchange> {
        if self.step == Step::Done {
            return None;
        }
        if self.waiting {
            return Some(Exchange {
                frame: None,
                wait: std::time::Duration::ZERO,
                read: true,
            });
        }
        let frame = self.frame().ok()?;
        self.waiting = true;
        Some(Exchange {
            frame: Some(frame),
            wait: if self.step == Step::ReadBack {
                PAUSE
            } else {
                SETTLE
            },
            read: true,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        if !self.waiting {
            return;
        }
        // The answer to a write has no value; whether it was taken is read back.
        if self.step == Step::Write {
            self.go_to(Step::ReadBack);
            return;
        }
        match reply_of(report, RECEIVER, REPORT) {
            Some(Reply::Value(value)) => self.take(value),
            Some(Reply::Refused) => self.go_to(Step::Done),
            None => {
                self.reads = self.reads.saturating_add(1);
                if report.is_empty() || self.reads >= READS {
                    self.go_to(Step::Done);
                }
            }
        }
    }

    fn settings(&self) -> Settings {
        let mut settings = Settings::default();
        if let Some(said) = &self.said {
            settings.offers.push(Offer {
                field: InputField::StraightLines,
                limits: Limits::Fixed,
                read_only: None,
                kept: true,
            });
            let value = said.clone().map(InputSetting::StraightLines);
            settings.values.push((InputField::StraightLines, value));
        }
        settings
    }
}

#[cfg(test)]
mod tests;
