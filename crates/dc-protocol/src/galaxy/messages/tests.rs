//! Tests for the Galaxy Buds Pro messages.

use super::super::frame::{Framing, decode_frame, encode};
use super::super::models::{GALAXY_MODELS, GalaxyModelId};
use super::*;
use crate::galaxy::guard::{NEVER_SENT_IDS, OFFICIAL_SENT_IDS, OTHER_SENT_IDS, SENT_IDS};

fn model(id: GalaxyModelId) -> &'static GalaxyModel {
    GALAXY_MODELS.iter().find(|m| m.id == id).unwrap()
}

fn pro() -> &'static GalaxyModel {
    model(GalaxyModelId::BudsPro)
}

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

fn decode_hex(s: &str) -> Frame {
    decode_frame(Framing::Standard, &hex(s)).unwrap()
}

// derived-upstream: galaxyBudsSocket.js _parseExtendedStatusUpdate :526-690 (Pro branch),
// _encode, c7d169b,
// computed by hand from the algorithm (independent script); values fictional
// The same frame Task 2's `split_across_pushes` uses (frame.rs).
const PRO_STATUS: &str = "fd 28 00 61 09 00 48 41 01 00 12 28 00 03 00 21 02 00 00 00 00 00 00 00 \
        00 56 00 02 01 00 01 01 00 10 00 01 00 01 32 02 00 47 30 dd";

fn status_frame(rev: u8, len: usize) -> Frame {
    let mut f = decode_hex(PRO_STATUS);
    f.payload[0] = rev;
    f.payload.truncate(len);
    f
}

fn extended(frame: &Frame) -> ExtendedStatus {
    match decode(frame, pro()) {
        Ok(Message::ExtendedStatus(s)) => s,
        other => panic!("not an extended status: {other:?}"),
    }
}

// derived-upstream: galaxyBudsSocket.js :526-690, configureWindow.js ranges, c7d169b
#[test]
fn pro_extended_status_decodes() {
    let s = extended(&decode_hex(PRO_STATUS));
    assert_eq!(s.revision, Field::Present(9));
    assert_eq!(s.left, Field::Present(72));
    assert_eq!(s.right, Field::Present(65));
    assert_eq!(s.case, Field::Present(40));
    assert_eq!(
        s.wear,
        Field::Present(Wear {
            left: WearState::Wearing,
            right: WearState::Idle
        })
    );
    assert_eq!(s.eq, Field::Present(GalaxyEq::Dynamic));
    assert_eq!(s.touch_lock, Field::Present(false));
    assert_eq!(s.touch, Field::Present(TouchAndHold { left: 2, right: 1 }));
    assert_eq!(s.noise_control, Field::Present(NoiseControl::Ambient));
    let cycle = NoiseCycle {
        left: CycleSet {
            off: true,
            ambient: false,
            anc: true,
            adaptive: false,
        },
        right: CycleSet {
            off: false,
            ambient: true,
            anc: true,
            adaptive: false,
        },
    };
    assert_eq!(s.noise_cycle, Field::Present(cycle));
    assert_eq!(s.ambient_level, Field::Present(2));
    assert_eq!(s.anc_level, Field::Present(1));
    assert_eq!(s.detect_conversations, Field::Present(true));
    assert_eq!(
        s.conversation_timeout,
        Field::Present(ConversationTimeout::Seconds10)
    );
    assert_eq!(s.stereo_balance, Field::Present(16));
    assert_eq!(s.outside_double_tap, Field::Present(true));
    assert_eq!(s.one_earbud, Field::Present(false));
    assert_eq!(
        s.ambient_custom,
        Field::Present(AmbientCustom {
            enabled: true,
            left: 3,
            right: 2,
            tone: 2
        })
    );
    assert_eq!(s.sidetone, Field::Present(false));
}

// derived-upstream: galaxyBudsSocket.js :526-690, rev gates `rev >= 5/7/8/9` at :630-642 and the
// EarlyExit `readByte` at :529-533, c7d169b; cut lengths from the brief.
#[test]
fn short_payload_marks_fields_absent() {
    // Rev 4 does not carry the later fields, whatever the length.
    let s = extended(&status_frame(4, 29));
    assert_eq!(s.stereo_balance, Field::NotInRevision);
    assert_eq!(s.outside_double_tap, Field::NotInRevision);
    assert_eq!(s.one_earbud, Field::NotInRevision);
    assert_eq!(s.ambient_custom, Field::NotInRevision);
    assert_eq!(s.sidetone, Field::NotInRevision);
    assert_eq!(s.left, Field::Present(72));
    assert!(matches!(s.wear, Field::Present(_)));
    assert_eq!(s.noise_control, Field::Present(NoiseControl::Ambient));

    // Rev 9 carries them, but 30 bytes hold only the balance.
    let s = extended(&status_frame(9, 30));
    assert_eq!(s.stereo_balance, Field::Present(16));
    assert_eq!(s.outside_double_tap, Field::Absent);
    assert_eq!(s.one_earbud, Field::Absent);
    assert_eq!(s.ambient_custom, Field::Absent);
    assert_eq!(s.sidetone, Field::Absent);
}

// derived-upstream: galaxyBudsSocket.js `readByte` throws EarlyExit past the payload end
// (:529-533), c7d169b; nothing is read from an empty payload.
#[test]
fn empty_payload_is_all_absent() {
    let s = extended(&status_frame(9, 0));
    assert_eq!(s.revision, Field::Absent);
    assert_eq!(s.left, Field::Absent);
    assert_eq!(s.stereo_balance, Field::Absent);
    assert_eq!(s.sidetone, Field::Absent);
}

// derived-upstream: galaxyBudsSocket.js _parseStatusUpdate :492-510, c7d169b. Frame: Task 2's
// STATUS fixture (frame.rs), CRC computed there by an independent script.
#[test]
fn status_push_decodes() {
    let f = decode_hex("fd 0b 00 60 00 47 41 00 00 11 28 00 21 e8 dd");
    assert_eq!(
        decode(&f, pro()),
        Ok(Message::Status(StatusUpdate {
            left: 71,
            right: 65,
            wear: Field::Present(Wear {
                left: WearState::Wearing,
                right: WearState::Wearing
            }),
            case: Some(40),
            charging: None,
        }))
    );
}

// derived-upstream: galaxyBudsSocket.js setEqPresets :739-750 (wire `preset + 1`, 0 off) and
// EqPresets :149-156 (TrebleBoost 4), c7d169b; plan call 4.
#[test]
fn eq_raw_5_is_treble_boost() {
    // Call 4: wire n is preset n-1, and EqPresets.TrebleBoost is 4 (galaxyBudsConfig.js:149-156).
    let mut f = status_frame(9, 37);
    f.payload[9] = 5;
    assert_eq!(extended(&f).eq, Field::Present(GalaxyEq::TrebleBoost));
    f.payload[9] = 0;
    assert_eq!(extended(&f).eq, Field::Present(GalaxyEq::Off));
}

// derived-upstream: galaxyBudsConfig.js EqPresets :149-156 has presets 0..=4 only, c7d169b;
// plan call 4 keeps an unlisted wire value as Unknown(raw).
#[test]
fn eq_raw_9_is_unknown() {
    let mut f = status_frame(9, 37);
    f.payload[9] = 9;
    assert_eq!(extended(&f).eq, Field::Present(GalaxyEq::Unknown(9)));
}

// derived-upstream: galaxyBudsSocket.js _parseFirmwareVersion :224-232, c7d169b. Payload bytes
// 2..14 are "R190XXU0AUA1" in ASCII; CRC computed by an independent script.
#[test]
fn firmware_push_decodes() {
    let f = decode_hex("fd 11 00 68 00 00 52 31 39 30 58 58 55 30 41 55 41 31 5d 01 dd");
    assert_eq!(
        decode(&f, pro()),
        Ok(Message::Firmware("R190XXU0AUA1".to_string()))
    );
    let short = Frame {
        id: 0x68,
        payload: f.payload[..13].to_vec(),
    };
    assert_eq!(
        decode(&short, pro()),
        Err(MessageError::TooShort { id: 0x68, len: 13 })
    );
    let mut bad = f.clone();
    bad.payload[3] = 0x07;
    assert_eq!(decode(&bad, pro()), Err(MessageError::NotAscii));
}

