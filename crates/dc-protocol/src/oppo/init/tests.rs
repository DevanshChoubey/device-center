//! Expected values: derived-private PN-OPPO-405, PN-OPPO-410, PN-OPPO-411 and PN-OPPO-412, laid
//! out by hand; the Buds 4 bitmap bytes are the ones PN-OPPO-410 quotes (`00 FF 77 5A EA 67 0E 20
//! 07`).

use super::*;
use crate::oppo::models::Feature;

#[test]
fn the_counter_runs_from_01_to_bf() {
    assert_eq!(next_paced_seq(0x00), 0x01);
    assert_eq!(next_paced_seq(0x01), 0x02);
    assert_eq!(next_paced_seq(0xBE), 0xBF);
    assert_eq!(next_paced_seq(0xBF), 0x01);
    // never the switch read's 00, the battery read's F0 or C0-DF
    let mut seq = 0;
    for _ in 0..600 {
        seq = next_paced_seq(seq);
        assert!((0x01..=0xBF).contains(&seq));
    }
}

#[test]
fn the_buds4_bitmap() {
    let b = Bitmap::parse(&[0x00, 0xFF, 0x77, 0x5A, 0xEA, 0x67, 0x0E, 0x20, 0x07]).unwrap();
    for command in [
        0x0100, 0x0103, 0x0105, 0x0106, 0x010C, 0x010D, 0x010F, 0x0124, 0x0205, 0x012F,
    ] {
        assert!(b.allows(command), "{command:#06x}");
    }
    // not a command this app sends
    assert!(!b.allows(0x0200) && !b.allows(0x0201) && !b.allows(0x0130));
}

#[test]
fn bits_name_their_commands() {
    // byte 1 bit 0 (8), byte 1 bit 2 (10), byte 2 bit 6 (22), byte 4 bit 6 (38), byte 7 bit 0 (56)
    let none = Bitmap::parse(&[0x00, 0x00]).unwrap();
    assert!(none.allows(0x0106) && none.allows(0x010D) && none.allows(0x0100));
    for command in [0x0105, 0x010C, 0x010F, 0x0205, 0x0124, 0x012F] {
        assert!(!none.allows(command), "{command:#06x}");
    }
    let one = |byte: usize, bit: u8| {
        let mut p = vec![0x00; 9];
        p[byte + 1] = 1 << bit;
        Bitmap::parse(&p).unwrap()
    };
    assert!(one(0, 0).allows(0x0105));
    assert!(one(1, 0).allows(0x010C));
    assert!(one(1, 2).allows(0x010F));
    assert!(one(2, 6).allows(0x0205));
    assert!(one(4, 6).allows(0x0124));
    assert!(one(7, 0).allows(0x012F));
    assert!(!one(7, 1).allows(0x012F));
    // a short bitmap: bits past its end are off
    assert!(!Bitmap::parse(&[0x00, 0xFF]).unwrap().allows(0x010C));
}

#[test]
fn a_bitmap_reply_without_status_or_bytes_is_none() {
    assert_eq!(Bitmap::parse(&[]), None);
    assert_eq!(Bitmap::parse(&[0x00]), None);
    assert_eq!(Bitmap::parse(&[0x01, 0xFF]), None);
}

#[test]
fn offered_codes_are_counted() {
    assert_eq!(
        offered_codes(&[
            0x00, 0x09, 0x01, 0x02, 0x03, 0x04, 0x08, 0x0B, 0xF1, 0xF2, 0xF3
        ]),
        Some(vec![0x01, 0x02, 0x03, 0x04, 0x08, 0x0B, 0xF1, 0xF2, 0xF3])
    );
    assert_eq!(
        offered_codes(&[0x00, 0x02, 0x02, 0x01]),
        Some(vec![0x02, 0x01])
    );
    assert_eq!(offered_codes(&[0x00, 0x00]), Some(vec![]));
    assert_eq!(offered_codes(&[0x00, 0x03, 0x01]), None);
    assert_eq!(offered_codes(&[0x01, 0x01, 0x01]), None);
    assert_eq!(offered_codes(&[0x00]), None);
}

