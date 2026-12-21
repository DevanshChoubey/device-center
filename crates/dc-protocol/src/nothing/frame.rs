// Ported from BudsLink (https://github.com/maniacx/BudsLink), nothingBuds/nothingBudsSocket.js
// (HEADER_MAGIC, HEADER_LEN, CRC_LEN :14-16; _encode :104-121; _extractMessage :137-164;
// _parseMessage :166-173) and nothingBuds/nothingBudsConfig.js (crc16Ansi :137-178), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.
// Expressions also found in earctl (AGPL-3.0); see NOTICE.

//! Nothing frame codec: `55 | control (2) | kind (2) | length (2) | seq | payload | crc (2)`.
//!
//! All multi-byte fields are little-endian. The control word is `60 01` on frames we send; a
//! frame carries its CRC-16/MODBUS (over every byte before it) iff bit `0x20` of the control
//! word is set. The sequence number runs 1 to 250 and then starts again at 1.
//!
//! Not from upstream, which never checks a received CRC: real devices use two forms. The Ear (2)
//! and Headphone (1) cover the whole frame, as we do; the CMF Buds Pro 2 covers the payload alone
//! (captures named in the tests). A received frame may use either; we always send the first.
//!
//! Also not from upstream: the ear (1) sets the CRC bit on its replies and then sends no CRC at
//! all (capture in `tests/no_crc.rs`). Such a frame is taken when the next frame starts where its
//! CRC should be, or, when nothing follows, once the caller has waited for the CRC
//! ([`Decoder::lacks_only_crc`], [`Decoder::take_without_crc`]).

use thiserror::Error;

use super::guard::{self, Refusal};

/// Start byte of every frame (`HEADER_MAGIC[0]`, `nothingBudsSocket.js:13`).
const MAGIC: u8 = 0x55;
/// The control word of the frames we send: `60 01` (`HEADER_MAGIC[1..]`), bit `0x20` set.
const CONTROL_OUT: u16 = 0x0160;
/// The control bit that says the frame ends with a CRC (`nothingBudsSocket.js:148`).
const CONTROL_HAS_CRC: u16 = 0x20;
/// The bits seen set in the low control byte of real frames (`00`, `20`, `40` and `60`).
const CONTROL_LOW_SEEN: u8 = 0x60;
/// Header length in bytes (`HEADER_LEN`).
const HEADER_LEN: usize = 8;
/// CRC length in bytes (`CRC_LEN`).
const CRC_LEN: usize = 2;

/// The largest frame we accept or build, in bytes. Upstream clears its buffer beyond 1500
/// (`nothingBudsSocket.js:160-161`); a header that announces more is an error here.
pub const MAX_FRAME_BYTES: usize = 1500;

/// The largest payload [`encode`] takes.
pub const MAX_PAYLOAD_BYTES: usize = MAX_FRAME_BYTES - HEADER_LEN - CRC_LEN;

/// One decoded frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// The control word (`60 01` on frames from a device that adds a CRC).
    pub control: u16,
    /// The message type.
    pub kind: u16,
    /// The sequence number the sender gave it.
    pub seq: u8,
    /// The payload.
    pub payload: Vec<u8>,
}

/// Why a frame could not be encoded or decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FrameError {
    /// The frame's CRC does not match its bytes.
    #[error("bad CRC on message {kind:#06x} (computed {expected:#06x}, frame has {found:#06x})")]
    BadCrc {
        /// The message type of the rejected frame.
        kind: u16,
        /// The CRC computed over the received bytes.
        expected: u16,
        /// The CRC the frame carried.
        found: u16,
    },
    /// The header announces a frame longer than [`MAX_FRAME_BYTES`], or the payload to encode
    /// does not fit one.
    #[error("frame too long ({len} bytes)")]
    TooLong {
        /// The announced (or requested) total length in bytes.
        len: usize,
    },
    /// The wire guard refused the command: it is never sent.
    #[error("{0}")]
    Refused(Refusal),
}

/// CRC-16/MODBUS: init `0xFFFF`, reflected polynomial `0xA001`, no final xor. The same function
/// as upstream's `crc16Ansi` table lookup (`nothingBudsConfig.js:137-178`).
#[must_use]
pub fn crc16(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0xFFFF_u16, |crc, &byte| {
        let mut crc = crc ^ u16::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xA001
            } else {
                crc >> 1
            };
        }
        crc
    })
}

