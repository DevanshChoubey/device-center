// Our code. The answer table it follows is derived-private: PN-OPPO-400, PN-OPPO-401 and PN-OPPO-403.

//! Answers to the requests the earbuds send on their own.
//!
//! Some firmwares wait for an answer to their time request (`0x0500`) and stop answering queries,
//! or reset the link, when none comes (derived-private: PN-OPPO-402). The table
//! (derived-private: PN-OPPO-400):
//!
//! | From the earbuds | Answer |
//! |---|---|
//! | `0x0500` | `00 <Unix seconds u32 LE>` |
//! | `0x050C` | `00 01 00` |
//! | `0x051C` | `00 00 00` |
//! | `0x051D` | `01` |
//! | push `0x0204 F2` | `00 F2` |
//! | push `0x0204 F4 <JSON>` | `00 F4 {"cmd":<its cmd>}`, `00 F4 {}` with no `"cmd"` string, `00 F4` when empty, `01 F4` when not JSON |
//! | a command outside groups `01`-`05` and `0F` | `01` |
//!
//! Every answer carries the request's sequence number and its command with bit 15 set. Nothing
//! else is answered (PN-OPPO-401): not a reply, not another push, not `0x0501`, `0x0502` or any
//! other command of groups `01`-`05` and `0F`. An answer is only ever made for a frame the
//! earbuds sent; nothing here sends one on its own. Every answer goes out through
//! [`super::guard::encode_answer`].

use super::frame::Frame;
use super::guard::{self, KNOWN_GROUPS, Refusal};
use super::json::{self, Scan};

/// The push command.
const PUSH: u16 = 0x0204;
/// The connected-devices push code.
const CONNECTED_DEVICES: u8 = 0xF2;
/// The diagnostic JSON push code.
const DIAGNOSTIC: u8 = 0xF4;

/// The answer to one frame the earbuds sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// The request's command with bit 15 set.
    pub command: u16,
    /// The request's sequence number.
    pub seq: u8,
    /// The payload.
    pub payload: Vec<u8>,
}

impl Answer {
    /// The frame to send.
    ///
    /// # Errors
    /// [`Refusal`] when the guard does not let it out (an echo too long for a frame, say).
    pub fn encode(&self) -> Result<Vec<u8>, Refusal> {
        guard::encode_answer(self.command, self.seq, &self.payload)
    }
}

/// The answer `frame` needs, if it is a request of the earbuds; `unix_seconds` is this machine's
/// clock, `None` when it does not fit: then the time request gets no answer (no time is made up) and
/// every other request still gets its own.
#[must_use]
pub fn answer(frame: &Frame, unix_seconds: Option<u32>) -> Option<Answer> {
    let command = frame.command;
    if command & 0x8000 != 0 {
        return None;
    }
    let payload = match command {
        0x0500 => {
            let mut p = vec![0x00];
            p.extend_from_slice(&unix_seconds?.to_le_bytes());
            p
        }
        0x050C => vec![0x00, 0x01, 0x00],
        0x051C => vec![0x00, 0x00, 0x00],
        0x051D => vec![0x01],
        PUSH => push_answer(&frame.payload)?,
        _ if !KNOWN_GROUPS.contains(&(command >> 8)) => vec![0x01],
        _ => return None,
    };
    Some(Answer {
        command: command | 0x8000,
        seq: frame.seq,
        payload,
    })
}

