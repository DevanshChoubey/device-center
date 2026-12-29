//! Tests of the status layouts: revision gates, short payloads, out-of-range bytes, the places of
//! each model's fields, the 0x60 push and the legacy framing of the 2019 Buds.
//! The recordings from real earbuds are in `recorded`.

use super::*;
use crate::galaxy::frame::{Framing, decode_frame, encode};
use crate::galaxy::messages::Field::{NotInLayout, NotInRevision, OutOfRange, Present};
use crate::galaxy::messages::{Message, Request, decode};
use crate::galaxy::models::GALAXY_MODELS;

mod observed;
mod recorded;

fn model(id: GalaxyModelId) -> &'static GalaxyModel {
    GALAXY_MODELS.iter().find(|m| m.id == id).unwrap()
}

/// Hex without spaces.
fn bytes(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(hex.get(i..i.saturating_add(2)).unwrap(), 16).unwrap())
        .collect()
}

/// Decodes a 0x61 payload through the public `decode`.
fn extended(m: &GalaxyModel, payload: &[u8]) -> ExtendedStatus {
    let frame = Frame {
        id: 0x61,
        payload: payload.to_vec(),
    };
    match decode(&frame, m) {
        Ok(Message::ExtendedStatus(s)) => s,
        other => panic!("{}: not an extended status: {other:?}", m.name),
    }
}

fn status(m: &GalaxyModel, payload: &[u8]) -> Result<StatusUpdate, MessageError> {
    let frame = Frame {
        id: 0x60,
        payload: payload.to_vec(),
    };
    match decode(&frame, m) {
        Ok(Message::Status(s)) => Ok(s),
        Err(e) => Err(e),
        other => panic!("{}: not a status: {other:?}", m.name),
    }
}

/// `len` zero bytes with the revision set.
fn zeros(rev: u8, len: usize) -> Vec<u8> {
    let mut p = vec![0; len];
    p[0] = rev;
    p
}

// derived-upstream: galaxyBudsSocket.js :526-690; every layout of the model table now decodes.
#[test]
fn every_model_decodes_both_status_messages() {
    for m in &GALAXY_MODELS {
        let s = extended(m, &zeros(20, 64));
        assert_eq!(s.revision, Present(20), "{}", m.name);
        assert_eq!(s.left, Present(0), "{}", m.name);
        assert!(status(m, &[0; 8]).is_ok(), "{}", m.name);
    }
}

#[test]
fn empty_payload_has_no_value_but_keeps_what_the_layout_lacks() {
    for m in &GALAXY_MODELS {
        let s = extended(m, &[]);
        assert_eq!(s.revision, Field::Absent, "{}", m.name);
        assert_eq!(s.left, Field::Absent, "{}", m.name);
        assert_eq!(s.right, Field::Absent, "{}", m.name);
        assert_eq!(s.wear, Field::Absent, "{}", m.name);
    }
    // The 2019 Buds have no case byte, whatever the payload holds.
    let s = extended(model(GalaxyModelId::Buds), &zeros(3, 15));
    assert_eq!(s.case, NotInLayout);
}

#[test]
fn a_payload_cut_short_keeps_the_fields_before_the_cut() {
    let m = model(GalaxyModelId::Buds2);
    let mut p = zeros(10, 37);
    p[2] = 50;
    p[36] = 0x10;
    let full = extended(m, &p);
    assert_eq!(
        full.charging,
        Present(Charging {
            left: true,
            right: false,
            case: false
        })
    );
    // 36 bytes end before the charging byte (36); the sidetone byte (33) is still there.
    let cut = extended(m, p.get(..36).unwrap());
    assert_eq!(cut.charging, Field::Absent);
    assert_eq!(cut.sidetone, Present(false));
    assert_eq!(cut.left, Present(50));
    // 33 bytes end before the sidetone byte.
    let cut = extended(m, p.get(..33).unwrap());
    assert_eq!(cut.sidetone, Field::Absent);
    assert_eq!(cut.outside_double_tap, Present(false));
}

