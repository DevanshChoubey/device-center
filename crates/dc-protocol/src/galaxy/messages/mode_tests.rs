//! Tests for the requests on every Galaxy model: the noise control wire forms (0x78, 0x80,
//! 0x98), the acknowledgement rules, and the settings refused where the sources disagree.
//!
//! Sources of the expected values: BudsLink `galaxyBudsSocket.js:703-900` and
//! `galaxyBudsDevice.js:877-882` (which form a model gets), `deviceConfigs/*.js` (c7d169b);
//! PairFree (46e760b) `data/samsung/devices.json` and `docs/samsung/PROTOCOL.md` for the
//! disagreements listed in `send_gate.rs`. Each frame's CRC was computed by a separate script
//! (CRC-16/XMODEM over the id and payload, checked first against the observed
//! `fd 04 00 78 01 d1 91 dd`). Nothing here has been run against a device.

use super::*;
use crate::galaxy::frame::{Framing, encode};
use crate::galaxy::models::{GALAXY_MODELS, GalaxyModelId as M};

fn model(id: M) -> &'static GalaxyModel {
    GALAXY_MODELS.iter().find(|m| m.id == id).unwrap()
}

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

#[derive(Debug)]
enum Want {
    Frame(u8, &'static [u8]),
    NotPorted,
    NotOnModel,
    OutOfRange(u8),
    Unknown(u8),
}
use Want::{Frame as Sent, NotOnModel, NotPorted, OutOfRange, Unknown};

#[expect(
    clippy::needless_pass_by_value,
    reason = "call sites build the request and the wanted outcome inline"
)]
fn expect(id: M, request: Request, want: Want) {
    let got = request.frame(model(id));
    let matched = match (&want, &got) {
        (Want::Frame(wid, payload), Ok(f)) => f.id == *wid && f.payload == *payload,
        (Want::NotPorted, Err(MessageError::NotPorted { .. }))
        | (Want::NotOnModel, Err(MessageError::NotOnModel { .. })) => true,
        (Want::OutOfRange(r), Err(MessageError::OutOfRange { raw, .. }))
        | (Want::Unknown(r), Err(MessageError::Unknown { raw, .. })) => raw == r,
        _ => false,
    };
    assert!(matched, "{id:?} {request:?}: wanted {want:?}, got {got:?}");
}

fn mode(m: NoiseControl) -> Request {
    Request::SetNoiseControl(m)
}

const OFF: NoiseControl = NoiseControl::Off;
const NC: NoiseControl = NoiseControl::NoiseReduction;
const AMBIENT: NoiseControl = NoiseControl::Ambient;
const ADAPTIVE: NoiseControl = NoiseControl::Adaptive;

// ---- noise control: which wire form a model gets ----------------------------------------------

#[test]
fn buds_and_buds_plus_set_ambient_sound_with_0x80() {
    for id in [M::Buds, M::BudsPlus] {
        expect(id, mode(OFF), Sent(0x80, &[0]));
        expect(id, mode(AMBIENT), Sent(0x80, &[1]));
        // Noise cancelling and adaptive do not exist on these models.
        expect(id, mode(NC), NotOnModel);
        expect(id, mode(ADAPTIVE), NotOnModel);
        expect(id, mode(NoiseControl::Unknown(9)), Unknown(9));
    }
}

#[test]
fn buds_live_sets_noise_cancelling_with_0x98() {
    expect(M::BudsLive, mode(OFF), Sent(0x98, &[0]));
    expect(M::BudsLive, mode(NC), Sent(0x98, &[1]));
    expect(M::BudsLive, mode(AMBIENT), NotOnModel);
    expect(M::BudsLive, mode(ADAPTIVE), NotOnModel);
    expect(M::BudsLive, mode(NoiseControl::Unknown(9)), Unknown(9));
}

