//! Tests of the custom equalizer curve.

use super::*;
use crate::nothing::message::Request;
use crate::nothing::models::model_by_id;

fn bytes(text: &str) -> Vec<u8> {
    text.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

fn curve(bass: i8, mid: i8, treble: i8) -> Curve {
    Curve { bass, mid, treble }
}

// provenance: observed by a third party (derived-doc): the vendor app's write to a CMF Buds Pro 2,
// arslanovngc/nada `crates/protocol/src/command.rs` L385-386, commit 415eb84.
#[test]
fn a_buds_pro_2_gets_the_captured_write() {
    let set = Request::SetCustomEq {
        curve: curve(0, 0, 1),
        bands: Bands::BudsPro2,
    };
    assert_eq!(
        set.frame(model_by_id(0xB172), 0x10).unwrap(),
        bytes(
            "55 60 01 41 f0 35 00 10 03 00 00 80 bf 01 00 00 00 00 00 00 75 44 c3 f5 28 3f \
             02 00 00 80 3f 00 c0 5a 45 00 00 80 3f 00 00 00 00 00 00 00 0c 43 cd cc 4c 3f \
             00 00 00 00 00 00 00 00 00 fc 0d"
        )
    );
}

// provenance: derived-doc: the layout and numbers of Zyrecx/noctalia-plugins `PROTOCOL.md`
// L420-427 (B155, commit 3018710): 3400 Hz and Q 0.7; the floats are their IEEE 754 encoding
// (`python3 -c 'import struct; struct.pack("<f", 3400)'`), not our output.
#[test]
fn an_ear_2_gets_its_own_bands() {
    assert_eq!(
        payload(curve(-3, 6, 0), Bands::Ear2),
        bytes(
            "03 00 00 c0 c0 01 00 00 c0 40 00 00 75 44 33 33 33 3f 02 00 00 00 00 00 80 54 45 \
             00 00 80 3f 00 00 00 40 c0 00 00 0c 43 cd cc 4c 3f 00 00 00 00 00 00 00 00 00"
        )
    );
    // Nothing boosted: the overall gain is minus zero (the same lines).
    assert_eq!(
        payload(curve(-3, 0, 0), Bands::Ear2).get(..5),
        Some(bytes("03 00 00 00 80").as_slice())
    );
}

// Every gain comes back as it was sent, in any order of the bands and with bytes after them.
#[test]
fn a_curve_reads_back() {
    for db in -MAX_GAIN..=MAX_GAIN {
        let sent = curve(db, 0, db);
        assert_eq!(parse(&payload(sent, Bands::Ear2)), Some(sent));
    }
    let mut p = payload(curve(1, 2, 3), Bands::BudsPro2);
    // bass, mid, treble: the order a Headphone (1) keeps them in.
    p[5..44].rotate_right(13);
    p.extend([0x55; 40]);
    assert_eq!(parse(&p), Some(curve(1, 2, 3)));
}

// provenance: derived-doc: before a curve is saved the read is all zeros, noctalia-plugins
// `PROTOCOL.md` L428. The rest are the shape rules of `parse`.
#[test]
fn what_is_not_a_curve_is_not_read() {
    assert_eq!(parse(&[0; 109]), Some(curve(0, 0, 0)));
    assert_eq!(parse(&[]), None);
    assert_eq!(parse(&[3, 0, 0, 0]), None);
    let good = payload(curve(0, 0, 0), Bands::Ear2);
    assert_eq!(parse(&good[..40]), None);
    let mut half_a_decibel = good.clone();
    // 0.5 as a float
    half_a_decibel[6..10].copy_from_slice(&[0, 0, 0, 0x3F]);
    assert_eq!(parse(&half_a_decibel), None);
    let mut two_of_a_type = good;
    two_of_a_type[5] = TREBLE;
    assert_eq!(parse(&two_of_a_type), None);
}

#[test]
fn an_unchecked_curve_never_leaves() {
    let set = |curve, bands| Request::SetCustomEq { curve, bands };
    let flat = curve(0, 0, 0);
    for (id, request, sent) in [
        (0xB155, set(flat, Bands::Ear2), true),
        (0xB155, set(flat, Bands::BudsPro2), false),
        (0xB172, set(curve(0, 7, 0), Bands::BudsPro2), false),
        (0xB172, set(curve(i8::MIN, 0, 0), Bands::BudsPro2), false),
        (0xB170, set(flat, Bands::BudsPro2), false),
        (0xB171, set(flat, Bands::BudsPro2), false),
        (0xB184, set(flat, Bands::BudsPro2), false),
    ] {
        assert_eq!(
            request.frame(model_by_id(id), 1).is_ok(),
            sent,
            "{id:#06x} {request:?}"
        );
    }
}

// provenance: observed, by others: two writes of the vendor app (Nothing X 3.10.0) to a CMF Headphone Pro (B175), recorded:
// vishnu-v-a/CMF-Headphones-Companion `tests/fixtures/eq-capture-packets.json` L7 (flat; the answer, whose 44 bytes the
// write has too) and L14 (bass 2), commit 79f88d98, read 2026-12-25.
#[test]
fn a_headphone_pro_gets_the_bytes_the_vendor_app_sent_it() {
    let bands = Bands::of(0xB175).unwrap();
    let curve = |bass| Curve {
        bass,
        mid: 0,
        treble: 0,
    };
    let flat = "03 00 00 00 80 01 00 00 00 00 00 00 75 44 c3 f5 28 3f 02 00 00 00 00 00 c0 5a 45 00 00 80 3f 00 00 00 00 00 00 \
        00 0c 43 cd cc 4c 3f 00 00 00 00 00 00 00 00 00";
    let bass = "03 00 00 00 c0 01 00 00 00 00 00 00 75 44 c3 f5 28 3f 02 00 00 00 00 00 c0 5a 45 00 00 80 3f 00 00 00 00 40 00 \
        00 0c 43 cd cc 4c 3f 00 00 00 00 00 00 00 00 00";
    assert_eq!(payload(curve(0), bands), bytes(flat));
    assert_eq!(payload(curve(2), bands), bytes(bass));
    // The CMF Buds 2 Plus: its owners' programs send another length, so its curve is only read.
    assert_eq!(Bands::of(0xB184), None);
}

// provenance: derived-doc: 980 Hz with Q 0.7, 6900 Hz with Q 1, 140 Hz with Q 0.8, and the total minus the highest boost:
// FRSRD/BudsControl `src/app/commands.rs` L62-L75 (85150a0e) and the vendor's list (PairFree 629c1344 `devices.json`, B185,
// `simple_eq`). The floats are from an independent script.
#[test]
fn a_buds_2a_has_its_own_bands() {
    let curve = Curve {
        bass: 0,
        mid: 1,
        treble: -2,
    };
    let want = "03 00 00 80 bf 01 00 00 80 3f 00 00 75 44 33 33 33 3f 02 00 00 00 c0 00 a0 d7 45 00 00 80 3f 00 00 00 00 00 00 \
        00 0c 43 cd cc 4c 3f 00 00 00 00 00 00 00 00 00";
    assert_eq!(payload(curve, Bands::of(0xB185).unwrap()), bytes(want));
}