// derived-upstream: galaxyBudsSocket.js :644-657 (Buds2: one earbud rev 3, custom ambient and
// outside double tap rev 5, sidetone rev 6, charging rev 10), c7d169b; PairFree SamsungStatus.kt
// "Buds2" branch, 46e760b.
#[test]
fn buds2_revision_gates() {
    let m = model(GalaxyModelId::Buds2);
    let at = |rev| extended(m, &zeros(rev, 37));
    assert_eq!(at(2).one_earbud, NotInRevision);
    assert_eq!(at(3).one_earbud, Present(false));
    assert_eq!(at(4).ambient_custom, NotInRevision);
    assert_eq!(at(4).outside_double_tap, NotInRevision);
    assert!(matches!(at(5).ambient_custom, Present(_)));
    assert_eq!(at(5).outside_double_tap, Present(false));
    assert_eq!(at(5).sidetone, NotInRevision);
    assert_eq!(at(6).sidetone, Present(false));
    assert_eq!(at(9).charging, NotInRevision);
    assert!(matches!(at(10).charging, Present(_)));
    // The balance has no revision gate on the Buds2.
    assert_eq!(at(0).stereo_balance, Present(0));
}

// derived-upstream: galaxyBudsSocket.js :664-665 (rev >= 11, byte 43); PairFree `readLater`
// Buds2 Pro: from byte 34, 7 bytes (rev 1), the auto adjust byte (rev 3), head tracking (rev 8),
// then charging, so byte 43 for every revision from 11.
#[test]
fn buds2_pro_charging_is_byte_43_from_revision_11() {
    let m = model(GalaxyModelId::Buds2Pro);
    for rev in [11, 12, 13, 14, 255] {
        let mut p = zeros(rev, 50);
        p[43] = 0x15;
        p[42] = 0x04;
        p[44] = 0x04;
        assert_eq!(
            extended(m, &p).charging,
            Present(Charging {
                left: true,
                right: true,
                case: true
            }),
            "revision {rev}"
        );
    }
    let mut p = zeros(10, 50);
    p[43] = 0x15;
    assert_eq!(extended(m, &p).charging, NotInRevision);
    assert_eq!(extended(m, &zeros(11, 43)).charging, Field::Absent);
}

// derived-upstream: galaxyBudsSocket.js :672-673 (Fe: byte 43, no revision gate); PairFree
// `readLater` Buds FE ends with `charging(next())` at 43, 46e760b.
#[test]
fn buds_fe_charging_is_byte_43_at_any_revision() {
    let m = model(GalaxyModelId::BudsFe);
    for rev in [0, 2, 9] {
        let mut p = zeros(rev, 46);
        p[43] = 0x01;
        assert_eq!(
            extended(m, &p).charging,
            Present(Charging {
                left: false,
                right: false,
                case: true
            }),
            "revision {rev}"
        );
    }
}

// Samsung's own apps have the charging byte of the Buds3 and later at 43 (PairFree 67877f4, `docs/samsung/PROTOCOL.md` L295, L412,
// L441-L444, L456-L459; openbuds db6d2ca, `re/vendors/samsung/PROTOCOL.md` L142). BudsLink reads 42 (`:675-677`), which is head
// tracking there. The Buds4 Pro's place is also in recordings (`tests/observed.rs`). The Pro, Live, Buds+ and Buds have no byte.
#[test]
fn charging_is_byte_43_on_the_buds3_and_later() {
    for m in &GALAXY_MODELS {
        let mut p = zeros(20, 64);
        p[42] = 1;
        p[43] = 0x15;
        let s = extended(m, &p);
        match m.id {
            GalaxyModelId::Buds2 => {} // byte 36, tested above
            GalaxyModelId::Buds
            | GalaxyModelId::BudsPlus
            | GalaxyModelId::BudsLive
            | GalaxyModelId::BudsPro => assert_eq!(s.charging, NotInLayout, "{}", m.name),
            GalaxyModelId::Buds2Pro
            | GalaxyModelId::BudsFe
            | GalaxyModelId::BudsCore
            | GalaxyModelId::Buds3
            | GalaxyModelId::Buds3Pro
            | GalaxyModelId::Buds3Fe
            | GalaxyModelId::Buds4
            | GalaxyModelId::Buds4Pro
            | GalaxyModelId::T1 => assert!(
                matches!(s.charging, Present(c) if c.left && c.right && c.case),
                "{}",
                m.name
            ),
        }
    }
}

// derived-upstream: galaxyBudsSocket.js :582-618 (Live returns after the balance, rev 7).
#[test]
fn live_balance_needs_revision_7() {
    let m = model(GalaxyModelId::BudsLive);
    let mut p = zeros(6, 25);
    p[22] = 16;
    assert_eq!(extended(m, &p).stereo_balance, NotInRevision);
    p[0] = 7;
    assert_eq!(extended(m, &p).stereo_balance, Present(16));
    p[22] = 33;
    assert_eq!(extended(m, &p).stereo_balance, OutOfRange { raw: 33 });
}