// The standard-framing bytes of the on/off forms. The Buds (2019) uses the legacy framing, whose
// bytes are not asserted here (unobserved, see frame.rs).
#[test]
fn on_off_noise_control_frames_have_these_bytes() {
    let bytes = |id: M, m: NoiseControl| {
        let frame = mode(m).frame(model(id)).unwrap();
        encode(Framing::Standard, &frame).unwrap()
    };
    assert_eq!(bytes(M::BudsPlus, OFF), hex("fd 04 00 80 00 98 1b dd"));
    assert_eq!(bytes(M::BudsPlus, AMBIENT), hex("fd 04 00 80 01 b9 0b dd"));
    assert_eq!(bytes(M::BudsLive, OFF), hex("fd 04 00 98 00 42 91 dd"));
    assert_eq!(bytes(M::BudsLive, NC), hex("fd 04 00 98 01 63 81 dd"));
    // The mode byte is unchanged where the model has it.
    assert_eq!(bytes(M::BudsPro, NC), hex("fd 04 00 78 01 d1 91 dd"));
    assert_eq!(bytes(M::Buds4, ADAPTIVE), hex("fd 04 00 78 03 93 b1 dd"));
}

// 0x80 reaches only the models with ambient sound and no mode byte, 0x98 only the one with
// noise cancelling and neither.
#[test]
fn the_noise_control_forms_reach_only_their_models() {
    for m in &GALAXY_MODELS {
        for control in [OFF, NC, AMBIENT, ADAPTIVE] {
            let Ok(frame) = mode(control).frame(m) else {
                continue;
            };
            let want_id = if m.caps.noise_control {
                0x78
            } else if m.caps.ambient_sound {
                0x80
            } else {
                0x98
            };
            assert_eq!(frame.id, want_id, "{} {control:?}", m.name);
            match frame.id {
                0x80 => assert!(matches!(m.id, M::Buds | M::BudsPlus), "{} got 0x80", m.name),
                0x98 => assert_eq!(m.id, M::BudsLive, "{} got 0x98", m.name),
                _ => assert!(m.caps.noise_control, "{}", m.name),
            }
            assert_eq!(frame.payload.len(), 1, "{} {control:?}", m.name);
        }
    }
}

#[test]
fn the_mode_byte_models_keep_0x78() {
    for id in [M::BudsPro, M::Buds2, M::Buds2Pro, M::BudsFe, M::BudsCore] {
        expect(id, mode(OFF), Sent(0x78, &[0]));
        expect(id, mode(NC), Sent(0x78, &[1]));
        expect(id, mode(AMBIENT), Sent(0x78, &[2]));
        expect(id, mode(ADAPTIVE), NotOnModel);
        expect(id, mode(NoiseControl::Unknown(9)), Unknown(9));
    }
    // Buds3: BudsLink has no ambient sound for it and no adaptive; PairFree lists ambient, and
    // adaptive is unverified: both refused as a disagreement, off and noise cancelling are not.
    expect(M::Buds3, mode(OFF), Sent(0x78, &[0]));
    expect(M::Buds3, mode(NC), Sent(0x78, &[1]));
    expect(M::Buds3, mode(AMBIENT), NotPorted);
    expect(M::Buds3, mode(ADAPTIVE), NotPorted);
    // Adaptive: BudsLink has it for four models. The Buds4 and Buds4 Pro are GalaxyBudsClient's too;
    // provenance: derived-doc: a real Buds3 Pro (R630XXU0AZG2) acknowledged it from
    // jcarmog/galaxybook-settings (`PLAN.md:74-81`, `daemon/galaxybudsd.py:46`, `:69`, `:368`,
    // 277defa475e134eb60904e8b74f4d7c108158b3d). Only BudsLink has it for the Buds3 FE.
    expect(M::Buds3Pro, mode(AMBIENT), Sent(0x78, &[2]));
    expect(M::Buds3Pro, mode(ADAPTIVE), Sent(0x78, &[3]));
    expect(M::Buds3Fe, mode(AMBIENT), Sent(0x78, &[2]));
    expect(M::Buds3Fe, mode(ADAPTIVE), NotPorted);
    for id in [M::Buds4, M::Buds4Pro] {
        expect(id, mode(AMBIENT), Sent(0x78, &[2]));
        expect(id, mode(ADAPTIVE), Sent(0x78, &[3]));
    }
}

// ---- acknowledgements --------------------------------------------------------------------------