// derived-upstream: galaxyBudsConfig.js GalaxyBudsAnc :127-132, GalaxyBudsEarDetectionState
// :134-140, configureWindow.js timeout values 0..=2 :249-250, c7d169b; rule A3 keeps Unknown(raw).
#[test]
fn out_of_set_values_are_unknown() {
    let mut f = status_frame(9, 37);
    f.payload[6] = 0x71;
    f.payload[12] = 9;
    f.payload[27] = 3;
    let s = extended(&f);
    assert_eq!(
        s.wear,
        Field::Present(Wear {
            left: WearState::Unknown(7),
            right: WearState::Wearing
        })
    );
    assert_eq!(s.noise_control, Field::Present(NoiseControl::Unknown(9)));
    assert_eq!(
        s.conversation_timeout,
        Field::Present(ConversationTimeout::Unknown(3))
    );
}

// derived-upstream: galaxyBudsSocket.js processData :142-216 (ids 0x77, 0x81, 0x84, 0x9B, 0x90,
// 0x92), GalaxyBudsAnc :127-132, UNIVERSAL_MSG_ID_ACKNOWLEDGEMENT 0x42 (galaxyBudsConfig.js:84),
// c7d169b.
#[test]
fn pushes_decode() {
    let one = |id, b| Frame {
        id,
        payload: vec![b],
    };
    let m = |f: &Frame| decode(f, pro());
    assert_eq!(
        m(&one(0x77, 1)),
        Ok(Message::NoiseControl(NoiseControl::NoiseReduction))
    );
    assert_eq!(m(&one(0x81, 1)), Ok(Message::AmbientOn(true)));
    assert_eq!(m(&one(0x84, 2)), Ok(Message::AmbientLevel(2)));
    assert_eq!(m(&one(0x9b, 0)), Ok(Message::NoiseReduction(false)));
    assert_eq!(m(&one(0x90, 1)), Ok(Message::TouchLock(true)));
    assert_eq!(
        m(&one(0x42, 0x78)),
        Ok(Message::Ack {
            id: 0x78,
            value: Vec::new()
        })
    );
    assert_eq!(
        m(&Frame {
            id: 0x92,
            payload: vec![2, 3]
        }),
        Ok(Message::Touch(TouchAndHold { left: 2, right: 3 }))
    );
    assert_eq!(
        m(&one(0x81, 2)),
        Err(MessageError::OutOfRange {
            what: "ambient on/off",
            raw: 2
        })
    );
    assert_eq!(
        m(&Frame {
            id: 0x84,
            payload: vec![]
        }),
        Err(MessageError::TooShort { id: 0x84, len: 0 })
    );
    assert_eq!(
        m(&Frame {
            id: 0xA0,
            payload: vec![1, 2]
        }),
        Ok(Message::Unknown { id: 0xA0, len: 2 })
    );
}

// Rule A1 / plan call 4: a byte outside 0 and 1 is not a reading. Upstream reads `=== 1`
// (galaxyBudsSocket.js:603, :625, :634, :637, :642, :476), which turns 2..=255 into false; we
// do not. Recorded in docs/upstream-sync.md.
#[test]
fn extended_on_off_bytes_outside_0_1_are_out_of_range() {
    let of = |i: usize, raw: u8| {
        let mut f = status_frame(9, 37);
        f.payload[i] = raw;
        extended(&f)
    };
    assert_eq!(of(10, 2).touch_lock, Field::OutOfRange { raw: 2 });
    assert_eq!(of(10, 1).touch_lock, Field::Present(true));
    assert_eq!(of(26, 7).detect_conversations, Field::OutOfRange { raw: 7 });
    assert_eq!(
        of(31, 255).outside_double_tap,
        Field::OutOfRange { raw: 255 }
    );
    assert_eq!(of(32, 2).one_earbud, Field::OutOfRange { raw: 2 });
    assert_eq!(of(36, 3).sidetone, Field::OutOfRange { raw: 3 });
    assert_eq!(of(33, 2).ambient_custom, Field::OutOfRange { raw: 2 });
    // The other fields are not disturbed.
    assert_eq!(of(36, 3).left, Field::Present(72));
}

// Rule A1: read-side values outside the model's caps or the field's range are not readings.
// Pro caps (GalaxyBudsPro.js:12-31, models.rs): ambient max 3, anc levels 1, custom volume 4;
// stereo [0, 32] and tone [0, 4] (configureWindow.js:306-315, :722-733). Never clamped.
#[test]
fn extended_values_outside_caps_are_out_of_range() {
    let of = |i: usize, raw: u8| {
        let mut f = status_frame(9, 37);
        f.payload[i] = raw;
        extended(&f)
    };
    assert_eq!(of(23, 9).ambient_level, Field::OutOfRange { raw: 9 });
    assert_eq!(of(23, 3).ambient_level, Field::Present(3));
    assert_eq!(of(24, 2).anc_level, Field::OutOfRange { raw: 2 });
    assert_eq!(of(29, 40).stereo_balance, Field::OutOfRange { raw: 40 });
    assert_eq!(of(29, 32).stereo_balance, Field::Present(32));
    // Left volume 5 (high nibble), right volume 5 (low nibble), tone 5.
    assert_eq!(of(34, 0x52).ambient_custom, Field::OutOfRange { raw: 5 });
    assert_eq!(of(34, 0x25).ambient_custom, Field::OutOfRange { raw: 5 });
    assert_eq!(of(35, 5).ambient_custom, Field::OutOfRange { raw: 5 });
    assert_eq!(
        of(35, 4).ambient_custom,
        Field::Present(AmbientCustom {
            enabled: true,
            left: 3,
            right: 2,
            tone: 4
        })
    );
}

// Same rule for pushes, as the file already does for 0x81 and 0x9B. 0x84: configureWindow.js
// ambient range (galaxyBudsDevice.js:937-965); 0x90: upstream `Boolean(payload[0])`
// (galaxyBudsSocket.js:483-486) folds 2..=255 into true, we do not.
#[test]
fn push_values_outside_range_are_errors() {
    let one = |id, b| Frame {
        id,
        payload: vec![b],
    };
    assert_eq!(
        decode(&one(0x84, 9), pro()),
        Err(MessageError::OutOfRange {
            what: "ambient level",
            raw: 9
        })
    );
    assert_eq!(decode(&one(0x84, 3), pro()), Ok(Message::AmbientLevel(3)));
    assert_eq!(
        decode(&one(0x90, 2), pro()),
        Err(MessageError::OutOfRange {
            what: "touch lock",
            raw: 2
        })
    );
}

fn enc(r: &Request) -> Vec<u8> {
    let f = r.frame(pro()).unwrap();
    encode(Framing::Standard, &f).unwrap()
}

// derived-upstream: galaxyBudsSocket.js set* encoders :703-900 and _encode, c7d169b; each frame
// computed by hand from the algorithm (independent script); values fictional.
#[test]
fn encodes_settings() {
    let set = |a: bool, m: bool, c: bool| CycleSet {
        off: a,
        ambient: m,
        anc: c,
        adaptive: false,
    };
    let cases: Vec<(Request, &str)> = vec![
        (Request::SetAmbientLevel(3), "fd 04 00 84 03 3f e7 dd"),
        (Request::SetAncLevel(0), "fd 04 00 83 00 cb 4e dd"),
        // The whole frame, CRC by the independent script. The number, the one byte and its values for the Pro:
        // see `the_buds_pro_equalizer_is_what_its_sources_send`.
        (
            Request::SetEq(GalaxyEq::BassBoost),
            "fd 04 00 86 01 1f a1 dd",
        ),
        (Request::SetTouchLock(true), "fd 04 00 90 01 ca 08 dd"),
        (
            Request::SetDetectConversations(false),
            "fd 04 00 7a 00 92 e7 dd",
        ),
        (
            Request::SetConversationTimeout(ConversationTimeout::Seconds15),
            "fd 04 00 7b 02 e1 f4 dd",
        ),
        (Request::SetStereoBalance(20), "fd 04 00 8f 14 13 59 dd"),
        (Request::SetSidetone(true), "fd 04 00 8b 01 43 d7 dd"),
        (Request::SetOneEarbud(true), "fd 04 00 6f 01 35 0b dd"),
        (
            Request::SetOutsideDoubleTap(false),
            "fd 04 00 95 00 1e e7 dd",
        ),
        // The order of the three bytes: mode_tests.rs `noise_cycle_per_model`.
        (
            Request::SetNoiseCycle(NoiseCycle {
                left: set(true, false, true),
                right: set(true, true, true),
            }),
            "fd 09 00 79 01 00 01 01 01 01 99 88 dd",
        ),
        (
            Request::SetNoiseControl(NoiseControl::NoiseReduction),
            "fd 04 00 78 01 d1 91 dd",
        ),
    ];
    for (request, want) in cases {
        assert_eq!(enc(&request), hex(want), "{request:?}");
    }
}