// derived-upstream: galaxyBudsSocket.js :576-577 (Buds+: sidetone byte 19 from revision 8).
#[test]
fn buds_plus_sidetone_needs_revision_8() {
    let m = model(GalaxyModelId::BudsPlus);
    let mut p = zeros(7, 24);
    p[19] = 1;
    assert_eq!(extended(m, &p).sidetone, NotInRevision);
    p[0] = 8;
    assert_eq!(extended(m, &p).sidetone, Present(true));
    p[19] = 2;
    assert_eq!(extended(m, &p).sidetone, OutOfRange { raw: 2 });
}

/// Index of the noise control byte of a layout's 0x61.
fn mode_byte(layout: Layout) -> usize {
    match layout {
        Layout::Legacy => 7,
        Layout::Plus => 8,
        Layout::Live
        | Layout::Pro
        | Layout::Buds2
        | Layout::Buds2Pro
        | Layout::Fe
        | Layout::Later => 12,
    }
}

// derived-upstream: galaxyBudsSocket.js _processAmbientMode :328-339 (ambient sound and no
// noise control: Buds, Buds+), _processNCOnOff :359-370 (noise cancelling and no noise control:
// Live), _processNCModes :372-380 (the mode byte), c7d169b.
#[test]
fn noise_control_is_read_in_the_form_the_model_has() {
    for m in &GALAXY_MODELS {
        let at = mode_byte(m.layout);
        let (one, two) = if m.caps.noise_control {
            (NoiseControl::NoiseReduction, NoiseControl::Ambient)
        } else if m.caps.ambient_sound {
            (NoiseControl::Ambient, NoiseControl::Ambient)
        } else {
            (NoiseControl::NoiseReduction, NoiseControl::NoiseReduction)
        };
        let mut p = zeros(20, 64);
        p[at] = 1;
        assert_eq!(extended(m, &p).noise_control, Present(one), "{}", m.name);
        p[at] = 0;
        assert_eq!(
            extended(m, &p).noise_control,
            Present(NoiseControl::Off),
            "{}",
            m.name
        );
        p[at] = 2;
        let got = extended(m, &p).noise_control;
        if m.caps.noise_control {
            assert_eq!(got, Present(two), "{}", m.name);
        } else {
            // A two-state byte holds 0 or 1 only.
            assert_eq!(got, OutOfRange { raw: 2 }, "{}", m.name);
        }
        assert!(m.caps.has_noise_modes(), "{}", m.name);
    }
}

#[test]
fn on_off_bytes_other_than_0_and_1_are_out_of_range() {
    let plus = model(GalaxyModelId::BudsPlus);
    let mut p = zeros(13, 24);
    p[12] = 2; // touch lock
    p[14] = 3; // outside double tap
    let s = extended(plus, &p);
    assert_eq!(s.touch_lock, OutOfRange { raw: 2 });
    assert_eq!(s.outside_double_tap, OutOfRange { raw: 3 });

    let live = model(GalaxyModelId::BudsLive);
    let mut p = zeros(9, 25);
    p[10] = 5; // touch lock
    assert_eq!(extended(live, &p).touch_lock, OutOfRange { raw: 5 });

    let buds2 = model(GalaxyModelId::Buds2);
    let mut p = zeros(10, 37);
    p[25] = 33; // balance, above 32
    p[28] = 2; // one earbud
    let s = extended(buds2, &p);
    assert_eq!(s.stereo_balance, OutOfRange { raw: 33 });
    assert_eq!(s.one_earbud, OutOfRange { raw: 2 });
}

#[test]
fn ambient_level_above_the_model_maximum_is_out_of_range() {
    // Buds+ has levels 0 to 2 (BudsLink GalaxyBudsPlus.js ambientVolumeMax 2); Buds 0 to 4.
    let mut p = zeros(13, 24);
    p[9] = 3;
    assert_eq!(
        extended(model(GalaxyModelId::BudsPlus), &p).ambient_level,
        OutOfRange { raw: 3 }
    );
    let mut p = zeros(3, 15);
    p[9] = 4;
    assert_eq!(
        extended(model(GalaxyModelId::Buds), &p).ambient_level,
        Present(4)
    );
    p[9] = 5;
    assert_eq!(
        extended(model(GalaxyModelId::Buds), &p).ambient_level,
        OutOfRange { raw: 5 }
    );
}

