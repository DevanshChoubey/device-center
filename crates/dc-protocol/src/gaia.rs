// Ported from BudsLink (https://github.com/maniacx/BudsLink), cambridgeBuds/cambridgeBudsSocket.js
// (`_buildFrame` :65-72, `processData` :100-141) and cambridgeBuds/cambridgeBudsConfig.js (:8-21),
// commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! GAIA frames: `FF`, version, flags, length, vendor (2), command (2), payload. Cambridge Audio and
//! Sennheiser both use them, each with its own vendor id.
//!
//! With flag `0x02` the length has two bytes. With flag `0x01` a checksum byte follows the payload;
//! upstream does not say how it is computed, so such a frame is dropped. Frames of any version
//! decode.

const START: u8 = 0xFF;
/// The version we send; every captured request of both brands has it.
const VERSION: u8 = 0x03;
const FLAG_CHECKSUM: u8 = 0x01;
const FLAG_WIDE_LENGTH: u8 = 0x02;
/// Bytes before the payload, with a one-byte length.
const HEADER: usize = 8;

/// A received frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// The vendor the command belongs to.
    pub vendor: u16,
    /// The command.
    pub command: u16,
    /// The payload.
    pub payload: Vec<u8>,
}

/// The bytes of a request to `vendor`; `None` when the payload does not fit. Only a brand's wire
/// guard reaches it, through its own `frame` module.
pub(crate) fn assemble(vendor: u16, command: u16, payload: &[u8]) -> Option<Vec<u8>> {
    assemble_version(VERSION, vendor, command, payload)
}

/// [`assemble`] with the frame version given: vivo's earbuds ignore a request with the wrong one.
pub(crate) fn assemble_version(
    version: u8,
    vendor: u16,
    command: u16,
    payload: &[u8],
) -> Option<Vec<u8>> {
    let len = u8::try_from(payload.len()).ok()?;
    let mut out = vec![START, version, 0, len];
    out.extend(vendor.to_be_bytes());
    out.extend(command.to_be_bytes());
    out.extend(payload);
    Some(out)
}

/// A piece of a byte stream.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Piece {
    /// Bytes outside any frame.
    Junk(Vec<u8>),
    /// A whole frame.
    Frame {
        raw: Vec<u8>,
        /// Where the payload starts.
        payload_at: usize,
        checksum: bool,
    },
}

/// Takes the next complete piece off the front of `pending`.
pub(crate) fn take(pending: &mut Vec<u8>) -> Option<Piece> {
    let start = pending
        .iter()
        .position(|b| *b == START)
        .unwrap_or(pending.len());
    if start > 0 {
        return Some(Piece::Junk(pending.drain(..start).collect()));
    }
    let (flags, first, second) = (*pending.get(2)?, *pending.get(3)?, *pending.get(4)?);
    let (payload_at, len) = if flags & FLAG_WIDE_LENGTH == 0 {
        (HEADER, usize::from(first))
    } else {
        let len = u16::from_be_bytes([first, second]);
        (HEADER.saturating_add(1), usize::from(len))
    };
    let checksum = flags & FLAG_CHECKSUM != 0;
    let total = payload_at
        .saturating_add(len)
        .saturating_add(usize::from(checksum));
    if pending.len() < total {
        return None;
    }
    Some(Piece::Frame {
        raw: pending.drain(..total).collect(),
        payload_at,
        checksum,
    })
}

/// The frame in `raw`, whose payload starts at `payload_at`.
pub(crate) fn parse(raw: &[u8], payload_at: usize) -> Option<Frame> {
    let (header, payload) = raw.split_at_checked(payload_at)?;
    let [.., v1, v0, c1, c0] = header else {
        return None;
    };
    Some(Frame {
        vendor: u16::from_be_bytes([*v1, *v0]),
        command: u16::from_be_bytes([*c1, *c0]),
        payload: payload.to_vec(),
    })
}

/// Turns received bytes into frames.
#[derive(Debug, Default)]
pub struct Decoder {
    pending: Vec<u8>,
}

impl Decoder {
    /// An empty decoder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes received bytes and returns the frames they complete. Bytes outside a frame and frames
    /// with a checksum are dropped. At most one unfinished frame (under 64 KiB) is held.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Frame> {
        self.pending.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(piece) = take(&mut self.pending) {
            if let Piece::Frame {
                raw,
                payload_at,
                checksum: false,
            } = piece
            {
                out.extend(parse(&raw, payload_at));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    // Rule H1: only a brand's guard may build a frame, so the builder is not public.
    #[test]
    fn the_unguarded_builder_is_private_to_the_crate() {
        let source = include_str!("gaia.rs");
        let public = ["pub fn", " assemble("].concat();
        assert!(source.contains("pub(crate) fn assemble(") && !source.contains(&public));
    }
}