// derived-upstream: galaxyBudsSocket.js :703-900 payload shapes, c7d169b. The frames are not
// checksummed here; only the payloads, whose bytes upstream builds directly.
#[test]
fn plain_payloads() {
    let p = |r: Request| r.frame(pro()).unwrap();
    assert_eq!(
        p(Request::SetAmbientCustom(AmbientCustom {
            enabled: true,
            left: 3,
            right: 4,
            tone: 2
        })),
        Frame {
            id: 0x82,
            payload: vec![1, 3, 4, 2]
        }
    );
    assert_eq!(
        p(Request::SetTouch(TouchAndHold { left: 2, right: 1 })),
        Frame {
            id: 0x92,
            payload: vec![2, 1]
        }
    );
    assert_eq!(
        p(Request::ExtendedStatus),
        Frame {
            id: 0x61,
            payload: vec![]
        }
    );
    assert_eq!(
        p(Request::ManagerInfo),
        Frame {
            id: 0x88,
            payload: vec![1, 1, 0x22]
        }
    );
}

// derived-upstream: GalaxyBudsPro.js:12-31 (caps), configureWindow.js ranges :306-315 (stereo),
// :722-733 (tone), galaxyBudsDevice.js:937-965 (levels), c7d169b; plan call 10 (empty cycle).
#[test]
fn ranges_are_checked() {
    let err = |r: Request| r.frame(pro()).unwrap_err();
    assert_eq!(
        err(Request::SetAmbientLevel(4)),
        MessageError::OutOfRange {
            what: "ambient level",
            raw: 4
        }
    );
    assert!(matches!(
        err(Request::SetAncLevel(2)),
        MessageError::OutOfRange { raw: 2, .. }
    ));
    assert!(matches!(
        err(Request::SetStereoBalance(33)),
        MessageError::OutOfRange { raw: 33, .. }
    ));
    let custom = |left, right, tone| {
        Request::SetAmbientCustom(AmbientCustom {
            enabled: true,
            left,
            right,
            tone,
        })
    };
    assert!(matches!(
        err(custom(1, 1, 5)),
        MessageError::OutOfRange { raw: 5, .. }
    ));
    assert!(matches!(
        err(custom(5, 1, 0)),
        MessageError::OutOfRange { raw: 5, .. }
    ));
    let none = CycleSet {
        off: false,
        ambient: false,
        anc: false,
        adaptive: false,
    };
    let one = CycleSet { off: true, ..none };
    for cycle in [
        NoiseCycle {
            left: none,
            right: none,
        },
        NoiseCycle {
            left: one,
            right: none,
        },
        NoiseCycle {
            left: none,
            right: one,
        },
    ] {
        assert!(matches!(
            err(Request::SetNoiseCycle(cycle)),
            MessageError::OutOfRange { .. }
        ));
    }
    // The upper bounds themselves are fine.
    assert!(Request::SetAmbientLevel(3).frame(pro()).is_ok());
    assert!(Request::SetAncLevel(1).frame(pro()).is_ok());
    assert!(Request::SetStereoBalance(32).frame(pro()).is_ok());
    assert!(custom(4, 4, 4).frame(pro()).is_ok());
}

// derived-upstream: the set* encoders (galaxyBudsSocket.js:703-900) send only listed values;
// c7d169b. Rule A3: an Unknown(raw) is never written.
#[test]
fn unknown_values_are_not_sent() {
    let err = |r: Request| r.frame(pro()).unwrap_err();
    assert_eq!(
        err(Request::SetNoiseControl(NoiseControl::Unknown(9))),
        MessageError::Unknown {
            what: "noise control",
            raw: 9
        }
    );
    assert_eq!(
        err(Request::SetEq(GalaxyEq::Unknown(9))),
        MessageError::Unknown {
            what: "equalizer",
            raw: 9
        }
    );
    assert!(matches!(
        err(Request::SetConversationTimeout(
            ConversationTimeout::Unknown(3)
        )),
        MessageError::Unknown { raw: 3, .. }
    ));
}

// derived-upstream: deviceConfigs/GalaxyBuds.js and GalaxyBudsPro.js `features` (c7d169b); the
// UI only offers a control the model's table lists (configureWindow.js feature checks).
#[test]
fn features_the_model_lacks_are_refused() {
    // The original Buds has none of the Pro's settings. (Noise control is not one of them: it
    // takes the on/off form 0x80, see `mode_tests.rs`; this list had it as `NotOnModel` before.)
    let buds = model(GalaxyModelId::Buds);
    for r in [
        Request::SetAncLevel(0),
        Request::SetStereoBalance(16),
        Request::SetSidetone(true),
        Request::SetOneEarbud(true),
        Request::SetDetectConversations(true),
        Request::SetAmbientCustom(AmbientCustom {
            enabled: false,
            left: 0,
            right: 0,
            tone: 0,
        }),
    ] {
        assert!(
            matches!(r.frame(buds), Err(MessageError::NotOnModel { .. })),
            "{r:?}"
        );
    }
    // The Pro has no adaptive mode.
    assert!(matches!(
        Request::SetNoiseControl(NoiseControl::Adaptive).frame(pro()),
        Err(MessageError::NotOnModel { .. })
    ));
}

// derived-upstream: galaxyBudsSocket.js setNcCycleLegacy :794-813 vs setNcCycle :815-843 (the
// newer encoding), c7d169b; `noiseTouchAndHoldNewVersion` per deviceConfigs. The Buds4 Pro was
// refused here until 2026-12-21; the newer encoding is now settled for it (`send_gate.rs`
// `writes_new_cycle`: GalaxyBudsClient 9896f5e, PairFree 0ebba78 from Samsung's plugin), so it sends
// that one, never the legacy six bytes.
#[test]
fn newer_touch_and_hold_models_do_not_get_the_legacy_cycle() {
    let cycle = CycleSet {
        off: true,
        ambient: true,
        anc: true,
        adaptive: false,
    };
    let req = Request::SetNoiseCycle(NoiseCycle {
        left: cycle,
        right: cycle,
    });
    let newer: Vec<_> = GALAXY_MODELS
        .iter()
        .filter(|m| m.caps.noise_touch_and_hold_new_version)
        .collect();
    assert_ne!(newer.len(), 0);
    for m in newer {
        if matches!(m.id, GalaxyModelId::Buds4Pro | GalaxyModelId::Buds3Pro) {
            // ambient 1, off 4, noise cancelling 8, the same on both sides.
            assert_eq!(req.frame(m).unwrap().payload, [13, 13], "{}", m.name);
            continue;
        }
        assert!(
            matches!(req.frame(m), Err(MessageError::NotPorted { .. })),
            "{}",
            m.name
        );
    }
}