// 0x98: PairFree `SamsungSession.kt:691` reads the acknowledgement's value, 1 on and 0 off.
#[test]
fn an_acknowledgement_confirms_noise_cancelling_on_the_buds_live() {
    let live = model(M::BudsLive);
    let on = mode(NC);
    assert!(on.acknowledged_by(live, 0x98, &[1]));
    assert!(on.acknowledged_by(live, 0x98, &[1, 0]));
    assert!(!on.acknowledged_by(live, 0x98, &[0]));
    assert!(!on.acknowledged_by(live, 0x98, &[]));
    assert!(!on.acknowledged_by(live, 0x78, &[1]));
    assert!(!on.acknowledged_by(live, 0x80, &[1]));
    let off = mode(OFF);
    assert!(off.acknowledged_by(live, 0x98, &[0]));
    assert!(!off.acknowledged_by(live, 0x98, &[1]));
    // A mode the model lacks is never confirmed.
    assert!(!mode(AMBIENT).acknowledged_by(live, 0x98, &[1]));
}

// 0x80: no source says what its acknowledgement holds (it is not on PairFree's list of the
// settings GalaxyBudsClient's decoder reads), so no acknowledgement confirms it, whatever it holds.
#[test]
fn no_acknowledgement_alone_confirms_ambient_sound_on_the_buds_and_buds_plus() {
    for id in [M::Buds, M::BudsPlus] {
        let m = model(id);
        for control in [OFF, AMBIENT] {
            let request = mode(control);
            let values: [&[u8]; 5] = [&[], &[0], &[1], &[0, 1], &[1, 0]];
            for ack_id in 0..=u8::MAX {
                for value in values {
                    assert!(
                        !request.acknowledged_by(m, ack_id, value),
                        "{id:?} {control:?}: ack {ack_id:#04x} {value:?} confirmed it"
                    );
                }
            }
        }
    }
}

// The mode byte keeps its rule (observed on the Buds Pro: `42 78 02`), on the other models too.
#[test]
fn an_acknowledgement_confirms_the_mode_byte_on_other_models() {
    for id in [M::BudsPro, M::Buds2Pro, M::Buds4Pro] {
        let m = model(id);
        assert!(mode(AMBIENT).acknowledged_by(m, 0x78, &[2]));
        assert!(!mode(AMBIENT).acknowledged_by(m, 0x78, &[1]));
        assert!(!mode(AMBIENT).acknowledged_by(m, 0x80, &[1]));
    }
    // A request the model refuses is not confirmed by anything.
    assert!(!mode(AMBIENT).acknowledged_by(model(M::Buds3), 0x78, &[2]));
    assert!(!mode(ADAPTIVE).acknowledged_by(model(M::Buds3Fe), 0x78, &[3]));
}

// ---- the other settings, per model ------------------------------------------------------------

#[test]
fn ambient_level_per_model() {
    // Buds 0 to 4 (BudsLink GalaxyBuds.js:13; PairFree max_ambient_volume 4), Buds+ 0 to 2, Buds
    // Pro 0 to 3, Buds4 Pro 0 to 4: the sources agree. provenance: observed for the Buds2, 0 to 2:
    // galaxy/captures/buds2_ambient_level.txt. provenance: derived-doc for the Buds2 Pro, 0 to 2:
    // GalaxyBudsClient and furkanisikay/BudsSwitch (4e6f679, docs/PROTOCOL.md L122: a real one); for
    // the Buds3 Pro, 0 to 4: Samsung's plugin (shu-vro/openbuds 80cc97a, re/vendors/samsung/
    // PROTOCOL.md L183-184) and linziyou0601/galaxy-buds-mac-control (f1ec18f, README.md L71: real).
    for (id, max) in [
        (M::Buds, 4),
        (M::BudsPlus, 2),
        (M::Buds2, 2),
        (M::Buds2Pro, 2),
        (M::BudsPro, 3),
        (M::Buds3Pro, 4),
        (M::Buds4Pro, 4),
    ] {
        let payload: &'static [u8] = match max {
            2 => &[2],
            3 => &[3],
            _ => &[4],
        };
        expect(id, Request::SetAmbientLevel(max), Sent(0x84, payload));
        expect(id, Request::SetAmbientLevel(0), Sent(0x84, &[0]));
        expect(id, Request::SetAmbientLevel(max + 1), OutOfRange(max + 1));
    }
    // The sources give these models different maximums, or only one has the setting.
    for id in [M::BudsLive, M::Buds3, M::Buds3Fe, M::Buds4] {
        expect(id, Request::SetAmbientLevel(0), NotPorted);
        expect(id, Request::SetAmbientLevel(2), NotPorted);
    }
    // Neither source has it.
    for id in [M::BudsFe, M::BudsCore] {
        expect(id, Request::SetAmbientLevel(0), NotOnModel);
    }
}

