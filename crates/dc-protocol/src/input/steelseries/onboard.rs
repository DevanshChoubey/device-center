//! Aerox 3 Wireless Gen 2 lighting program, separate from live colour and the general save command.
//!
//! Derived from the GG 1.1.5 lighting object and its receiver mirror. See
//! `docs/research/input/aerox-gen2-lighting.md` for the protocol and simulation scope.
//! No arbitrary offset, length or save selector can be supplied through this API.

use std::time::Duration;

use super::{Proof, Purpose, Sent, packet, unread::light_route};
use crate::input::unread::{LiveLights, LiveZone};
use crate::input::{Exchange, Frame, Model};

const READ: u8 = 0xA0;
const WRITE: u8 = 0x20;
const SAVE: u8 = 0x11;
const RADIO: u8 = 0x40;
const PROGRAM: u8 = 0x94;
const LAYOUT: u8 = 0x74;
const BYTES: u8 = 56;
const SIZE: usize = BYTES as usize;
const INDEXES: [u8; 32] = [
    3, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0xff, 0, 0, 0, 0, 2, 0, 0, 0xff, 0, 0, 0, 0, 3, 0,
    0, 0,
];
const ZONES: [LiveZone; 3] = [LiveZone::Top, LiveZone::Middle, LiveZone::Bottom];

// The firmware note describes the program. The GG specification supplies the transport and USB ids.
const EVIDENCE: [Proof; 2] = [
    Proof {
        url: "https://github.com/DevanshChoubey/device-center/blob/b8c9cb86f8dbf6b68cd39ffab9094dc3f50441c2/docs/research/input/aerox-gen2-lighting.md#reports",
        real: false,
    },
    Proof {
        url: "https://github.com/OpenMouse-Project/mouse-protocol/blob/a83006e23eaefc21c0abdbcbaaff031ecf49bd90/src/steelseries/aerox-3-wireless-gen2.ts#L22-L29",
        real: false,
    },
];

const fn listed(command: u8, purpose: Purpose, name: &'static str) -> Sent {
    // Only the forwarded operations were verified on a real mouse. The direct
    // read also inspects the mirror, which does not verify the cable transport.
    let mut proofs = EVIDENCE;
    proofs[0].real = command & RADIO != 0;
    Sent {
        command: command as u16,
        purpose,
        name,
        proofs,
    }
}

static COMMANDS: &[Sent] = &[
    listed(READ, Purpose::Ask, "read Aerox Gen 2 lighting program"),
    listed(
        READ | RADIO,
        Purpose::Ask,
        "read Aerox Gen 2 lighting program by receiver",
    ),
    listed(
        WRITE,
        Purpose::Change {
            read_back: READ as u16,
        },
        "stage Aerox Gen 2 lighting",
    ),
    listed(
        WRITE | RADIO,
        Purpose::Change {
            read_back: (READ | RADIO) as u16,
        },
        "stage Aerox Gen 2 lighting by receiver",
    ),
    listed(SAVE, Purpose::Unread, "commit Aerox Gen 2 lighting only"),
    listed(
        SAVE | RADIO,
        Purpose::Unread,
        "commit Aerox Gen 2 lighting only by receiver",
    ),
];

/// This is the whole permitted region, including the fixed parts that identify it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Program([u8; SIZE]);

impl Program {
    fn parse(data: &[u8]) -> Option<Self> {
        let bytes: [u8; SIZE] = data.try_into().ok()?;
        let (zones, mode) = bytes.split_at(48);
        for (number, record) in (0_u8..3).zip(zones.as_chunks::<16>().0) {
            let [prefix @ .., _, _, _, index, 0, 0, 0, 0] = record.as_slice() else {
                return None;
            };
            if *index != number || prefix != [0xff; 8] {
                return None;
            }
        }
        matches!(mode, [0 | 1, 0, 0, 0, 0, 0, 0, 0]).then_some(Self(bytes))
    }

    /// Change only the RGB fields and mode. A global animation cannot be partially disabled.
    #[must_use]
    pub fn with_lights(mut self, lights: LiveLights) -> Option<Self> {
        let (zones, mode) = self.0.split_at_mut(48);
        let animation = mode.first_mut()?;
        let (zone, rgb) = match lights {
            LiveLights::Colour { zone, colour } => {
                if *animation != 0 && zone != LiveZone::All {
                    return None;
                }
                *animation = 0;
                (zone, [colour.r, colour.g, colour.b])
            }
            LiveLights::Rainbow => {
                *animation = 1;
                (LiveZone::All, [0; 3])
            }
        };
        for (target, record) in ZONES.into_iter().zip(zones.as_chunks_mut::<16>().0) {
            if zone == LiveZone::All || zone == target {
                record.get_mut(8..11)?.copy_from_slice(&rgb);
            }
        }
        Some(self)
    }
}