// Rule A4: ringing is sensitive. `Request::Find` is the only request that does it (the front ends
// confirm a start), and none sends 0xA6, which also rings worn earbuds. The match below is
// exhaustive, so a new variant fails to compile until it is listed here.
#[test]
fn no_ring_request_but_find_exists() {
    let samples = [
        Request::ExtendedStatus,
        Request::ManagerInfo,
        Request::SetNoiseControl(NoiseControl::Off),
        Request::SetAmbientLevel(0),
        Request::SetAncLevel(0),
        Request::SetTouchLock(false),
        // The Pro's option codes are 1 to 6 (BudsLink `touchOptions`, PairFree `touch_hold`): 0 is
        // refused, so the sample is a listed code.
        Request::SetTouch(TouchAndHold { left: 1, right: 1 }),
        Request::SetNoiseCycle(NoiseCycle {
            left: CycleSet {
                off: true,
                ambient: false,
                anc: true,
                adaptive: false,
            },
            right: CycleSet {
                off: true,
                ambient: false,
                anc: true,
                adaptive: false,
            },
        }),
        Request::AllData,
        Request::SetDetectConversations(false),
        Request::SetConversationTimeout(ConversationTimeout::Seconds5),
        Request::SetStereoBalance(0),
        Request::SetSidetone(false),
        Request::SetOneEarbud(false),
        Request::SetOutsideDoubleTap(false),
        Request::SetAmbientCustom(AmbientCustom {
            enabled: false,
            left: 0,
            right: 0,
            tone: 0,
        }),
    ];
    let listed = |r: &Request| match r {
        Request::ExtendedStatus
        | Request::ManagerInfo
        | Request::AllData
        | Request::SetNoiseControl(_)
        | Request::SetAmbientLevel(_)
        | Request::SetAncLevel(_)
        | Request::SetEq(_)
        | Request::SetTouchLock(_)
        | Request::SetTouch(_)
        | Request::SetNoiseCycle(_)
        | Request::SetDetectConversations(_)
        | Request::SetConversationTimeout(_)
        | Request::SetStereoBalance(_)
        | Request::SetSidetone(_)
        | Request::SetOneEarbud(_)
        | Request::SetOutsideDoubleTap(_)
        | Request::SetAmbientCustom(_)
        | Request::SetLowLatency(_)
        | Request::SetCurve(_)
        | Request::Curves
        | Request::SetBeside(..)
        | Request::Find(_) => true,
    };
    for r in &samples {
        assert!(listed(r));
        let id = r.frame(pro()).unwrap().id;
        assert!(![0xA0, 0xA1, 0xA6].contains(&id), "{r:?}");
    }
    for start in [true, false] {
        assert_ne!(Request::Find(start).frame(pro()).unwrap().id, 0xA6);
    }
}

// provenance: derived-upstream, BudsLink a7fce99 galaxyBudsConfig.js:108-109 (0xA0, 0xA1),
// galaxyBudsSocket.js:889-899 (no payload); derived-doc, GalaxyBudsClient 9896f5e
// SppMessageEnums.cs:190-191 (160, 161), FindMyBudsPageViewModel.cs:39-53, and Gadgetbridge a0948ee
// GalaxyBudsProtocol.java:68-69, :321-324. The models: `messages/find.rs`. CRCs (CRC-16/XMODEM of the
// id) by an independent script.
#[test]
fn find_starts_and_stops_with_an_empty_payload() {
    let standard: [(bool, &[u8]); 2] = [
        (true, &[0xfd, 0x03, 0x00, 0xa0, 0xea, 0xb5, 0xdd]),
        (false, &[0xfd, 0x03, 0x00, 0xa1, 0xcb, 0xa5, 0xdd]),
    ];
    let legacy: [(bool, &[u8]); 2] = [
        (true, &[0xfe, 0x00, 0x03, 0xa0, 0xea, 0xb5, 0xee]),
        (false, &[0xfe, 0x00, 0x03, 0xa1, 0xcb, 0xa5, 0xee]),
    ];
    for id in [
        GalaxyModelId::Buds,
        GalaxyModelId::BudsLive,
        GalaxyModelId::BudsPro,
        GalaxyModelId::Buds2,
        GalaxyModelId::Buds2Pro,
    ] {
        let m = model(id);
        let framing = Framing::of(&m.caps);
        let expected = match framing {
            Framing::Standard => standard,
            Framing::Legacy => legacy,
        };
        for (start, bytes) in expected {
            let frame = Request::Find(start).frame(m).unwrap();
            assert_eq!(
                encode(framing, &frame).unwrap(),
                bytes,
                "{} {start}",
                m.name
            );
        }
    }
}

// provenance: the same sources. For these models BudsLink and GalaxyBudsClient start with 0xA6
// only, and one client (Budsy) with 0xA0: a start is refused with that reason. A stop is 0xA1 on
// every model in both.
#[test]
fn find_is_not_started_where_only_the_worn_start_is_known() {
    for id in [
        GalaxyModelId::BudsFe,
        GalaxyModelId::BudsCore,
        GalaxyModelId::Buds3,
        GalaxyModelId::Buds3Pro,
        GalaxyModelId::Buds3Fe,
        GalaxyModelId::Buds4,
        GalaxyModelId::Buds4Pro,
    ] {
        let m = model(id);
        assert_eq!(
            Request::Find(true).frame(m),
            Err(MessageError::Unproven {
                what: "find my earbuds",
                reason: FIND_ONLY_WHILE_WORN,
            }),
            "{}",
            m.name
        );
        assert_eq!(Request::Find(false).frame(m).unwrap().id, 0xA1);
    }
}

// provenance: derived-doc, Gadgetbridge a0948ee DeviceType.java:505-509 has no Buds+, and no other
// source of its 0xA0 is shown to be independent of GalaxyBudsClient (docs/galaxy-id-audit.md).
#[test]
fn find_is_not_started_on_the_buds_plus() {
    let plus = model(GalaxyModelId::BudsPlus);
    assert_eq!(
        Request::Find(true).frame(plus),
        Err(MessageError::Unproven {
            what: "find my earbuds",
            reason: FIND_NOT_INDEPENDENT,
        })
    );
    assert_eq!(Request::Find(false).frame(plus).unwrap().id, 0xA1);
}

// provenance: derived-doc, GalaxyBudsClient 9896f5e SppMessageReceiver.cs:79-80 (an incoming 161
// ends the search). No source shows an acknowledgement of either, so none confirms them.
#[test]
fn the_earbuds_say_they_stopped_with_the_stop_id() {
    let frame = Frame {
        id: 0xA1,
        payload: Vec::new(),
    };
    assert_eq!(decode(&frame, pro()), Ok(Message::FindStopped));
    for start in [true, false] {
        for id in [0xA0, 0xA1] {
            assert!(!Request::Find(start).acknowledged_by(pro(), id, &[]));
        }
    }
}

// Rule A4: the start that also rings worn earbuds can never be framed, on any model, by any
// request or by hand. provenance: derived-doc, GalaxyBudsClient 9896f5e SppMessageEnums.cs:196.
#[test]
fn the_start_that_rings_worn_earbuds_is_never_sent() {
    assert!(NEVER_SENT_IDS.contains(&(166, "FIND_MY_EARBUDS_ON_WEARING_START")));
    assert_eq!(check_sent(166), Err(MessageError::NotSent { id: 166 }));
    let frame = Frame {
        id: 166,
        payload: Vec::new(),
    };
    for framing in [Framing::Standard, Framing::Legacy] {
        assert!(matches!(
            encode(framing, &frame),
            Err(FrameError::NeverSent { id: 166, .. })
        ));
    }
}

// provenance: derived-upstream, BudsLink a7fce99 galaxyBudsConfig.js GalaxyBudsEarDetectionState
// (0 disconnected, 1 wearing, 2 idle, 3 case, 4 closed case) and the legacy byte (0 is worn by
// neither), galaxyBudsSocket.js _processEar. Not known is never "no" (rule A1).
#[test]
fn only_a_known_place_says_an_earbud_is_not_worn() {
    for (raw, worn) in [
        (0, None),
        (1, Some(true)),
        (2, Some(false)),
        (3, Some(false)),
        (4, Some(false)),
        (5, None),
        (255, None),
    ] {
        assert_eq!(WearState::from_code(raw).worn(), worn, "{raw}");
    }
    assert_eq!(super::layouts::NOT_WORN.worn(), Some(false));
}