#[test]
fn ambient_level_frame_bytes() {
    let frame = Request::SetAmbientLevel(4)
        .frame(model(M::Buds4Pro))
        .unwrap();
    assert_eq!(
        encode(Framing::Standard, &frame).unwrap(),
        hex("fd 04 00 84 04 d8 97 dd")
    );
}

#[test]
fn noise_cancelling_level_per_model() {
    // The Buds Pro: BudsLink gives it 0 to 1 and PairFree says two levels, 1 high, 0 low.
    expect(M::BudsPro, Request::SetAncLevel(1), Sent(0x83, &[1]));
    expect(M::BudsPro, Request::SetAncLevel(2), OutOfRange(2));
    // provenance: observed, galaxy/captures/buds4_pro_anc_level.txt: 0, 2, 3 and 4 acknowledged.
    expect(M::Buds4Pro, Request::SetAncLevel(0), Sent(0x83, &[0]));
    expect(M::Buds4Pro, Request::SetAncLevel(4), Sent(0x83, &[4]));
    expect(M::Buds4Pro, Request::SetAncLevel(5), OutOfRange(5));
    // provenance: derived-doc: the Buds3 Pro, by the two sources of its ambient level.
    expect(M::Buds3Pro, Request::SetAncLevel(0), Sent(0x83, &[0]));
    expect(M::Buds3Pro, Request::SetAncLevel(4), Sent(0x83, &[4]));
    expect(M::Buds3Pro, Request::SetAncLevel(5), OutOfRange(5));
    for id in [M::BudsFe, M::Buds3Fe, M::BudsCore] {
        expect(id, Request::SetAncLevel(0), NotPorted);
        expect(id, Request::SetAncLevel(1), NotPorted);
    }
    for id in [
        M::Buds,
        M::BudsPlus,
        M::BudsLive,
        M::Buds2,
        M::Buds2Pro,
        M::Buds3,
        M::Buds4,
    ] {
        expect(id, Request::SetAncLevel(0), NotOnModel);
    }
    let frame = Request::SetAncLevel(1).frame(model(M::BudsPro)).unwrap();
    assert_eq!(
        encode(Framing::Standard, &frame).unwrap(),
        hex("fd 04 00 83 01 ea 5e dd")
    );
}

#[test]
fn voice_detection_per_model() {
    for id in [M::Buds2Pro, M::Buds3Pro, M::Buds4Pro] {
        expect(id, Request::SetDetectConversations(true), Sent(0x7A, &[1]));
        expect(
            id,
            Request::SetConversationTimeout(ConversationTimeout::Seconds10),
            Sent(0x7B, &[1]),
        );
    }
    // BudsLink lists it for the Buds3 FE, GalaxyBudsClient does not.
    expect(M::Buds3Fe, Request::SetDetectConversations(true), NotPorted);
    expect(
        M::Buds3Fe,
        Request::SetConversationTimeout(ConversationTimeout::Seconds5),
        NotPorted,
    );
    for id in [
        M::Buds,
        M::BudsPlus,
        M::BudsLive,
        M::Buds2,
        M::Buds3,
        M::Buds4,
    ] {
        expect(id, Request::SetDetectConversations(true), NotOnModel);
    }
}

#[test]
fn stereo_balance_per_model() {
    for m in &GALAXY_MODELS {
        let want = |bal: u8| -> Want {
            if m.caps.stereo_pan {
                if bal <= 32 {
                    match bal {
                        0 => Sent(0x8F, &[0]),
                        16 => Sent(0x8F, &[16]),
                        _ => Sent(0x8F, &[32]),
                    }
                } else {
                    OutOfRange(bal)
                }
            } else {
                NotOnModel
            }
        };
        for bal in [0, 16, 32, 33] {
            expect(m.id, Request::SetStereoBalance(bal), want(bal));
        }
    }
    let frame = Request::SetStereoBalance(16)
        .frame(model(M::BudsLive))
        .unwrap();
    assert_eq!(
        encode(Framing::Standard, &frame).unwrap(),
        hex("fd 04 00 8f 10 97 19 dd")
    );
}

