//! Tests of `NEVER_SENT`: commands refused by opcode and sub-id, beside the ones we send.

use super::*;

// Factory reset is F8/09 on v2; speak-to-chat, which we send, is F8/0C and pause-when-taken-off
// is F8/01. The denylist matches the sub-id, so the first is refused and the others still go.
#[test]
fn factory_reset_is_refused_while_speak_to_chat_is_still_sent() {
    assert!(matches!(
        check(Dialect::V2, MessageType::Command1, &[0xF8, 0x09, 0x01]),
        Err(Refusal::NeverSent { opcode: 0xF8, .. })
    ));
    assert!(matches!(
        encode(
            Dialect::V2,
            &Frame {
                kind: MessageType::Command1,
                seq: 0,
                payload: vec![0xF8, 0x09, 0x01]
            }
        ),
        Err(FrameError::NeverSent { opcode: 0xF8, .. })
    ));
    assert_eq!(
        check(Dialect::V2, MessageType::Command1, &[0xF8, 0x0C, 0x01]),
        Ok(())
    );
    assert_eq!(
        check(Dialect::V2, MessageType::Command1, &[0xF8, 0x01, 0x00]),
        Ok(())
    );
    // Without a sub-id there is nothing to match: not one we send either.
    assert!(check(Dialect::V2, MessageType::Command1, &[0xF8]).is_err());
}

// Every denylist entry is refused by `encode`, the one door to the wire, in every dialect it
// covers and with the sub-ids it names; and the entries that name the dangerous neighbours of
// commands we send (test modes, factory reset, reboot, GET_TEST) are all present.
#[test]
fn encode_refuses_every_never_sent_entry() {
    for n in NEVER_SENT {
        for dialect in DIALECTS {
            if !n.scope.covers(dialect) {
                continue;
            }
            let subs: Vec<u8> = match n.sub {
                Some(sub) => vec![sub],
                None => vec![0x00, 0x16, 0x06, 0x7F, 0xFF],
            };
            for sub in subs {
                let frame = Frame {
                    kind: n.kind,
                    seq: 0,
                    payload: vec![n.opcode, sub, 0x00, 0x01],
                };
                assert!(
                    matches!(
                        encode(dialect, &frame),
                        Err(FrameError::NeverSent { opcode, .. }) if opcode == n.opcode
                    ),
                    "{} {dialect:?} {sub:#04x}",
                    n.name
                );
            }
        }
    }
    for (kind, opcode, sub) in [
        (MessageType::Command1, 0xF8, Some(0x09)),
        (MessageType::Command1, 0xF8, Some(0x0B)),
        (MessageType::Command1, 0xF8, Some(0x10)),
        (MessageType::Command1, 0x66, Some(0x40)),
        (MessageType::Command1, 0x68, Some(0x40)),
        (MessageType::Command1, 0x98, None),
        (MessageType::Command1, 0x0F, None),
    ] {
        assert!(
            NEVER_SENT.iter().any(|n| n.scope.covers(Dialect::V2)
                && n.kind == kind
                && n.opcode == opcode
                && n.sub == sub),
            "v2 {kind:?} {opcode:#04x} {sub:?} is not on the denylist"
        );
    }
}

// 0x98 reboots the device (`98 00 16 01` on v2, `98 01 02 01` on v1) and GET_TEST exists on v2
// only. Both are refused at every sub-id. [Gadgetbridge SonyProtocolImplV2.java L698-708 and
// SonyProtocolImplV1.java L668-678, e5507037; mos9527 ProtocolV2T1.hpp L386, 40f6d291]
#[test]
fn reboot_and_get_test_are_refused_at_every_sub_id() {
    for (dialect, opcode) in [
        (Dialect::V1, 0x98),
        (Dialect::V2, 0x98),
        (Dialect::V2, 0x0F),
    ] {
        for sub in 0..=u8::MAX {
            assert!(
                matches!(
                    check(dialect, MessageType::Command1, &[opcode, sub, 0x00, 0x01]),
                    Err(Refusal::NeverSent { .. })
                ),
                "{dialect:?} {opcode:#04x}/{sub:#04x}"
            );
        }
    }
}

// A denylist entry covers its own command table and dialect only: the same bytes on Command 2, or
// on v1 for a v2 entry, are another command (there: on no list, so refused as unlisted).
#[test]
fn a_denied_sub_id_does_not_reach_another_command_table() {
    for (opcode, sub) in [
        (0xF8, 0x09),
        (0xF8, 0x0B),
        (0xF8, 0x10),
        (0x66, 0x40),
        (0x68, 0x40),
        (0x0F, 0x00),
    ] {
        for (dialect, kind) in [
            (Dialect::V2, MessageType::Command2),
            (Dialect::V1, MessageType::Command1),
            (Dialect::V1, MessageType::Command2),
        ] {
            assert_eq!(
                never_sent(dialect, kind, opcode, Some(sub)),
                None,
                "{dialect:?} {kind:?} {opcode:#04x}/{sub:#04x}"
            );
        }
    }
}

// The test modes of noise control: 66/40 and 68/40 are refused while the sub-ids beside them that
// we send (15, 17 and 22) still pass.
#[test]
fn the_noise_control_test_mode_is_refused_beside_the_noise_control_we_send() {
    for op in [0x66, 0x68] {
        assert!(matches!(
            check(Dialect::V2, MessageType::Command1, &[op, 0x40]),
            Err(Refusal::NeverSent { .. })
        ));
        for sub in [0x15, 0x17, 0x22] {
            assert_eq!(
                check(Dialect::V2, MessageType::Command1, &[op, sub]),
                Ok(()),
                "{op:#04x}/{sub:#04x}"
            );
        }
    }
}