// our rule L1 (no payload bytes in logs): the session logs a request error with `%`, so its text
// is pinned. It carries an id, a length, a fixed feature name or a raw setting value, never
// payload bytes, an address or a device name.
#[test]
fn message_errors_display_no_payload() {
    let cases = [
        (
            MessageError::TooShort { id: 0x60, len: 3 },
            "message 0x60 too short (3 bytes)",
        ),
        (
            MessageError::OutOfRange {
                what: "ambient level",
                raw: 9,
            },
            "ambient level out of range: 9",
        ),
        (
            MessageError::Unknown {
                what: "noise control",
                raw: 7,
            },
            "noise control has an unknown value (7) and is not sent",
        ),
        (
            MessageError::NotOnModel { what: "sidetone" },
            "not available on this model: sidetone",
        ),
        (
            MessageError::NotPorted { what: "touch lock" },
            "not ported yet: touch lock",
        ),
        (
            MessageError::Disabled { what: "equalizer" },
            "equalizer changes are turned off in this version while a safety fix is checked",
        ),
        (
            MessageError::NotAscii,
            "firmware version is not printable ASCII",
        ),
        (MessageError::Frame(FrameError::TooShort), "frame too short"),
        (
            MessageError::Unproven {
                what: "find my earbuds",
                reason: "why",
            },
            "find my earbuds is not sent to this model: why",
        ),
    ];
    for (error, text) in cases {
        assert_eq!(error.to_string(), text);
    }
}

// ---- wire guard (galaxy-rf-hotfix) ------------------------------------------------------------
//
// Incident: v0.1.3 sent `EQUALIZER = 0x56` for an EQ preset. 0x56 (86) is Samsung's RF test-mode
// command (`RFTESTMODE = 86`, `TWU_AT_CMD_ID_RF_TEST`); the real equalizer id is 0x86 (134).
// BudsLink has the same wrong id. 0x86 is now sent, to the models it is shown to work on
// (`send_gate::equalizer`); 0x56 never is. These tests encode every `Request` value and pin the ids that
// may reach the wire.

// One entry per `Request` variant, written once: the macro makes the `Kind` enum and `KINDS`
// from the same list. `kind_of` matches `Request` exhaustively (no wildcard), so a new `Request`
// variant fails to compile until it has a `Kind`; `values_of` matches `Kind` exhaustively, so a
// new `Kind` fails to compile until its values are listed. A variant cannot be left out.
macro_rules! kinds {
    ($($k:ident),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        enum Kind { $($k),* }
        const KINDS: &[Kind] = &[$(Kind::$k),*];
    };
}

kinds!(
    ExtendedStatus,
    ManagerInfo,
    AllData,
    NoiseControl,
    AmbientLevel,
    AncLevel,
    Eq,
    TouchLock,
    Touch,
    NoiseCycle,
    DetectConversations,
    ConversationTimeout,
    StereoBalance,
    Sidetone,
    OneEarbud,
    OutsideDoubleTap,
    AmbientCustom,
    LowLatency,
    Find,
    Curve,
    Curves,
    Beside,
);

fn kind_of(r: &Request) -> Kind {
    match r {
        Request::ExtendedStatus => Kind::ExtendedStatus,
        Request::ManagerInfo => Kind::ManagerInfo,
        Request::AllData => Kind::AllData,
        Request::SetNoiseControl(_) => Kind::NoiseControl,
        Request::SetAmbientLevel(_) => Kind::AmbientLevel,
        Request::SetAncLevel(_) => Kind::AncLevel,
        Request::SetEq(_) => Kind::Eq,
        Request::SetTouchLock(_) => Kind::TouchLock,
        Request::SetTouch(_) => Kind::Touch,
        Request::SetNoiseCycle(_) => Kind::NoiseCycle,
        Request::SetDetectConversations(_) => Kind::DetectConversations,
        Request::SetConversationTimeout(_) => Kind::ConversationTimeout,
        Request::SetStereoBalance(_) => Kind::StereoBalance,
        Request::SetSidetone(_) => Kind::Sidetone,
        Request::SetOneEarbud(_) => Kind::OneEarbud,
        Request::SetOutsideDoubleTap(_) => Kind::OutsideDoubleTap,
        Request::SetAmbientCustom(_) => Kind::AmbientCustom,
        Request::SetLowLatency(_) => Kind::LowLatency,
        Request::Find(_) => Kind::Find,
        Request::SetCurve(_) => Kind::Curve,
        Request::Curves => Kind::Curves,
        Request::SetBeside(..) => Kind::Beside,
    }
}

fn bools(make: fn(bool) -> Request) -> Vec<Request> {
    vec![make(false), make(true)]
}

fn touch_values() -> Vec<Request> {
    let mut all = Vec::new();
    for raw in 0..=u8::MAX {
        for other in [0, 1, 4, 255] {
            all.push(Request::SetTouch(TouchAndHold {
                left: raw,
                right: other,
            }));
            all.push(Request::SetTouch(TouchAndHold {
                left: other,
                right: raw,
            }));
        }
    }
    all
}

fn noise_cycle_values() -> Vec<Request> {
    let sets: Vec<CycleSet> = (0..16u8)
        .map(|n| CycleSet {
            off: n & 1 != 0,
            ambient: n & 2 != 0,
            anc: n & 4 != 0,
            adaptive: n & 8 != 0,
        })
        .collect();
    let mut all = Vec::new();
    for left in &sets {
        for right in &sets {
            all.push(Request::SetNoiseCycle(NoiseCycle {
                left: *left,
                right: *right,
            }));
        }
    }
    all
}

fn ambient_custom_values() -> Vec<Request> {
    let mut all = Vec::new();
    for raw in 0..=u8::MAX {
        for other in [0, 1, 4, 255] {
            for enabled in [false, true] {
                all.push(Request::SetAmbientCustom(AmbientCustom {
                    enabled,
                    left: raw,
                    right: other,
                    tone: raw,
                }));
            }
        }
    }
    all
}

/// Every change of a message with several settings, beside a state that is all known.
fn beside_values() -> Vec<Request> {
    let mut all: Vec<Change> = GalaxySwitch::ALL
        .into_iter()
        .flat_map(|s| [Change::Switch(s, false), Change::Switch(s, true)])
        .collect();
    all.extend([Change::TouchOn(false), Change::TouchOn(true)]);
    for request in touch_values().into_iter().chain(ambient_custom_values()) {
        if let Request::SetTouch(touch) = request {
            all.push(Change::Touch(touch));
        } else if let Request::SetAmbientCustom(custom) = request {
            all.push(Change::AmbientCustom(custom));
        }
    }
    all.into_iter()
        .map(|change| Request::SetBeside(change, Beside::all_known()))
        .collect()
}

/// Every value of one kind of request (all 256 raw values where the value is a byte).
fn values_of(kind: Kind) -> Vec<Request> {
    let bytes = |make: fn(u8) -> Request| (0..=u8::MAX).map(make).collect::<Vec<_>>();
    match kind {
        Kind::ExtendedStatus => vec![Request::ExtendedStatus],
        Kind::AllData => vec![Request::AllData],
        Kind::ManagerInfo => vec![Request::ManagerInfo],
        Kind::NoiseControl => [
            NoiseControl::Off,
            NoiseControl::NoiseReduction,
            NoiseControl::Ambient,
            NoiseControl::Adaptive,
        ]
        .into_iter()
        .chain((0..=u8::MAX).map(NoiseControl::Unknown))
        .map(Request::SetNoiseControl)
        .collect(),
        Kind::AmbientLevel => bytes(Request::SetAmbientLevel),
        Kind::AncLevel => bytes(Request::SetAncLevel),
        Kind::Eq => [
            GalaxyEq::Off,
            GalaxyEq::BassBoost,
            GalaxyEq::Soft,
            GalaxyEq::Dynamic,
            GalaxyEq::Clear,
            GalaxyEq::TrebleBoost,
            GalaxyEq::Custom,
        ]
        .into_iter()
        .chain((0..=u8::MAX).map(GalaxyEq::Unknown))
        .map(Request::SetEq)
        .collect(),
        Kind::TouchLock => bools(Request::SetTouchLock),
        Kind::Touch => touch_values(),
        Kind::NoiseCycle => noise_cycle_values(),
        Kind::DetectConversations => bools(Request::SetDetectConversations),
        Kind::ConversationTimeout => [
            ConversationTimeout::Seconds5,
            ConversationTimeout::Seconds10,
            ConversationTimeout::Seconds15,
        ]
        .into_iter()
        .chain((0..=u8::MAX).map(ConversationTimeout::Unknown))
        .map(Request::SetConversationTimeout)
        .collect(),
        Kind::StereoBalance => bytes(Request::SetStereoBalance),
        Kind::Sidetone => bools(Request::SetSidetone),
        Kind::OneEarbud => bools(Request::SetOneEarbud),
        Kind::OutsideDoubleTap => bools(Request::SetOutsideDoubleTap),
        Kind::AmbientCustom => ambient_custom_values(),
        Kind::LowLatency => bools(Request::SetLowLatency),
        Kind::Find => bools(Request::Find),
        Kind::Curve => (i8::MIN..=i8::MAX)
            .map(|gain| Request::SetCurve(GalaxyCurve([gain; CURVE_BANDS])))
            .collect(),
        Kind::Curves => vec![Request::Curves],
        Kind::Beside => beside_values(),
    }
}