/// Only these exact reports may reach the dedicated constructor in the frame guard.
pub(in crate::input) fn checked(model: &Model, bytes: &[u8]) -> Option<&'static Sent> {
    let route = light_route(model)?;
    if bytes.len() != super::REPORT + 1 {
        return None;
    }
    let valid = match bytes {
        [0, op, 32, LAYOUT, 0, rest @ ..] | [0, op, BYTES, PROGRAM, 0, rest @ ..]
            if *op == READ || *op == (READ | route) =>
        {
            rest.iter().all(|b| *b == 0)
        }
        [0, op, BYTES, PROGRAM, 0, data @ .., 0, 0, 0, 0] if *op == (WRITE | route) => {
            Program::parse(data).is_some()
        }
        [0, op, 2, rest @ ..] if *op == (SAVE | route) => rest.iter().all(|b| *b == 0),
        _ => false,
    };
    let op = u16::from(*bytes.get(1)?);
    COMMANDS.iter().find(|item| valid && item.command == op)
}

/// What a single lighting operation asks for. A read of the receiver itself uses the cable opcode.
#[derive(Clone, Copy)]
pub enum Request {
    /// Confirm the zone table for this protocol layout.
    Layout,
    /// Three records and the animation selector.
    Read,
    /// Stage a validated block.
    Stage(Program),
    /// Commit the lighting object alone.
    Commit,
}

/// An answer to one operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The matching read operation returned a well-formed program.
    Program(Program),
    /// Expected layout or successful command receipt.
    Accepted,
    /// A different lighting record or layout.
    Unknown,
    /// A negative receipt.
    Refused,
    /// No mouse at the receiver.
    Asleep,
    /// Unrelated report. A bounded number can precede the reply.
    Other,
}

/// The set of endpoints to check. The receiver mirrors a forwarded write on the way back.
#[derive(Debug, Clone, Copy)]
pub struct Lighting {
    model: &'static Model,
    route: u8,
}

impl Lighting {
    /// Only these exact products use this layout.
    #[must_use]
    pub fn for_model(model: &'static Model) -> Option<Self> {
        Some(Self {
            model,
            route: light_route(model)?,
        })
    }

    /// On wireless, inspect the receiver as well as the mouse.
    #[must_use]
    pub fn mirrored(self) -> bool {
        self.route != 0
    }

    /// One request, checked independently by the frame guard.
    #[must_use]
    pub fn request(self, request: Request, mirror: bool) -> Option<Exchange> {
        let read = if mirror { READ } else { READ | self.route };
        if mirror && (!self.mirrored() || !matches!(request, Request::Layout | Request::Read)) {
            return None;
        }
        let bytes = match request {
            Request::Layout => packet(&[read, 32, LAYOUT, 0]),
            Request::Read => packet(&[read, BYTES, PROGRAM, 0]),
            Request::Stage(program) => {
                let mut data = vec![WRITE | self.route, BYTES, PROGRAM, 0];
                data.extend_from_slice(&program.0);
                packet(&data)
            }
            Request::Commit => packet(&[SAVE | self.route, 2]),
        };
        let frame = Frame::aerox_program(self.model, bytes)?;
        let wait = if matches!(request, Request::Commit) {
            Duration::from_millis(100)
        } else {
            self.model.wait
        };
        Some(Exchange {
            frame: Some(frame),
            wait,
            read: true,
        })
    }

    /// Validate echo, fixed-size report and payload before allowing another step.
    #[must_use]
    pub fn answer(self, request: Request, mirror: bool, report: &[u8]) -> Answer {
        if mirror && (!self.mirrored() || !matches!(request, Request::Layout | Request::Read)) {
            return Answer::Other;
        }
        let [0, echo, data @ ..] = report else {
            return Answer::Other;
        };
        if report.len() != super::REPORT + 1 {
            return Answer::Other;
        }
        if *echo == RADIO && data.first() == Some(&0xff) {
            return Answer::Asleep;
        }
        let expected = match request {
            Request::Layout | Request::Read => {
                if mirror {
                    READ
                } else {
                    READ | self.route
                }
            }
            Request::Stage(_) => WRITE | self.route,
            Request::Commit => SAVE | self.route,
        };
        if *echo != expected {
            return Answer::Other;
        }
        match request {
            Request::Layout if data.starts_with(&INDEXES) => Answer::Accepted,
            Request::Layout => Answer::Unknown,
            Request::Read => data
                .get(..SIZE)
                .and_then(Program::parse)
                .map_or(Answer::Unknown, Answer::Program),
            Request::Stage(_) | Request::Commit => {
                if data.first() == Some(&0) {
                    Answer::Accepted
                } else {
                    Answer::Refused
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
