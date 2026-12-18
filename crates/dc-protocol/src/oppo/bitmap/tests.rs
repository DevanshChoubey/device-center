//! Tests of the command bitmap decoder.

use super::*;

// observed by a third party: realme Buds Air7 Pro, the `0x8100` reply in hakimifr/realme-buds
// tests/test_real_capture.py:17-19 (b8122f9), payload `00 BF 4F 5A E6 65 DC 40 04`. Its test
// (:41-45) asserts 32 set bits, bits 3, 7, 8, 10, 34, 38, 43 and 54 set, and 56 clear.
const AIR7_PRO: [u8; 9] = [0x00, 0xBF, 0x4F, 0x5A, 0xE6, 0x65, 0xDC, 0x40, 0x04];

// derived-private: PN-OPPO-104 (a capture): OnePlus Buds 4 `065414`, `00 FF 77 5A EA 67 0E 20 07`;
// it enables neither `0x0422` nor `0x012A` (bit 47, PN-OPPO-245).
const BUDS4: [u8; 9] = [0x00, 0xFF, 0x77, 0x5A, 0xEA, 0x67, 0x0E, 0x20, 0x07];

#[test]
fn the_air7_pro_capture_reads_as_its_own_test_says() {
    let caps = Capabilities::from_reply(&AIR7_PRO).unwrap();
    let set: Vec<u16> = (0..72).filter(|b| caps.has_bit(*b)).collect();
    assert_eq!(set.len(), 32);
    for bit in [3, 7, 8, 10, 34, 38, 43, 54] {
        assert!(caps.has_bit(bit), "{bit}");
    }
    assert!(!caps.has_bit(56));
    // derived-private: PN-OPPO-245: the Air7 Pro lists `0x012A` (bit 47).
    assert!(caps.has_bit(SPATIAL_TYPE));
}

#[test]
fn the_buds4_capture_has_no_spatial_type() {
    let caps = Capabilities::from_reply(&BUDS4).unwrap();
    assert!(!caps.has_bit(SPATIAL_TYPE));
    // derived-private: PN-OPPO-245: bit 38 is the bass level (`0x0124`, `0x041B`); the Buds 4 has
    // it (BudsLink deviceConfigs/OnePlusBuds4.js, `dynamicBassOpo`, c7d169b).
    assert!(caps.has_bit(BASS_LEVEL));
}

// derived-private: PN-OPPO-245: bits past the bitmap's length are off.
#[test]
fn bits_past_the_end_are_off() {
    let caps = Capabilities::from_reply(&[0x00, 0xFF]).unwrap();
    assert!((0..8).all(|b| caps.has_bit(b)));
    assert!(!caps.has_bit(8) && !caps.has_bit(GAME_SOUND) && !caps.has_bit(u16::MAX));
    let none = Capabilities::from_reply(&[0x00]).unwrap();
    assert!(!none.has_bit(0));
}

// A reply with a non-zero status, or none at all, is not a bitmap: nothing is assumed.
#[test]
fn a_refused_or_empty_reply_is_no_bitmap() {
    assert_eq!(Capabilities::from_reply(&[]), None);
    assert_eq!(Capabilities::from_reply(&[0x01, 0xFF]), None);
}

// The bit numbers, typed out: derived-private: PN-OPPO-245 (bit 38 `0x0124` `0x041B`, bit 43
// `0xEF03` `0x041E`, bit 47 `0x0422` `0x012A`, bit 49 `0x0423` `0x012B`). Second source for 38, 47
// and 49: OP22007/Sony-Sound-Studio src-tauri/src/oneplus.rs (c089ec8) :259, :422, :1195.
#[test]
fn the_bits_are_the_sources_numbers() {
    assert_eq!(
        (BASS_LEVEL, BUDS_RENDER_3D, SPATIAL_TYPE, GAME_SOUND),
        (38, 43, 47, 49)
    );
}

