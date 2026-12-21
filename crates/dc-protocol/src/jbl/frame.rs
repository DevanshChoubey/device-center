// The frame layout is a fact from Limplom/jblcli `src/jblcli/frames.py` (0376a54, Unlicense), a
// capture of a Live 770NC, and from edsuuu/OpenHeadphones `src/protocol/jbl.rs:192-205` (dfb48e8,
// MIT), notifications of a Tune Flex 2; read 2026-12-20. The code is ours.

//! JBL frames: `AA`, command, payload length, payload. There is no checksum. The length is one
//! byte, except for commands `06` and `13` and every `A2` frame but a request, where it is two
//! bytes, low byte first.
//!
//! One notification holds one or more whole frames, and a frame is never continued in the next
//! notification (a long one is cut off when the link's packets are small). So each chunk is read
//! on its own, and a frame that does not fit in it is dropped.

/// The first byte of every frame.
const START: u8 = 0xAA;

/// A received frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// The command byte.
    pub command: u8,
    /// The payload.
    pub payload: Vec<u8>,
}

/// The bytes of a request; `None` when the payload does not fit. Only the guard calls it.
pub(super) fn assemble(command: u8, payload: &[u8]) -> Option<Vec<u8>> {
    let len = u16::try_from(payload.len()).ok()?;
    let mut out = vec![START, command];
    let wide = match command {
        0x06 | 0x13 => true,
        0xA2 => payload.first() != Some(&0x01),
        _ => false,
    };
    if wide {
        out.extend(len.to_le_bytes());
    } else {
        out.push(u8::try_from(len).ok()?);
    }
    out.extend(payload);
    Some(out)
}

/// The bytes before the payload, and its length, of the frame `bytes` starts with.
fn head(bytes: &[u8]) -> Option<(usize, usize)> {
    let (&start, rest) = bytes.split_first()?;
    if start != START {
        return None;
    }
    let (&command, rest) = rest.split_first()?;
    let low = *rest.first()?;
    let wide = match command {
        0x06 | 0x13 => true,
        // A request (`AA A2 02 01 FF`) has its sub-command where the high length byte would be.
        0xA2 => rest.get(1) == Some(&0),
        _ => false,
    };
    if wide {
        Some((4, usize::from(u16::from_le_bytes([low, *rest.get(1)?]))))
    } else {
        Some((3, usize::from(low)))
    }
}

/// A piece of a chunk.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Piece<'a> {
    /// A whole frame: the bytes before its payload, and its payload.
    Frame(&'a [u8], &'a [u8]),
    /// The rest of the chunk, which is no whole frame.
    Rest(&'a [u8]),
}

/// The pieces of one chunk, in order.
pub(super) fn pieces(mut chunk: &[u8]) -> Vec<Piece<'_>> {
    let mut out = Vec::new();
    while !chunk.is_empty() {
        let frame = head(chunk).and_then(|(before, len)| {
            let (whole, rest) = chunk.split_at_checked(before.checked_add(len)?)?;
            let (before, payload) = whole.split_at_checked(before)?;
            Some((before, payload, rest))
        });
        let Some((before, payload, rest)) = frame else {
            out.push(Piece::Rest(chunk));
            break;
        };
        out.push(Piece::Frame(before, payload));
        chunk = rest;
    }
    out
}

/// The whole frames of one notification, in order. What follows the last whole frame is dropped.
#[must_use]
pub fn frames(chunk: &[u8]) -> Vec<Frame> {
    pieces(chunk)
        .into_iter()
        .filter_map(|piece| match piece {
            Piece::Frame(before, payload) => Some(Frame {
                command: *before.get(1)?,
                payload: payload.to_vec(),
            }),
            Piece::Rest(_) => None,
        })
        .collect()
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(crate) fn hex(s: &str) -> Vec<u8> {
        let digits: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
        digits
            .chunks(2)
            .map(|b| u8::from_str_radix(&b.iter().collect::<String>(), 16).unwrap())
            .collect()
    }

    // provenance: observed (Tune Flex 2, edsuuu/OpenHeadphones dfb48e8 src/protocol/jbl.rs:383)
    #[test]
    fn one_notification_can_hold_two_frames() {
        let chunk = hex("aa 91 07 12 01 00 02 01 03 00 aa 91 09 22 01 01 04 06 05 01 a1 06");
        assert_eq!(
            frames(&chunk),
            [
                Frame {
                    command: 0x91,
                    payload: hex("12 01 00 02 01 03 00"),
                },
                Frame {
                    command: 0x91,
                    payload: hex("22 01 01 04 06 05 01 a1 06"),
                },
            ]
        );
    }

    // provenance: observed (Tune Flex 2, as above, :433; Live 770NC, jblcli 0376a54
    // tests/fixtures/live770nc_capture.json `eq_req_current`)
    #[test]
    fn lengths_of_two_bytes_and_the_equalizer_request() {
        let info = hex("aa 06 10 00 02 00 1a 02 01 64 00 1b 02 00 64 00 1c 02 00 3e");
        assert_eq!(frames(&info)[0].payload.len(), 16);
        assert_eq!(frames(&hex("aa a2 02 01 ff"))[0].payload, [0x01, 0xFF]);
        assert_eq!(
            assemble(0xA2, &[0x01, 0xFF]).unwrap(),
            hex("aa a2 02 01 ff")
        );
        assert_eq!(
            assemble(0xA2, &[0x03, 0x07]).unwrap(),
            hex("aa a2 02 00 03 07")
        );
    }

    #[test]
    fn a_cut_off_frame_and_junk_are_dropped() {
        // an equalizer answer cut off by small packets; provenance: derived-doc
        // (docs/jbl-id-audit.md, "Frames")
        assert_eq!(frames(&hex("aa a2 74 00 04 03 00 00 00 00 30")), []);
        assert_eq!(frames(&hex("00 aa 91 01 11")), []);
        assert_eq!(frames(&hex("aa")), []);
        assert_eq!(frames(&hex("aa a2 02")), []);
        assert_eq!(frames(&[]), []);
        // what came before it is kept
        assert_eq!(frames(&hex("aa 91 01 11 aa 25")).len(), 1);
    }

    // Rule H1: only the guard may build a frame.
    #[test]
    fn the_unguarded_builder_is_private() {
        let source = include_str!("frame.rs");
        let public = ["pub fn", " assemble("].concat();
        assert!(source.contains("pub(super) fn assemble(") && !source.contains(&public));
    }
}
