// The frame layout is a fact read in Kindleshard/unofficial-jabra-elite-8-active
// `jabra-protocol-notes.md` (commit cb19218, captures of a real Elite 8 Active) and in
// pLum0/JabraLibre `README.md` L72-L88 (commit 0abedd6, captures of a real Elite 10 and Elite
// Active 75t), read 2026-12-21; see `docs/jabra-id-audit.md`. The code is ours.

//! GNP frames as Jabra earbuds use them over the serial port: destination, source, sequence number,
//! a byte with the kind (top two bits) and the length of the whole frame (low six bits), command,
//! payload. There is no checksum, so a stream that starts in the middle of a frame is searched byte
//! by byte for the two addresses.

/// The address of the earbuds.
const EARBUDS: u8 = 0x04;
/// The address of the app.
const APP: u8 = 0x09;
/// Bytes before the payload: the two addresses, sequence number, kind and length, command.
const HEAD: usize = 5;
/// The longest frame the six length bits allow.
const MAX_FRAME: usize = 0x3F;

/// What a frame is, in the top two bits of its fourth byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The earbuds say something nobody asked for.
    Event,
    /// A question.
    Read,
    /// A change.
    Write,
    /// The answer to a question or a change; it repeats the sequence number.
    Reply,
}

impl Kind {
    const fn bits(self) -> u8 {
        match self {
            Self::Event => 0,
            Self::Read => 1,
            Self::Write => 2,
            Self::Reply => 3,
        }
    }

    const fn of(byte: u8) -> Self {
        match byte >> 6 {
            0 => Self::Event,
            1 => Self::Read,
            2 => Self::Write,
            _ => Self::Reply,
        }
    }
}

/// A frame from the earbuds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// What it is.
    pub kind: Kind,
    /// The sequence number; `0` on events.
    pub sequence: u8,
    /// The command byte.
    pub command: u8,
    /// Everything after the command, starting with the setting it is about.
    pub payload: Vec<u8>,
}

/// The bytes of a frame to the earbuds; `None` when it is too long. Only the guard calls it.
pub(super) fn assemble(sequence: u8, kind: Kind, command: u8, payload: &[u8]) -> Option<Vec<u8>> {
    let len = HEAD
        .checked_add(payload.len())
        .filter(|l| *l <= MAX_FRAME)?;
    let shape = (kind.bits() << 6) | u8::try_from(len).ok()?;
    let mut out = vec![EARBUDS, APP, sequence, shape, command];
    out.extend(payload);
    Some(out)
}

/// A piece of a byte stream.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Piece {
    /// Bytes outside any frame.
    Junk(Vec<u8>),
    /// A whole frame, as sent, in either direction.
    Frame(Vec<u8>),
}

/// Takes the next complete piece off the front of `pending`.
pub(super) fn take(pending: &mut Vec<u8>) -> Option<Piece> {
    let is_start = |at: usize| match (pending.get(at), pending.get(at.saturating_add(1))) {
        (Some(&a), Some(&b)) => matches!((a, b), (APP, EARBUDS) | (EARBUDS, APP)),
        // One byte left: it may be the first of a frame.
        (Some(&a), None) => a == APP || a == EARBUDS,
        (None, _) => true,
    };
    let start = (0..=pending.len()).find(|at| is_start(*at))?;
    if start > 0 {
        return Some(Piece::Junk(pending.drain(..start).collect()));
    }
    let len = usize::from(*pending.get(3)? & 0x3F);
    if len < HEAD {
        return Some(Piece::Junk(pending.drain(..1).collect()));
    }
    if pending.len() < len {
        return None;
    }
    Some(Piece::Frame(pending.drain(..len).collect()))
}