// Bit 7 (`0403`): PN-OPPO-247; Sony-Sound-Studio oneplus.rs :422-425 (`capability(support, 7)` for
// the switch path) and docs/research/oneplus-heymelody.md :110. Bit 41: `EF01` in PN-OPPO-247,
// `0423` in Sony-Sound-Studio's notes :116, so it is named disputed.
#[test]
fn the_switch_bit_and_the_disputed_bit() {
    assert_eq!((SWITCH_SET, GAME_SOUND_DISPUTED), (7, 41));
    // the Buds 4 capture (PN-OPPO-104) sets both
    let buds4 = Capabilities::from_reply(&BUDS4).unwrap();
    assert!(buds4.has_bit(SWITCH_SET) && buds4.has_bit(GAME_SOUND_DISPUTED));
}

// derived-private: PN-OPPO-410, with the capture it quotes (the Buds 4's).
#[test]
fn the_buds4_bitmap_enables_its_commands() {
    let b = Capabilities::from_reply(&BUDS4).unwrap();
    for command in [
        0x0100, 0x0103, 0x0105, 0x0106, 0x010C, 0x010D, 0x010F, 0x0124, 0x0205, 0x012F,
    ] {
        assert!(b.allows(command), "{command:#06x}");
    }
    // not a command this app sends
    assert!(!b.allows(0x0130));
    // sent by the paced init, on no bit: the init never asks the bitmap for them
    assert!(!b.allows(0x0200) && !b.allows(0x0201));
}

// derived-private: PN-OPPO-410 (bits 0, 8, 10, 22, 38, 56); bits 3, 5, 7, 29 and 34 as their
// constants cite.
#[test]
fn bits_name_their_commands() {
    let none = Capabilities::from_reply(&[0x00, 0x00]).unwrap();
    assert!(none.allows(0x0106) && none.allows(0x010D) && none.allows(0x0100));
    // byte and bit typed out: bit n is bit n % 8 of byte n / 8
    let table: [(usize, u8, &[u16]); 11] = [
        (0, 0, &[0x0105]),
        (0, 3, &[0x0108, 0x0401]),
        (0, 5, &[0x0400]),
        (0, 7, &[0x0403]),
        (1, 0, &[0x010C, 0x0404]),
        (1, 2, &[0x010F, 0x0406]),
        (2, 6, &[0x0205]),
        (3, 5, &[0x0112]),
        (4, 2, &[0x0122]),
        (4, 6, &[0x0124, 0x041B]),
        (7, 0, &[0x012F]),
    ];
    for (byte, bit, commands) in table {
        let mut p = vec![0x00; 9];
        p[byte + 1] = 1 << bit;
        let one = Capabilities::from_reply(&p).unwrap();
        for (_, _, others) in table {
            for command in others {
                assert!(!none.allows(*command), "{command:#06x}");
                assert_eq!(
                    one.allows(*command),
                    commands.contains(command),
                    "byte {byte} bit {bit}: {command:#06x}"
                );
            }
        }
    }
    let mut p = vec![0x00; 9];
    p[8] = 0x02;
    assert!(!Capabilities::from_reply(&p).unwrap().allows(0x012F));
    // a short bitmap: bits past its end are off
    assert!(
        !Capabilities::from_reply(&[0x00, 0xFF])
            .unwrap()
            .allows(0x010C)
    );
}

// A status alone is a reply that says nothing about any bit.
#[test]
fn a_status_alone_covers_nothing() {
    let caps = Capabilities::from_reply(&[0x00]).unwrap();
    assert!(!caps.covers(0));
    assert!(!caps.allows(0x0105) && caps.allows(0x0106));
}

// Every request this app sends is on the decoder's list, so none is ever "not listed" by mistake.
#[test]
fn every_sent_request_has_its_bit() {
    let all =
        Capabilities::from_reply(&[0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]).unwrap();
    for s in crate::oppo::guard::SENT {
        assert!(all.allows(s.command), "{:#06x}", s.command);
    }
}
