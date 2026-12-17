// Our code. The rules it follows are derived-private: PN-OPPO-405, PN-OPPO-410, PN-OPPO-411 and
// PN-OPPO-412.

//! What the paced session (the Nord rows, [`super::models::SessionRules::Paced`]) needs beyond the
//! requests of [`super::messages`]: the command bitmap of the handshake reply, the event codes the
//! earbuds offer, the batch read and its replies, and the sequence numbers.
//!
//! - The handshake reply (`0x8100`) is `00`, then bytes read least significant bit first; bit `n`
//!   enables a fixed list of commands, and a few commands are always enabled (PN-OPPO-410). Before
//!   the reply every command counts as enabled.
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
/// The handshake reply, which carries the bitmap.
pub const BITMAP_REPLY: u16 = 0x8100;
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

/// Commands every bitmap enables.
const ALWAYS: [u16; 11] = [
    0x0100, 0x0101, 0x0102, 0x0103, 0x0104, 0x0106, 0x010B, 0x010D, 0x0F00, 0x0F03, 0x0F04,
];

/// The bits that enable the commands this app sends, and what each enables (the other bits enable
/// nothing this app sends).
const BITS: [(usize, &[u16]); 6] = [
    (0, &[0x0105]),
    (8, &[0x010C, 0x0404]),
    (10, &[0x0406, 0x010F]),
    (22, &[0x0205]),
    (38, &[0x0124, 0x041B]),
    (56, &[BATCH]),
];

/// The commands the earbuds' handshake reply enables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bitmap {
    commands: Vec<u16>,
}

impl Bitmap {
    /// The bitmap of a handshake reply payload; `None` for one that is not `00` and at least one
    /// byte.
    #[must_use]
    pub fn parse(payload: &[u8]) -> Option<Self> {
        let [0x00, bytes @ ..] = payload else {
            return None;
        };
        if bytes.is_empty() {
            return None;
        }
        let mut commands = ALWAYS.to_vec();
        for (bit, enabled) in BITS {
            let set = bytes
                .get(bit / 8)
                .is_some_and(|b| (b >> (bit % 8)) & 1 == 1);
            if set {
                commands.extend_from_slice(enabled);
            }
        }
        Some(Self { commands })
    }

    /// Whether the bitmap enables `command`. Only the commands this app sends are known: any other
    /// is not enabled.
    #[must_use]
    pub fn allows(&self, command: u16) -> bool {
        self.commands.contains(&command)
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