/// The frame in `raw`, a whole frame from [`take`].
pub(super) fn parse(raw: &[u8]) -> Option<Frame> {
    Some(Frame {
        kind: Kind::of(*raw.get(3)?),
        sequence: *raw.get(2)?,
        command: *raw.get(4)?,
        payload: raw.get(HEAD..)?.to_vec(),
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

    /// Takes received bytes and returns the frames they complete, in order. Junk and frames
    /// addressed to the earbuds are dropped; at most one unfinished frame is held.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Frame> {
        self.pending.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(piece) = take(&mut self.pending) {
            if let Piece::Frame(raw) = piece
                && raw.first() == Some(&APP)
            {
                out.extend(parse(&raw));
            }
        }
        out
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(crate) fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace()
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect()
    }

    /// The only frame in `s`.
    pub(crate) fn one(s: &str) -> Frame {
        let mut frames = Decoder::new().push(&hex(s));
        assert_eq!(frames.len(), 1, "{s}");
        frames.remove(0)
    }

    // provenance: derived-doc, Kindleshard/unofficial-jabra-elite-8-active cb19218
    // `android/app/src/test/java/io/github/kindleshard/elite8active/gnp/GnpTest.kt`
    // (`buildsCapturedRequests`, `buildsCapturedEqWrite`): frames of the vendor's app to a real
    // Elite 8 Active, read 2026-12-21
    #[test]
    fn captured_requests_are_built_byte_for_byte() {
        for (sequence, kind, command, payload, frame) in [
            (0x03, Kind::Read, 0x02, "03", "04 09 03 46 02 03"),
            (0x6F, Kind::Read, 0x13, "be 01", "04 09 6f 47 13 be 01"),
            (
                0x6C,
                Kind::Write,
                0x13,
                "be 01 02",
                "04 09 6c 88 13 be 01 02",
            ),
        ] {
            assert_eq!(
                assemble(sequence, kind, command, &hex(payload)).unwrap(),
                hex(frame)
            );
        }
        assert_eq!(assemble(1, Kind::Write, 0x13, &[0; 58]).unwrap().len(), 63);
        assert_eq!(assemble(1, Kind::Write, 0x13, &[0; 59]), None);
    }

    // provenance: derived-doc, the same file (`splitsConcatenatedAndPartialFrames`): the firmware
    // answer of a real Elite 8 Active; and undone37/EarCtl 8ea6751 `src/jabra.rs` L246-L254, an
    // acknowledgement, a mode event and half a frame of a real Elite 10, read 2026-12-21
    #[test]
    fn captured_answers_decode_split_anywhere() {
        let mut bytes = hex("09 04 03 cc 02 03 05 34 2e 36 2e 30");
        bytes.extend(hex("09 04 00 ca ff 04 09 00 88 13"));
        bytes.extend(hex("09 04 00 09 0d 4c 09 01 01"));
        bytes.extend(hex("09 04 00 c7"));
        let want = [
            Frame {
                kind: Kind::Reply,
                sequence: 3,
                command: 0x02,
                payload: hex("03 05 34 2e 36 2e 30"),
            },
            Frame {
                kind: Kind::Reply,
                sequence: 0,
                command: 0xFF,
                payload: hex("04 09 00 88 13"),
            },
            Frame {
                kind: Kind::Event,
                sequence: 0,
                command: 0x0D,
                payload: hex("4c 09 01 01"),
            },
        ];
        assert_eq!(Decoder::new().push(&bytes), want);
        let mut d = Decoder::new();
        let one_by_one: Vec<Frame> = bytes.iter().flat_map(|b| d.push(&[*b])).collect();
        assert_eq!(one_by_one, want);
    }

    // provenance: ours; the frame in the middle is EarCtl's mode event, as above
    #[test]
    fn junk_short_lengths_and_our_own_frames_are_dropped() {
        let mut bytes = hex("00 11 04 22 09");
        bytes.extend(hex("09 04 00 02")); // a length shorter than a header
        bytes.extend(hex("04 09 6f 47 13 be 01")); // a request, echoed
        bytes.extend(hex("09 04 00 09 0d 4c 09 01 01"));
        let got = Decoder::new().push(&bytes);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].payload, hex("4c 09 01 01"));
    }

    // Rule H1: only the guard may build a frame.
    #[test]
    fn the_unguarded_builder_is_private() {
        let source = include_str!("frame.rs");
        let public = ["pub fn", " assemble("].concat();
        assert!(source.contains("pub(super) fn assemble(") && !source.contains(&public));
    }
}