// derived-upstream: galaxyBudsConfig.js GalaxyBudsLegacyEarDetectionState :142-147 (R 1, L 16,
// Both 17, None 0), c7d169b; PairFree SamsungStatus.kt WEAR_RIGHT 1, WEAR_LEFT 16, WEAR_BOTH 17,
// 46e760b. The two agree on the sides. Any other byte is no reading (BudsLink reads it as idle).
#[test]
fn legacy_wear_is_one_whole_byte() {
    let m = model(GalaxyModelId::Buds);
    let wear = |b| {
        let mut p = zeros(3, 15);
        // Both connected: a battery of 0 is an earbud that is not (its own test, below).
        (p[2], p[3], p[6]) = (70, 95, b);
        extended(m, &p).wear
    };
    let both = Wear {
        left: WearState::Wearing,
        right: WearState::Wearing,
    };
    assert_eq!(wear(17), Present(both));
    assert_eq!(
        wear(16),
        Present(Wear {
            left: WearState::Wearing,
            right: NOT_WORN
        })
    );
    assert_eq!(
        wear(1),
        Present(Wear {
            left: NOT_WORN,
            right: WearState::Wearing
        })
    );
    assert_eq!(
        wear(0),
        Present(Wear {
            left: NOT_WORN,
            right: NOT_WORN
        })
    );
    for raw in [2, 3, 15, 18, 0x11 | 0x20, 255] {
        assert_eq!(wear(raw), OutOfRange { raw }, "byte {raw}");
    }
    // Nothing is said about the case or "idle": an earbud out of the ear is neither.
    assert_ne!(NOT_WORN, WearState::Idle);
    assert_ne!(NOT_WORN, WearState::Case);
    assert_ne!(NOT_WORN, WearState::Disconnected);
}

// derived-upstream: galaxyBudsSocket.js _processEqPresets :421-436 (legacy: `enabled` byte 10,
// type byte 11, type up to 9), EqPresets :149-156 (from 0), c7d169b.
#[test]
fn legacy_equalizer_is_two_bytes() {
    let m = model(GalaxyModelId::Buds);
    let eq = |on, ty| {
        let mut p = zeros(3, 15);
        p[10] = on;
        p[11] = ty;
        extended(m, &p).eq
    };
    assert_eq!(eq(0, 3), Present(GalaxyEq::Off));
    assert_eq!(eq(1, 0), Present(GalaxyEq::BassBoost));
    assert_eq!(eq(1, 1), Present(GalaxyEq::Soft));
    assert_eq!(eq(1, 4), Present(GalaxyEq::TrebleBoost));
    assert_eq!(eq(1, 5), Present(GalaxyEq::Unknown(5)));
    assert_eq!(eq(1, 9), Present(GalaxyEq::Unknown(9)));
    assert_eq!(eq(1, 10), OutOfRange { raw: 10 });
    assert_eq!(eq(2, 0), OutOfRange { raw: 2 });
    // Off needs no type byte; on needs it.
    let mut p = zeros(3, 11);
    p[10] = 0;
    assert_eq!(extended(m, &p).eq, Present(GalaxyEq::Off));
    p[10] = 1;
    assert_eq!(extended(m, &p).eq, Field::Absent);
}

// derived-upstream: galaxyBudsSocket.js :550-561 (touch in two lengths), PairFree
// SamsungStatus.kt "Buds" branch; they differ for payloads of 11 to 13 bytes.
#[test]
fn legacy_touch_bytes_come_in_two_lengths() {
    let m = model(GalaxyModelId::Buds);
    let mut p = zeros(3, 15);
    p[12] = 1;
    p[13] = 0x34;
    let long = extended(m, &p);
    assert_eq!(long.touch_lock, Present(true));
    assert_eq!(long.touch, Present(TouchAndHold { left: 3, right: 4 }));
    // 14 bytes are the shortest long form.
    let s = extended(m, p.get(..14).unwrap());
    assert_eq!(s.touch_lock, Present(true));
    assert_eq!(s.touch, Present(TouchAndHold { left: 3, right: 4 }));
    // 11 to 13 bytes: BudsLink and PairFree read different forms, so neither.
    for len in 11..=13 {
        let s = extended(m, p.get(..len).unwrap());
        assert_eq!(s.touch_lock, NotInLayout, "{len} bytes");
        assert_eq!(s.touch, NotInLayout, "{len} bytes");
    }
    // 10 bytes or fewer cannot hold either form.
    for len in [10, 7, 1] {
        let s = extended(m, p.get(..len).unwrap());
        assert_eq!(s.touch_lock, Field::Absent, "{len} bytes");
        assert_eq!(s.touch, Field::Absent, "{len} bytes");
    }
    // The long form's lock byte is 0 or 1.
    p[12] = 16;
    assert_eq!(extended(m, &p).touch_lock, OutOfRange { raw: 16 });
}