#[test]
fn one_earbud_sidetone_and_double_tap_per_model() {
    // One earbud: BudsLink and GalaxyBudsClient agree, except Samsung's own Buds2 app (listed
    // for revisions 3 and 4 only) and the Buds3 (BudsLink has none).
    for id in [M::BudsPro, M::Buds2Pro, M::BudsFe, M::Buds4Pro] {
        expect(id, Request::SetOneEarbud(true), Sent(0x6F, &[1]));
    }
    // The Buds3 Pro since 2026-12-26: one byte in Samsung's own plugin (openbuds PROTOCOL.md L186), three on a real one (Pinna
    // BudsModel.swift L64).
    for id in [M::Buds2, M::Buds3, M::Buds3Pro] {
        expect(id, Request::SetOneEarbud(true), NotPorted);
    }
    expect(M::BudsLive, Request::SetOneEarbud(true), NotOnModel);
    // Sidetone: the Buds3 only is disputed.
    for id in [M::BudsPlus, M::Buds2, M::BudsCore, M::Buds3Pro, M::Buds4] {
        expect(id, Request::SetSidetone(false), Sent(0x8B, &[0]));
    }
    expect(M::Buds3, Request::SetSidetone(true), NotPorted);
    expect(M::Buds, Request::SetSidetone(true), NotOnModel);
    // Double tap for volume: the Buds FE and the Buds4 family are disputed.
    // provenance: derived-upstream: the Buds4 was sent 0x95 here until 2026-12-21; GalaxyBudsClient
    // no longer lists the feature for it, as its firmware has no handler for the id
    // (Buds4Pro/DeviceSpecTests.cs:12-18, 9896f5e). BudsLink still does (GalaxyBuds4.js:18, a7fce99).
    for id in [M::BudsPlus, M::Buds2, M::Buds3, M::Buds3Fe] {
        expect(id, Request::SetOutsideDoubleTap(true), Sent(0x95, &[1]));
    }
    expect(M::BudsFe, Request::SetOutsideDoubleTap(true), NotPorted);
    for on in [false, true] {
        expect(M::Buds4, Request::SetOutsideDoubleTap(on), NotPorted);
        expect(M::Buds4Pro, Request::SetOutsideDoubleTap(on), NotPorted);
    }
    expect(M::Buds, Request::SetOutsideDoubleTap(true), NotOnModel);
}

// provenance: derived-doc. Sent where both sources have the switch for the model: GalaxyBudsClient
// lists `AdjustSoundSync` (Model/Specifications/*DeviceSpec.cs, 9896f5e; one boolean byte in
// AdvancedPageViewModel.cs:104-105) and Samsung's own app writes 133 with 1 or 0 (PairFree
// docs/samsung/PROTOCOL.md:410-422, 0ebba78). The Core: Samsung's app, and a real one acknowledged it
// (Mr-L3gne/buds-studio a0ef0a2, docs/PROTOCOLO.md L489). The Pro, since 2026-12-25: Samsung's app, and Gadgetbridge
// (a0948ee, GalaxyBudsProtocol.java L416-L419, devicesettings_galaxy_buds_pro.xml). The FE, since
// 2026-12-26: Samsung's app alone (`send_gate::LOW_LATENCY_BASIS`). Only GalaxyBudsClient has it for the Buds4 family.
#[test]
fn low_latency_per_model() {
    for id in [
        M::BudsPlus,
        M::BudsLive,
        M::Buds2,
        M::Buds2Pro,
        M::Buds3,
        M::Buds3Pro,
        M::Buds3Fe,
        M::BudsCore,
        M::BudsPro,
        M::BudsFe,
    ] {
        expect(id, Request::SetLowLatency(true), Sent(0x85, &[1]));
        expect(id, Request::SetLowLatency(false), Sent(0x85, &[0]));
    }
    for id in [M::Buds4, M::Buds4Pro] {
        expect(id, Request::SetLowLatency(true), NotPorted);
        expect(id, Request::SetLowLatency(false), NotPorted);
    }
    // 0x85 is the voice focus on the 2019 Buds (GalaxyBudsClient SppMessageEnums.cs:163 "prior:
    // AMBIENT_VOICE_FOCUS"; BudsLink galaxyBudsConfig.js:117, a7fce99): never sent there.
    expect(M::Buds, Request::SetLowLatency(true), NotOnModel);
    expect(M::Buds, Request::SetLowLatency(false), NotOnModel);
    // CRC by the independent script named at the top of this file.
    let frame = Request::SetLowLatency(true)
        .frame(model(M::Buds2Pro))
        .unwrap();
    assert_eq!(
        encode(Framing::Standard, &frame).unwrap(),
        hex("fd 04 00 85 01 4c f4 dd")
    );
}