#[test]
fn a_batch_reply_is_its_answers() {
    // two answers (battery, noise), then one cut short
    let frame = Frame {
        command: BATCH_REPLY,
        seq: 7,
        payload: vec![
            0x00, 0x03, 0x06, 0x01, 0x04, 0x00, 0x00, 0x01, 0x01, 0x64, 0x0C, 0x01, 0x02, 0x00,
            0x00, 0x02, 0x0D, 0x01, 0x09, 0x00, 0x00,
        ],
    };
    assert_eq!(
        unbatch(&frame),
        [
            Frame {
                command: 0x8106,
                seq: 7,
                payload: vec![0x00, 0x01, 0x01, 0x64]
            },
            Frame {
                command: 0x810C,
                seq: 7,
                payload: vec![0x00, 0x02]
            }
        ]
    );
    // fewer answers than the count says, an empty list, another command
    let short = Frame {
        command: BATCH_REPLY,
        seq: 1,
        payload: vec![0x00, 0x02, 0x0F, 0x01, 0x02, 0x00, 0x00, 0x01],
    };
    assert_eq!(unbatch(&short).len(), 1);
    let empty = Frame {
        command: BATCH_REPLY,
        seq: 1,
        payload: vec![0x00, 0x00],
    };
    assert_eq!(unbatch(&empty), []);
    let other = Frame {
        command: 0x8106,
        seq: 1,
        payload: vec![0x00, 0x01, 0x06, 0x01, 0x00, 0x00],
    };
    assert_eq!(unbatch(&other), []);
    // a non-zero status, and an answer naming the batch itself
    let refused = Frame {
        command: BATCH_REPLY,
        seq: 1,
        payload: vec![0x01, 0x01, 0x06, 0x01, 0x00, 0x00],
    };
    assert_eq!(unbatch(&refused), []);
    let nested = Frame {
        command: BATCH_REPLY,
        seq: 1,
        payload: vec![
            0x00, 0x02, 0x2F, 0x01, 0x00, 0x00, 0x0F, 0x01, 0x01, 0x00, 0x00,
        ],
    };
    assert_eq!(
        unbatch(&nested),
        [Frame {
            command: 0x810F,
            seq: 1,
            payload: vec![0x00]
        }]
    );
}

#[test]
fn init_requests_are_laid_out() {
    static IDS: [Feature; 2] = [Feature::InEarDetection, Feature::DualConnection];
    assert_eq!(
        InitRequest::BroadcastCodes.encode(3).unwrap(),
        [0xAA, 0x07, 0x00, 0x00, 0x00, 0x02, 0x03, 0x00, 0x00]
    );
    assert_eq!(
        InitRequest::Subscribe(vec![0x01, 0x02, 0x03])
            .encode(4)
            .unwrap(),
        [
            0xAA, 0x0B, 0x00, 0x00, 0x05, 0x02, 0x04, 0x04, 0x00, 0x03, 0x01, 0x02, 0x03
        ]
    );
    assert_eq!(
        InitRequest::Subscribe(vec![0x01, 0x02]).encode(4).unwrap(),
        [
            0xAA, 0x0A, 0x00, 0x00, 0x05, 0x02, 0x04, 0x03, 0x00, 0x02, 0x01, 0x02
        ]
    );
    assert_eq!(
        InitRequest::SubscribeOne(0x03).encode(9).unwrap(),
        [0xAA, 0x08, 0x00, 0x00, 0x01, 0x02, 0x09, 0x01, 0x00, 0x03]
    );
    let batch = InitRequest::Batch(vec![
        Request::FeatureSwitches(&IDS),
        Request::NoiseControl,
        Request::Battery,
    ]);
    assert_eq!(
        batch.payload(),
        [
            0x03, 0x0D, 0x01, 0x03, 0x00, 0x02, 0x04, 0x11, 0x0C, 0x01, 0x02, 0x00, 0x01, 0x01,
            0x06, 0x01, 0x00, 0x00
        ]
    );
    assert!(batch.encode(5).is_ok());
}