// BudsLink reads the cycle byte in the new order when the model has adaptive noise control and
// PairFree when the model is a Buds3 or newer: the models where both read the old order are read
// so. The newer order is read where a recording or every source has it: the Buds3 Pro, Buds4 and
// Buds4 Pro (`new_cycle_order_settled`; not read at all until 2026-12-21).
#[test]
fn noise_cycle_is_read_only_where_its_order_is_settled() {
    for m in GALAXY_MODELS
        .iter()
        .filter(|m| m.caps.noise_control && !m.caps.legacy_header)
    {
        let mut p = zeros(20, 64);
        p[21] = 0x25; // old order: right off, anc; left ambient. New: right ambient, off; left adaptive
        let got = extended(m, &p).noise_cycle;
        let reads = matches!(
            m.id,
            GalaxyModelId::BudsPro
                | GalaxyModelId::Buds2
                | GalaxyModelId::Buds2Pro
                | GalaxyModelId::BudsCore
        );
        if reads {
            assert_eq!(
                got,
                Present(NoiseCycle {
                    left: CycleSet {
                        off: false,
                        ambient: true,
                        anc: false,
                        adaptive: false,
                    },
                    right: CycleSet {
                        off: true,
                        ambient: false,
                        anc: true,
                        adaptive: false,
                    },
                }),
                "{}",
                m.name
            );
        } else if matches!(
            m.id,
            GalaxyModelId::Buds3Pro | GalaxyModelId::Buds4 | GalaxyModelId::Buds4Pro
        ) {
            // provenance: derived-upstream: GalaxyBudsClient ExtendedStatusUpdateDecoder.cs:468-479
            // (9896f5e), BudsLink galaxyBudsSocket.js:385-393 (a7fce99).
            assert_eq!(
                got,
                Present(NoiseCycle {
                    left: CycleSet {
                        off: false,
                        ambient: false,
                        anc: false,
                        adaptive: true,
                    },
                    right: CycleSet {
                        off: true,
                        ambient: true,
                        anc: false,
                        adaptive: false,
                    },
                }),
                "{}",
                m.name
            );
        } else {
            assert_eq!(got, NotInLayout, "{}", m.name);
        }
    }
    // The three layouts before the Pro have no cycle byte.
    for id in [
        GalaxyModelId::Buds,
        GalaxyModelId::BudsPlus,
        GalaxyModelId::BudsLive,
    ] {
        assert_eq!(extended(model(id), &zeros(20, 64)).noise_cycle, NotInLayout);
    }
}

// The touch byte with one bit for each gesture is read on the models whose touch message is known (`messages/more.rs`), and stays
// unread on the others that have it: the Buds3 and Buds3 FE.
#[test]
fn the_touch_byte_is_read_where_its_message_is_known() {
    for m in &GALAXY_MODELS {
        let mut p = zeros(20, 64);
        p[10] = 0x80;
        let s = extended(m, &p);
        let expected = match m.id {
            GalaxyModelId::Buds3 | GalaxyModelId::Buds3Fe => NotInLayout,
            // the whole byte is the lock: 0x80 is not one of its values
            GalaxyModelId::Buds
            | GalaxyModelId::BudsPlus
            | GalaxyModelId::BudsLive
            | GalaxyModelId::BudsPro => continue,
            GalaxyModelId::Buds2
            | GalaxyModelId::Buds2Pro
            | GalaxyModelId::BudsFe
            | GalaxyModelId::BudsCore
            | GalaxyModelId::Buds3Pro
            | GalaxyModelId::Buds4
            | GalaxyModelId::Buds4Pro
            | GalaxyModelId::T1 => Present(false),
        };
        assert_eq!(s.touch_lock, expected, "{}", m.name);
    }
}