#[test]
fn an_opened_noise_cycle_names_its_sources() {
    for (id, basis) in &super::send_gate::CYCLE_BASIS {
        assert_eq!(basis.lacks(0x79), None, "{id:?}");
    }
}

// The owner's rule of 2026-12-25 (docs/engineering-rules.md, H2): what rests on one official source names it.
#[test]
fn a_low_latency_that_samsungs_app_alone_has_names_the_app() {
    for (id, basis) in &super::send_gate::LOW_LATENCY_BASIS {
        assert_eq!(basis.lacks(0x85), None, "{id:?}");
        assert!(super::not_tried(*id).contains(&"low latency"), "{id:?}");
        expect(*id, Request::SetLowLatency(true), Sent(0x85, &[1]));
    }
}

// provenance: derived-doc, GalaxyBudsClient AcknowledgementDecoder.cs:28 (one value byte after the
// id), 9896f5e.
#[test]
fn a_low_latency_acknowledgement_confirms_only_its_value() {
    let m = model(M::Buds2Pro);
    let on = Request::SetLowLatency(true);
    assert!(on.acknowledged_by(m, 0x85, &[1]));
    assert!(!on.acknowledged_by(m, 0x85, &[0]));
    assert!(!on.acknowledged_by(m, 0x85, &[]));
    assert!(!on.acknowledged_by(m, 0x8B, &[1]));
}

#[test]
fn custom_ambient_sound_per_model() {
    let custom = |left, right, tone| {
        Request::SetAmbientCustom(AmbientCustom {
            enabled: true,
            left,
            right,
            tone,
        })
    };
    // Volumes 0 to 4 (BudsLink ambientCustomizeVolume 4). The one model whose owner tried the four bytes.
    expect(M::BudsPro, custom(2, 1, 4), Sent(0x82, &[1, 2, 1, 4]));
    expect(M::BudsPro, custom(5, 1, 0), OutOfRange(5));
    expect(M::BudsPro, custom(1, 1, 5), OutOfRange(5));
    // Sent as four bytes until 2026-12-25, where real ones have six or nobody showed four. Now nothing goes out,
    // whatever the values are.
    for id in [M::Buds2, M::Buds2Pro, M::BudsFe, M::BudsCore, M::Buds3Pro] {
        for enabled in [false, true] {
            for left in 0..=5 {
                for tone in 0..=5 {
                    let request = Request::SetAmbientCustom(AmbientCustom {
                        enabled,
                        left,
                        right: left,
                        tone,
                    });
                    assert!(
                        matches!(request.frame(model(id)), Err(MessageError::Unproven { .. })),
                        "{id:?}"
                    );
                }
            }
        }
    }
    // Disputed: BudsLink lacks it and GalaxyBudsClient has it (Buds3, Buds3 FE, Buds4), or
    // Samsung's plugin writes six bytes with no tone (Buds4 and Buds4 Pro).
    for id in [M::Buds3, M::Buds3Fe, M::Buds4, M::Buds4Pro] {
        expect(id, custom(1, 1, 0), NotPorted);
    }
    for id in [M::Buds, M::BudsPlus, M::BudsLive] {
        expect(id, custom(1, 1, 0), NotOnModel);
    }
}

