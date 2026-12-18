// Our code. The rules it follows are derived-private: PN-OPPO-405, PN-OPPO-411 and PN-OPPO-412.

//! What the paced session (the Nord rows, [`super::models::SessionRules::Paced`]) needs beyond the
//! requests of [`super::messages`]: the event codes the earbuds offer, the batch read and its
//! replies, and the sequence numbers. The command bitmap it picks its reads by is
//! [`super::bitmap`]'s, as for every session.
//!
//! - `0x0200` asks which event codes the earbuds offer; the reply (`0x8200`) is
//!   `00 <count> <codes>` (PN-OPPO-411).
//! - A batch read (`0x012F`, bitmap bit 56) carries `<count>`, then `<cmd LE> <len u16 LE>
//!   <payload>` per read. Its replies (`0x812F`, the batch's sequence number) carry `00 <count>`,
//!   then `<cmd LE> <len u16 LE> <reply payload>` per answer; each is the reply `cmd | 0x8000`
//!   with the batch's sequence number, and an answer that runs past the end ends the list
//!   (PN-OPPO-412).
//! - Sequence numbers (PN-OPPO-405): `00` for the switch read `0x010D`, `F0` for the battery read
//!   of the init, and a counter from `01` to `BF` for everything else.

use super::frame::Frame;
use super::guard::{self, Refusal};
use super::messages::Request;

/// The batch read.
pub const BATCH: u16 = 0x012F;
/// The batch reply.
pub const BATCH_REPLY: u16 = 0x812F;
/// The reply to [`InitRequest::BroadcastCodes`].
pub const OFFERED_REPLY: u16 = 0x8200;
/// The sequence number of the switch read `0x010D`.
pub const STATUS_SEQ: u8 = 0x00;
/// The sequence number of the battery read of the init.
pub const INIT_BATTERY_SEQ: u8 = 0xF0;

/// The counter after `seq`: `01` after `00` and after `BF`, else one more.
#[must_use]
pub const fn next_paced_seq(seq: u8) -> u8 {
    if seq >= 0xBF {
        0x01
    } else {
        seq.saturating_add(1)
    }
}

/// The event codes of a `0x8200` reply payload; `None` when it is not `00 <count> <codes>` with
/// `count` codes.
#[must_use]
pub fn offered_codes(payload: &[u8]) -> Option<Vec<u8>> {
    let [0x00, count, codes @ ..] = payload else {
        return None;
    };
    codes.get(..usize::from(*count)).map(<[u8]>::to_vec)
}

/// The replies a batch reply carries, in order. Anything but a batch reply gives none; an answer
/// that runs past the end ends the list, and an answer that names the batch itself is skipped.
#[must_use]
pub fn unbatch(frame: &Frame) -> Vec<Frame> {
    let mut out = Vec::new();
    if frame.command != BATCH_REPLY {
        return out;
    }
    let [0x00, count, answers @ ..] = frame.payload.as_slice() else {
        return out;
    };
    let mut rest: &[u8] = answers;
    for _ in 0..*count {
        let [c0, c1, l0, l1, tail @ ..] = rest else {
            break;
        };
        let len = usize::from(u16::from_le_bytes([*l0, *l1]));
        let (Some(payload), Some(next)) = (tail.get(..len), tail.get(len..)) else {
            break;
        };
        let command = u16::from_le_bytes([*c0, *c1]) | 0x8000;
        if command != BATCH_REPLY {
            out.push(Frame {
                command,
                seq: frame.seq,
                payload: payload.to_vec(),
            });
        }
        rest = next;
    }
    out
}

/// A request of the paced session's init that [`Request`] does not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitRequest {
    /// `0x0200`: which event codes the earbuds offer.
    BroadcastCodes,
    /// `0x0205 <count> <codes>`: subscribe to these of battery, wearing and noise control.
    Subscribe(Vec<u8>),
    /// `0x0201 <code>`: subscribe to one, for earbuds whose bitmap lacks `0x0205`.
    SubscribeOne(u8),
    /// `0x012F`: these reads in one frame.
    Batch(Vec<Request>),
}

impl InitRequest {
    /// The command.
    #[must_use]
    pub const fn command(&self) -> u16 {
        match self {
            InitRequest::BroadcastCodes => 0x0200,
            InitRequest::Subscribe(_) => 0x0205,
            InitRequest::SubscribeOne(_) => 0x0201,
            InitRequest::Batch(_) => BATCH,
        }
    }

    /// The payload.
    #[must_use]
    pub fn payload(&self) -> Vec<u8> {
        match self {
            InitRequest::BroadcastCodes => Vec::new(),
            InitRequest::Subscribe(codes) => {
                let mut p = vec![u8::try_from(codes.len()).unwrap_or(0)];
                p.extend_from_slice(codes);
                p
            }
            InitRequest::SubscribeOne(code) => vec![*code],
            InitRequest::Batch(reads) => {
                let mut p = vec![u8::try_from(reads.len()).unwrap_or(0)];
                for read in reads {
                    let payload = read.payload();
                    p.extend_from_slice(&read.command().to_le_bytes());
                    p.extend_from_slice(&u16::try_from(payload.len()).unwrap_or(0).to_le_bytes());
                    p.extend_from_slice(&payload);
                }
                p
            }
        }
    }

    /// The frame to send, with this sequence number.
    ///
    /// # Errors
    /// [`Refusal`] when the wire guard does not let it out.
    pub fn encode(&self, seq: u8) -> Result<Vec<u8>, Refusal> {
        guard::encode_init(self.command(), seq, &self.payload())
    }
}

#[cfg(test)]
mod tests;