/// Every value of every `Request` variant.
fn every_request() -> Vec<Request> {
    let all: Vec<Request> = KINDS.iter().flat_map(|k| values_of(*k)).collect();
    // `values_of` must hand back requests of the kind it was asked for.
    for k in KINDS {
        assert!(
            values_of(*k).iter().all(|r| kind_of(r) == *k),
            "{k:?} has a value of another kind"
        );
        assert!(!values_of(*k).is_empty(), "{k:?} has no values");
    }
    all
}

#[test]
fn guard_lists_do_not_overlap() {
    for sent in SENT_IDS {
        assert!(
            !NEVER_SENT_IDS.iter().any(|(d, _)| *d == sent.id),
            "{} ({:#04x}) is in both lists",
            sent.budslink,
            sent.id
        );
    }
    for other in OTHER_SENT_IDS {
        assert!(
            !NEVER_SENT_IDS.iter().any(|(d, _)| *d == other.id),
            "{} ({:#04x}) is in both lists",
            other.name,
            other.id
        );
        assert!(
            SENT_IDS.iter().all(|sent| sent.id != other.id),
            "{} ({:#04x}) is listed twice",
            other.name,
            other.id
        );
    }
    for (id, what) in OFFICIAL_SENT_IDS {
        assert!(!NEVER_SENT_IDS.iter().any(|(d, _)| *d == id), "{what}");
        assert!(SENT_IDS.iter().all(|sent| sent.id != id), "{what}");
        assert!(OTHER_SENT_IDS.iter().all(|sent| sent.id != id), "{what}");
    }
}

/// Every id on an allowlist.
fn listed_ids() -> std::collections::BTreeSet<u8> {
    SENT_IDS
        .iter()
        .map(|sent| sent.id)
        .chain(OTHER_SENT_IDS.iter().map(|other| other.id))
        .chain(OFFICIAL_SENT_IDS.iter().map(|(id, _)| *id))
        .collect()
}

// Every id we encode is one we deliberately send, and every deliberate id is produced.
#[test]
fn every_encoded_request_uses_an_allowed_id() {
    let mut seen = std::collections::BTreeSet::new();
    for m in &GALAXY_MODELS {
        for r in every_request() {
            if let Ok(frame) = r.frame(m) {
                assert!(
                    listed_ids().contains(&frame.id),
                    "{r:?} on {} encodes id {:#04x}, which is not in the allowlist",
                    m.name,
                    frame.id
                );
                seen.insert(frame.id);
            }
        }
    }
    assert_eq!(
        seen,
        listed_ids(),
        "the allowlist and the ids encoded differ"
    );
}

// The guard is in production code too: an id that is not listed cannot leave `frame()`.
#[test]
fn an_id_that_is_not_listed_is_refused() {
    for sent in SENT_IDS {
        assert_eq!(check_sent(sent.id), Ok(()), "{}", sent.budslink);
    }
    for other in OTHER_SENT_IDS {
        assert_eq!(check_sent(other.id), Ok(()), "{}", other.name);
    }
    for id in 0..=u8::MAX {
        if !listed_ids().contains(&id) {
            assert_eq!(check_sent(id), Err(MessageError::NotSent { id }));
        }
    }
}

// Independent of the allowlist: no encoded id is a command that must never be sent.
#[test]
fn no_encoded_request_uses_a_denied_id() {
    for m in &GALAXY_MODELS {
        for r in every_request() {
            let Ok(frame) = r.frame(m) else { continue };
            if let Some((_, name)) = NEVER_SENT_IDS.iter().find(|(id, _)| *id == frame.id) {
                panic!(
                    "{r:?} on {} encodes id {:#04x} = {name}, a command that must never be sent",
                    m.name, frame.id
                );
            }
        }
    }
}

/// The models the equalizer write is shown to work on.
// provenance: observed for the Buds2 and Buds4 Pro (galaxy/captures/*_equalizer.txt); derived-doc for
// the Buds2 Pro (Gadgetbridge 84e452b), the Buds3 Pro (two owners' reports) and the Buds4 (PairFree
// PROTOCOL.md:321-323, 0ebba78, from Samsung's plugin): docs/galaxy-id-audit.md, "0x86".
const EQ_MODELS: [GalaxyModelId; 12] = [
    // Samsung's own app alone (PairFree 67877f4, docs/samsung/PROTOCOL.md L271-L285, L330).
    GalaxyModelId::T1,
    // The first three since 2026-12-24: `send_gate::equalizer` names the owners.
    GalaxyModelId::BudsCore,
    GalaxyModelId::Buds3,
    GalaxyModelId::BudsFe,
    GalaxyModelId::Buds2,
    GalaxyModelId::Buds2Pro,
    GalaxyModelId::Buds3Pro,
    GalaxyModelId::Buds4,
    GalaxyModelId::Buds4Pro,
    GalaxyModelId::BudsPro,
    GalaxyModelId::BudsLive,
    GalaxyModelId::BudsPlus,
];

// The hotfix still holds on every model that has no two sources for the equalizer: no request
// reaches the wire, with any value.
#[test]
fn equalizer_requests_are_refused() {
    let mut refused = 0;
    for m in GALAXY_MODELS.iter().filter(|m| !EQ_MODELS.contains(&m.id)) {
        refused += 1;
        for r in values_of(Kind::Eq) {
            assert_eq!(
                r.frame(m),
                Err(MessageError::Disabled { what: "equalizer" }),
                "{r:?} must not encode on {}",
                m.name
            );
        }
    }
    assert_eq!(refused, 2);
}

// provenance: derived-doc, the projects that write the equalizer to each of the three models nobody is known to have tried
// it on, every line opened again on 2026-12-25. BudsLink is not one of them (its number, 0x56, put the owner's Buds Pro into
// the RF test mode).
// - tommie/pygalaxybuds 2ba710a, for the Buds Pro alone: requests.py L23-L24 (0x86, one unsigned byte), device.py L11-L17
//   (0 normal, 1 bass boost, 2 soft, 3 dynamic, 4 clear, 5 treble boost), L122-L131 (waits for 0x42 that names 0x86).
// - Gadgetbridge a0948ee, Buds Pro and Buds Live: GalaxyBudsProtocol.java L80 (0x86), L436-L437 (one byte on the framing of
//   L541-L545), devicesettings_galaxy_buds_pro.xml L120-L123, devicesettings_galaxy_buds_live.xml L14-L15, arrays.xml
//   L3258-L3274 (0 to 5, the same names).
// - JojiiOfficial/GalaxyBuds-rs e9e6492, Buds Live and Buds+: ids.rs L7 (134), simple.rs L47-L49 (one byte), bud_property.rs
//   L158-L168 (0 to 5, the same names).
// - GalaxyBudsClient b5906c4, all three: SppMessageEnums.cs L164 (134), SetEqualizerEncoder.cs L33.
#[test]
fn the_three_untried_equalizers_are_what_their_sources_send() {
    use GalaxyModelId::{BudsLive, BudsPlus, BudsPro};
    let sources: [(&str, u8, &[GalaxyModelId]); 4] = [
        ("pygalaxybuds", 0x86, &[BudsPro]),
        ("Gadgetbridge", 0x86, &[BudsPro, BudsLive]),
        ("GalaxyBuds-rs", 134, &[BudsLive, BudsPlus]),
        ("GalaxyBudsClient", 134, &[BudsPro, BudsLive, BudsPlus]),
    ];
    let presets = [
        (GalaxyEq::Off, 0),
        (GalaxyEq::BassBoost, 1),
        (GalaxyEq::Soft, 2),
        (GalaxyEq::Dynamic, 3),
        (GalaxyEq::Clear, 4),
        (GalaxyEq::TrebleBoost, 5),
    ];
    for (source, id, models) in sources {
        for on in models {
            for (preset, byte) in presets {
                let request = Request::SetEq(preset);
                let frame = request.frame(model(*on)).unwrap();
                assert_eq!(
                    (frame.id, frame.payload),
                    (id, vec![byte]),
                    "{source} {on:?}"
                );
                assert!(request.acknowledged_by(model(*on), id, &[byte]), "{on:?}");
            }
        }
    }
}