#[test]
fn touch_and_hold_per_model() {
    let touch = |left, right| Request::SetTouch(TouchAndHold { left, right });
    // Both BudsLink (`touchOptions`) and PairFree (`touch_hold`) list 0 to 6 on the Buds and 1 to
    // 6 on the other models.
    expect(M::Buds, touch(0, 6), Sent(0x92, &[0, 6]));
    expect(M::Buds, touch(7, 1), OutOfRange(7));
    for id in [
        M::BudsPlus,
        M::BudsLive,
        M::BudsPro,
        M::Buds2,
        M::Buds2Pro,
        M::BudsFe,
        M::Buds3Pro,
        M::BudsCore,
    ] {
        expect(id, touch(2, 3), Sent(0x92, &[2, 3]));
        expect(id, touch(0, 3), OutOfRange(0));
        expect(id, touch(2, 7), OutOfRange(7));
    }
    // Samsung's apps send four bytes for the Buds3 and Buds3 FE, and the Buds4 family has other
    // codes: the sources disagree.
    for id in [M::Buds3, M::Buds3Fe, M::Buds4, M::Buds4Pro] {
        expect(id, touch(2, 3), NotPorted);
    }
    let frame = touch(2, 3).frame(model(M::Buds2)).unwrap();
    assert_eq!(
        encode(Framing::Standard, &frame).unwrap(),
        hex("fd 05 00 92 02 03 58 40 dd")
    );
}

#[test]
fn touch_lock_per_model() {
    for m in &GALAXY_MODELS {
        let want = if m.caps.advanced_touch_lock || m.caps.advanced_touch_is_pinch {
            NotPorted
        } else {
            Sent(0x90, &[1])
        };
        expect(m.id, Request::SetTouchLock(true), want);
    }
}

// provenance: derived-doc: three bytes a side, left first, each side noise cancelling, ambient sound, off:
// GalaxyBudsClient TouchAndHoldNoiseControlsEncoder.cs L29-L46 (b5906c4); Gadgetbridge GalaxyBudsProtocol.java
// L451-L464, L526-L535 (a0948ee), for the Pro, Buds2 and Buds2 Pro. On real ones, read back from byte 21 after it:
// furkanisikay/BudsSwitch Settings.cs L202-L203, L264-L265 and docs/PROTOCOL.md L133 (4e6f679), a Buds2 Pro, another
// value on each side; memoliertorerr/MacBuds docs/PROTOCOL.md L408, L461, L483-L491 (f0df28a), a Buds2. The Core:
// Mr-L3gne/buds-studio docs/PROTOCOLO.md L252-L257 (a0ef0a2), from Samsung's app, tried on a real one. Until 2026-12-25 a
// cycle with off or noise cancelling alone was refused, as BudsLink (a7fce99) alone has the reverse.
#[test]
fn noise_cycle_per_model() {
    let side = |off, ambient, anc| CycleSet {
        off,
        ambient,
        anc,
        adaptive: false,
    };
    let cycle = |left, right| Request::SetNoiseCycle(NoiseCycle { left, right });
    let anc_off = side(true, false, true);
    let all = side(true, true, true);
    let ambient_off = side(true, true, false);
    let anc_ambient = side(false, true, true);
    for id in [M::BudsPro, M::Buds2, M::Buds2Pro, M::BudsCore] {
        expect(id, cycle(anc_off, anc_off), Sent(0x79, &[1, 0, 1, 1, 0, 1]));
        expect(id, cycle(all, anc_off), Sent(0x79, &[1, 1, 1, 1, 0, 1]));
        expect(
            id,
            cycle(ambient_off, anc_ambient),
            Sent(0x79, &[0, 1, 1, 1, 1, 0]),
        );
        expect(
            id,
            cycle(anc_ambient, ambient_off),
            Sent(0x79, &[1, 1, 0, 0, 1, 1]),
        );
        // An empty side, and off or noise cancelling alone, which no source sends.
        expect(id, cycle(side(false, false, false), anc_off), OutOfRange(0));
        expect(id, cycle(side(true, false, false), anc_off), NotPorted);
        expect(id, cycle(anc_off, side(false, false, true)), NotPorted);
        // The acknowledgement names the six bytes.
        let sent = cycle(ambient_off, anc_ambient);
        assert!(sent.acknowledged_by(model(id), 0x79, &[0, 1, 1, 1, 1, 0]));
        assert!(!sent.acknowledged_by(model(id), 0x79, &[1, 1, 0, 0, 1, 1]));
    }
    // The old layout has no byte for adaptive.
    let adaptive_anc = CycleSet {
        adaptive: true,
        ..side(false, false, true)
    };
    for id in [M::BudsPro, M::Buds2, M::Buds2Pro, M::BudsCore] {
        expect(id, cycle(anc_off, adaptive_anc), NotOnModel);
    }
    // A newer layout, or a disputed one.
    for id in [M::BudsFe, M::Buds3, M::Buds3Fe] {
        expect(id, cycle(anc_off, anc_off), NotPorted);
        expect(id, cycle(anc_off, adaptive_anc), NotPorted);
    }
    for id in [M::Buds, M::BudsPlus, M::BudsLive] {
        expect(id, cycle(anc_off, anc_off), NotOnModel);
    }
}

