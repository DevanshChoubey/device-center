// Ported from BudsLink src/lib/devices/senhBuds/senhBudsSocket.js (c7d169b), GPL-3.0-or-later.
// Deviation: upstream's `_extractMessage` (`senhBudsSocket.js:149-182`) resyncs to any `ff 03` found
// inside the announced length (`:164-175`), which cuts a frame short whenever a payload holds
// those two bytes. This decoder trusts the length, and only resyncs after garbage or a length over
// `MAX_PAYLOAD`.

//! Sennheiser frame codec: `ff 03 ‖ length (u16 BE) ‖ vendor (u16 BE) ‖ command (u16 BE) ‖ payload`.
//!
//! The whole frame is `length + 8` bytes. There is no checksum and no end marker.

use thiserror::Error;

/// Largest payload we accept or send, in bytes. Our cap, not upstream's.
pub const MAX_PAYLOAD: usize = 1024;

/// The two header bytes (`senhBudsSocket.js` `HEADER`).
const HEADER: [u8; 2] = [0xff, 0x03];
/// Bytes of a frame that the length field does not count: header, length, vendor, command.
const OVERHEAD: usize = 8;

/// One decoded or to-be-encoded frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Vendor id (`0x0495` Sennheiser, `0x001d` Qualcomm).
    pub vendor: u16,
    /// Command id.
    pub command: u16,
    /// The payload.
    pub payload: Vec<u8>,
}

/// Why a frame could not be encoded or decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FrameError {
    /// The payload is longer than [`MAX_PAYLOAD`].
    #[error("payload too long ({len} bytes)")]
    TooLong {
        /// The announced or given payload length.
        len: usize,
    },
}

/// Encodes one frame for sending (`senhBudsSocket.js:113-128`).
///
/// # Errors
/// [`FrameError::TooLong`] when the payload is longer than [`MAX_PAYLOAD`].
pub fn encode(vendor: u16, command: u16, payload: &[u8]) -> Result<Vec<u8>, FrameError> {
    let len = payload.len();
    if len > MAX_PAYLOAD {
        return Err(FrameError::TooLong { len });
    }
    let len16 = u16::try_from(len).map_err(|_| FrameError::TooLong { len })?;
    let mut out = Vec::with_capacity(len.saturating_add(OVERHEAD));
    out.extend_from_slice(&HEADER);
    out.extend_from_slice(&len16.to_be_bytes());
    out.extend_from_slice(&vendor.to_be_bytes());
    out.extend_from_slice(&command.to_be_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}

/// A streaming decoder: feed it whatever each read returned.
#[derive(Debug, Default)]
pub struct Decoder {
    buf: Vec<u8>,
    skipped: u64,
}

impl Decoder {
    /// An empty decoder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Bytes thrown away so far because they were not part of any frame.
    #[must_use]
    pub fn skipped(&self) -> u64 {
        self.skipped
    }

    /// Bytes held back waiting for the rest of a frame.
    #[must_use]
    pub fn buffered(&self) -> usize {
        self.buf.len()
    }

    /// Adds bytes and returns every frame (or error) they complete, in order.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Result<Frame, FrameError>> {
        self.buf.extend_from_slice(bytes);
        let mut out = Vec::new();
        loop {
            let Some(start) = self.buf.windows(2).position(|w| w == HEADER) else {
                // No header. A trailing 0xff may be the first byte of one; keep only that.
                let keep = usize::from(self.buf.last() == Some(&HEADER[0]));
                self.discard(self.buf.len().saturating_sub(keep));
                break;
            };
            self.discard(start);
            let [_, _, len_hi, len_lo, ..] = self.buf[..] else {
                break;
            };
            let len = usize::from(u16::from_be_bytes([len_hi, len_lo]));
            if len > MAX_PAYLOAD {
                out.push(Err(FrameError::TooLong { len }));
                // Drop the header so the scan continues behind it.
                self.discard(HEADER.len());
                continue;
            }
            let total = len.saturating_add(OVERHEAD);
            if self.buf.len() < total {
                break;
            }
            let rest = self.buf.split_off(total);
            let raw = std::mem::replace(&mut self.buf, rest);
            if let [_, _, _, _, v_hi, v_lo, c_hi, c_lo, payload @ ..] = &raw[..] {
                out.push(Ok(Frame {
                    vendor: u16::from_be_bytes([*v_hi, *v_lo]),
                    command: u16::from_be_bytes([*c_hi, *c_lo]),
                    payload: payload.to_vec(),
                }));
            }
        }
        out
    }

    fn discard(&mut self, count: usize) {
        self.buf.drain(..count);
        self.skipped = self.skipped.saturating_add(count as u64);
    }
}

#[cfg(test)]
mod tests;