// The owner's rule of 2026-12-25 (docs/engineering-rules.md, H2): an entry with neither an official source nor two separate
// ones fails, and so does one of these models without an entry.
#[test]
fn an_untried_equalizer_names_what_it_rests_on() {
    for (id, basis) in &super::send_gate::EQUALIZER_BASIS {
        assert_eq!(basis.lacks(0x86), None, "{id:?}");
        assert!(basis.lacks(0x56).is_some(), "{id:?}");
        assert!(super::not_tried(*id).contains(&"equalizer"), "{id:?}");
    }
    for m in &GALAXY_MODELS {
        assert_eq!(
            super::not_tried(m.id).contains(&"equalizer"),
            super::send_gate::EQUALIZER_BASIS
                .iter()
                .any(|(id, _)| *id == m.id),
            "{}",
            m.name
        );
    }
}

// provenance: derived-doc, GalaxyBudsClient SetEqualizerEncoder.cs:17-36 (9896f5e): one byte, 0 off,
// else the preset number plus one; the captures below show the same bytes. Rule A3: an Unknown(raw)
// is never written. 0x56, the RF test command, is never the id.
#[test]
fn the_equalizer_is_0x86_and_one_byte_where_it_is_sent() {
    for id in EQ_MODELS {
        let m = model(id);
        for (eq, byte) in [
            (GalaxyEq::Off, 0),
            (GalaxyEq::BassBoost, 1),
            (GalaxyEq::Soft, 2),
            (GalaxyEq::Dynamic, 3),
            (GalaxyEq::Clear, 4),
            (GalaxyEq::TrebleBoost, 5),
        ] {
            assert_eq!(
                Request::SetEq(eq).frame(m),
                Ok(Frame {
                    id: 0x86,
                    payload: vec![byte]
                }),
                "{eq:?} on {}",
                m.name
            );
        }
        // 6 is the custom curve on the Buds4 family; we do not write it.
        for raw in [6, 7, 9, 255] {
            assert_eq!(
                Request::SetEq(GalaxyEq::Unknown(raw)).frame(m),
                Err(MessageError::Unknown {
                    what: "equalizer",
                    raw
                }),
                "{}",
                m.name
            );
        }
    }
}

// No request, on any model, is 0x56, and only equalizer requests are 0x86.
#[test]
fn the_rf_test_id_is_never_encoded_and_0x86_is_only_the_equalizer() {
    for m in &GALAXY_MODELS {
        for r in every_request() {
            let Ok(frame) = r.frame(m) else { continue };
            assert_ne!(frame.id, 0x56, "{r:?} on {}", m.name);
            assert_eq!(
                frame.id == 0x86,
                kind_of(&r) == Kind::Eq,
                "{r:?} on {}",
                m.name
            );
        }
    }
    assert!(NEVER_SENT_IDS.iter().any(|(id, _)| *id == 0x56));
}

// provenance: observed, by another project on real earbuds (each file's header has the source): the
// app sent bass boost, soft, dynamic, clear, treble boost and off, and the earbuds acknowledged
// each with its number. Our frames are the bytes that were sent, and each answer confirms its own
// request and no other.
#[test]
fn the_observed_equalizer_writes_are_ours_and_their_answers_confirm_them() {
    let order = [
        GalaxyEq::BassBoost,
        GalaxyEq::Soft,
        GalaxyEq::Dynamic,
        GalaxyEq::Clear,
        GalaxyEq::TrebleBoost,
        GalaxyEq::Off,
    ];
    for (id, capture) in [
        (
            GalaxyModelId::Buds2,
            include_str!("../captures/buds2_equalizer.txt"),
        ),
        (
            GalaxyModelId::Buds4Pro,
            include_str!("../captures/buds4_pro_equalizer.txt"),
        ),
    ] {
        let m = model(id);
        let side = |dir: &str| -> Vec<Vec<u8>> {
            capture
                .lines()
                .filter(|line| !line.starts_with('#'))
                .filter_map(|line| line.split_once(' ').unwrap().1.split_once(' '))
                .filter(|(d, _)| *d == dir)
                .map(|(_, bytes)| hex(bytes))
                .collect()
        };
        let (sent, answers) = (side("out"), side("in"));
        assert_eq!((sent.len(), answers.len()), (6, 6), "{}", m.name);
        for (i, eq) in order.into_iter().enumerate() {
            let frame = Request::SetEq(eq).frame(m).unwrap();
            assert_eq!(encode(Framing::Standard, &frame).unwrap(), sent[i]);
            for (j, answer) in answers.iter().enumerate() {
                let ack = decode_frame(Framing::Standard, answer).unwrap();
                assert_eq!(ack.id, 0x42);
                let (named, value) = ack.payload.split_first().unwrap();
                assert_eq!(
                    Request::SetEq(eq).acknowledged_by(m, *named, value),
                    i == j,
                    "{eq:?}, answer {j}, {}",
                    m.name
                );
            }
        }
    }
}

// Rule H5: an acknowledgement with no value, of another id, or on a model we send nothing to is not a
// confirmation.
#[test]
fn only_an_equalizer_acknowledgement_with_the_value_confirms() {
    let soft = Request::SetEq(GalaxyEq::Soft);
    let buds2 = model(GalaxyModelId::Buds2);
    // provenance: observed, galaxy/captures/buds2_equalizer.txt (`42 86 02`)
    assert!(soft.acknowledged_by(buds2, 0x86, &[2]));
    assert!(!soft.acknowledged_by(buds2, 0x86, &[]));
    assert!(!soft.acknowledged_by(buds2, 0x86, &[0]));
    assert!(!soft.acknowledged_by(buds2, 0x78, &[2]));
    // Nothing is sent to the first Buds, so no answer confirms anything there.
    assert!(!soft.acknowledged_by(model(GalaxyModelId::Buds), 0x86, &[2]));
}

// Wire safety, rule "every id we send needs two independent sources": every allowlisted id names a
// second source that agrees with BudsLink on the value. The sources are data in `SENT_IDS`, so
// this fails for an entry added on BudsLink's word alone (which is how 0x56 got through).
#[test]
fn every_sent_id_has_a_second_source_that_agrees() {
    use crate::wire::Source;
    for sent in SENT_IDS {
        assert!(
            matches!(
                sent.second,
                Source::GalaxyBudsClient { .. } | Source::Observed { .. }
            ),
            "{} ({:#04x}): a Galaxy id's second source is GalaxyBudsClient or a capture",
            sent.budslink,
            sent.id
        );
        assert!(
            sent.second.agrees(sent.id, None),
            "{} ({:#04x}): {} does not give the same value",
            sent.budslink,
            sent.id,
            sent.second.label()
        );
        assert!(
            !sent.budslink.is_empty(),
            "{:#04x} has no BudsLink name",
            sent.id
        );
    }
    // Ids are listed once.
    let mut ids: Vec<u8> = SENT_IDS.iter().map(|s| s.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), SENT_IDS.len());
}