// provenance: derived-upstream: two bytes, left then right, each 1 ambient, 2 adaptive, 4 off, 8
// noise cancelling: GalaxyBudsClient TouchAndHoldNoiseControlsEncoder.cs:16-22 and Constants.cs:380-411
// (9896f5e), PairFree PROTOCOL.md:302-303 (0ebba78, from Samsung's plugin); [9, 12] is the case of
// PairFree's SamsungBuds4Test.kt:131-134. Both models were refused here until 2026-12-21, when
// BudsLink's legacy form for the Buds4 was the only write source read against PairFree. The Buds3 Pro since 2026-12-25:
// GalaxyBudsClient writes the two bytes for it too now (TouchAndHoldNoiseControlsEncoder.cs L18-L24, b5906c4), and Samsung's
// own app for that model has the same bits (shu-vro/openbuds re/vendors/samsung/PROTOCOL.md L187, 80cc97a).
#[test]
fn the_buds4_family_and_the_buds3_pro_take_the_newer_noise_cycle() {
    let side = |off, ambient, anc, adaptive| CycleSet {
        off,
        ambient,
        anc,
        adaptive,
    };
    let cycle = |left, right| Request::SetNoiseCycle(NoiseCycle { left, right });
    let anc_ambient = side(false, true, true, false);
    let anc_off = side(true, false, true, false);
    let anc_adaptive = side(false, false, true, true);
    let ambient_off = side(true, true, false, false);
    let all = side(true, true, true, true);
    for id in [M::Buds4, M::Buds4Pro, M::Buds3Pro] {
        expect(id, cycle(anc_ambient, anc_off), Sent(0x79, &[9, 12]));
        expect(id, cycle(anc_ambient, anc_adaptive), Sent(0x79, &[9, 10]));
        expect(id, cycle(ambient_off, all), Sent(0x79, &[5, 15]));
        // Two modes or more a side (Constants.cs:383-384): one or none is refused.
        let one = side(false, false, false, true);
        expect(id, cycle(one, anc_off), OutOfRange(2));
        let none = side(false, false, false, false);
        expect(id, cycle(anc_off, none), OutOfRange(0));
        // The acknowledgement echoes the request (TouchAndHoldNoiseControlsAckParameter.cs:18-22).
        let sent = cycle(anc_ambient, anc_off);
        assert!(sent.acknowledged_by(model(id), 0x79, &[9, 12]));
        assert!(!sent.acknowledged_by(model(id), 0x79, &[12, 9]));
    }
    let frame = cycle(anc_ambient, anc_off)
        .frame(model(M::Buds4Pro))
        .unwrap();
    assert_eq!(
        encode(Framing::Standard, &frame).unwrap(),
        hex("fd 05 00 79 09 0c 8d 3d dd")
    );
}

// The Buds Pro keeps every behaviour it had for the settings above (the check covers the other
// twelve models). Its noise cycles are in `noise_cycle_per_model`.
#[test]
fn the_buds_pro_still_encodes_what_it_did() {
    let pro = M::BudsPro;
    expect(pro, Request::SetAmbientLevel(3), Sent(0x84, &[3]));
    expect(pro, Request::SetAncLevel(1), Sent(0x83, &[1]));
    expect(pro, Request::SetSidetone(true), Sent(0x8B, &[1]));
    expect(pro, Request::SetOneEarbud(true), Sent(0x6F, &[1]));
    expect(pro, Request::SetOutsideDoubleTap(true), Sent(0x95, &[1]));
    expect(pro, Request::SetDetectConversations(true), Sent(0x7A, &[1]));
}