/// The sequence number after `seq`: 1 to 250, then 1 again; the first one is 1
/// (`this._seq = this._seq >= 250 ? 1 : this._seq + 1`, `nothingBudsSocket.js:105`).
#[must_use]
pub fn next_seq(seq: u8) -> u8 {
    if seq >= 250 { 1 } else { seq.saturating_add(1) }
}

/// Encodes a frame for sending, with its CRC. The wire guard checks the command id first.
///
/// # Errors
/// - [`FrameError::Refused`] for a command id this app does not send ([`guard::check`]).
/// - [`FrameError::TooLong`] when the payload is over [`MAX_PAYLOAD_BYTES`].
pub fn encode(kind: u16, seq: u8, payload: &[u8]) -> Result<Vec<u8>, FrameError> {
    guard::check(kind).map_err(FrameError::Refused)?;
    frame_bytes(kind, seq, payload)
}

/// The bytes of a frame, unchecked. Private: only [`encode`] and this codec's tests call it.
fn frame_bytes(kind: u16, seq: u8, payload: &[u8]) -> Result<Vec<u8>, FrameError> {
    let total = HEADER_LEN
        .saturating_add(payload.len())
        .saturating_add(CRC_LEN);
    if total > MAX_FRAME_BYTES {
        return Err(FrameError::TooLong { len: total });
    }
    let len = u16::try_from(payload.len()).map_err(|_| FrameError::TooLong { len: total })?;
    let mut out = Vec::with_capacity(total);
    out.push(MAGIC);
    out.extend_from_slice(&CONTROL_OUT.to_le_bytes());
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&len.to_le_bytes());
    out.push(seq);
    out.extend_from_slice(payload);
    let crc = crc16(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    Ok(out)
}

/// What the start of a buffer announces.
enum Header {
    /// Fewer than [`HEADER_LEN`] bytes: wait for more.
    Incomplete,
    /// A frame of this many bytes in all, and whether it ends with a CRC.
    Frame { total: usize, has_crc: bool },
}

/// Reads the header at the start of `buf` (which begins with the start byte).
fn header(buf: &[u8]) -> Result<Header, FrameError> {
    let [_, c0, c1, _, _, l0, l1, _, ..] = buf else {
        return Ok(Header::Incomplete);
    };
    let control = u16::from_le_bytes([*c0, *c1]);
    let has_crc = control & CONTROL_HAS_CRC != 0;
    // Upstream reads only the low length byte; both are read here.
    let len = usize::from(u16::from_le_bytes([*l0, *l1]));
    let crc_len = if has_crc { CRC_LEN } else { 0 };
    let total = HEADER_LEN.saturating_add(len).saturating_add(crc_len);
    if total > MAX_FRAME_BYTES {
        return Err(FrameError::TooLong { len: total });
    }
    Ok(Header::Frame { total, has_crc })
}

/// Decodes the whole frame `raw` (its length is the header's total).
fn parse(raw: &[u8], has_crc: bool) -> Result<Frame, FrameError> {
    let [_, c0, c1, k0, k1, _, _, seq, rest @ ..] = raw else {
        // `raw` holds a whole header; kept as an error rather than an unreachable arm.
        return Err(FrameError::TooLong { len: raw.len() });
    };
    let kind = u16::from_le_bytes([*k0, *k1]);
    let payload = if has_crc {
        let split = raw.len().saturating_sub(CRC_LEN);
        let (body, crc) = raw.split_at(split);
        let found = match crc {
            [lo, hi] => u16::from_le_bytes([*lo, *hi]),
            _ => 0,
        };
        let payload = body.get(HEADER_LEN..).unwrap_or(&[]);
        let expected = crc16(body);
        // Some buds cover the payload alone (see the module documentation).
        if expected != found && crc16(payload) != found {
            return Err(FrameError::BadCrc {
                kind,
                expected,
                found,
            });
        }
        rest.get(..rest.len().saturating_sub(CRC_LEN))
            .unwrap_or(&[])
    } else {
        rest
    };
    Ok(Frame {
        control: u16::from_le_bytes([*c0, *c1]),
        kind,
        seq: *seq,
        payload: payload.to_vec(),
    })
}

