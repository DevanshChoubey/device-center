//! Tests for the Galaxy Buds Pro messages.

use super::super::frame::{Framing, decode_frame, encode};
use super::super::models::{GALAXY_MODELS, GalaxyModelId, Layout};
use super::*;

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
        },
        right: CycleSet {
            off: false,
            ambient: true,
            anc: true,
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
            wear: Wear {
                left: WearState::Wearing,
                right: WearState::Wearing
            },
            case: 40,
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
    assert_eq!(m(&one(0x42, 0x78)), Ok(Message::Ack { id: 0x78 }));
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

// derived-upstream: the Pro branch only is ported (galaxyBudsSocket.js:526-690); every other
// layout in the model table (galaxyBudsConfig.js model list, c7d169b) must refuse.
#[test]
fn extended_status_on_other_layouts_is_not_ported() {
    let f = decode_hex(PRO_STATUS);
    let others: Vec<_> = GALAXY_MODELS
        .iter()
        .filter(|m| m.layout != Layout::Pro)
        .collect();
    for layout in [
        Layout::Legacy,
        Layout::Plus,
        Layout::Live,
        Layout::Buds2,
        Layout::Buds2Pro,
        Layout::Other,
    ] {
        assert!(others.iter().any(|m| m.layout == layout), "{layout:?}");
    }
    for m in others {
        assert_eq!(
            decode(&f, m),
            Err(MessageError::LayoutNotPorted { layout: m.layout }),
            "{}",
            m.name
        );
        let status = Frame {
            id: 0x60,
            payload: vec![0, 1, 2, 0, 0, 0x11, 3, 0],
        };
        assert_eq!(
            decode(&status, m),
            Err(MessageError::LayoutNotPorted { layout: m.layout }),
            "{}",
            m.name
        );
    }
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
    };
    let cases: Vec<(Request, &str)> = vec![
        (Request::SetAmbientLevel(3), "fd 04 00 84 03 3f e7 dd"),
        (Request::SetAncLevel(0), "fd 04 00 83 00 cb 4e dd"),
        // No SetEq case: equalizer writes are turned off (see `equalizer_requests_are_refused`).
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
        (
            Request::SetNoiseCycle(NoiseCycle {
                left: set(true, false, true),
                right: set(false, true, true),
            }),
            "fd 09 00 79 01 00 01 00 01 01 a9 bf dd",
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
    // An equalizer request is refused before its value is looked at.
    assert_eq!(
        err(Request::SetEq(GalaxyEq::Unknown(9))),
        MessageError::Disabled { what: "equalizer" }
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
    // The original Buds has none of the Pro's settings.
    let buds = model(GalaxyModelId::Buds);
    for r in [
        Request::SetNoiseControl(NoiseControl::Off),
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
// newer encoding is not ported), c7d169b; `noiseTouchAndHoldNewVersion` per deviceConfigs.
#[test]
fn newer_touch_and_hold_models_do_not_get_the_legacy_cycle() {
    let cycle = CycleSet {
        off: true,
        ambient: true,
        anc: true,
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
        assert!(
            matches!(req.frame(m), Err(MessageError::NotPorted { .. })),
            "{}",
            m.name
        );
    }
}

// Rule A4: ring and find-my-buds are sensitive and have no request. The match below is
// exhaustive, so a new variant fails to compile until it is listed here.
#[test]
fn no_ring_request_exists() {
    let samples = [
        Request::ExtendedStatus,
        Request::ManagerInfo,
        Request::SetNoiseControl(NoiseControl::Off),
        Request::SetAmbientLevel(0),
        Request::SetAncLevel(0),
        Request::SetTouchLock(false),
        Request::SetTouch(TouchAndHold { left: 0, right: 0 }),
        Request::SetNoiseCycle(NoiseCycle {
            left: CycleSet {
                off: true,
                ambient: false,
                anc: false,
            },
            right: CycleSet {
                off: true,
                ambient: false,
                anc: false,
            },
        }),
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
        | Request::SetAmbientCustom(_) => true,
    };
    for r in &samples {
        assert!(listed(r));
        let id = r.frame(pro()).unwrap().id;
        assert!(![0xA0, 0xA1, 0xA6].contains(&id), "{r:?}");
    }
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
            MessageError::LayoutNotPorted {
                layout: Layout::Pro,
            },
            "status layout Pro is not ported yet",
        ),
        (
            MessageError::NotAscii,
            "firmware version is not printable ASCII",
        ),
        (MessageError::Frame(FrameError::TooShort), "frame too short"),
    ];
    for (error, text) in cases {
        assert_eq!(error.to_string(), text);
    }
}

// ---- wire guard (galaxy-rf-hotfix) ------------------------------------------------------------
//
// Incident: v0.1.3 sent `EQUALIZER = 0x56` for an EQ preset. 0x56 (86) is Samsung's RF test-mode
// command (`RFTESTMODE = 86`, `TWU_AT_CMD_ID_RF_TEST`); the real equalizer id is 0x86 (134).
// BudsLink has the same wrong id. These tests encode every `Request` value and pin the ids that
// may reach the wire.

/// Message ids we deliberately send, each with its BudsLink name (`GalaxyBudsMsgIds`,
/// `galaxyBudsConfig.js:82-112`, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5).
// derived-upstream: galaxyBudsConfig.js GalaxyBudsMsgIds + the `_sendPacket` calls in
// galaxyBudsSocket.js, c7d169b. Cross-checked by hand against GalaxyBudsClient's `MsgIds`
// (derived-doc, see the denylist below).
const SENT_ID_ALLOWLIST: [(u8, &str); 15] = [
    (0x61, "EXTENDED_STATUS_UPDATED"),
    (0x88, "MANAGER_INFO"),
    (0x78, "NOISE_CONTROLS"),
    (0x84, "AMBIENT_VOLUME"),
    (0x83, "NOISE_REDUCTION_LEVEL"),
    (0x90, "LOCK_TOUCHPAD"),
    (0x92, "SET_TOUCHPAD_OPTION"),
    (0x79, "SET_TOUCH_AND_HOLD_NOISE_CONTROLS"),
    (0x7A, "SET_DETECT_CONVERSATIONS"),
    (0x7B, "SET_DETECT_CONVERSATIONS_DURATION"),
    (0x8F, "SET_HEARING_ENHANCEMENTS (stereo balance)"),
    (0x8B, "SET_SIDETONE"),
    (0x6F, "SET_ANC_WITH_ONE_EARBUD"),
    (0x95, "OUTSIDE_DOUBLE_TAP"),
    (0x82, "CUSTOMIZE_AMBIENT_SOUND"),
];

/// Message ids that must never be sent: test, power, reset, factory, debug, log, firmware-update,
/// find-my-earbuds and similar. Values and names are copied exactly.
// derived-doc: timschneeb/GalaxyBudsClient, `GalaxyBudsClient/Message/SppMessageEnums.cs`
// (`MsgIds`, decimal values written here in hex) and `GalaxyBudsClient/Message/HiddenCmds.cs`
// (`HiddenCmds.Commands`), commit da9da2783f865b97c560e78c5153bc0228c72674, read 2026-12-01.
const SENT_ID_DENYLIST: &[(u8, &str)] = &[
    (15, "HOT_COMMAND_MANAGE"),
    (16, "SET_MODE_CHANGE"),
    (18, "HIDDEN_CMD_MODE"),
    (19, "HIDDEN_CMD_DATA"),
    (21, "HIDDEN_FACTORYINFO_MODE1"),
    (22, "HIDDEN_FACTORYINFO_MODE2"),
    (23, "HIDDEN_FACTORYINFO_MODE3"),
    (32, "SET_DEBUG_MODE"),
    (33, "DEBUG_MODE_LOG"),
    (34, "DEBUG_SKU"),
    (36, "DEBUG_GET_VERSION"),
    (38, "DEBUG_GET_ALL_DATA"),
    (39, "UNKNOWN_39"), // upstream comment: Buds+ disconnects device
    (40, "DEBUG_BUILD_INFO"),
    (41, "DEBUG_SERIAL_NUMBER"),
    (42, "ACC_SENSOR_LOGGING"),
    (48, "LOG_COREDUMP_COMMIT_SUICIDE"),
    (49, "LOG_COREDUMP_DATA_SIZE"),
    (50, "LOG_COREDUMP_DATA"),
    (51, "LOG_COREDUMP_COMPLETE"),
    (52, "LOG_TRACE_START"),
    (53, "LOG_TRACE_DATA"),
    (54, "LOG_TRACE_COMPLETE"),
    (55, "LOG_TRACE_ROLE_SWITCH"),
    (56, "LOG_COREDUMP_DATA_DONE"),
    (57, "LOG_TRACE_DATA_DONE"),
    (58, "LOG_SESSION_OPEN"),
    (59, "LOG_SESSION_CLOSE"),
    (60, "LOG_GET_CONFIG"),
    (61, "LOG_SET_CONFIG"),
    (67, "WRITE_PROPERTY"),
    (74, "AGING_TEST_REPORT"),
    (75, "ACT_TEST_CMD"),
    (80, "RESET"),
    (82, "REBOOT"),
    (83, "POWEROFF"),
    (86, "RFTESTMODE"),
    (100, "SET_HOT_COMMAND"),
    (114, "PAIRING_MODE"),
    (141, "TAP_TEST_MODE"),
    (160, "FIND_MY_EARBUDS_START"),
    (161, "FIND_MY_EARBUDS_STOP"),
    (166, "FIND_MY_EARBUDS_ON_WEARING_START"),
    (170, "COUPLING_HELPER_WRITE"),
    (171, "SELF_TEST"),
    (172, "SET_FMM_CONFIG"),
    (176, "FOTA_V1_SESSION"),
    (177, "FOTA_V1_CONTROL"),
    (178, "FOTA_V1_DOWNLOAD_DATA"),
    (179, "FOTA_V1_UPDATED"),
    (180, "FOTA_DEVICE_INFO_SW_VERSION"),
    (181, "FOTA_BACKGROUND_NEED"),
    (182, "FOTA_BACKGROUND_READY"),
    (183, "FOTA_CHANGE_HALL_IC_STATUS"),
    (185, "FOTA_RESULT"),
    (186, "FOTA_EMERGENCY"),
    (187, "FOTA_OPEN"),
    (188, "FOTA_CONTROL"),
    (189, "FOTA_DOWNLOAD_DATA"),
    (190, "FOTA_UPDATE"),
    (207, "RESET_BATTERY_SOC_CYCLE"),
    (241, "DEBUG_ERROR_CODE"),
    (242, "DEBUG_EVENT"),
    // `HiddenCmds.Commands` ids that fit in one byte. They travel inside HIDDEN_CMD_DATA, not as
    // SPP message ids, but a frame must not carry them as an id either.
    (0x4A, "TWU_AT_CMD_ID_SLEEP_MODE_SET"),
    (0x55, "TWU_AT_CMD_ID_FACTORY_RESET"),
    (0x56, "TWU_AT_CMD_ID_RF_TEST"),
    (0x5B, "TWU_AT_CMD_ID_POWER_OFF"),
    (0x5C, "TWU_AT_CMD_ID_SHIP_MODE_SET"),
    (0x74, "TWU_AT_CMD_ID_PGM_LOG"),
    (0x75, "TWU_AT_CMD_ID_POWER_OFF_TIMER_THREE_MIN"),
    (0xCB, "TWU_AT_CMD_ID_POWER_OFF_TIMER"),
    (0xFF, "TWU_AT_CMD_ID_BT_RF_TEST"),
];

/// Compile-time check for [`every_request`]: a new `Request` variant fails to compile here until
/// it is listed (and so enumerated above).
fn is_listed(r: &Request) -> bool {
    match r {
        Request::ExtendedStatus
        | Request::ManagerInfo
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
        | Request::SetAmbientCustom(_) => true,
    }
}

/// Every value of every `Request` variant. The match makes a new variant fail to compile until
/// it is enumerated here.
fn every_request() -> Vec<Request> {
    let noise = [
        NoiseControl::Off,
        NoiseControl::NoiseReduction,
        NoiseControl::Ambient,
        NoiseControl::Adaptive,
    ];
    let eqs = [
        GalaxyEq::Off,
        GalaxyEq::BassBoost,
        GalaxyEq::Soft,
        GalaxyEq::Dynamic,
        GalaxyEq::Clear,
        GalaxyEq::TrebleBoost,
    ];
    let timeouts = [
        ConversationTimeout::Seconds5,
        ConversationTimeout::Seconds10,
        ConversationTimeout::Seconds15,
    ];
    let sets: Vec<CycleSet> = (0..8u8)
        .map(|n| CycleSet {
            off: n & 1 != 0,
            ambient: n & 2 != 0,
            anc: n & 4 != 0,
        })
        .collect();
    let mut all = vec![Request::ExtendedStatus, Request::ManagerInfo];
    all.extend(noise.iter().map(|m| Request::SetNoiseControl(*m)));
    all.push(Request::SetNoiseControl(NoiseControl::Unknown(9)));
    all.extend(eqs.iter().map(|e| Request::SetEq(*e)));
    all.push(Request::SetEq(GalaxyEq::Unknown(9)));
    all.extend(timeouts.iter().map(|t| Request::SetConversationTimeout(*t)));
    all.push(Request::SetConversationTimeout(
        ConversationTimeout::Unknown(9),
    ));
    for raw in 0..=u8::MAX {
        all.push(Request::SetAmbientLevel(raw));
        all.push(Request::SetAncLevel(raw));
        all.push(Request::SetStereoBalance(raw));
        for other in [0, 1, 4, 255] {
            all.push(Request::SetTouch(TouchAndHold {
                left: raw,
                right: other,
            }));
            all.push(Request::SetTouch(TouchAndHold {
                left: other,
                right: raw,
            }));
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
    for on in [false, true] {
        all.push(Request::SetTouchLock(on));
        all.push(Request::SetDetectConversations(on));
        all.push(Request::SetSidetone(on));
        all.push(Request::SetOneEarbud(on));
        all.push(Request::SetOutsideDoubleTap(on));
    }
    for left in &sets {
        for right in &sets {
            all.push(Request::SetNoiseCycle(NoiseCycle {
                left: *left,
                right: *right,
            }));
        }
    }
    for r in &all {
        assert!(is_listed(r));
    }
    all
}

#[test]
fn guard_lists_do_not_overlap() {
    for (id, name) in SENT_ID_ALLOWLIST {
        assert!(
            !SENT_ID_DENYLIST.iter().any(|(d, _)| *d == id),
            "{name} ({id:#04x}) is in both lists"
        );
    }
}

// Every id we encode is one we deliberately send, and every deliberate id is produced.
#[test]
fn every_encoded_request_uses_an_allowed_id() {
    let mut seen = std::collections::BTreeSet::new();
    for m in &GALAXY_MODELS {
        for r in every_request() {
            if let Ok(frame) = r.frame(m) {
                assert!(
                    SENT_ID_ALLOWLIST.iter().any(|(id, _)| *id == frame.id),
                    "{r:?} on {} encodes id {:#04x}, which is not in the allowlist",
                    m.name,
                    frame.id
                );
                seen.insert(frame.id);
            }
        }
    }
    let listed: std::collections::BTreeSet<u8> =
        SENT_ID_ALLOWLIST.iter().map(|(id, _)| *id).collect();
    assert_eq!(seen, listed, "the allowlist and the ids encoded differ");
}

// Independent of the allowlist: no encoded id is a command that must never be sent.
#[test]
fn no_encoded_request_uses_a_denied_id() {
    for m in &GALAXY_MODELS {
        for r in every_request() {
            if let Ok(frame) = r.frame(m) {
                if let Some((_, name)) = SENT_ID_DENYLIST.iter().find(|(id, _)| *id == frame.id) {
                    panic!(
                        "{r:?} on {} encodes id {:#04x} = {name}, a command that must never be sent",
                        m.name, frame.id
                    );
                }
            }
        }
    }
}

// The hotfix: no equalizer request reaches the wire, on any model, with any value.
#[test]
fn equalizer_requests_are_refused() {
    for m in &GALAXY_MODELS {
        for r in every_request() {
            if matches!(r, Request::SetEq(_)) {
                assert!(
                    r.frame(m).is_err(),
                    "{r:?} must not encode on {} (EQ writes are turned off)",
                    m.name
                );
            }
        }
    }
}