// A field of a feature the model does not have is not in its layout, even where the byte exists.
#[test]
fn features_the_model_lacks_are_not_in_its_layout() {
    let buds2 = extended(model(GalaxyModelId::Buds2), &zeros(20, 64));
    assert_eq!(buds2.detect_conversations, NotInLayout);
    assert_eq!(buds2.conversation_timeout, NotInLayout);
    // provenance: observed, galaxy/captures/buds2_ambient_level.txt: the Buds2 has the level.
    assert_eq!(buds2.ambient_level, Present(0));
    assert_eq!(buds2.anc_level, NotInLayout);
    let pro = extended(model(GalaxyModelId::BudsPro), &zeros(20, 64));
    assert_eq!(pro.charging, NotInLayout);
    assert!(matches!(pro.detect_conversations, Present(false)));
    assert!(matches!(pro.anc_level, Present(0)));
    let buds3 = extended(model(GalaxyModelId::Buds3), &zeros(20, 64));
    assert_eq!(buds3.ambient_custom, NotInLayout);
    assert_eq!(buds3.sidetone, NotInLayout);
    assert_eq!(buds3.detect_conversations, NotInLayout);
    assert!(matches!(buds3.stereo_balance, Present(0)));
}

// derived-doc: GalaxyBudsClient ExtendedStatusUpdateDecoder.cs:299 (Buds+, byte 10) and :340 (Buds
// Live and later, byte 8), commit 9896f5e; PairFree docs/samsung/PROTOCOL.md:414 (the same places,
// read from Samsung's own apps), commit 0ebba78. The 2019 Buds have the ambient type in byte 8 and no
// such switch in either source.
#[test]
fn the_low_latency_switch_is_byte_10_on_the_plus_and_byte_8_later() {
    for m in &GALAXY_MODELS {
        let at = match m.id {
            GalaxyModelId::Buds => {
                let ones = vec![1; 64];
                assert_eq!(extended(m, &ones).low_latency, NotInLayout, "{}", m.name);
                continue;
            }
            // Samsung's app names no such switch for it.
            GalaxyModelId::T1 => continue,
            GalaxyModelId::BudsPlus => 10,
            GalaxyModelId::BudsLive
            | GalaxyModelId::BudsPro
            | GalaxyModelId::Buds2
            | GalaxyModelId::Buds2Pro
            | GalaxyModelId::BudsFe
            | GalaxyModelId::Buds3
            | GalaxyModelId::Buds3Pro
            | GalaxyModelId::Buds3Fe
            | GalaxyModelId::BudsCore
            | GalaxyModelId::Buds4
            | GalaxyModelId::Buds4Pro => 8,
        };
        // No revision gate: revision 1 carries it too.
        let mut p = zeros(1, 64);
        assert_eq!(extended(m, &p).low_latency, Present(false), "{}", m.name);
        p[at] = 1;
        assert_eq!(extended(m, &p).low_latency, Present(true), "{}", m.name);
        p[at] = 2;
        let odd = extended(m, &p).low_latency;
        assert_eq!(odd, OutOfRange { raw: 2 }, "{}", m.name);
        let short = extended(m, &p[..at]).low_latency;
        assert_eq!(short, Field::Absent, "{}", m.name);
    }
}

// ---- 0x60 ----

// derived-upstream: galaxyBudsSocket.js _parseStatusUpdate :492-510 (batteries 1 and 2, wear 5,
// case 6 except on the first Buds, mask 7 where `chargingState`); PairFree basicStatus
// (SamsungSession.kt), 46e760b.
#[test]
fn status_push_of_the_first_buds_has_no_case() {
    let m = model(GalaxyModelId::Buds);
    assert_eq!(
        status(m, &[0, 70, 95, 1, 0, 16, 99, 0x15]),
        Ok(StatusUpdate {
            left: 70,
            right: 95,
            wear: Present(Wear {
                left: WearState::Wearing,
                right: NOT_WORN
            }),
            case: None,
            charging: None,
        })
    );
    // A wear byte no source lists (2) says nothing of the wear, and the batteries beside it are read.
    // The whole push was dropped until 2026-12-22, which left the wear of an older message in place as
    // if it were current (rule A1).
    let odd = status(m, &[0, 70, 95, 1, 0, 2]).unwrap();
    assert_eq!((odd.left, odd.right), (70, 95));
    assert_eq!(odd.wear, OutOfRange { raw: 2 });
    assert_eq!(
        status(m, &[0, 70, 95, 1, 0]),
        Err(MessageError::TooShort { id: 0x60, len: 5 })
    );
}

