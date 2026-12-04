//! Tests of the Fast Pair wire guard: the lists, and that the encoder obeys them.

use super::*;
use crate::gfps::frame::{FrameError, encode};

fn frame(group: u8, code: u8, len: usize) -> Frame {
    Frame {
        group,
        code,
        payload: vec![0; len],
    }
}

// Rule H2: every message we send has a second source besides BudsLink that gives the same group and
// code: a pinned file and line with the date it was read.
#[test]
fn every_sent_message_has_a_second_source_that_agrees() {
    for s in SENT {
        assert_ne!(s.budslink, "");
        assert!(
            s.second.agrees_id(u16::from_be_bytes([s.group, s.code])),
            "{}",
            s.budslink
        );
        let Source::Command {
            name, url, date, ..
        } = s.second
        else {
            panic!("{}: no second source with a pinned line", s.budslink);
        };
        assert!(!name.is_empty() && date == "2026-12-05");
        assert!(url.starts_with("https://") && url.contains("/blob/") && url.contains("#L"));
        assert!(!url.contains("BudsLink"));
    }
}

// Typed out, so a change to the list cannot move with the test.
#[test]
fn encode_sends_two_messages_and_nothing_else() {
    for group in 0..=u8::MAX {
        for code in 0..=u8::MAX {
            for len in [0, 1, 4, 20, 21] {
                let sent = matches!((group, code, len), (0x08, 0x11, 0) | (0x08, 0x12, 20));
                let result = encode(&frame(group, code, len));
                assert_eq!(result.is_ok(), sent, "{group:#04x} {code:#04x} {len}");
            }
        }
    }
}

// derived-doc: the deviceaction (ring 04 01), changecapability (06 01) and sass (switch the audio 07 30,
// multipoint 07 12) pages of the Fast Pair specification, read 2026-12-05
#[test]
fn dangerous_messages_are_refused_by_name() {
    for (group, code) in [(0x04, 0x01), (0x06, 0x01), (0x07, 0x12), (0x07, 0x30)] {
        assert!(matches!(
            encode(&frame(group, code, 2)),
            Err(FrameError::Refused(Refusal::NeverSent { .. }))
        ));
    }
    for n in NEVER_SENT {
        assert!(n.first <= n.last && !n.name.is_empty() && !n.what.is_empty());
        assert!(SENT.iter().all(|s| s.group != n.group));
    }
}

// observed: a Pixel Buds Pro refuses the four-byte SET (docs/gfps-id-audit.md)
#[test]
fn the_four_byte_set_is_refused() {
    assert_eq!(
        check(&frame(0x08, 0x12, 4)),
        Err(Refusal::Length {
            group: 0x08,
            code: 0x12,
            len: 4
        })
    );
}