/// The answer to a push: only `F2` and `F4` get one.
fn push_answer(payload: &[u8]) -> Option<Vec<u8>> {
    match payload {
        [CONNECTED_DEVICES, ..] => Some(vec![0x00, CONNECTED_DEVICES]),
        [DIAGNOSTIC] => Some(vec![0x00, DIAGNOSTIC]),
        [DIAGNOSTIC, text @ ..] => {
            let echo = match json::cmd_of(text) {
                Scan::NotJson => return Some(vec![0x01, DIAGNOSTIC]),
                Scan::NoCmd => "{}".to_owned(),
                Scan::Cmd(cmd) => json::echo(&cmd),
            };
            let mut p = vec![0x00, DIAGNOSTIC];
            p.extend_from_slice(echo.as_bytes());
            Some(p)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    // Expected values: derived-private PN-OPPO-400 and PN-OPPO-401, laid out by hand.
    use super::*;

    fn frame(command: u16, seq: u8, payload: &[u8]) -> Frame {
        Frame {
            command,
            seq,
            payload: payload.to_vec(),
        }
    }

    fn answered(command: u16, seq: u8, payload: &[u8]) -> Option<(u16, u8, Vec<u8>)> {
        answer(&frame(command, seq, payload), Some(0x6512_3456))
            .map(|a| (a.command, a.seq, a.payload))
    }

    #[test]
    fn the_table() {
        assert_eq!(
            answered(0x0500, 0x21, &[0, 0, 0, 0]),
            Some((0x8500, 0x21, vec![0x00, 0x56, 0x34, 0x12, 0x65]))
        );
        assert_eq!(
            answered(0x0500, 0x00, &[]),
            Some((0x8500, 0x00, vec![0x00, 0x56, 0x34, 0x12, 0x65]))
        );
        assert_eq!(
            answered(0x050C, 3, &[]),
            Some((0x850C, 3, vec![0x00, 0x01, 0x00]))
        );
        assert_eq!(
            answered(0x051C, 4, &[9]),
            Some((0x851C, 4, vec![0x00, 0x00, 0x00]))
        );
        assert_eq!(answered(0x051D, 5, &[2]), Some((0x851D, 5, vec![0x01])));
        assert_eq!(
            answered(0x0204, 0xFF, &[0xF2]),
            Some((0x8204, 0xFF, vec![0x00, 0xF2]))
        );
        assert_eq!(
            answered(0x0204, 0xFF, &[0xF4]),
            Some((0x8204, 0xFF, vec![0x00, 0xF4]))
        );
        let mut json_push = vec![0xF4];
        json_push.extend_from_slice(br#"{"cmd":"a\"b","x":1}"#);
        let mut json_answer = vec![0x00, 0xF4];
        json_answer.extend_from_slice(br#"{"cmd":"a\"b"}"#);
        assert_eq!(
            answered(0x0204, 0xFF, &json_push),
            Some((0x8204, 0xFF, json_answer))
        );
        let mut array = vec![0xF4];
        array.extend_from_slice(b"[1]");
        let mut empty_object = vec![0x00, 0xF4];
        empty_object.extend_from_slice(b"{}");
        assert_eq!(
            answered(0x0204, 0xFF, &array),
            Some((0x8204, 0xFF, empty_object))
        );
        assert_eq!(
            answered(0x0204, 0xFF, &[0xF4, b'{']),
            Some((0x8204, 0xFF, vec![0x01, 0xF4]))
        );
        for command in [0x0000, 0x0014, 0x0601, 0x0E00, 0x1000, 0x7FFF] {
            assert_eq!(
                answered(command, 9, &[1, 2]),
                Some((command | 0x8000, 9, vec![0x01])),
                "{command:#06x}"
            );
        }
    }

    #[test]
    fn nothing_else() {
        for (command, payload) in [
            (0x0501, &[1][..]),
            (0x0502, &[5]),
            (0x0503, &[1, 4, 1]),
            (0x0504, &[1]),
            (0x050E, &[]),
            (0x0204, &[0x01, 1, 1, 0x50]),
            (0x0204, &[0x02, 1, 1, 3]),
            (0x0204, &[0x03, 1, 1, 8]),
            (0x0204, &[0x06]),
            (0x0204, &[0xF3]),
            (0x0204, &[]),
            (0x0106, &[]),
            (0x0205, &[]),
            (0x0301, &[]),
            (0x0404, &[1]),
            (0x0F01, &[]),
        ] {
            assert_eq!(answered(command, 1, payload), None, "{command:#06x}");
        }
        // replies, from any group
        for command in [0x8500, 0x850C, 0x8204, 0x8601, 0x8000, 0xFFFF] {
            assert_eq!(answered(command, 1, &[0]), None, "{command:#06x}");
        }
    }

    #[test]
    fn every_answer_passes_the_guard() {
        let mut json_push = vec![0xF4];
        json_push.extend_from_slice(br#"{"cmd":"log"}"#);
        for (command, payload) in [
            (0x0500, &[][..]),
            (0x050C, &[]),
            (0x051C, &[]),
            (0x051D, &[]),
            (0x0204, &[0xF2, 1]),
            (0x0204, &[0xF4]),
            (0x0204, &json_push),
            (0x0204, &[0xF4, b'[', b'1', b']']),
            (0x0204, &[0xF4, b'x']),
            (0x0601, &[]),
            (0x0014, &[]),
        ] {
            let a = answer(&frame(command, 7, payload), Some(1)).unwrap();
            assert!(a.encode().is_ok(), "{command:#06x} {payload:?}");
        }
    }

    // Our rule, not the source's: no time is made up. A clock that four bytes of seconds cannot
    // hold leaves the time request without an answer, and every other request keeps its own.
    #[test]
    fn a_clock_that_does_not_fit_gives_no_time_answer() {
        assert_eq!(answer(&frame(0x0500, 7, &[]), None), None);
        for (command, payload, expected) in [
            (0x050C, &[][..], &[0x00, 0x01, 0x00][..]),
            (0x051C, &[], &[0x00, 0x00, 0x00]),
            (0x051D, &[0x02], &[0x01]),
            (0x0204, &[0xF2], &[0x00, 0xF2]),
            (0x0204, &[0xF4], &[0x00, 0xF4]),
            (0x0601, &[], &[0x01]),
        ] {
            let given = answer(&frame(command, 7, payload), None).unwrap();
            assert_eq!(given.payload, expected, "{command:#06x}");
        }
    }
}