impl Frame {
    /// The frame as bytes again, for the recorder only (it is no way to a device): the same
    /// control word and sequence number, with a CRC over the whole frame iff the control word says
    /// there is one.
    ///
    /// # Errors
    /// [`FrameError::TooLong`] when the payload does not fit a frame.
    pub(super) fn to_wire(&self) -> Result<Vec<u8>, FrameError> {
        let crc_len = if self.control & CONTROL_HAS_CRC != 0 {
            CRC_LEN
        } else {
            0
        };
        let total = HEADER_LEN
            .saturating_add(self.payload.len())
            .saturating_add(crc_len);
        if total > MAX_FRAME_BYTES {
            return Err(FrameError::TooLong { len: total });
        }
        let len =
            u16::try_from(self.payload.len()).map_err(|_| FrameError::TooLong { len: total })?;
        let mut out = Vec::with_capacity(total);
        out.push(MAGIC);
        out.extend_from_slice(&self.control.to_le_bytes());
        out.extend_from_slice(&self.kind.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.push(self.seq);
        out.extend_from_slice(&self.payload);
        if crc_len != 0 {
            let crc = crc16(&out);
            out.extend_from_slice(&crc.to_le_bytes());
        }
        Ok(out)
    }
}

/// What the start of a buffer holds.
pub(super) enum Scan {
    /// An unfinished frame: wait for more bytes.
    Incomplete,
    /// A whole frame, this many bytes long.
    Frame {
        /// The frame.
        frame: Frame,
        /// Its length on the wire.
        used: usize,
    },
    /// Not a frame (bad CRC or announced length); the caller drops the start byte and resyncs.
    Bad(FrameError),
}

/// Reads one frame from the start of `buf`, which must begin with the start byte.
pub(super) fn scan(buf: &[u8]) -> Scan {
    match header(buf) {
        Err(error) => Scan::Bad(error),
        Ok(Header::Incomplete) => Scan::Incomplete,
        Ok(Header::Frame { total, has_crc }) => match buf.get(..total) {
            None => Scan::Incomplete,
            Some(raw) => match parse(raw, has_crc) {
                Ok(frame) => Scan::Frame { frame, used: total },
                Err(error) => scan_without_crc(raw).unwrap_or(Scan::Bad(error)),
            },
        },
    }
}

/// `raw` announces a CRC and does not end with a valid one. If the next frame starts where the CRC
/// should be, the CRC was left out: the frame ends before it.
fn scan_without_crc(raw: &[u8]) -> Option<Scan> {
    let (body, [MAGIC, control]) = raw.split_last_chunk::<CRC_LEN>()? else {
        return None;
    };
    if control & !CONTROL_LOW_SEEN != 0 {
        return None;
    }
    let frame = parse(body, false).ok()?;
    Some(Scan::Frame {
        frame,
        used: body.len(),
    })
}

/// Streaming decoder: feed received bytes, get frames and frame errors back.
///
/// Bytes before a start byte are skipped. After any error the decoder drops that frame's start
/// byte and resyncs on the next one. At most [`MAX_FRAME_BYTES`] of an unfinished frame are kept
/// between calls.
#[derive(Debug, Clone, Default)]
pub struct Decoder {
    pending: Vec<u8>,
}

impl Decoder {
    /// An empty decoder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether all that is held is one frame that announces a CRC, whole but for that CRC. The
    /// CRC is on its way, or the device leaves it out (see the module documentation): wait a
    /// moment for more bytes, then call [`Self::take_without_crc`].
    #[must_use]
    pub fn lacks_only_crc(&self) -> bool {
        matches!(
            header(&self.pending),
            Ok(Header::Frame { total, has_crc: true })
                if self.pending.len().saturating_add(CRC_LEN) == total
        )
    }

    /// Takes the frame [`Self::lacks_only_crc`] tells of, as one sent without its CRC; `None` when
    /// that is not what is held.
    pub fn take_without_crc(&mut self) -> Option<Frame> {
        if !self.lacks_only_crc() {
            return None;
        }
        parse(&std::mem::take(&mut self.pending), false).ok()
    }

    /// Feeds received bytes and returns every frame (or frame error) they complete.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Result<Frame, FrameError>> {
        self.pending.extend_from_slice(bytes);
        let mut out = Vec::new();
        loop {
            let skip = self
                .pending
                .iter()
                .position(|&b| b == MAGIC)
                .unwrap_or(self.pending.len());
            self.pending.drain(..skip);
            if self.pending.is_empty() {
                break;
            }
            match scan(&self.pending) {
                Scan::Incomplete => break,
                Scan::Frame { frame, used } => {
                    self.pending.drain(..used);
                    out.push(Ok(frame));
                }
                // A bad frame costs its start byte only.
                Scan::Bad(error) => {
                    self.pending.drain(..1);
                    out.push(Err(error));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests;