// Wire safety for an id BudsLink does not have: two other sources name the same value, one of
// them GalaxyBudsClient or a capture and the other of a different kind (so not the same source
// twice), and the entry says why sending it is safe.
#[test]
fn every_id_outside_budslink_has_two_other_sources_that_agree() {
    use crate::wire::Source;
    for other in OTHER_SENT_IDS {
        let label = format!("{} ({:#04x})", other.name, other.id);
        assert!(
            matches!(
                other.second,
                Source::GalaxyBudsClient { .. } | Source::Observed { .. }
            ),
            "{label}: the second source is GalaxyBudsClient or a capture"
        );
        assert!(other.second.agrees(other.id, None), "{label}: second");
        assert_ne!(
            std::mem::discriminant(&other.second),
            std::mem::discriminant(&other.third),
            "{label}: the third source is the same kind as the second"
        );
        assert!(
            other.third.agrees(other.id, None) || other.third.agrees_id(u16::from(other.id)),
            "{label}: {} does not give the same value",
            other.third.label()
        );
        assert!(!other.name.is_empty() && !other.why.is_empty(), "{label}");
    }
}

// The second source's own value is not on the denylist under a different name: a source that
// calls the id a test, reset or power command would be a disagreement, not a second source.
#[test]
fn second_sources_never_name_a_denied_command() {
    for sent in SENT_IDS {
        let denied = NEVER_SENT_IDS.iter().find(|(id, _)| *id == sent.id);
        assert!(
            denied.is_none(),
            "{} ({:#04x}) is denied",
            sent.budslink,
            sent.id
        );
    }
    for other in OTHER_SENT_IDS {
        assert!(
            NEVER_SENT_IDS.iter().all(|(id, _)| *id != other.id),
            "{} ({:#04x}) is denied",
            other.name,
            other.id
        );
    }
}

// The on/off forms of noise control (0x80 ambient sound, 0x98 noise cancelling) are on the send
// list with BudsLink's names, a second source that agrees, and not on the never-send list, by
// their own values (derived-upstream: galaxyBudsConfig.js:93 and :105, c7d169b; second source:
// PairFree data/samsung/messages.json:37 and :56, 46e760b).
#[test]
fn the_on_off_noise_ids_are_sent_ids_and_not_denied() {
    for (id, budslink, value) in [
        (0x80, "SET_AMBIENT_MODE", 128),
        (0x98, "SET_NOISE_REDUCTION", 152),
    ] {
        let sent = SENT_IDS
            .iter()
            .find(|sent| sent.id == id)
            .unwrap_or_else(|| panic!("{id:#04x} is not on the send list"));
        assert_eq!(sent.budslink, budslink);
        assert_eq!(
            sent.second,
            crate::wire::Source::GalaxyBudsClient {
                name: budslink,
                value
            }
        );
        assert!(sent.second.agrees(id, None));
        assert!(NEVER_SENT_IDS.iter().all(|(denied, _)| *denied != id));
        assert!(OTHER_SENT_IDS.iter().all(|other| other.id != id));
    }
}

// observed: Galaxy Buds Pro, 2026-12-05 (`buds_pro_writes_observed.txt`): SET 78 02, answer 42 78 02.
// The other layouts: GalaxyBudsClient AcknowledgementDecoder.cs, da9da2783f865b97c560e78c5153bc0228c72674
// (custom ambient sound carries two more bytes; the stereo balance has no value there).
#[test]
fn an_acknowledgement_names_the_setting_and_its_value() {
    let model = GALAXY_MODELS
        .iter()
        .find(|m| m.id == GalaxyModelId::BudsPro)
        .unwrap();
    let ambient = Request::SetNoiseControl(NoiseControl::Ambient);
    assert!(ambient.acknowledged_by(model, 0x78, &[2]));
    assert!(!ambient.acknowledged_by(model, 0x78, &[1]));
    assert!(!ambient.acknowledged_by(model, 0x78, &[]));
    assert!(!ambient.acknowledged_by(model, 0x84, &[2]));
    let custom = Request::SetAmbientCustom(AmbientCustom {
        enabled: true,
        left: 1,
        right: 2,
        tone: 3,
    });
    assert!(custom.acknowledged_by(model, 0x82, &[1, 1, 2, 3, 0, 0]));
    assert!(!custom.acknowledged_by(model, 0x82, &[1, 1, 2]));
    assert!(!Request::SetStereoBalance(16).acknowledged_by(model, 0x8f, &[16]));
    assert!(!Request::ExtendedStatus.acknowledged_by(model, 0x61, &[]));
}

// derived-doc: GalaxyBudsClient `DebugGetAllDataDecoder.cs` (`VersionDataToString`, the branch for
// Buds+ to Buds Core: start index 2, three bytes) and `Model/Constants.cs` (`BuildPrefix`), commit
// 591e7243a676065677c948d85ba343ebeaeeb2a6, read 2026-12-09. Byte 2 bit 0 = 1 -> "U"; byte 3 =
// 0x60 -> year table [6] = "U", month table [0] = "A"; byte 4 = 1 -> release "1". GBC writes "XX"
// and "0A" itself. Payload: message version, hardware revision, the three version bytes, touch
// firmware, then two addresses (fictional here) and sensor data. Not hardware-verified.
const ALL_DATA_PRO: [u8; 18] = [
    0x01, 0x11, 0x01, 0x60, 0x01, 0x07, 2, 0, 0, 0, 0, 1, 2, 0, 0, 0, 0, 2,
];

fn all_data(payload: &[u8]) -> Frame {
    Frame {
        id: 0x26,
        payload: payload.to_vec(),
    }
}

#[test]
fn all_data_request_is_the_empty_0x26_frame() {
    assert_eq!(
        Request::AllData.frame(pro()),
        Ok(Frame {
            id: 0x26,
            payload: Vec::new()
        })
    );
}

// Only models whose reply we decode are asked: the first Buds use another layout and Buds3 and
// later send an ASCII string (GBC `VersionDataToString`), neither ported.
#[test]
fn all_data_is_asked_only_where_its_reply_is_decoded() {
    use GalaxyModelId as M;
    for m in &GALAXY_MODELS {
        let decoded = match m.id {
            M::BudsPlus
            | M::BudsLive
            | M::BudsPro
            | M::Buds2
            | M::Buds2Pro
            | M::BudsFe
            | M::BudsCore => true,
            M::Buds | M::Buds3 | M::Buds3Pro | M::Buds3Fe | M::Buds4 | M::Buds4Pro | M::T1 => false,
        };
        let frame = Request::AllData.frame(m);
        assert_eq!(frame.is_ok(), decoded, "{}: {frame:?}", m.name);
    }
}

#[test]
fn all_data_reply_gives_the_firmware_version() {
    assert_eq!(
        decode(&all_data(&ALL_DATA_PRO), pro()),
        Ok(Message::FirmwareRead("R190XXU0AUA1".to_owned()))
    );
    // byte 2 bit 0 = 0 -> "E"; year 0xB -> "Z", month 0xB -> "L"; release 35 -> "Z"
    let mut p = ALL_DATA_PRO;
    p[2] = 0x00;
    p[3] = 0xBB;
    p[4] = 35;
    assert_eq!(
        decode(&all_data(&p), model(GalaxyModelId::Buds2)),
        Ok(Message::FirmwareRead("R177XXE0AZLZ".to_owned()))
    );
}

// The tables have 12 years, 12 months and 36 releases: a value past them is an error, never a
// guessed letter.
#[test]
fn all_data_reply_outside_the_tables_is_refused() {
    for (at, raw) in [(3, 0xC0), (3, 0x0C), (4, 36)] {
        let mut p = ALL_DATA_PRO;
        p[at] = raw;
        assert!(
            matches!(
                decode(&all_data(&p), pro()),
                Err(MessageError::OutOfRange { .. })
            ),
            "byte {at} = {raw:#04x}"
        );
    }
}

#[test]
fn short_all_data_reply_is_too_short() {
    assert_eq!(
        decode(&all_data(&ALL_DATA_PRO[..4]), pro()),
        Err(MessageError::TooShort { id: 0x26, len: 4 })
    );
}

// A model whose reply is not ported keeps only the id and length.
#[test]
fn all_data_reply_of_another_model_is_unknown() {
    assert_eq!(
        decode(&all_data(&ALL_DATA_PRO), model(GalaxyModelId::Buds3Pro)),
        Ok(Message::Unknown { id: 0x26, len: 18 })
    );
}