// provenance: derived-upstream: a battery of 0 is an earbud that is not connected (BudsLink
// galaxyBudsSocket.js `_processBattery` :251-262, c7d169b, `disconnected`). The 2019 wear byte has no
// code for that: its bit is 0 as for an earbud that is out of the ear, so 0 must not read as that.
#[test]
fn a_first_buds_earbud_with_no_battery_is_not_connected() {
    let m = model(GalaxyModelId::Buds);
    let wear = |left, right, b| {
        let push = status(m, &[0, left, right, 1, 0, b]).unwrap().wear;
        let mut p = zeros(3, 15);
        (p[2], p[3], p[6]) = (left, right, b);
        assert_eq!(extended(m, &p).wear, push, "{left} {right} {b}");
        push
    };
    let away = WearState::Disconnected;
    let is = |left, right| Present(Wear { left, right });
    assert_eq!(wear(0, 95, 0), is(away, NOT_WORN));
    assert_eq!(wear(70, 0, 16), is(WearState::Wearing, away));
    assert_eq!(wear(0, 0, 0), is(away, away));
    // One that says it is worn stays worn: the safe side.
    assert_eq!(wear(0, 95, 16), is(WearState::Wearing, NOT_WORN));
}

#[test]
fn status_push_carries_the_case_and_charging_the_model_has() {
    for m in &GALAXY_MODELS {
        let p = [0, 80, 81, 1, 0, 0x11, 60, 0x14];
        let s = status(m, &p).unwrap();
        assert_eq!(s.left, 80, "{}", m.name);
        assert_eq!(s.right, 81, "{}", m.name);
        if m.id == GalaxyModelId::Buds {
            assert_eq!(s.case, None);
            continue;
        }
        assert_eq!(
            s.wear,
            Present(Wear {
                left: WearState::Wearing,
                right: WearState::Wearing
            }),
            "{}",
            m.name
        );
        assert_eq!(s.case, Some(60), "{}", m.name);
        let charging = Charging {
            left: true,
            right: true,
            case: false,
        };
        assert_eq!(
            s.charging,
            if m.caps.charging_state {
                Some(charging)
            } else {
                None
            },
            "{}",
            m.name
        );
        // A push without the charging byte keeps its batteries; charging is not known.
        let short = status(m, p.get(..7).unwrap()).unwrap();
        assert_eq!((short.left, short.right), (80, 81), "{}", m.name);
        assert_eq!(short.case, Some(60), "{}", m.name);
        assert_eq!(short.charging, None, "{}", m.name);
    }
}

// ---- framing of the 2019 Buds ----

// derived-upstream: PairFree PROTOCOL.md section 2 and SamsungPacket.kt (`FE`, type, 1-byte
// length of id + payload + CRC, id, payload, CRC low byte first, `EE`; a request has type 0),
// 46e760b. BudsLink's own `_isLegacy` is never set at c7d169b, so its legacy header is dead code;
// the recording in `recorded` (type 1, length 0x12 for 15 payload bytes) is the evidence.
#[test]
fn legacy_framing_is_complete_both_ways() {
    let m = model(GalaxyModelId::Buds);
    assert_eq!(Framing::of(&m.caps), Framing::Legacy);
    let request = Request::ExtendedStatus.frame(m).unwrap();
    assert_eq!(
        encode(Framing::Legacy, &request),
        Ok(vec![0xfe, 0x00, 0x03, 0x61, 0x87, 0x7c, 0xee])
    );
    // The earbuds answer with type 1; the type byte is not part of the frame we keep.
    let raw = bytes("fe0112610300465f0100000000020107002201a575ee");
    let frame = decode_frame(Framing::Legacy, &raw).unwrap();
    assert_eq!(frame.id, 0x61);
    assert_eq!(frame.payload.len(), 15);
    assert_eq!(encode(Framing::Legacy, &frame).unwrap().len(), raw.len());
    // The standard framing does not read it, nor the legacy framing a standard frame.
    assert!(decode_frame(Framing::Standard, &raw).is_err());
    let standard = encode(Framing::Standard, &frame).unwrap();
    assert!(decode_frame(Framing::Legacy, &standard).is_err());
}
